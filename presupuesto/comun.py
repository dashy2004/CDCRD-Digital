"""Utilidades compartidas: texto normalizado, números escritos como texto y lectura de JSON."""
from __future__ import annotations

import json
import re
import unicodedata
from typing import Any

_NUMERO = re.compile(r"[-+]?\s*(?:[A-Za-z]{0,3}\$)?\s*[\d.,\s]*\d")


class ErrorEntrada(Exception):
    """Configuración o archivo de entrada que no se puede usar."""


def normalizar(texto: Any) -> str:
    """Minúsculas y sin acentos; '²' y '³' pasan a '2' y '3'."""
    plano = unicodedata.normalize("NFKD", str(texto if texto is not None else ""))
    return "".join(c for c in plano if not unicodedata.combining(c)).lower().strip()


def normalizar_unidad(unidad: Any) -> str:
    """Unidad sin acentos, espacios ni puntos: 'M²' y 'm2.' quedan como 'm2'."""
    return re.sub(r"[\s.]", "", normalizar(unidad))


def a_numero(valor: Any, separador_decimal: str = ".") -> float | None:
    """Convierte a número o devuelve None. Los booleanos y el texto libre no son números.

    Con separador_decimal '.', la coma es separador de miles; con ',', lo es el punto.
    """
    if isinstance(valor, bool) or valor is None:
        return None
    if isinstance(valor, (int, float)):
        return float(valor)
    texto = str(valor).strip()
    if not _NUMERO.fullmatch(texto):
        return None
    texto = re.sub(r"[^\d.,\-]", "", texto)
    if separador_decimal == ",":
        texto = texto.replace(".", "").replace(",", ".")
    else:
        texto = texto.replace(",", "")
    try:
        return float(texto)
    except ValueError:
        return None


def cargar_json(ruta: str) -> dict:
    """Lee un JSON de configuración; acepta UTF-8 con o sin BOM."""
    try:
        with open(ruta, encoding="utf-8-sig") as archivo:
            datos = json.load(archivo)
    except (OSError, ValueError) as error:
        raise ErrorEntrada(f"no se pudo leer la configuración {ruta}: {error}") from error
    if not isinstance(datos, dict):
        raise ErrorEntrada(f"la configuración {ruta} debe ser un objeto JSON")
    return datos
