"""Segmentos y rectángulos de una lámina DXF, medidos de su geometría.

Sirve para localizar elementos por su tamaño —un hueco de 2.40, un paño de
0.50— y para contarlos. Contar por geometría tiene una trampa conocida: dos
polilíneas superpuestas dan dos elementos donde hay uno. Por eso los
solapados se devuelven aparte.
"""

from __future__ import annotations

import math
from collections import Counter
from collections.abc import Iterable, Iterator
from pathlib import Path

from .reading import Window, check_window, inside, layer_matches, load, walk

Range = tuple[float, float]
Point = tuple[float, float]


def _points(entity) -> tuple[list[tuple[float, float, float]], bool] | None:
    """Vértices con su curvatura; None si la entidad no es una poligonal 2D."""
    kind = entity.dxftype()
    if kind == "LWPOLYLINE":
        return [(p[0], p[1], p[2]) for p in entity.get_points("xyb")], bool(entity.closed)
    if kind == "POLYLINE" and entity.is_2d_polyline:
        return [(v.dxf.location.x, v.dxf.location.y, v.dxf.get("bulge", 0.0))
                for v in entity.vertices], bool(entity.is_closed)
    return None


def _segments(entity) -> Iterator[tuple[Point, Point]]:
    """Tramos rectos de una línea o poligonal; los arcos no son segmentos."""
    if entity.dxftype() == "LINE":
        start, end = entity.dxf.start, entity.dxf.end
        yield (start.x, start.y), (end.x, end.y)
        return
    polyline = _points(entity)
    if polyline is None:
        return
    points, closed = polyline
    pairs = list(zip(points, points[1:])) + ([(points[-1], points[0])] if closed else [])
    for a, b in pairs:
        if a[2] == 0 and (a[0], a[1]) != (b[0], b[1]):
            yield (a[0], a[1]), (b[0], b[1])


def _in_range(value: float, limits: Range | None, tolerance: float) -> bool:
    return limits is None or limits[0] - tolerance <= value <= limits[1] + tolerance


def _direction(a: Point, b: Point, tolerance: float) -> str:
    if abs(a[1] - b[1]) <= tolerance:
        return "horizontal"
    return "vertical" if abs(a[0] - b[0]) <= tolerance else "oblique"


def _entities(source: Path, layers: tuple[str, ...], blocks: bool, warnings: list[str]):
    """Entidades del espacio modelo con su capa efectiva, filtradas por capa."""
    for found in walk(load(source).modelspace(), "Model", warnings, blocks=blocks):
        if layer_matches(found.layer, layers):
            yield found.entity, found.layer


def find_segments(source: Path, *, length: Range | None = None, direction: str | None = None,
                  layers: Iterable[str] = (), window: Window | None = None,
                  blocks: bool = True, tolerance: float = 1e-3, top: int = 20) -> dict:
    """Segmentos rectos filtrados por largo, dirección, capa y ventana.

    ``histogram`` da los largos más repetidos entre los segmentos hallados,
    para saber qué tamaños hay antes de buscar uno.
    """
    if direction not in (None, "horizontal", "vertical", "oblique"):
        raise ValueError("direccion debe ser horizontal, vertical u oblique.")
    source, window = Path(source), check_window(window)
    warnings: list[str] = []
    rows = []
    for entity, layer in _entities(source, tuple(layers), blocks, warnings):
        for a, b in _segments(entity):
            size = math.dist(a, b)
            kind = _direction(a, b, tolerance)
            middle = ((a[0] + b[0]) / 2.0, (a[1] + b[1]) / 2.0)
            if (_in_range(size, length, tolerance) and direction in (None, kind)
                    and inside(window, *middle)):
                rows.append({"x": round(middle[0], 4), "y": round(middle[1], 4),
                             "length": round(size, 4), "direction": kind,
                             "layer": layer,
                             "start": [round(a[0], 4), round(a[1], 4)],
                             "end": [round(b[0], 4), round(b[1], 4)]})
    rows.sort(key=lambda row: (row["direction"], row["x"], row["y"]))
    histogram = Counter(round(row["length"], 3) for row in rows).most_common(top)
    return {"path": str(source.resolve()), "count": len(rows), "rows": rows,
            "histogram": [{"length": size, "count": count} for size, count in histogram],
            "warnings": warnings}


def _rectangle(points: list[tuple[float, float, float]], tolerance: float) -> dict | None:
    """Reconoce un rectángulo de cuatro vértices, en cualquier ángulo."""
    corners = [(p[0], p[1]) for p in points]
    if len(corners) == 5 and math.dist(corners[0], corners[-1]) <= tolerance:
        corners = corners[:-1]
    if len(corners) != 4 or any(p[2] != 0 for p in points):
        return None
    sides = [math.dist(corners[i], corners[(i + 1) % 4]) for i in range(4)]
    diagonals = math.dist(corners[0], corners[2]), math.dist(corners[1], corners[3])
    if (abs(sides[0] - sides[2]) > tolerance or abs(sides[1] - sides[3]) > tolerance
            or abs(diagonals[0] - diagonals[1]) > tolerance or min(sides) <= tolerance):
        return None
    a, b = (corners[0], corners[1]) if sides[0] >= sides[1] else (corners[1], corners[2])
    xs, ys = [c[0] for c in corners], [c[1] for c in corners]
    return {"x": sum(xs) / 4.0, "y": sum(ys) / 4.0, "length": max(sides[:2]),
            "width": min(sides[:2]),
            "angle": math.degrees(math.atan2(b[1] - a[1], b[0] - a[0])) % 180.0,
            "box": (min(xs), min(ys), max(xs), max(ys)), "source": "polyline"}


def _key(value: float, tolerance: float) -> int:
    return round(value / tolerance)


def _has(cells: set[tuple[int, int]], x: float, y: float, tolerance: float) -> bool:
    kx, ky = _key(x, tolerance), _key(y, tolerance)
    return any((kx + i, ky + j) in cells for i in (-1, 0, 1) for j in (-1, 0, 1))


def _assembled(segments: list[tuple[Point, Point]], size_x: float, size_y: float,
               tolerance: float) -> list[dict]:
    """Rectángulos de lados dados, alineados con los ejes, hechos de segmentos sueltos."""
    horizontal: set[tuple[int, int]] = set()
    vertical: set[tuple[int, int]] = set()
    origins = []
    for a, b in segments:
        low = (min(a[0], b[0]), min(a[1], b[1]))
        if abs(a[1] - b[1]) <= tolerance and abs(abs(a[0] - b[0]) - size_x) <= tolerance:
            horizontal.add((_key(low[0], tolerance), _key(low[1], tolerance)))
            origins.append(low)
        elif abs(a[0] - b[0]) <= tolerance and abs(abs(a[1] - b[1]) - size_y) <= tolerance:
            vertical.add((_key(low[0], tolerance), _key(low[1], tolerance)))
    found = {}
    for x, y in origins:
        if (_has(horizontal, x, y + size_y, tolerance) and _has(vertical, x, y, tolerance)
                and _has(vertical, x + size_x, y, tolerance)):
            found[(_key(x, tolerance), _key(y, tolerance))] = {
                "x": x + size_x / 2.0, "y": y + size_y / 2.0,
                "length": max(size_x, size_y), "width": min(size_x, size_y),
                "angle": 0.0 if size_x >= size_y else 90.0,
                "box": (x, y, x + size_x, y + size_y), "source": "segments"}
    return list(found.values())


def _overlap(a, b) -> float:
    """Parte común de dos cajas sobre su unión (1.0 = la misma caja)."""
    width = min(a[2], b[2]) - max(a[0], b[0])
    height = min(a[3], b[3]) - max(a[1], b[1])
    if width <= 0 or height <= 0:
        return 0.0
    common = width * height
    union = (a[2] - a[0]) * (a[3] - a[1]) + (b[2] - b[0]) * (b[3] - b[1]) - common
    return common / union if union > 0 else 0.0


def _duplicates(rows: list[dict], threshold: float) -> list[list[int]]:
    """Grupos de rectángulos casi coincidentes: dibujo duplicado, no dos elementos."""
    order = sorted(range(len(rows)), key=lambda index: rows[index]["box"][0])
    group_of: dict[int, int] = {}
    groups: list[list[int]] = []
    for position, i in enumerate(order):
        for j in order[position + 1:]:
            if rows[j]["box"][0] > rows[i]["box"][2]:
                break
            if _overlap(rows[i]["box"], rows[j]["box"]) >= threshold:
                target = group_of.setdefault(i, len(groups))
                if target == len(groups):
                    groups.append([i])
                if j not in group_of:
                    group_of[j] = target
                    groups[target].append(j)
    return [sorted(group) for group in groups]


def _runs(rows: list[dict], axis: str, tolerance: float, gap: float) -> list[dict]:
    """Filas de rectángulos y, dentro de cada fila, las corridas contiguas."""
    along, across = ("x", "y") if axis == "x" else ("y", "x")
    lines: list[list[dict]] = []
    for row in sorted(rows, key=lambda row: row[across]):
        if lines and row[across] - lines[-1][-1][across] <= tolerance:
            lines[-1].append(row)
        else:
            lines.append([row])
    result = []
    for line in lines:
        line.sort(key=lambda row: row[along])
        steps = [round(b[along] - a[along], 4) for a, b in zip(line, line[1:])]
        size = [r["box"][2] - r["box"][0] if axis == "x" else r["box"][3] - r["box"][1]
                for r in line]
        runs, current = [], [line[0]]
        for index, step in enumerate(steps):
            if step - (size[index] + size[index + 1]) / 2.0 > gap:
                runs.append(current)
                current = []
            current.append(line[index + 1])
        runs.append(current)
        result.append({across: round(line[0][across], 4), "count": len(line),
                       "runs": [{"from": round(run[0][along], 4), "count": len(run)}
                                for run in runs],
                       "steps": steps})
    return result


def find_rectangles(source: Path, *, length: Range | None = None, width: Range | None = None,
                    sides: tuple[float, float] | None = None, layers: Iterable[str] = (),
                    window: Window | None = None, blocks: bool = True,
                    tolerance: float = 1e-3, axis: str = "x", run_gap: float | None = None,
                    duplicate_overlap: float = 0.9) -> dict:
    """Rectángulos por tamaño: poligonales cerradas y, con ``sides``, segmentos sueltos.

    ``length`` y ``width`` son rangos (mínimo, máximo) del lado largo y del
    corto. ``sides`` (ancho en X, alto en Y) activa además la búsqueda de
    rectángulos armados con líneas sueltas, alineados con los ejes. Cada lado
    debe ser un segmento propio: un paño cuyo borde es parte de una línea más
    larga no se reconoce.

    ``duplicates`` agrupa los que se solapan casi por completo y ``unique``
    es la cuenta con cada grupo contado una vez. ``rows_of_runs`` ordena los
    únicos en filas y corridas contiguas a lo largo de ``axis``.
    """
    if axis not in ("x", "y"):
        raise ValueError("eje debe ser x o y.")
    source, window = Path(source), check_window(window)
    warnings: list[str] = []
    rows, loose = [], []
    for entity, layer in _entities(source, tuple(layers), blocks, warnings):
        polyline = None if entity.dxftype() == "LINE" else _points(entity)
        shape = _rectangle(polyline[0], tolerance) if polyline else None
        if shape is not None:
            rows.append(dict(shape, layer=layer))
        else:
            loose.extend(_segments(entity))
    if sides is not None:
        rows += [dict(shape, layer="") for shape in _assembled(loose, *sides, tolerance)]
    rows = [row for row in rows if _in_range(row["length"], length, tolerance)
            and _in_range(row["width"], width, tolerance) and inside(window, row["x"], row["y"])]
    rows.sort(key=lambda row: (round(row["y"], 3), row["x"]))
    duplicates = _duplicates(rows, duplicate_overlap)
    repeated = {index for group in duplicates for index in group[1:]}
    unique = [row for index, row in enumerate(rows) if index not in repeated]
    gap = run_gap if run_gap is not None else 0.25 * min(
        (row["width"] for row in unique), default=0.0)
    lines = _runs(unique, axis, max(tolerance, 0.01), gap) if unique else []
    for row in rows:
        row.update({key: round(row[key], 4) for key in ("x", "y", "length", "width", "angle")})
        row["box"] = [round(value, 4) for value in row["box"]]
    return {"path": str(source.resolve()), "count": len(rows), "unique": len(unique),
            "duplicates": duplicates, "rows": rows, "rows_of_runs": lines,
            "warnings": warnings}
