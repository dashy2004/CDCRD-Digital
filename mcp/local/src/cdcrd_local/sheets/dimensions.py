"""Cotas rotuladas y cadenas de cotas de una lámina DXF.

Una cota puede venir como entidad DIMENSION o, en láminas explotadas o
convertidas, como un texto numérico suelto. Las dos se leen. Lo que la
lámina rotula y lo que mide su geometría son datos distintos: se devuelven
los dos y se marca cuándo no coinciden.
"""

from __future__ import annotations

import math
import re
from collections.abc import Iterable
from pathlib import Path
from statistics import median

from .reading import (
    MODEL,
    Window,
    check_window,
    inside,
    layer_matches,
    load,
    spaces,
    text_of,
    walk,
    wcs_xy,
)

_NUMBER = re.compile(r"[-+]?\d+(?:[.,]\d+)?")
_DECIMAL = re.compile(r"[-+]?\d+[.,]\d+")
_ALIGNED_PREFIX = re.compile(r"\\A\d;")
_LABEL = re.compile(r"(?:\\A\d;)?\s*([-+]?\d+(?:[.,]\d+)?)\s*(?:mm|cm|m|\"|')?\s*")
LINEAR, ALIGNED = 0, 1
GAP_FACTOR = 1.5  # un salto mayor que 1,5 veces lo esperado separa dos cadenas
COHERENCE = 0.10  # dispersión admitida entre lo rotulado y lo dibujado


def parse_number(text: str, *, decimals_only: bool = True) -> float | None:
    """Convierte «3.00» o «3,00» en número; cualquier otro rótulo devuelve None."""
    text = text.strip()
    if not (_DECIMAL if decimals_only else _NUMBER).fullmatch(text):
        return None
    return float(text.replace(",", "."))


def _orientation(angle: float) -> str:
    folded = angle % 180.0
    return "horizontal" if folded < 45.0 or folded > 135.0 else "vertical"


def _dimension_angle(entity) -> float:
    if entity.dimtype == ALIGNED:
        delta = entity.dxf.defpoint3 - entity.dxf.defpoint2
        return math.degrees(math.atan2(delta.y, delta.x))
    return float(entity.dxf.get("angle", 0.0))


def parse_label(text: str) -> float | None:
    """Número de un rótulo de cota escrito a mano: admite «2.50 m» y el prefijo «\\A1;»."""
    match = _LABEL.fullmatch(text.strip())
    return float(match.group(1).replace(",", ".")) if match else None


def _scale_factor(entity, space: str, warnings: list[str]) -> float:
    """Factor de escala de la cota: el propio de la entidad antes que el de su estilo.

    Un factor negativo vale solo en una presentación; en el espacio modelo la
    cota imprime su medida tal cual.
    """
    try:
        factor = float(entity.override().get("dimlfac", 1.0))
    except Exception as exc:
        warnings.append(f"DIMENSION en {space}: sin factor de escala legible, se tomó 1 ({exc}).")
        return 1.0
    if factor < 0:
        return 1.0 if space == MODEL else abs(factor)
    return factor or 1.0


def _from_dimension(entity, layer: str, space: str, tolerance: float,
                    warnings: list[str]) -> dict | None:
    """Lee una cota lineal o alineada; las angulares y radiales no forman cadenas."""
    if entity.dimtype not in (LINEAR, ALIGNED):
        return None
    geometry = float(entity.get_measurement())
    measured = geometry * _scale_factor(entity, space, warnings)
    override = entity.dxf.get("text", "").strip()
    written = override not in ("", "<>") and "<>" not in override
    labeled = parse_label(override) if written else None
    angle = _dimension_angle(entity)
    middle = entity.dxf.get("text_midpoint")
    point = wcs_xy(entity, middle) if middle is not None else entity.dxf.defpoint
    line = entity.dxf.defpoint
    horizontal = _orientation(angle) == "horizontal"
    return {
        "source": "DIMENSION",
        "value": round(measured if labeled is None else labeled, 6),
        "measured": round(measured, 6),
        "geometry": round(geometry, 6),
        "label": override or None,
        "mismatch": labeled is not None and abs(labeled - measured) > tolerance,
        "unreadable_label": written and labeled is None,
        "orientation": "horizontal" if horizontal else "vertical",
        "x": round(float(point[0]), 4),
        "y": round(float(point[1]), 4),
        "line": round(float(line[1] if horizontal else line[0]), 4),
        "along": round(float(point[0] if horizontal else point[1]), 4),
        "layer": layer,
    }


def _from_text(entity, layer: str, decimals_only: bool) -> dict | None:
    parts = text_of(entity)
    if parts is None:
        return None
    text, (x, y), _height, angle = parts
    value = parse_number(text, decimals_only=decimals_only)
    if value is None or value <= 0:
        return None
    horizontal = _orientation(angle) == "horizontal"
    raw = entity.dxf.get("text", "") if entity.dxftype() == "MTEXT" else ""
    return {
        "source": "TEXT",
        "value": value,
        "measured": None,
        "geometry": None,
        "label": text.strip(),
        "mismatch": False,
        "unreadable_label": False,
        "exploded_dimension": bool(_ALIGNED_PREFIX.match(raw)),
        "orientation": "horizontal" if horizontal else "vertical",
        "x": round(x, 4),
        "y": round(y, 4),
        "line": round(y if horizontal else x, 4),
        "along": round(x if horizontal else y, 4),
        "layer": layer,
    }


def read_dimensions(source: Path, *, layers: Iterable[str] = (), window: Window | None = None,
                    origin: str = "todas", decimals_only: bool = True,
                    tolerance: float = 0.005, blocks: bool = True,
                    which: str = "modelo") -> dict:
    """Lista las cotas rotuladas de una lámina.

    ``origin`` elige entre «dimension» (entidades de cota), «texto» (números
    sueltos) y «todas». En una entidad de cota, ``geometry`` es la distancia
    en unidades de dibujo, ``measured`` lo que la cota imprime por sí sola
    (geometría por el factor de escala de su estilo) y ``value`` lo que la
    lámina rotula. ``mismatch`` marca el rótulo escrito a mano que no
    coincide con ``measured``. ``unreadable_label`` marca el rótulo escrito a
    mano que no es un número («VAR.», «2½»): ahí ``value`` es la medida, no
    lo rotulado, y hay que mirar la cota.
    """
    if origin not in ("todas", "dimension", "texto"):
        raise ValueError("origen debe ser 'todas', 'dimension' o 'texto'.")
    source = Path(source)
    window = check_window(window)
    layers = tuple(layers)
    warnings: list[str] = []
    rows = []
    for name, layout in spaces(load(source), which):
        for found in walk(layout, name, warnings, blocks=blocks):
            kind = found.entity.dxftype()
            try:
                if kind == "DIMENSION" and origin != "texto":
                    row = _from_dimension(found.entity, found.layer, name, tolerance,
                                          warnings)
                elif kind in ("TEXT", "MTEXT") and origin != "dimension":
                    row = _from_text(found.entity, found.layer, decimals_only)
                else:
                    row = None
            except Exception as exc:
                warnings.append(f"{kind} en {name}: cota ilegible ({exc}).")
                continue
            if row and layer_matches(row["layer"], layers) and inside(window, row["x"], row["y"]):
                rows.append(row)
    rows.sort(key=lambda row: (row["orientation"], row["line"], row["along"]))
    return {"path": str(source.resolve()), "count": len(rows),
            "mismatches": sum(row["mismatch"] for row in rows),
            "unreadable_labels": sum(row["unreadable_label"] for row in rows), "rows": rows,
            "warnings": warnings}


def _cluster(rows: list[dict], tolerance: float) -> list[list[dict]]:
    """Agrupa cotas que comparten línea: se abre grupo nuevo al superar la tolerancia."""
    groups: list[list[dict]] = []
    for row in sorted(rows, key=lambda row: row["line"]):
        if groups and row["line"] - groups[-1][-1]["line"] <= tolerance:
            groups[-1].append(row)
        else:
            groups.append([row])
    return groups


def _ratios(rows: list[dict]) -> list[float]:
    """Separación dibujada entre dos cotas vecinas sobre la que rotulan entre las dos."""
    return [(b["along"] - a["along"]) / ((a["value"] + b["value"]) / 2.0)
            for a, b in zip(rows, rows[1:])]


def _split(rows: list[dict]) -> list[list[dict]]:
    """Parte una línea de cotas donde el salto dibujado no corresponde a lo rotulado."""
    rows = sorted(rows, key=lambda row: row["along"])
    ratios = _ratios(rows)
    if not ratios:
        return [rows]
    scale = median(ratios)
    pieces, current = [], [rows[0]]
    for row, ratio in zip(rows[1:], ratios):
        if scale > 0 and ratio > GAP_FACTOR * scale:
            pieces.append(current)
            current = [row]
        else:
            current.append(row)
    pieces.append(current)
    return pieces


def _chain(rows: list[dict], others: list[dict]) -> dict:
    ratios = _ratios(rows)
    scale = median(ratios) if ratios else None
    total = sum(row["value"] for row in rows)
    start, end = rows[0]["along"], rows[-1]["along"]
    margin = 0.005 * len(rows) + 0.001  # redondeo a dos decimales acumulado
    closes = sorted({other["value"] for other in others
                     if abs(other["value"] - total) <= margin
                     and start <= other["along"] <= end})
    return {
        "orientation": rows[0]["orientation"],
        "line": rows[0]["line"],
        "from": start,
        "to": end,
        "count": len(rows),
        "values": [row["value"] for row in rows],
        "sum": round(total, 6),
        "drawing_scale": None if scale is None else round(scale, 6),
        "coherent": bool(ratios) and scale > 0
        and all(abs(ratio - scale) <= COHERENCE * scale for ratio in ratios),
        "closes_with": closes,
        "mismatches": sum(row["mismatch"] for row in rows),
        "unreadable_labels": sum(row["unreadable_label"] for row in rows),
    }


def dimension_chains(source: Path, *, minimum: int = 3, line_tolerance: float = 0.01,
                     **options) -> dict:
    """Agrupa las cotas en cadenas, las suma y busca la cota total que las cierra.

    ``drawing_scale`` es cuántas unidades de dibujo hay por unidad rotulada y
    ``coherent`` dice si la separación dibujada sigue a los valores rotulados.
    ``closes_with`` lista las cotas de la misma dirección cuyo valor iguala la
    suma. Admite las mismas opciones que :func:`read_dimensions`.
    """
    if minimum < 2:
        raise ValueError("Una cadena necesita al menos 2 cotas.")
    if line_tolerance < 0:
        raise ValueError("La tolerancia de línea no puede ser negativa.")
    listing = read_dimensions(source, **options)
    chains = []
    for orientation in ("horizontal", "vertical"):
        same = [row for row in listing["rows"]
                if row["orientation"] == orientation and row["value"] > 0]
        for group in _cluster(same, line_tolerance):
            for piece in _split(group):
                if len(piece) >= minimum:
                    members = {id(row) for row in piece}
                    chains.append(_chain(piece, [r for r in same if id(r) not in members]))
    chains.sort(key=lambda chain: (chain["orientation"], chain["line"], chain["from"]))
    return {"path": listing["path"], "dimensions": listing["count"],
            "mismatches": listing["mismatches"],
            "unreadable_labels": listing["unreadable_labels"], "count": len(chains),
            "chains": chains, "warnings": listing["warnings"]}
