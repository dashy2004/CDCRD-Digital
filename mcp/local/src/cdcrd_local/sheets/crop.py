"""Recorte de una zona de una lámina DXF a PNG, para mirarla.

Lo dibujado se mira antes de darlo por bueno. Un recorte es una ayuda para
la vista, hecha con ezdxf y Matplotlib: los tipos de letra, los sombreados y
las referencias externas pueden diferir del programa de CAD.
"""

from __future__ import annotations

from pathlib import Path

from ..cad import _new_output
from .reading import Window, check_window, entity_box, layer_matches, load

MAX_PIXELS = 50_000_000
DPI = 100
OTHER_LAYERS = "#9a9a9a"


def _size(window: Window, width_px: int) -> tuple[int, int]:
    if not 200 <= width_px <= 12_000:
        raise ValueError("ancho_px debe estar entre 200 y 12000.")
    height_px = max(1, round(width_px * (window[3] - window[1]) / (window[2] - window[0])))
    if width_px * height_px > MAX_PIXELS:
        raise ValueError("El recorte supera 50 millones de píxeles; reduzca ancho_px.")
    return width_px, height_px


def _touches(window: Window):
    def keep(entity) -> bool:
        box = entity_box(entity)
        # Ante la duda se dibuja: lo que no se puede medir no se oculta.
        return box is None or not (box[2] < window[0] or box[0] > window[2]
                                   or box[3] < window[1] or box[1] > window[3])
    return keep


def crop(source: Path, output: Path, window: Window, *, width_px: int = 1800,
         colors: dict[str, str] | None = None) -> dict:
    """Dibuja la ventana ``x0 y0 x1 y1`` del espacio modelo en un PNG nuevo.

    Sin ``colors`` sale en negro sobre blanco. Con ``colors`` (patrón de capa
    → color) esas capas salen en su color y el resto en gris, para separar a
    la vista lo que se busca. Nunca sobrescribe un archivo existente.
    """
    source, output = Path(source), Path(output)
    if output.suffix.lower() != ".png":
        raise ValueError("La salida del recorte debe ser .png")
    window = check_window(window)
    if window is None:
        raise ValueError("El recorte necesita una ventana x0 y0 x1 y1.")
    width_px, height_px = _size(window, width_px)
    document = load(source)
    from ezdxf.addons.drawing import Frontend, RenderContext
    from ezdxf.addons.drawing.config import (
        BackgroundPolicy,
        ColorPolicy,
        Configuration,
        LinePolicy,
    )
    from ezdxf.addons.drawing.matplotlib import MatplotlibBackend
    from matplotlib.backends.backend_agg import FigureCanvasAgg
    from matplotlib.figure import Figure

    figure = Figure(figsize=(width_px / DPI, height_px / DPI), dpi=DPI)
    FigureCanvasAgg(figure)
    axes = figure.add_axes((0, 0, 1, 1))
    config = Configuration(
        background_policy=BackgroundPolicy.WHITE, line_policy=LinePolicy.SOLID,
        color_policy=ColorPolicy.COLOR if colors else ColorPolicy.BLACK)
    frontend = Frontend(RenderContext(document), MatplotlibBackend(axes), config=config)
    if colors:
        def paint(entity, properties) -> None:
            # La capa ya resuelta: lo dibujado en la capa 0 de un bloque toma la del bloque.
            layer = getattr(properties, "layer", None) or entity.dxf.get("layer", "0")
            properties.color = next((color for pattern, color in colors.items()
                                     if layer_matches(layer, (pattern,))), OTHER_LAYERS)
        frontend.push_property_override_function(paint)
    try:
        with _new_output(output, binary=True) as stream:
            frontend.draw_layout(document.modelspace(), finalize=False,
                                 filter_func=_touches(window))
            axes.set_xlim(window[0], window[2])
            axes.set_ylim(window[1], window[3])
            axes.set_axis_off()
            figure.savefig(stream, format="png", dpi=DPI, facecolor="white")
    except FileExistsError:
        raise
    except Exception as exc:
        raise ValueError(f"No se pudo dibujar el recorte: {exc}") from exc
    finally:
        figure.clear()
    return {"source": str(source.resolve()), "path": str(output.resolve()),
            "window": list(window), "pixels": [width_px, height_px],
            "renderer": "ezdxf + Matplotlib (sin interfaz)",
            "limitation": "El recorte puede diferir de lo que muestra el programa de CAD."}
