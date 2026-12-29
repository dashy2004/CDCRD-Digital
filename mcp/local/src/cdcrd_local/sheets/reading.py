"""Textos, estructura y búsqueda en láminas DXF. Solo lee; nunca escribe el DXF.

Los bloques se recorren hasta cuatro niveles, porque un rótulo puede estar
dentro de un bloque insertado. Lo que no se pudo leer se devuelve en
``warnings``: nunca se descarta en silencio.
"""

from __future__ import annotations

import fnmatch
import gc
import re
from collections import Counter
from collections.abc import Iterable, Iterator
from dataclasses import dataclass
from pathlib import Path

import ezdxf
from ezdxf import bbox
from ezdxf.tools.text import fast_plain_mtext

MAX_BLOCK_DEPTH = 4
MODEL = "Model"
Window = tuple[float, float, float, float]


@dataclass(frozen=True)
class Found:
    """Una entidad con el bloque, el espacio y la capa efectiva en que apareció.

    Dentro de un bloque, lo dibujado en la capa 0 toma la capa del bloque
    insertado, igual que en el programa de CAD.
    """

    entity: object
    block: str
    space: str
    layer: str


def load(source: Path):
    """Abre el DXF en memoria; el archivo original no se modifica."""
    try:
        return ezdxf.readfile(source)
    except (ezdxf.DXFError, UnicodeError, OSError) as exc:
        raise ValueError(f"No se puede leer el DXF {source}: {exc}") from exc


def check_window(window: Window | None) -> Window | None:
    if window is None:
        return None
    x0, y0, x1, y1 = (float(value) for value in window)
    if not (x1 > x0 and y1 > y0):
        raise ValueError("La ventana debe ser x0 y0 x1 y1 con x1 > x0 e y1 > y0.")
    return x0, y0, x1, y1


def inside(window: Window | None, x: float, y: float) -> bool:
    return window is None or (window[0] <= x <= window[2] and window[1] <= y <= window[3])


def layer_matches(layer: str, patterns: Iterable[str]) -> bool:
    """Sin patrones pasa todo; con patrones, comodines de fnmatch sin distinguir mayúsculas."""
    patterns = tuple(patterns)
    return not patterns or any(
        fnmatch.fnmatchcase(layer.lower(), pattern.lower()) for pattern in patterns
    )


def spaces(document, which: str) -> list[tuple[str, object]]:
    if which not in ("modelo", "todos"):
        raise ValueError("espacios debe ser 'modelo' o 'todos'.")
    found = [(MODEL, document.modelspace())]
    if which == "todos":
        found += [(name, document.layout(name)) for name in document.layout_names()
                  if name != MODEL]
    return found


def _effective_layer(entity, inherited: str | None) -> str:
    layer = entity.dxf.get("layer", "0")
    return inherited if layer == "0" and inherited is not None else layer


def walk(entities, space: str, warnings: list[str], *, blocks: bool = True,
         _depth: int = 0, _path: str = "", _layer: str | None = None) -> Iterator[Found]:
    """Recorre un espacio y, si se pide, el contenido de sus bloques insertados."""
    for entity in entities:
        layer = _effective_layer(entity, _layer)
        yield Found(entity, _path, space, layer)
        if entity.dxftype() != "INSERT" or not blocks:
            continue
        name = f"{_path}/{entity.dxf.name}"
        if _depth >= MAX_BLOCK_DEPTH:
            warnings.append(f"Bloque {name}: no se abrió más allá de {MAX_BLOCK_DEPTH} niveles.")
            continue
        try:
            # Un bloque en matriz (MINSERT) se abre copia a copia.
            copies = list(entity.multi_insert()) if entity.mcount > 1 else [entity]
            children = [(copy, list(copy.attribs), list(copy.virtual_entities()))
                        for copy in copies]
        except Exception as exc:  # ezdxf lanza tipos distintos según el bloque dañado
            warnings.append(f"Bloque {name}: no se pudo abrir ({exc}).")
            continue
        for _copy, attributes, inner in children:
            for attribute in attributes:
                yield Found(attribute, name, space, _effective_layer(attribute, layer))
            yield from walk(inner, space, warnings, blocks=True, _depth=_depth + 1,
                            _path=name, _layer=layer)


def wcs_xy(entity, point) -> tuple[float, float]:
    """Pasa un punto del sistema de la entidad al del dibujo.

    Un texto o una poligonal espejados guardan sus puntos en un sistema
    propio, con el eje X invertido. Sin convertirlos saldrían en el lado
    contrario del dibujo.
    """
    ocs = entity.ocs()
    if ocs.transform:
        point = ocs.to_wcs((point[0], point[1], point[2] if len(point) > 2 else 0.0))
    return float(point[0]), float(point[1])


def _position(entity) -> tuple[float, float] | None:
    """Posición de un TEXT o ATTRIB, que se guarda en el sistema de la entidad."""
    for attribute in ("insert", "align_point"):
        point = entity.dxf.get(attribute)
        if point is not None:
            return wcs_xy(entity, point)
    return None


def _multileader_text(entity) -> tuple[str, tuple[float, float], float, float] | None:
    data = getattr(getattr(entity, "context", None), "mtext", None)
    if data is None:
        return None
    text = fast_plain_mtext(data.default_content, split=False)
    return text, (float(data.insert[0]), float(data.insert[1])), float(
        getattr(data, "char_height", 0.0)), 0.0


def text_of(entity) -> tuple[str, tuple[float, float], float, float] | None:
    """Devuelve texto, posición, altura y ángulo, o None si la entidad no lleva texto."""
    kind = entity.dxftype()
    if kind in ("TEXT", "ATTRIB"):
        position = _position(entity)
        if position is None:
            return None
        return (entity.plain_text(), position, float(entity.dxf.get("height", 0.0)),
                float(entity.dxf.get("rotation", 0.0)))
    if kind == "MTEXT":
        point = entity.dxf.get("insert")  # el MTEXT ya guarda su punto en el dibujo
        if point is None:
            return None
        return (entity.plain_text(), (float(point[0]), float(point[1])),
                float(entity.dxf.get("char_height", 0.0)), float(entity.get_rotation()))
    if kind in ("MULTILEADER", "MLEADER"):
        return _multileader_text(entity)
    return None


def _row(found: Found, text: str, position, height: float, angle: float) -> dict:
    return {
        "x": round(position[0], 4),
        "y": round(position[1], 4),
        "height": round(height, 4),
        "angle": round(angle % 360.0, 2),
        "layer": found.layer,
        "type": found.entity.dxftype(),
        "text": " | ".join(part.strip() for part in text.splitlines() if part.strip()),
        "block": found.block,
        "space": found.space,
    }


def text_rows(document, *, blocks: bool, which: str, warnings: list[str]) -> Iterator[dict]:
    for name, layout in spaces(document, which):
        for found in walk(layout, name, warnings, blocks=blocks):
            try:
                parts = text_of(found.entity)
            except Exception as exc:
                warnings.append(f"{found.entity.dxftype()} en {name}: texto ilegible ({exc}).")
                continue
            if parts is not None and parts[0].strip():
                yield _row(found, *parts)


def read_texts(source: Path, *, pattern: str | None = None, layers: Iterable[str] = (),
               window: Window | None = None, blocks: bool = True,
               which: str = "modelo") -> dict:
    """Lista los textos de una lámina de arriba abajo y de izquierda a derecha.

    ``pattern`` es una expresión regular sin distinguir mayúsculas. ``window``
    se aplica a la posición del texto, en las unidades del dibujo.
    """
    source = Path(source)
    window = check_window(window)
    layers = tuple(layers)
    try:
        regex = re.compile(pattern, re.IGNORECASE) if pattern else None
    except re.error as exc:
        raise ValueError(f"Expresión regular no válida: {exc}") from exc
    warnings: list[str] = []
    rows = [
        row for row in text_rows(load(source), blocks=blocks, which=which, warnings=warnings)
        if layer_matches(row["layer"], layers) and inside(window, row["x"], row["y"])
        and (regex is None or regex.search(row["text"]))
    ]
    rows.sort(key=lambda row: (-row["y"], row["x"]))
    return {"path": str(source.resolve()), "count": len(rows), "rows": rows,
            "warnings": warnings}


def entity_box(entity) -> tuple[float, float, float, float] | None:
    """Caja envolvente rápida de una entidad, o None si ezdxf no puede calcularla."""
    try:
        box = bbox.extents([entity], fast=True)
    except Exception:
        return None
    if not box.has_data:
        return None
    return box.extmin.x, box.extmin.y, box.extmax.x, box.extmax.y


def _overlaps(box, window: Window | None) -> bool:
    return window is None or not (
        box[2] < window[0] or box[0] > window[2] or box[3] < window[1] or box[1] > window[3]
    )


def structure(source: Path, *, window: Window | None = None) -> dict:
    """Capas con su recuento por tipo y su extensión, y bloques insertados.

    Cuenta solo lo que está suelto en el espacio modelo: un bloque insertado
    es un INSERT, no sus piezas. Con ``window`` cuenta lo que la toca.
    """
    source = Path(source)
    window = check_window(window)
    document = load(source)
    layers: dict[str, dict] = {}
    inserts: Counter[str] = Counter()
    unmeasured = 0
    for entity in document.modelspace():
        box = entity_box(entity)
        if box is None:
            unmeasured += 1
            if window is not None:
                continue
        elif not _overlaps(box, window):
            continue
        entry = layers.setdefault(entity.dxf.get("layer", "0"), {"entities": Counter(),
                                                               "bounds": None})
        entry["entities"][entity.dxftype()] += 1
        if box is not None:
            old = entry["bounds"]
            entry["bounds"] = list(box) if old is None else [
                min(old[0], box[0]), min(old[1], box[1]), max(old[2], box[2]), max(old[3], box[3])]
        if entity.dxftype() == "INSERT":
            inserts[entity.dxf.name] += 1
    return {
        "path": str(source.resolve()),
        "insunits": document.units,
        "layouts": list(document.layout_names()),
        "layers": {name: {"entities": dict(sorted(entry["entities"].items())),
                          "bounds": entry["bounds"] and [round(v, 4) for v in entry["bounds"]]}
                   for name, entry in sorted(layers.items())},
        "inserts": dict(inserts.most_common()),
        "without_bounds": unmeasured,
    }


def _matches(source: Path, regex: re.Pattern, which: str) -> tuple[list[dict], list[str]]:
    warnings: list[str] = []
    seen: dict[str, dict] = {}
    for row in text_rows(load(source), blocks=True, which=which, warnings=warnings):
        if regex.search(row["text"]):
            hit = seen.setdefault(row["text"], {"text": row["text"], "count": 0,
                                                "x": row["x"], "y": row["y"],
                                                "layer": row["layer"], "space": row["space"]})
            hit["count"] += 1
    return list(seen.values()), warnings


def search_folder(folder: Path, pattern: str, *, recursive: bool = False,
                  which: str = "todos") -> dict:
    """Busca un texto en todas las láminas DXF de una carpeta.

    Devuelve la carpeta entera: las láminas con resultado, las que no lo
    tienen, las leídas a medias y las que no se pudieron leer. Así queda a la
    vista lo que hay, y no solo las láminas que ya se conocían. Una lámina
    sin resultado pero con avisos va a ``incomplete``, no a
    ``without_matches``: no haber encontrado nada donde no se pudo leer todo
    no es lo mismo que no haberlo.
    """
    folder = Path(folder)
    if not folder.is_dir():
        raise ValueError(f"No es una carpeta: {folder}")
    try:
        regex = re.compile(pattern, re.IGNORECASE)
    except re.error as exc:
        raise ValueError(f"Expresión regular no válida: {exc}") from exc
    files = sorted(path for path in (folder.rglob("*") if recursive else folder.iterdir())
                   if path.is_file() and path.suffix.lower() == ".dxf")
    with_hits, without_hits, incomplete, unreadable = [], [], [], []
    for path in files:
        name = str(path.relative_to(folder))
        try:
            hits, warnings = _matches(path, regex, which)
        except ValueError as exc:
            unreadable.append({"file": name, "error": str(exc)})
            continue
        finally:
            gc.collect()  # las láminas grandes no deben acumularse en memoria
        if hits:
            with_hits.append({"file": name, "matches": hits, "warnings": warnings})
        elif warnings:
            incomplete.append({"file": name, "warnings": warnings})
        else:
            without_hits.append(name)
    return {"folder": str(folder.resolve()), "pattern": pattern, "files": len(files),
            "with_matches": with_hits, "without_matches": without_hits,
            "incomplete": incomplete, "unreadable": unreadable}
