"""Archivos de salida: DXF revisado, DWG con ODA File Converter y PNG de control."""
from __future__ import annotations

import os
from pathlib import Path

import ezdxf
from ezdxf.addons import odafc

from .lienzo import TRAZO

ODA_BASE = Path(os.environ.get("ProgramFiles", r"C:\Program Files")) / "ODA"


def guardar_dxf(doc, ruta: Path) -> Path:
    """Revisa el documento y lo guarda; con errores no escribe nada."""
    revision = doc.audit()
    if revision.has_errors:
        raise RuntimeError("el DXF tiene errores: " + "; ".join(e.message for e in revision.errors))
    ruta.parent.mkdir(parents=True, exist_ok=True)
    doc.saveas(ruta)
    return ruta


def buscar_oda() -> Path:
    """El ODAFileConverter.exe instalado mas reciente."""
    encontrados = sorted(ODA_BASE.glob("ODAFileConverter*/ODAFileConverter.exe"))
    if not encontrados:
        raise FileNotFoundError(f"no esta ODA File Converter en {ODA_BASE}")
    return encontrados[-1]


def convertir(origen: Path, destino: Path, version: str = "R2018") -> Path:
    """DXF -> DWG o DWG -> DXF, segun la extension del destino. Reemplaza el destino."""
    ezdxf.options.set("odafc-addon", "win_exec_path", str(buscar_oda()))
    odafc.convert(str(origen), str(destino), version=version, audit=True, replace=True)
    return destino


def png(doc, carpeta: Path, prefijo: str, dpi: int = 110) -> list[Path]:
    """Una imagen por lamina, para mirarla sin CAD."""
    carpeta.mkdir(parents=True, exist_ok=True)
    # El visor de ezdxf divide los trazos por la escala de la ventana y los aplica ya en papel. Se compensa
    # mientras dibuja, para que se vean como al imprimir en AutoCAD, y luego se repone.
    escalados = [(e, e.dxf.ltscale) for e in doc.modelspace() if e.dxf.hasattr("ltscale")]
    for e, antes in escalados:
        e.dxf.ltscale = 100 * TRAZO ** 2 / antes
    try:
        return [_png_de(doc, hoja, carpeta, prefijo, dpi) for hoja in doc.layouts if not hoja.is_modelspace]
    finally:
        for e, antes in escalados:
            e.dxf.ltscale = antes


def _png_de(doc, hoja, carpeta: Path, prefijo: str, dpi: int) -> Path:
    from ezdxf.addons.drawing import Frontend, RenderContext, config
    from ezdxf.addons.drawing.matplotlib import MatplotlibBackend
    from matplotlib.backends.backend_agg import FigureCanvasAgg
    from matplotlib.figure import Figure
    ajustes = config.Configuration(background_policy=config.BackgroundPolicy.WHITE)
    ancho, alto = hoja.dxf.paper_width, hoja.dxf.paper_height
    figura = Figure(figsize=(ancho / 25.4, alto / 25.4), dpi=dpi)
    FigureCanvasAgg(figura)
    ejes = figura.add_axes((0, 0, 1, 1))
    Frontend(RenderContext(doc), MatplotlibBackend(ejes, adjust_figure=False), config=ajustes).draw_layout(hoja)
    ejes.set_xlim(0, ancho)
    ejes.set_ylim(0, alto)
    ruta = carpeta / f"{prefijo}-{hoja.name.split()[0]}.png"
    figura.savefig(ruta, dpi=dpi)
    return ruta
