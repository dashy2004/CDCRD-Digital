"""Turno de CSiBridge entre servidores MCP y guiones: solo cabe una instancia y un modelo abierto.

Tres piezas, cada una con un fin:
- un MUTEX de Windows con nombre: quien lo tiene, tiene el turno. No se puede fingir ni olvidar: si el
  proceso muere, Windows lo suelta.
- un LOCK en disco (JSON) con el dueno, el PID de CSiBridge y el modelo. Solo lo escribe quien tiene el
  mutex; con el mutex libre, lo que diga el archivo es basura de un proceso muerto.
- una COLA en disco por orden de llegada. Solo el primero puede tomar el mutex.

Nadie roba un turno. Caduca solo: el proceso que lo tiene lo suelta al pasar N minutos sin llamadas.
Un lock escrito a mano (el `csibridge.lock` del protocolo) se respeta: mientras exista, nadie toma el turno.
"""
from __future__ import annotations

import atexit
import contextlib
import json
import logging
import os
import sys
import threading
import time
import uuid
from concurrent.futures import ThreadPoolExecutor
from typing import Any, Callable, Iterator

from procesos_win import Mutex, Proceso, inicio_de, proceso_vivo, procesos_por_nombre

logger = logging.getLogger('bridge_mcp_server')

PROGRAMA = "CSiBridge.exe"
CARPETA = r"C:\Documentos\AIQ-CSiBridge\_turno"
NOMBRE = "AIQ-CSiBridge"
CADUCA_MIN, CADUCA_MAX_MIN = 20, 120      # minutos sin llamadas tras los que el dueno suelta el turno
ESPERA_CADUCA_S = 600                     # un puesto en la cola se pierde si no se vuelve a pedir en este plazo
LATIDO_S = 10                             # cada cuanto se escribe el ultimo uso en el lock
ESPERA_MUTEX_MS, ESPERA_COLA_MS = 200, 2000
MARCA_SERVIDOR = "ficha_servidor:"


class ErrorTurno(RuntimeError):
    """No se tiene el turno, o la instancia o el modelo ya no son los del turno."""


def _hora(t: float | None) -> str:
    if not t:
        return "?"
    mismo_dia = time.localtime(t)[:3] == time.localtime()[:3]
    return time.strftime("%H:%M" if mismo_dia else "%Y-%m-%d %H:%M", time.localtime(t))


def _leer_json(ruta: str) -> Any:
    try:
        with open(ruta, "r", encoding="utf-8") as f:
            return json.load(f)
    except (OSError, ValueError):
        return None


def _misma_ruta(a: str, b: str) -> bool:
    return os.path.normcase(os.path.abspath(a)) == os.path.normcase(os.path.abspath(b)) if a and b else a == b


def describir(reg: dict) -> str:
    """«X» desde hh:mm (para ...; modelo ...; ultimo uso hh:mm)."""
    if not reg or not reg.get("dueno"):
        return "un proceso sin registrar"
    partes = ["para: %s" % reg.get("para", "?")]
    if reg.get("pid_csibridge"):
        partes.append("CSiBridge PID %s" % reg["pid_csibridge"])
    if reg.get("modelo"):
        partes.append("modelo %s" % os.path.basename(reg["modelo"]))
    partes.append("último uso %s" % _hora(reg.get("latido")))
    partes.append("caduca tras %s min sin uso" % reg.get("caduca_sin_uso_min", "?"))
    return "«%s» desde %s (%s)" % (reg["dueno"], _hora(reg.get("desde")), "; ".join(partes))


class Turno:
    """Un turno por proceso. Seguro entre hilos: el mutex vive en un hilo propio."""

    def __init__(self, carpeta: str | None = None, nombre: str = NOMBRE, lock_manual: str | None = None,
                 listar: Callable[[], list[Proceso]] | None = None, reloj: Callable[[], float] = time.time,
                 espera_caduca_s: float = ESPERA_CADUCA_S):
        self.carpeta = carpeta or os.environ.get("CSIBRIDGE_TURNO_DIR") or CARPETA
        self.lock_manual = os.environ.get("CSIBRIDGE_LOCK_MANUAL", "") if lock_manual is None else lock_manual
        self.ficha = uuid.uuid4().hex[:12]
        self._listar = listar or (lambda: procesos_por_nombre(PROGRAMA))
        self._reloj, self._espera_caduca_s = reloj, espera_caduca_s
        self._yo = Proceso(os.getpid(), inicio_de(os.getpid()))
        self._candado = threading.RLock()
        self._reg: dict | None = None
        self._en_curso, self._ultimo_uso, self._latido_escrito = 0, 0.0, 0.0
        self._aviso = ""                   # por que se perdio el turno, para decirlo en la siguiente llamada
        self._temporizador: threading.Timer | None = None
        self._id_hilo: int | None = None
        self._hilo = ThreadPoolExecutor(max_workers=1, thread_name_prefix="turno")
        self._mutex, self._mutex_cola = self._en_hilo(
            lambda: (Mutex("Global\\%s-turno" % nombre), Mutex("Global\\%s-cola" % nombre)))
        atexit.register(self.cerrar)

    # ---- rutas ------------------------------------------------------------
    @property
    def ruta_lock(self) -> str:
        return os.path.join(self.carpeta, "csibridge.lock.json")

    @property
    def ruta_cola(self) -> str:
        return os.path.join(self.carpeta, "cola.json")

    @property
    def ruta_bitacora(self) -> str:
        return os.path.join(self.carpeta, "turno.log")

    # ---- hilo del mutex -----------------------------------------------------
    def _en_hilo(self, fn: Callable, *args: Any) -> Any:
        """Todo lo que toca el mutex corre en un unico hilo. No llamar con _candado tomado."""
        if threading.get_ident() == self._id_hilo:
            return fn(*args)

        def tarea() -> Any:
            self._id_hilo = threading.get_ident()
            return fn(*args)
        return self._hilo.submit(tarea).result()

    # ---- disco ------------------------------------------------------------
    def _escribir_json(self, ruta: str, dato: Any) -> None:
        os.makedirs(self.carpeta, exist_ok=True)
        tmp = "%s.%s.tmp" % (ruta, self.ficha)
        with open(tmp, "w", encoding="utf-8") as f:
            json.dump(dato, f, ensure_ascii=False, indent=1)
        for intento in range(5):
            try:
                os.replace(tmp, ruta)
                return
            except PermissionError:            # otro proceso lo esta leyendo en este instante
                if intento == 4:
                    raise
                time.sleep(0.05)

    def _anotar(self, evento: str, **datos: Any) -> None:
        try:
            os.makedirs(self.carpeta, exist_ok=True)
            linea = "%s %s %s\n" % (time.strftime("%Y-%m-%dT%H:%M:%S"), evento,
                                    json.dumps({"ficha": self.ficha, **datos}, ensure_ascii=False))
            with open(self.ruta_bitacora, "a", encoding="utf-8") as f:
                f.write(linea)
        except OSError as e:
            logger.warning("No se pudo anotar el turno en la bitacora: %s", e)

    def _manual_ajeno(self) -> str:
        """Texto del lock escrito a mano, si lo hay. El que escribe un servidor solo vale con el mutex tomado,
        asi que aqui no cuenta: de ese caso responde el mutex."""
        if not self.lock_manual:
            return ""
        try:
            with open(self.lock_manual, "r", encoding="utf-8", errors="replace") as f:
                texto = f.read().strip()
        except OSError:
            return ""
        return "" if MARCA_SERVIDOR in texto else (texto or "(lock vacío)")

    def _escribir_manual(self, reg: dict) -> None:
        if not self.lock_manual:
            return
        texto = ("sesion: %s\nmodelo: %s\ndesde: %s\npara: %s\npid_csibridge: %s\n%s %s (lo escribe y lo borra "
                 "el servidor MCP; detalle en %s)\n" % (
                     reg["dueno"], reg.get("modelo") or "sin fijar", time.strftime("%Y-%m-%d %H:%M", time.localtime(reg["desde"])),
                     reg["para"], reg.get("pid_csibridge") or "sin fijar", MARCA_SERVIDOR, self.ficha, self.ruta_lock))
        try:
            with open(self.lock_manual, "w", encoding="utf-8") as f:
                f.write(texto)
        except OSError as e:
            logger.warning("No se pudo escribir el lock de texto %s: %s", self.lock_manual, e)

    def _borrar_lo_mio(self) -> None:
        reg = _leer_json(self.ruta_lock)
        if isinstance(reg, dict) and reg.get("ficha") == self.ficha:
            with contextlib.suppress(OSError):
                os.remove(self.ruta_lock)
        if self.lock_manual:
            try:
                with open(self.lock_manual, "r", encoding="utf-8", errors="replace") as f:
                    mio = "%s %s" % (MARCA_SERVIDOR, self.ficha) in f.read()
                if mio:
                    os.remove(self.lock_manual)
            except OSError:
                pass

    def _guardar_reg(self) -> None:
        """Vuelca el registro al lock. Llamar con _candado tomado."""
        if self._reg is None:
            return
        self._reg = {**self._reg, "latido": self._ultimo_uso, "latido_hora": time.strftime(
            "%Y-%m-%dT%H:%M:%S", time.localtime(self._ultimo_uso))}
        self._latido_escrito = self._ultimo_uso
        try:
            self._escribir_json(self.ruta_lock, self._reg)
        except OSError as e:
            logger.warning("No se pudo escribir el lock del turno: %s", e)

    # ---- cola -------------------------------------------------------------
    def _con_cola(self, cambio: Callable[[list], list]) -> list:
        if not self._mutex_cola.tomar(ESPERA_COLA_MS):
            raise ErrorTurno("La cola del turno está ocupada por otro proceso; repita la llamada.")
        try:
            en_disco = _leer_json(self.ruta_cola)
            en_disco = en_disco if isinstance(en_disco, list) else []
            ahora = self._reloj()
            vivos = [e for e in en_disco if isinstance(e, dict) and ahora - e.get("latido", 0) <= self._espera_caduca_s
                     and proceso_vivo(e.get("pid_servidor", 0), e.get("inicio_servidor", 0))]
            nueva = cambio(vivos)
            if nueva != en_disco:
                self._escribir_json(self.ruta_cola, nueva)
            return nueva
        finally:
            self._mutex_cola.soltar()

    # ---- estado -----------------------------------------------------------
    def estado(self) -> dict:
        """Quien tiene el turno, quien espera y que instancias hay. No toma nada ni usa COM."""
        return self._en_hilo(self._estado)

    def _ocupante(self) -> dict | None:
        """Registro de quien tiene el mutex; None si esta libre. Sin dueno conocido: {}."""
        with self._candado:
            if self._reg is not None:
                return dict(self._reg)
        if self._mutex.tomar(0):               # sondeo: se suelta al instante
            self._mutex.soltar()
            return None
        reg = _leer_json(self.ruta_lock)
        return reg if isinstance(reg, dict) else {}

    def _foto(self) -> tuple:
        """Ocupante, lock manual y cola leidos de una vez, con la cola cerrada: quien toma o suelta el turno
        lo hace tambien con la cola cerrada, asi que nunca se ve un turno a medio tomar."""
        visto = {}

        def leer(cola: list) -> list:
            visto["ocupante"] = self._ocupante()
            return cola
        cola = self._con_cola(leer)
        return visto["ocupante"], self._manual_ajeno(), cola

    def _estado(self) -> dict:
        ocupante, manual, cola = self._foto()
        with self._candado:
            mio = self._reg is not None
        return {"libre": ocupante is None and not manual, "mio": mio, "ocupante": ocupante,
                "lock_manual": manual, "ruta_lock_manual": self.lock_manual,
                "cola": [{"dueno": e["dueno"], "para": e["para"], "pidio": _hora(e["pedido"])} for e in cola],
                "instancias": [p.pid for p in self._listar()], "carpeta": self.carpeta, "ficha": self.ficha}

    def _texto_ocupado(self, ocupante: dict | None, manual: str, cola: list) -> str:
        if ocupante is not None:
            quien = "CSiBridge está ocupado por %s." % describir(ocupante)
        elif manual:
            quien = ("CSiBridge está ocupado según el lock escrito a mano en %s: «%s». Ese lock lo borra su dueño "
                     "o Emil; este servidor no lo reclama." % (self.lock_manual, " | ".join(manual.splitlines())))
        else:
            antes = next((e for e in cola if e["ficha"] != self.ficha), None)
            quien = "CSiBridge está libre, pero antes va «%s», que pidió a las %s." % (
                antes["dueno"], _hora(antes["pedido"])) if antes else "CSiBridge está libre."
        puesto = next((i for i, e in enumerate(cola, 1) if e["ficha"] == self.ficha), 0)
        if puesto:
            quien += (" Su puesto en la cola: %d de %d. Vuelva a llamar a tomar_turno para mantenerlo (se pierde a "
                      "los %d min sin pedir)." % (puesto, len(cola), self._espera_caduca_s // 60))
        return quien

    # ---- pedir y soltar -----------------------------------------------------
    def pedir(self, dueno: str, para: str, minutos: int = CADUCA_MIN) -> dict:
        """Pide el turno. Devuelve {'concedido': bool, 'mensaje': ...}; si no, deja a quien llama en la cola."""
        dueno, para = (dueno or "").strip(), (para or "").strip()
        if not dueno or not para:
            raise ValueError("sesion y para son obligatorios: diga quién toma el turno y para qué")
        if isinstance(minutos, bool) or not isinstance(minutos, int) or not 1 <= minutos <= CADUCA_MAX_MIN:
            raise ValueError("minutos_sin_uso debe ser un entero entre 1 y %d" % CADUCA_MAX_MIN)
        return self._en_hilo(self._pedir, dueno, para, minutos)

    def _pedir(self, dueno: str, para: str, minutos: int) -> dict:
        ahora = self._reloj()
        with self._candado:
            renovado = None
            if self._reg is not None:           # ya era suyo: renueva
                self._reg = {**self._reg, "dueno": dueno, "para": para, "caduca_sin_uso_min": minutos}
                self._ultimo_uso = ahora
                self._guardar_reg()
                renovado = dict(self._reg)
        if renovado is not None:
            self._escribir_manual(renovado)
            self._armar(minutos * 60.0)          # el plazo puede haber cambiado
            return {"concedido": True, "renovado": True, "registro": renovado,
                    "mensaje": "El turno ya era suyo; renovado."}
        visto = {}

        def cambio(cola: list) -> list:
            """Con la cola cerrada: apuntarse y, si toca, tomar el mutex y escribir el lock."""
            if any(e["ficha"] == self.ficha for e in cola):
                cola = [{**e, "dueno": dueno, "para": para, "latido": ahora} if e["ficha"] == self.ficha else e
                        for e in cola]
            else:
                cola = [*cola, {"ficha": self.ficha, "dueno": dueno, "para": para, "pid_servidor": self._yo.pid,
                                "inicio_servidor": self._yo.inicio, "pedido": ahora, "latido": ahora}]
            visto["manual"] = self._manual_ajeno()
            primero = cola[0]["ficha"] == self.ficha
            if visto["manual"] or not primero or not self._mutex.tomar(ESPERA_MUTEX_MS):
                visto["ocupante"] = self._ocupante()
                return cola
            try:
                reg = {"version": 1, "ficha": self.ficha, "dueno": dueno, "para": para,
                       "pid_servidor": self._yo.pid, "inicio_servidor": self._yo.inicio, "desde": ahora,
                       "desde_hora": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(ahora)),
                       "caduca_sin_uso_min": minutos, "pid_csibridge": None, "inicio_csibridge": None,
                       "modelo": None}
                with self._candado:
                    self._reg, self._ultimo_uso, self._aviso = reg, ahora, ""
                    self._guardar_reg()
                    visto["reg"] = dict(self._reg)
            except BaseException:
                with self._candado:
                    self._reg = None
                self._mutex.soltar()
                raise
            return [e for e in cola if e["ficha"] != self.ficha]

        try:
            cola = self._con_cola(cambio)
        except BaseException:
            # El mutex pudo quedar tomado y la cola sin escribir: sin esto el turno seguiria tomado y sin caducidad.
            self._soltar("se soltó por un fallo al tomarlo")
            raise
        if "reg" not in visto:
            mensaje = self._texto_ocupado(visto["ocupante"], visto["manual"], cola)
            self._anotar("RECHAZADO", dueno=dueno, para=para, ocupante=(visto["ocupante"] or {}).get("dueno"),
                         manual=bool(visto["manual"]))
            return {"concedido": False, "mensaje": mensaje, "ocupante": visto["ocupante"],
                    "lock_manual": visto["manual"],
                    "puesto": next((i for i, e in enumerate(cola, 1) if e["ficha"] == self.ficha), 0),
                    "cola": [e["dueno"] for e in cola]}
        self._escribir_manual(visto["reg"])
        self._armar(minutos * 60.0)
        self._anotar("TOMADO", dueno=dueno, para=para, caduca_min=minutos)
        return {"concedido": True, "renovado": False, "registro": visto["reg"], "mensaje": "Turno tomado."}

    def soltar(self, motivo: str = "soltado") -> dict:
        """Suelta el turno si se tiene. Devuelve si se tenia."""
        return self._en_hilo(self._soltar, motivo)

    def _soltar(self, motivo: str) -> dict:
        with self._candado:
            reg = self._quitar_reg(motivo)
        return self._liberar(reg, motivo)

    def _quitar_reg(self, motivo: str) -> dict | None:
        """Deja de tener el turno EN MEMORIA. Llamar con _candado tomado: desde aqui exigir() ya falla."""
        reg, self._reg = self._reg, None
        if reg is not None and motivo != "soltado":
            self._aviso = "Su turno %s a las %s." % (motivo, _hora(self._reloj()))
        return reg

    def _liberar(self, reg: dict | None, motivo: str) -> dict:
        """Borra el lock y suelta el mutex de un turno ya quitado con _quitar_reg."""
        if reg is None:
            return {"tenia": False}
        with self._candado:
            temporizador, self._temporizador = self._temporizador, None
        if temporizador is not None:
            temporizador.cancel()

        def cambio(cola: list) -> list:
            """Con la cola cerrada, para que nadie vea el mutex tomado sin su lock."""
            self._borrar_lo_mio()
            self._mutex.soltar()
            return [e for e in cola if e["ficha"] != self.ficha]
        try:
            self._con_cola(cambio)
        except Exception as e:                  # la cola no respondio o no se pudo escribir: se suelta igual
            logger.warning("Al soltar el turno fallo la cola (%s); se suelta de todos modos", e)
            with contextlib.suppress(OSError):
                self._borrar_lo_mio()
            with contextlib.suppress(OSError):  # si cambio() ya lo solto, este hilo ya no lo tiene
                self._mutex.soltar()
        minutos = round((self._reloj() - reg["desde"]) / 60.0, 1)
        self._anotar("SOLTADO", dueno=reg["dueno"], motivo=motivo, minutos=minutos)
        return {"tenia": True, "dueno": reg["dueno"], "minutos": minutos, "motivo": motivo}

    def cerrar(self) -> None:
        """Al salir el proceso: suelta y limpia. Si el hilo ya no existe, Windows libera el mutex."""
        try:
            self._en_hilo(self._soltar, "se soltó al cerrar el servidor")
        except RuntimeError:                   # interprete apagandose: el hilo del mutex ya termino
            with self._candado:
                tenia, self._reg = self._reg is not None, None
            if tenia:
                self._borrar_lo_mio()
        self._hilo.shutdown(wait=False)

    @contextlib.contextmanager
    def tomado(self, dueno: str, para: str, minutos: int = CADUCA_MIN) -> Iterator[dict]:
        """Para guiones: `with Turno().tomado("sesion", "para") as reg:`. Falla si esta ocupado."""
        r = self.pedir(dueno, para, minutos)
        if not r["concedido"]:
            raise ErrorTurno(r["mensaje"])
        try:
            yield r["registro"]
        finally:
            self.soltar()

    # ---- caducidad ----------------------------------------------------------
    def _armar(self, segundos: float) -> None:
        t = threading.Timer(max(segundos, 1.0), self._tic)
        t.daemon = True
        with self._candado:
            viejo, self._temporizador = self._temporizador, t
        if viejo is not None:
            viejo.cancel()
        t.start()

    def _tic(self) -> None:
        with contextlib.suppress(RuntimeError):         # interprete apagandose
            self.revisar_caducidad()

    def revisar_caducidad(self) -> bool:
        """Suelta el turno si paso el plazo sin llamadas y no hay ninguna en curso. Devuelve si caduco."""
        return self._en_hilo(self._vencer)

    def _vencer(self) -> bool:
        with self._candado:
            if self._reg is None:
                return False
            minutos = self._reg["caduca_sin_uso_min"]
            resto = self._ultimo_uso + minutos * 60.0 - self._reloj()
            sigue = resto > 0 or self._en_curso > 0
            motivo = "caducó tras %d min sin uso" % minutos
            # Decidir y dejar de tenerlo es un solo paso: una llamada que llegue ahora o renueva antes, o falla.
            reg = None if sigue else self._quitar_reg(motivo)
        if sigue:
            self._armar(max(resto, 5.0))
            return False
        self._liberar(reg, motivo)
        return True

    # ---- comprobacion en cada llamada -----------------------------------------
    def exigir(self) -> dict:
        """El registro del turno, si este proceso lo tiene; si no, ErrorTurno diciendo quien lo tiene."""
        with self._candado:
            if self._reg is not None:
                self._ultimo_uso = self._reloj()
                if self._ultimo_uso - self._latido_escrito >= LATIDO_S:
                    self._guardar_reg()
                return dict(self._reg)
            aviso = self._aviso
        situacion = self._en_hilo(self._situacion)
        raise ErrorTurno(" ".join(x for x in (
            aviso, "Este servidor no tiene el turno de CSiBridge y no ha tocado nada.", situacion,
            "Llame a tomar_turno(sesion, para) antes de cualquier otra herramienta.") if x))

    def _situacion(self) -> str:
        return self._texto_ocupado(*self._foto())

    @contextlib.contextmanager
    def llamada(self) -> Iterator[dict]:
        """Envuelve una llamada: exige el turno y evita que caduque mientras dura."""
        with self._candado:                     # comprobar y contar en un solo paso: la caducidad no cabe en medio
            tengo = self._reg is not None
            if tengo:
                self._en_curso += 1
        if not tengo:
            self.exigir()                       # lanza ErrorTurno diciendo quien lo tiene
            raise ErrorTurno("Este servidor no tiene el turno de CSiBridge.")
        try:
            yield self.exigir()
        finally:
            with self._candado:
                self._en_curso -= 1
                self._ultimo_uso = self._reloj()

    def instancias(self) -> list[Proceso]:
        return self._listar()

    def fijar_instancia(self, proceso: Proceso | None, modelo: str) -> dict:
        """Deja escrito con que instancia y que modelo se tomo el turno."""
        with self._candado:
            if self._reg is None:
                raise ErrorTurno("no se puede fijar la instancia sin tener el turno")
            self._reg = {**self._reg, "pid_csibridge": proceso.pid if proceso else None,
                         "inicio_csibridge": proceso.inicio if proceso else None, "modelo": modelo}
            self._guardar_reg()
            reg = dict(self._reg)
        self._escribir_manual(reg)
        return reg

    def fijar_modelo(self, modelo: str) -> None:
        """El modelo cambio por una herramienta de este mismo servidor (abrir, guardar copia, analizar)."""
        with self._candado:
            if self._reg is None:
                return
            self._reg = {**self._reg, "modelo": modelo}
            self._guardar_reg()
            reg = dict(self._reg)
        self._escribir_manual(reg)

    def comprobar_instancia(self) -> Proceso:
        """La unica instancia viva, que debe ser la del turno."""
        reg = self.exigir()
        vivos = self._listar()
        if len(vivos) > 1:
            raise ErrorTurno("Hay %d instancias de CSiBridge (PID %s) y solo cabe una: no se toca ninguna. "
                             "Cierre la que sobra; lo decide Emil." % (len(vivos), ", ".join(str(p.pid) for p in vivos)))
        if not vivos:
            raise ErrorTurno("No hay CSiBridge abierto. Este servidor no arranca instancias por su cuenta: "
                             "ábralo y llame otra vez a tomar_turno.")
        unico = vivos[0]
        if reg["pid_csibridge"] is None:
            raise ErrorTurno("Cuando tomó el turno no había CSiBridge abierto y ahora hay uno (PID %d). Llame otra "
                             "vez a tomar_turno para fijar la instancia y el modelo." % unico.pid)
        if (unico.pid, unico.inicio) != (reg["pid_csibridge"], reg["inicio_csibridge"]):
            raise ErrorTurno("CSiBridge cambió de instancia: el turno se tomó con el PID %s y ahora corre el PID %d. "
                             "No se ha tocado nada. Llame otra vez a tomar_turno y compruebe qué modelo hay abierto."
                             % (reg["pid_csibridge"], unico.pid))
        return unico

    def comprobar_modelo(self, actual: str) -> None:
        """El modelo abierto debe ser el que se fijo al tomar el turno."""
        esperado = self.exigir()["modelo"]
        if esperado is None or _misma_ruta(esperado, actual):
            return
        raise ErrorTurno("El modelo abierto cambió fuera de este servidor: el turno se tomó con «%s» y ahora hay «%s». "
                         "No se ha tocado nada. Si el cambio es de Emil, pare y pregúntele; si es suyo, llame otra vez "
                         "a tomar_turno para fijar el modelo nuevo." % (esperado or "sin guardar", actual or "sin guardar"))


def main(argv: list[str]) -> int:
    """`python turno.py estado`: imprime quien tiene el turno, sin tomarlo."""
    if argv[1:] != ["estado"]:
        sys.stderr.write("uso: python turno.py estado\n")
        return 2
    sys.stdout.write(json.dumps(Turno().estado(), ensure_ascii=False, indent=1) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv))
