"""Comprobacion de forma contra puente.schema.json, sin dependencias.

Entiende solo las palabras clave que usa ese esquema (type, const, enum, required, properties,
additionalProperties, items, minItems, maxItems, minLength, minimum, exclusiveMinimum, pattern, $ref a $defs).
Una palabra clave nueva en el esquema hace fallar la carga: no se ignora en silencio.
"""
from __future__ import annotations

import json
import re
from functools import lru_cache
from pathlib import Path
from typing import Any

RUTA_ESQUEMA = Path(__file__).resolve().parents[1] / "puente.schema.json"
CONOCIDAS = frozenset({"$schema", "$id", "$defs", "$ref", "title", "description", "type", "const", "enum",
                       "required", "properties", "additionalProperties", "items", "minItems", "maxItems",
                       "minLength", "minimum", "exclusiveMinimum", "pattern"})


def _es(tipo: str, v: Any) -> bool:
    if tipo == "null":
        return v is None
    if tipo == "boolean":
        return isinstance(v, bool)
    if tipo == "string":
        return isinstance(v, str)
    if tipo == "object":
        return isinstance(v, dict)
    if tipo == "array":
        return isinstance(v, list)
    numero = isinstance(v, (int, float)) and not isinstance(v, bool)
    if tipo == "number":
        return numero and v == v and abs(v) != float("inf")          # ni NaN ni infinito
    if tipo == "integer":
        return numero and float(v).is_integer()
    raise ValueError("tipo de esquema desconocido: " + tipo)


def _revisar_esquema(nodo: Any, donde: str = "#") -> None:
    if isinstance(nodo, dict):
        if "properties" in nodo or "type" in nodo or "$ref" in nodo or "enum" in nodo or "const" in nodo:
            raras = set(nodo) - CONOCIDAS
            if raras:
                raise ValueError("el esquema usa palabras que este validador no entiende en %s: %s"
                                 % (donde, ", ".join(sorted(raras))))
        for k, v in nodo.items():
            if k in ("const", "enum"):
                continue
            if k in ("properties", "$defs"):
                for nombre, hijo in v.items():
                    _revisar_esquema(hijo, "%s/%s/%s" % (donde, k, nombre))
            else:
                _revisar_esquema(v, "%s/%s" % (donde, k))


@lru_cache(maxsize=1)
def cargar_esquema() -> dict:
    esquema = json.loads(RUTA_ESQUEMA.read_text(encoding="utf-8"))
    _revisar_esquema(esquema)
    return esquema


def comprobar(dato: Any, esquema: dict | None = None) -> list[str]:
    """Lista de faltas de forma, cada una con su ruta. Vacia si cumple."""
    raiz = esquema or cargar_esquema()
    errores: list[str] = []
    _nodo(dato, raiz, raiz, "", errores)
    return errores


def _nodo(v: Any, e: dict, raiz: dict, ruta: str, errores: list[str]) -> None:
    if "$ref" in e:
        e = raiz["$defs"][e["$ref"].rsplit("/", 1)[1]]
    aqui = ruta or "(raiz)"
    if "const" in e and v != e["const"]:
        errores.append("%s: debe ser %s" % (aqui, json.dumps(e["const"], ensure_ascii=False)))
        return
    if "enum" in e and v not in e["enum"]:
        errores.append("%s: %s no es uno de %s" % (aqui, json.dumps(v, ensure_ascii=False),
                                                   json.dumps(e["enum"], ensure_ascii=False)))
        return
    if "type" in e:
        tipos = e["type"] if isinstance(e["type"], list) else [e["type"]]
        if not any(_es(t, v) for t in tipos):
            errores.append("%s: se esperaba %s y hay %s" % (aqui, " o ".join(tipos), json.dumps(v, ensure_ascii=False)[:60]))
            return
    if isinstance(v, dict):
        props = e.get("properties", {})
        for k in e.get("required", []):
            if k not in v:
                errores.append("%s: falta '%s'" % (aqui, k))
        if e.get("additionalProperties") is False:
            for k in sorted(set(v) - set(props)):
                errores.append("%s: '%s' no esta en el contrato" % (aqui, k))
        for k, hijo in props.items():
            if k in v:
                _nodo(v[k], hijo, raiz, "%s.%s" % (ruta, k) if ruta else k, errores)
    elif isinstance(v, list):
        if len(v) < e.get("minItems", 0):
            errores.append("%s: hacen falta al menos %d elementos y hay %d" % (aqui, e["minItems"], len(v)))
        if "maxItems" in e and len(v) > e["maxItems"]:
            errores.append("%s: caben %d elementos y hay %d" % (aqui, e["maxItems"], len(v)))
        if "items" in e:
            for i, x in enumerate(v):
                _nodo(x, e["items"], raiz, "%s[%d]" % (ruta, i), errores)
    elif isinstance(v, str):
        if len(v) < e.get("minLength", 0):
            errores.append("%s: no puede estar vacio" % aqui)
        if "pattern" in e and not re.search(e["pattern"], v):
            errores.append("%s: no cumple el patron %s" % (aqui, e["pattern"]))
    elif isinstance(v, (int, float)) and not isinstance(v, bool):
        if "minimum" in e and v < e["minimum"]:
            errores.append("%s: %s es menor que %s" % (aqui, v, e["minimum"]))
        if "exclusiveMinimum" in e and v <= e["exclusiveMinimum"]:
            errores.append("%s: %s debe ser mayor que %s" % (aqui, v, e["exclusiveMinimum"]))
