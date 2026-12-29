"""Sonda de puentes: por qué no contesta el puente de API de un programa.

Un puente (pyRevit, Open API, un complemento con servidor HTTP) puede no
contestar por causas que desde fuera se ven igual —la llamada expira— y que
piden cosas opuestas:

- el programa no está abierto;
- está abierto en la pantalla de inicio, sin documento: el puente cuelga
  del documento, no del programa, y esperar no sirve;
- hay documento pero el complemento aún no escucha: esperar sí sirve;
- el puente contesta, pero una llamada quedó en vuelo y bloquea la cola del
  hilo de la API: reintentar no sirve y solo añade llamadas a la cola.

Por defecto la sonda mira solo la tabla de procesos del sistema: no abre,
no activa y no consulta el programa. ``--puente`` y ``--api`` sí hablan con
el servidor del puente, siempre en 127.0.0.1; úselos respetando el turno o
el bloqueo que su equipo tenga sobre ese programa.

    python tools/sonda_puente.py revit --version-esperada 2027
    python tools/sonda_puente.py revit --puente --api --esperar 180
    python tools/sonda_puente.py --proceso MiPrograma --patron-documento "(?P<doc>.+)"

Solo biblioteca estándar. La lista de procesos usa PowerShell: es de Windows.
"""

from __future__ import annotations

import argparse
import http.client
import json
import os
import re
import socket
import subprocess
import sys
import time
import urllib.error
import urllib.request
from dataclasses import dataclass, replace

HOST = "127.0.0.1"
HEALTHY = ("sano", "puente_vivo", "documento_abierto")
_NAME = re.compile(r"[A-Za-z0-9_.\-]{1,64}")
_ROUTE = re.compile(r"/[A-Za-z0-9_\-./~%?=&]*")


class _NoRedirect(urllib.request.HTTPRedirectHandler):
    """Una redirección sacaría la sonda de 127.0.0.1: se devuelve tal cual, sin seguirla."""

    def redirect_request(self, *_args, **_kwargs):
        return None


# Sin proxy del entorno y sin seguir redirecciones: la sonda no sale de esta máquina.
_OPENER = urllib.request.build_opener(urllib.request.ProxyHandler({}), _NoRedirect)

ADVICE = {
    "sin_proceso": "El programa no está abierto. El puente no lo arranca: se abre con su "
                   "documento.",
    "proceso_distinto": "El proceso o la versión no son los esperados. No escribir: comprobar "
                        "qué versión pide el proyecto y qué proceso tiene el documento.",
    "sin_documento": "El programa está abierto sin documento. El puente cuelga del documento, "
                     "no del programa: abrir uno. Esperar no sirve.",
    "documento_abierto": "Hay documento abierto. El puente no se sondeó (--puente).",
    "puente_no_escucha": "Hay documento, pero el puerto del puente está cerrado. Tras abrir el "
                         "documento puede tardar minutos (--esperar); si no levanta, el "
                         "complemento no está cargado.",
    "puente_sin_respuesta": "El puerto está abierto pero la ruta ligera no contesta: el "
                            "servidor del puente está colgado.",
    "puente_vivo": "El puente contesta. La cola de la API no se sondeó (--api).",
    "cola_bloqueada": "El puente contesta pero la ruta que pasa por la API expira: una llamada "
                      "quedó en vuelo y bloquea la cola. Reintentar no sirve. Lo destraba "
                      "recargar el complemento o reiniciar el programa, y eso lo decide quien "
                      "responde por los documentos abiertos.",
    "sano": "El puente contesta y la cola de la API corre.",
}


@dataclass(frozen=True)
class Profile:
    """Cómo reconocer un programa y su puente."""

    process: str
    document: str | None = None  # regex con grupo «doc» sobre el título de la ventana
    version: str | None = None  # regex con grupo «version» sobre el título o el ejecutable
    port: int | None = None
    light: str | None = None  # ruta que no pasa por el hilo de la API
    api: str | None = None  # ruta que sí pasa


PROFILES = {
    # Título con documento comprobado en Revit 2027: «… - [Proyecto - Vista]».
    "revit": Profile("Revit", r"\[(?P<doc>.+?) - [^\[\]]+\]\s*$", r"Revit (?P<version>\d{4})",
                     48884, "/revit_mcp/status/", "/revit_mcp/list_levels/"),
    # Comprobado: sin modelo cargado la ventana principal no tiene título.
    "tekla": Profile("TeklaStructures", r"(?P<doc>.+)", r"(?P<version>\d{4}(?:\.\d+)?)"),
}


def parse_processes(text: str) -> list[dict]:
    """Interpreta la salida JSON de PowerShell: nada, un objeto o una lista."""
    text = text.strip()
    if not text:
        return []
    data = json.loads(text)
    return [data] if isinstance(data, dict) else list(data)


def run_powershell(script: str) -> str:
    """Ejecuta un guion de PowerShell y devuelve su salida, siempre en UTF-8.

    PowerShell 5.1 escribe en la página de códigos de la consola; sin fijar
    UTF-8, un título de ventana con tildes llega ilegible.
    """
    done = subprocess.run(
        ["powershell", "-NoProfile", "-NonInteractive", "-Command",
         "[Console]::OutputEncoding = [Text.Encoding]::UTF8; " + script],
        capture_output=True, text=True, encoding="utf-8", errors="replace", timeout=30)
    if done.returncode != 0:
        raise RuntimeError(f"PowerShell falló: {(done.stderr or '').strip()}")
    return done.stdout or ""


def list_processes(name: str) -> list[dict]:
    """Procesos con ese nombre: PID, título de ventana, ejecutable y arranque."""
    if not _NAME.fullmatch(name):
        raise ValueError(f"Nombre de proceso no válido: {name!r}")
    if os.name != "nt":
        raise RuntimeError("La lista de procesos de la sonda solo funciona en Windows.")
    # Sin coincidencias Get-Process deja un código de salida 1: se sale con 0 a propósito.
    return parse_processes(run_powershell(
        f"$found = @(Get-Process -Name '{name}' -ErrorAction SilentlyContinue); "
        "if ($found.Count -eq 0) { exit 0 }; $found | Select-Object "
        "@{n='pid';e={$_.Id}},@{n='title';e={$_.MainWindowTitle}},@{n='exe';e={$_.Path}},"
        "@{n='started';e={try { $_.StartTime.ToString('s') } catch { $null }}} "
        "| ConvertTo-Json -Compress; exit 0"))


def check_port(port: int) -> int:
    if not 1 <= port <= 65535:
        raise ValueError(f"Puerto fuera de rango: {port}")
    return port


def port_open(port: int, timeout: float = 1.0) -> bool:
    with socket.socket(socket.AF_INET, socket.SOCK_STREAM) as probe:
        probe.settimeout(timeout)
        return probe.connect_ex((HOST, check_port(port))) == 0


def fetch(port: int, route: str, timeout: float) -> dict:
    """GET a una ruta del puente en 127.0.0.1; lo que falle se devuelve, no se lanza.

    No usa el proxy del entorno ni sigue redirecciones: una respuesta 3xx
    cuenta como que la ruta no contestó.
    """
    if not _ROUTE.fullmatch(route):
        raise ValueError(f"Ruta de puente no válida: {route!r}. Debe empezar por «/».")
    started = time.monotonic()
    try:
        with _OPENER.open(f"http://{HOST}:{check_port(port)}{route}", timeout=timeout) as reply:
            status, error = reply.status, None
    except urllib.error.HTTPError as exc:
        status, error = exc.code, f"HTTP {exc.code}"
    except TimeoutError:
        status, error = None, "expira"
    except urllib.error.URLError as exc:
        status, error = None, "expira" if isinstance(exc.reason, TimeoutError) else str(
            exc.reason)
    except (http.client.HTTPException, OSError) as exc:
        status, error = None, f"respuesta que no es HTTP: {exc!r}"
    return {"route": route, "ok": status == 200, "status": status, "error": error,
            "seconds": round(time.monotonic() - started, 2)}


def describe(process: dict, profile: Profile) -> dict:
    """Añade a un proceso el documento y la versión que su título deja ver."""
    title = (process.get("title") or "").strip()
    found = re.search(profile.document, title) if profile.document and title else None
    version = None
    for text in (process.get("exe") or "", title):  # el título puede traer otros números
        match = re.search(profile.version, text) if profile.version else None
        if match:
            version = match.group("version")
            break
    return {"pid": process.get("pid"), "title": title, "exe": process.get("exe"),
            "started": process.get("started"), "version": version,
            "document": found.group("doc").strip() if found else None}


def _choose(processes: list[dict], expected_pid: int | None,
            expected_version: str | None) -> dict | None:
    """El proceso esperado; si no se dice cuál, el que tiene documento."""
    if expected_version is not None:
        processes = [p for p in processes if p["version"] == expected_version]
    if expected_pid is not None:
        return next((p for p in processes if p["pid"] == expected_pid), None)
    return next((p for p in processes if p["document"]), processes[0] if processes else None)


def _bridge_state(profile: Profile, *, api: bool, timeouts: tuple[float, float], port_check,
                  opener) -> tuple[str, dict]:
    if profile.port is None or profile.light is None:
        raise ValueError("Este perfil no declara puerto y ruta ligera: no hay puente HTTP "
                         "que sondear.")
    detail: dict = {"port": profile.port, "listening": port_check(profile.port)}
    if not detail["listening"]:
        return "puente_no_escucha", detail
    detail["light"] = opener(profile.port, profile.light, timeouts[0])
    if not detail["light"]["ok"]:
        return "puente_sin_respuesta", detail
    if not api:
        return "puente_vivo", detail
    if profile.api is None:
        raise ValueError("Este perfil no declara una ruta que pase por la API.")
    detail["api"] = opener(profile.port, profile.api, timeouts[1])
    return ("sano" if detail["api"]["ok"] else "cola_bloqueada"), detail


def probe(profile: Profile, *, expected_pid: int | None = None,
          expected_version: str | None = None, bridge: bool = False, api: bool = False,
          timeouts: tuple[float, float] = (5.0, 10.0), lister=list_processes,
          port_check=port_open, opener=fetch) -> dict:
    """Diagnostica un puente. Sin ``bridge`` ni ``api`` no contacta con el programa."""
    processes = [describe(process, profile) for process in lister(profile.process)]
    chosen = _choose(processes, expected_pid, expected_version)
    result: dict = {"process": profile.process, "processes": processes, "chosen": chosen,
                    "bridge": None, "warnings": []}
    if len(processes) > 1:
        result["warnings"].append(
            f"Hay {len(processes)} procesos {profile.process}. La identidad del proceso se "
            "lee dentro de la misma llamada que escribe, no antes.")
    if not processes:
        state = "sin_proceso"
    elif chosen is None:
        state = "proceso_distinto"
    elif profile.document and not chosen["document"]:
        state = "sin_documento"
    elif bridge or api:
        state, result["bridge"] = _bridge_state(profile, api=api, timeouts=timeouts,
                                                port_check=port_check, opener=opener)
    else:
        state = "documento_abierto"
    result.update(state=state, ok=state in HEALTHY, advice=ADVICE[state])
    return result


def wait(run, seconds: float, *, interval: float = 5.0, clock=time.monotonic,
         sleep=time.sleep) -> dict:
    """Repite la sonda mientras el puente esté levantando.

    Solo ``puente_no_escucha`` se arregla esperando; cualquier otro estado se
    devuelve en el acto, para no gastar la espera donde no sirve.
    """
    started = clock()
    while True:
        result = run()
        result["waited_seconds"] = round(clock() - started, 1)
        if result["state"] != "puente_no_escucha" or clock() - started >= seconds:
            return result
        sleep(interval)


def _parser() -> argparse.ArgumentParser:
    cli = argparse.ArgumentParser(
        description="Diagnostica por qué no contesta el puente de API de un programa.")
    cli.add_argument("perfil", nargs="?", choices=sorted(PROFILES),
                     help="Programa conocido; sin él, use --proceso")
    cli.add_argument("--proceso", help="Nombre del proceso, sin .exe")
    cli.add_argument("--patron-documento", help="Regex con grupo «doc» sobre el título")
    cli.add_argument("--puerto", type=int)
    cli.add_argument("--ruta-ligera")
    cli.add_argument("--ruta-api")
    cli.add_argument("--pid-esperado", type=int)
    cli.add_argument("--version-esperada")
    cli.add_argument("--puente", action="store_true",
                     help="Sondear el puerto y la ruta ligera (contacta con el puente)")
    cli.add_argument("--api", action="store_true",
                     help="Sondear además una ruta que pasa por el hilo de la API")
    cli.add_argument("--esperar", type=float, default=0.0, metavar="SEG",
                     help="Reintentar hasta SEG segundos mientras el puente levanta")
    cli.add_argument("--tiempo-ligera", type=float, default=5.0)
    cli.add_argument("--tiempo-api", type=float, default=10.0)
    return cli


def _profile(args: argparse.Namespace) -> Profile:
    if args.perfil:
        base = PROFILES[args.perfil]
    elif args.proceso:
        base = Profile(args.proceso)
    else:
        raise ValueError("Indique un perfil conocido o --proceso.")
    changes = {"process": args.proceso, "document": args.patron_documento, "port": args.puerto,
               "light": args.ruta_ligera, "api": args.ruta_api}
    profile = replace(base, **{key: value for key, value in changes.items() if value is not None})
    if profile.document and "(?P<doc>" not in profile.document:
        raise ValueError("--patron-documento necesita un grupo con nombre «doc».")
    return profile


def main(argv: list[str] | None = None) -> int:
    for stream in (sys.stdout, sys.stderr):
        if hasattr(stream, "reconfigure"):
            stream.reconfigure(encoding="utf-8")
    args = _parser().parse_args(argv)
    try:
        profile = _profile(args)

        def run() -> dict:
            return probe(profile, expected_pid=args.pid_esperado,
                         expected_version=args.version_esperada,
                         bridge=args.puente or args.api, api=args.api,
                         timeouts=(args.tiempo_ligera, args.tiempo_api))

        result = wait(run, args.esperar) if args.esperar > 0 else run()
    except (ValueError, RuntimeError, OSError, OverflowError, re.error,
            subprocess.TimeoutExpired) as exc:
        print(json.dumps({"ok": False, "error": str(exc)}, ensure_ascii=False), file=sys.stderr)
        return 2
    print(json.dumps(result, ensure_ascii=False, indent=2))
    return 0 if result["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
