"""Lectura en vivo por el servidor de CSiBridge del repositorio (mcp/bridge), con su turno.

CSiBridge admite una instancia y un modelo abierto. Este modulo no se conecta por su cuenta: usa la clase
`Bridge` del servidor, que en cada acceso comprueba el turno, el PID y el modelo. Sin ella no se lee en vivo.
"""
from __future__ import annotations

import importlib
import os
import sys
from pathlib import Path
from typing import Any, Callable

from .lectura import ErrorLectura

VARIABLE = "CSIBRIDGE_SERVIDOR"
LOCK_TEXTO = "CSIBRIDGE_LOCK_MANUAL"      # la lee el servidor al crear su turno
RELATIVA = Path("mcp", "bridge", "src")


def carpeta_servidor(indicada: Path | None = None) -> Path:
    """La indicada, la de la variable de entorno o la de este repositorio."""
    pedida = indicada or (Path(os.environ[VARIABLE]) if os.environ.get(VARIABLE) else None)
    candidatas = [pedida] if pedida else [p / RELATIVA for p in Path(__file__).resolve().parents]
    for c in candidatas:
        if (c / "Bridge.py").is_file() and (c / "turno.py").is_file():
            return c
    raise ErrorLectura("no encuentro el servidor de CSiBridge con turno (mcp/bridge/src con Bridge.py y turno.py). "
                       f"Indique su carpeta con --servidor o con {VARIABLE}, o dibuje desde una foto `puente`")


def exigir_lock_de_texto() -> None:
    """El servidor solo respeta el lock escrito a mano si conoce su ruta: sin ella pisaria a quien lo tenga."""
    ruta = os.environ.get(LOCK_TEXTO)
    if ruta is None:
        raise ErrorLectura(f"defina {LOCK_TEXTO} con la ruta del lock de texto de CSiBridge, o vacia si ya nadie lo usa")
    if ruta and not Path(ruta).parent.is_dir():
        raise ErrorLectura(f"{LOCK_TEXTO}: no existe la carpeta de {ruta}")


def cargar(carpeta: Path) -> tuple[Any, Callable]:
    """(servidor, envoltura que ejecuta en su hilo COM)."""
    if str(carpeta) not in sys.path:
        sys.path.insert(0, str(carpeta))
    try:
        return importlib.import_module("Bridge").Bridge(), importlib.import_module("comthread").com_call
    except ImportError as e:
        raise ErrorLectura(f"el servidor de {carpeta} no se puede cargar: {e}") from e


class _ModeloVigilado:
    """Cada acceso vuelve a pasar por la puerta del servidor: turno, PID y modelo."""

    def __init__(self, servidor: Any):
        self._servidor = servidor

    def __getattr__(self, nombre: str) -> Any:
        return getattr(self._servidor._modelo(), nombre)


def leer_con_turno(leer: Callable[[Any], dict], sesion: str, modelo: str, carpeta: Path | None = None) -> dict:
    """Toma el turno, ejecuta `leer(modelo)` y suelta el turno pase lo que pase. No espera: si esta ocupado, falla."""
    if not sesion.strip() or not modelo.strip():
        raise ErrorLectura("diga quien lee (--sesion) y que modelo debe estar abierto (--modelo)")
    exigir_lock_de_texto()
    servidor, en_hilo_com = cargar(carpeta_servidor(carpeta))
    r = servidor.tomar_turno(sesion, "leer las tablas para los planos", modelo_esperado=modelo)
    if not r["ok"]:
        raise ErrorLectura(r["error"])
    try:
        if r["pid_csibridge"] is None:
            raise ErrorLectura("no hay un CSiBridge abierto; este programa no lo arranca")
        return en_hilo_com(lambda: leer(_ModeloVigilado(servidor)))()
    finally:
        servidor.soltar_turno()
