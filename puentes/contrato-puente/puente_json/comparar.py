"""Que cambio entre dos fotos puente.json de un mismo puente: geometria, secciones, cargas, casos, resultados.

Las listas de objetos con nombre se emparejan por nombre (no por posicion), asi que reordenar no cuenta como
cambio. Los numeros se comparan con tolerancia relativa. No se comparan la fecha de extraccion ni la huella.
"""
from __future__ import annotations

from typing import Any

SIN_COMPARAR = frozenset({"origen.extraido", "origen.huella", "origen.ruta", "origen.archivo", "id"})
TOLERANCIA = 1e-9


def _clave(lista: list) -> str | None:
    """Campo que identifica a los elementos de la lista, si todos lo tienen y no se repite."""
    for campo in ("nombre", "indice", "lado", "luz_anterior"):
        if all(isinstance(x, dict) and campo in x for x in lista):
            valores = [x[campo] for x in lista]
            if len(set(map(str, valores))) == len(valores):
                return campo
    return None


def _igual(a: Any, b: Any, tolerancia: float) -> bool:
    numeros = all(isinstance(x, (int, float)) and not isinstance(x, bool) for x in (a, b))
    return abs(a - b) <= tolerancia * max(1.0, abs(a), abs(b)) if numeros else a == b


def comparar(antes: Any, despues: Any, tolerancia: float = TOLERANCIA) -> list[dict]:
    """Lista de diferencias: {'ruta', 'antes', 'despues'}. Lo que falta en un lado va como None con 'cambio'."""
    cambios: list[dict] = []
    _nodo(antes, despues, "", tolerancia, cambios)
    return cambios


def _nodo(a: Any, b: Any, ruta: str, tol: float, cambios: list[dict]) -> None:
    if ruta in SIN_COMPARAR:
        return
    if isinstance(a, dict) and isinstance(b, dict):
        for k in sorted(set(a) | set(b)):
            hija = "%s.%s" % (ruta, k) if ruta else k
            if k not in a:
                cambios.append({"ruta": hija, "cambio": "nuevo", "antes": None, "despues": b[k]})
            elif k not in b:
                cambios.append({"ruta": hija, "cambio": "quitado", "antes": a[k], "despues": None})
            else:
                _nodo(a[k], b[k], hija, tol, cambios)
    elif isinstance(a, list) and isinstance(b, list):
        campo = _clave(a) if _clave(a) == _clave(b) else None
        if campo and (a or b):
            da, db = ({str(x[campo]): x for x in lado} for lado in (a, b))
            for k in sorted(set(da) | set(db)):
                hija = "%s[%s]" % (ruta, k)
                if k not in da:
                    cambios.append({"ruta": hija, "cambio": "nuevo", "antes": None, "despues": db[k]})
                elif k not in db:
                    cambios.append({"ruta": hija, "cambio": "quitado", "antes": da[k], "despues": None})
                else:
                    _nodo(da[k], db[k], hija, tol, cambios)
        elif len(a) != len(b):
            cambios.append({"ruta": ruta, "cambio": "longitud", "antes": len(a), "despues": len(b)})
        else:
            for i, (x, y) in enumerate(zip(a, b)):
                _nodo(x, y, "%s[%d]" % (ruta, i), tol, cambios)
    elif not _igual(a, b, tol):
        cambios.append({"ruta": ruta, "cambio": "valor", "antes": a, "despues": b})
