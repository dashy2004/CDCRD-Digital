"""Genera una lámina DXF de ejemplo, con datos inventados, para probar la lectura.

Uso, desde la raíz del repositorio:

    python mcp/local/ejemplos/lectura-laminas/generar_lamina.py salida.dxf

La lámina tiene lo que suele traer un plano real: textos sueltos y dentro de
bloques, una tabla, cotas nativas en cadena con su cota total, una cota con
el rótulo cambiado a mano, cotas explotadas a texto, huecos como poligonales
cerradas (uno duplicado) y paños armados con líneas sueltas.
"""

import sys
from pathlib import Path

import ezdxf
from ezdxf import units


def _rectangle(space, x, y, width, height, layer):
    space.add_lwpolyline([(x, y), (x + width, y), (x + width, y + height), (x, y + height)],
                         close=True, dxfattribs={"layer": layer})


def _square_of_lines(space, x, y, side, layer):
    corners = [(x, y), (x + side, y), (x + side, y + side), (x, y + side)]
    for start, end in zip(corners, corners[1:] + corners[:1]):
        space.add_line(start, end, dxfattribs={"layer": layer})


def _texts(document, space):
    space.add_text("PLANTA DE EJEMPLO", dxfattribs={"layer": "A-TEXT", "height": 0.25,
                                                    "insert": (1, 12)})
    space.add_mtext("TABLA DE PUERTAS\\PP1 Abatible 0.90 x 2.10",
                    dxfattribs={"layer": "A-TEXT", "char_height": 0.2, "insert": (20, 12)})
    block = document.blocks.new("ROTULO_COL")
    block.add_text("COL", dxfattribs={"height": 0.1, "insert": (0, 0)})
    block.add_attdef("MARCA", (0, 0.2), dxfattribs={"height": 0.1})
    for index, mark in enumerate(("C1", "C2", "C1")):
        reference = space.add_blockref("ROTULO_COL", (index * 5, 0),
                                       dxfattribs={"layer": "A-TEXT"})
        reference.add_auto_attribs({"MARCA": mark})
    document.layout("Layout1").add_text("LAM-01 EJEMPLO",
                                        dxfattribs={"height": 3, "insert": (10, 10)})


def _dimensions(document, space):
    document.dimstyles.new("EJ_METROS", dxfattribs={"dimlfac": 1.0, "dimtxt": 0.1})
    style = {"dimstyle": "EJ_METROS", "dxfattribs": {"layer": "A-COTA"}}
    stations = [0.0, 0.40, 5.00, 5.40, 10.00]
    for start, end in zip(stations, stations[1:]):
        space.add_linear_dim(base=(start, -1), p1=(start, 0), p2=(end, 0), **style).render()
    space.add_linear_dim(base=(0, -2), p1=(0, 0), p2=(10, 0), **style).render()
    # Rótulo escrito a mano que no coincide con lo que mide la geometría (3.00).
    space.add_linear_dim(base=(12, -5), p1=(12, 0), p2=(15, 0), text="2.50", **style).render()
    for x, value in ((0.2, "0.40"), (2.7, "4.60"), (5.2, "0.40"), (7.7, "4.60"),
                     (30.6, "1.20"), (31.8, "1.20"), (33.0, "1.20")):
        space.add_mtext(f"\\A1;{value}", dxfattribs={"layer": "A-COTA", "char_height": 0.1,
                                                      "insert": (x, 20)})
    for y, value in ((1.5, "3.00"), (4.5, "3.00"), (7.25, "2.50")):
        space.add_mtext(f"\\A1;{value}", dxfattribs={"layer": "A-COTA", "char_height": 0.1,
                                                      "insert": (-3, y), "rotation": 90})


def _geometry(space):
    _rectangle(space, 0, 40, 2.40, 0.20, "A-MURO")
    _rectangle(space, 0, 40, 2.403, 0.20, "A-MURO")  # duplicado de dibujo, no otro hueco
    _rectangle(space, 10, 40, 2.40, 0.20, "A-MURO")
    _rectangle(space, 20, 40, 0.20, 2.40, "A-MURO")
    _rectangle(space, 30, 40, 5.00, 0.20, "A-MURO")
    space.add_lwpolyline([(40, 40), (42, 40), (41, 41)], close=True,
                         dxfattribs={"layer": "A-MURO"})
    for row in (30.0, 32.0):
        for start in (0.0, 6.0):
            for pane in range(3):
                _square_of_lines(space, start + 0.5 * pane, row, 0.5, "A-VENT")


def build(path: Path) -> Path:
    """Escribe la lámina de ejemplo en ``path`` y devuelve la ruta."""
    document = ezdxf.new("R2018", setup=True)
    document.units = units.M
    for layer in ("A-MURO", "A-COTA", "A-TEXT", "A-VENT"):
        document.layers.new(layer)
    space = document.modelspace()
    _texts(document, space)
    _dimensions(document, space)
    _geometry(space)
    document.saveas(path)
    return Path(path)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        sys.exit("Uso: generar_lamina.py SALIDA.dxf")
    print(build(Path(sys.argv[1])))
