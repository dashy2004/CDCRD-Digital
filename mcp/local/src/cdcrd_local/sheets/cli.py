"""Órdenes «lamina …» de la CLI. Este módulo no importa ezdxf al cargarse."""

from __future__ import annotations

import argparse
from pathlib import Path

COLUMNS = {
    "textos": ("x", "y", "height", "layer", "type", "text", "block"),
    "cotas": ("orientation", "line", "along", "value", "measured", "mismatch",
              "unreadable_label", "label", "source", "layer"),
    "cadenas": ("orientation", "line", "from", "to", "count", "sum", "coherent",
                "closes_with", "unreadable_labels", "values"),
    "segmentos": ("direction", "x", "y", "length", "layer"),
    "rectangulos": ("x", "y", "length", "width", "angle", "source", "layer"),
}
ROWS_KEY = {"cadenas": "chains"}


def _common(parser: argparse.ArgumentParser, *, window: bool = True) -> None:
    parser.add_argument("--capa", action="append", default=[],
                        help="Capa, con comodines (* ?). Se puede repetir")
    if window:
        parser.add_argument("--ventana", type=float, nargs=4,
                            metavar=("X0", "Y0", "X1", "Y1"))
    parser.add_argument("--sin-bloques", action="store_true",
                        help="No abrir los bloques insertados")
    parser.add_argument("--tabla", action="store_true",
                        help="Salida compacta por filas en vez de JSON")


def _dimension_options(parser: argparse.ArgumentParser) -> None:
    parser.add_argument("--origen", choices=["todas", "dimension", "texto"], default="todas")
    parser.add_argument("--enteros", action="store_true",
                        help="Admitir rótulos sin decimales (por defecto se exigen)")
    parser.add_argument("--tolerancia", type=float, default=0.005,
                        help="Diferencia admitida entre rótulo y medida")
    parser.add_argument("--espacios", choices=["modelo", "todos"], default="modelo")


def register(sub) -> None:
    """Añade la orden «lamina» y sus subórdenes al analizador de la CLI."""
    sheet = sub.add_parser("lamina", help="Leer láminas DXF sin abrir un programa de CAD")
    actions = sheet.add_subparsers(dest="action", required=True)

    texts = actions.add_parser("textos", help="Textos con su posición, de arriba abajo")
    texts.add_argument("source", type=Path)
    texts.add_argument("--patron", help="Expresión regular, sin distinguir mayúsculas")
    texts.add_argument("--espacios", choices=["modelo", "todos"], default="modelo")
    _common(texts)

    layout = actions.add_parser("estructura", help="Capas, tipos, extensión y bloques")
    layout.add_argument("source", type=Path)
    layout.add_argument("--ventana", type=float, nargs=4, metavar=("X0", "Y0", "X1", "Y1"))

    search = actions.add_parser("buscar", help="Buscar un texto en toda una carpeta de DXF")
    search.add_argument("folder", type=Path)
    search.add_argument("patron")
    search.add_argument("--recursivo", action="store_true")
    search.add_argument("--espacios", choices=["modelo", "todos"], default="todos")

    dimensions = actions.add_parser("cotas", help="Cotas rotuladas y lo que mide su geometría")
    dimensions.add_argument("source", type=Path)
    _dimension_options(dimensions)
    _common(dimensions)

    chains = actions.add_parser("cadenas", help="Cadenas de cotas, su suma y su cierre")
    chains.add_argument("source", type=Path)
    chains.add_argument("--minimo", type=int, default=3, help="Cotas mínimas por cadena")
    chains.add_argument("--tolerancia-linea", type=float, default=0.01)
    _dimension_options(chains)
    _common(chains)

    segments = actions.add_parser("segmentos", help="Segmentos por largo y dirección")
    segments.add_argument("source", type=Path)
    segments.add_argument("--largo", type=float, nargs=2, metavar=("MIN", "MAX"))
    segments.add_argument("--direccion", choices=["horizontal", "vertical", "oblique"])
    segments.add_argument("--precision", type=float, default=1e-3)
    _common(segments)

    rectangles = actions.add_parser("rectangulos", help="Rectángulos por tamaño, con duplicados")
    rectangles.add_argument("source", type=Path)
    rectangles.add_argument("--largo", type=float, nargs=2, metavar=("MIN", "MAX"))
    rectangles.add_argument("--ancho", type=float, nargs=2, metavar=("MIN", "MAX"))
    rectangles.add_argument("--lados", type=float, nargs=2, metavar=("EN_X", "EN_Y"),
                            help="Buscar también rectángulos armados con líneas sueltas")
    rectangles.add_argument("--eje", choices=["x", "y"], default="x",
                            help="Dirección de las corridas")
    rectangles.add_argument("--salto", type=float, help="Hueco que separa dos corridas")
    rectangles.add_argument("--precision", type=float, default=1e-3)
    _common(rectangles)

    crop = actions.add_parser("recorte", help="Dibujar una zona en PNG para mirarla")
    crop.add_argument("source", type=Path)
    crop.add_argument("output", type=Path)
    crop.add_argument("--ventana", type=float, nargs=4, required=True,
                      metavar=("X0", "Y0", "X1", "Y1"))
    crop.add_argument("--ancho-px", type=int, default=1800)
    crop.add_argument("--color", action="append", default=[], metavar="CAPA=COLOR",
                      help="Capa (con comodines) y color; el resto sale en gris")


def _colors(pairs: list[str]) -> dict[str, str] | None:
    colors = {}
    for pair in pairs:
        layer, separator, color = pair.rpartition("=")
        if not separator or not layer or not color:
            raise ValueError(f"--color espera CAPA=COLOR y recibió {pair!r}.")
        colors[layer] = color
    return colors or None


def _dimension_kwargs(args: argparse.Namespace) -> dict:
    return {"layers": args.capa, "window": args.ventana, "origin": args.origen,
            "decimals_only": not args.enteros, "tolerance": args.tolerancia,
            "blocks": not args.sin_bloques, "which": args.espacios}


def execute(args: argparse.Namespace) -> dict:
    """Ejecuta la suborden; las funciones de lectura se importan aquí, no antes."""
    try:
        return _run(args)
    except ModuleNotFoundError as exc:
        raise RuntimeError(f"Falta el paquete {exc.name}: ejecute mcp/local/instalar.ps1 "
                           "y use mcp/local/cdcrd.ps1.") from exc


def _run(args: argparse.Namespace) -> dict:
    action = args.action
    if action in ("textos", "estructura", "buscar"):
        from .reading import read_texts, search_folder, structure

        if action == "textos":
            return read_texts(args.source, pattern=args.patron, layers=args.capa,
                              window=args.ventana, blocks=not args.sin_bloques,
                              which=args.espacios)
        if action == "estructura":
            return structure(args.source, window=args.ventana)
        return search_folder(args.folder, args.patron, recursive=args.recursivo,
                             which=args.espacios)
    if action in ("cotas", "cadenas"):
        from .dimensions import dimension_chains, read_dimensions

        if action == "cotas":
            return read_dimensions(args.source, **_dimension_kwargs(args))
        return dimension_chains(args.source, minimum=args.minimo,
                                line_tolerance=args.tolerancia_linea,
                                **_dimension_kwargs(args))
    if action in ("segmentos", "rectangulos"):
        from .geometry import find_rectangles, find_segments

        shared = {"layers": args.capa, "window": args.ventana,
                  "blocks": not args.sin_bloques, "tolerance": args.precision}
        if action == "segmentos":
            return find_segments(args.source, length=args.largo, direction=args.direccion,
                                 **shared)
        return find_rectangles(args.source, length=args.largo, width=args.ancho,
                               sides=args.lados, axis=args.eje, run_gap=args.salto, **shared)
    from .crop import crop

    return crop(args.source, args.output, args.ventana, width_px=args.ancho_px,
                colors=_colors(args.color))


def _cell(value) -> str:
    if isinstance(value, float):
        return f"{value:.4f}".rstrip("0").rstrip(".")
    if isinstance(value, dict):
        return "(" + " ".join(f"{key}={_cell(item)}" for key, item in value.items()) + ")"
    if isinstance(value, (list, tuple)):
        return " | ".join(_cell(item) for item in value)
    return "" if value is None else str(value)


def table(action: str, result: dict) -> str:
    """Formato compacto: un resumen y una fila por línea, para leer mucho con poco."""
    rows = result.get(ROWS_KEY.get(action, "rows"), [])
    columns = COLUMNS[action]
    summary = {key: value for key, value in result.items() if key not in ("path", "folder")
               and (not isinstance(value, (list, dict)) or key in ("duplicates", "warnings"))}
    summary["path"] = result.get("path", result.get("folder"))  # al final: es lo más largo
    lines = ["# " + "  ".join(f"{key}={_cell(value)}" for key, value in summary.items()),
             "\t".join(columns)]
    lines += ["\t".join(_cell(row.get(column)) for column in columns) for row in rows]
    for extra in ("histogram", "rows_of_runs"):
        for item in result.get(extra, []):
            lines.append(f"# {extra}: " + "  ".join(f"{k}={_cell(v)}" for k, v in item.items()))
    return "\n".join(lines)
