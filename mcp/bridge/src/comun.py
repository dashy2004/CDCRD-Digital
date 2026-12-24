"""Piezas comunes de las herramientas: respuesta, errores de la API y validaciones de entrada."""
from __future__ import annotations

import functools
import logging
import math
from typing import Any, Callable

from comthread import com_call
from turno import ErrorTurno

logger = logging.getLogger('bridge_mcp_server')

KN_M_C = 6  # eUnits.kN_m_C
TOL = 1e-6


class ErrorApi(RuntimeError):
    """La API devolvio un codigo distinto de 0 o no guardo lo que se le pidio."""


def ok(**kw) -> dict:
    return {"ok": True, **kw}


def err(msg: str, **kw) -> dict:
    return {"ok": False, "error": msg, **kw}


def herramienta(fn: Callable) -> Callable:
    """Ejecuta en el hilo COM y convierte cualquier fallo en una respuesta de error explicita.

    Si la herramienta ya habia dado de alta algo (servidor.altas), el error dice que quedo a medias.
    """
    @functools.wraps(fn)
    def envoltura(servidor, /, *args, **kwargs) -> dict:      # solo posicional: hay herramientas con 'puente='
        servidor.altas = ()
        try:
            return fn(servidor, *args, **kwargs)
        except (ErrorApi, ErrorTurno, ValueError) as e:
            mensaje = str(e)
        except Exception as e:
            logger.exception("Fallo en %s", fn.__name__)
            mensaje = "%s: %s" % (type(e).__name__, e)
        if not servidor.altas:
            return err(mensaje)
        return err("%s. Quedo a medias en el modelo abierto: %s; use otro nombre o reabra la copia sin guardar"
                   % (mensaje, ", ".join(servidor.altas)), a_medias=list(servidor.altas))
    return com_call(envoltura)


def llamar(nombre: str, metodo: Callable, *args: Any) -> list:
    """Llama a la API y devuelve sus salidas. El codigo de retorno es el ultimo valor; si no es 0, falla."""
    r = metodo(*args)
    salidas, ret = (list(r[:-1]), r[-1]) if isinstance(r, (list, tuple)) else ([], r)
    if ret != 0:
        raise ErrorApi("%s devolvio %s" % (nombre, ret))
    return salidas


def igual(que: str, leido: Any, esperado: Any) -> None:
    """Comprueba lo leido de vuelta contra lo escrito."""
    if isinstance(esperado, (list, tuple)):
        leido = list(leido or ())
        if len(leido) != len(esperado):
            raise ErrorApi("%s: se escribio %s y se leyo %s" % (que, list(esperado), leido))
        for i, (a, b) in enumerate(zip(leido, esperado)):
            igual("%s[%d]" % (que, i), a, b)
        return
    numerico = isinstance(esperado, (int, float)) and not isinstance(esperado, bool)
    if not (abs(leido - esperado) <= TOL if numerico else leido == esperado):
        raise ErrorApi("%s: se escribio %s y se leyo %s" % (que, esperado, leido))


def positivo(que: str, valor: float) -> float:
    v = finito(que, valor)
    if v <= 0:
        raise ValueError("%s debe ser mayor que 0 (recibido %s)" % (que, valor))
    return v


def finito(que: str, valor: float) -> float:
    if isinstance(valor, bool) or not isinstance(valor, (int, float)) or not math.isfinite(valor):
        raise ValueError("%s debe ser un numero finito (recibido %r)" % (que, valor))
    return float(valor)


def nombre_valido(que: str, valor: str) -> str:
    if not isinstance(valor, str) or not valor.strip():
        raise ValueError("%s es obligatorio" % que)
    return valor.strip()
