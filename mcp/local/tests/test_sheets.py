"""Lectura de láminas sobre el DXF de ejemplo del repositorio, con datos inventados."""

import importlib.util
import json
import os
import subprocess
import sys
from pathlib import Path

import ezdxf
import pytest
from ezdxf import units

from cdcrd_local.sheets.crop import crop
from cdcrd_local.sheets.dimensions import dimension_chains, parse_number, read_dimensions
from cdcrd_local.sheets.geometry import find_rectangles, find_segments
from cdcrd_local.sheets.reading import read_texts, search_folder, structure

SRC = Path(__file__).resolve().parents[1] / "src"


def _example():
    path = Path(__file__).resolve().parents[1] / "ejemplos/lectura-laminas/generar_lamina.py"
    spec = importlib.util.spec_from_file_location("generar_lamina", path)
    module = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(module)
    return module


@pytest.fixture(scope="module")
def sheet(tmp_path_factory) -> Path:
    return _example().build(tmp_path_factory.mktemp("lamina") / "LAM-01 planta de ejemplo.dxf")


def test_texts_are_listed_top_down_with_blocks_and_attributes(sheet):
    result = read_texts(sheet, layers=["A-TEXT"])
    texts = [row["text"] for row in result["rows"]]
    assert texts[:2] == ["PLANTA DE EJEMPLO", "TABLA DE PUERTAS | P1 Abatible 0.90 x 2.10"]
    assert texts.count("COL") == 3 and sorted(t for t in texts if t.startswith("C")
                                              and len(t) == 2) == ["C1", "C1", "C2"]
    marks = [row for row in result["rows"] if row["type"] == "ATTRIB"]
    assert {row["block"] for row in marks} == {"/ROTULO_COL"}
    assert sorted(row["x"] for row in marks) == [0.0, 5.0, 10.0]
    assert result["warnings"] == []


def test_texts_filter_by_pattern_window_blocks_and_space(sheet):
    assert [r["text"] for r in read_texts(sheet, pattern=r"^c\d$")["rows"]] == ["C1", "C2", "C1"]
    assert read_texts(sheet, pattern=r"^C\d$", window=(4, -1, 6, 1))["count"] == 1
    assert read_texts(sheet, pattern="COL", blocks=False)["count"] == 0
    assert read_texts(sheet, pattern="LAM-01")["count"] == 0
    paper = read_texts(sheet, pattern="LAM-01", which="todos")["rows"]
    assert [row["space"] for row in paper] == ["Layout1"]


@pytest.mark.parametrize("window", [(1, 1, 1, 2), (2, 0, 1, 5)])
def test_invalid_windows_are_rejected(sheet, window):
    with pytest.raises(ValueError, match="ventana"):
        read_texts(sheet, window=window)


def test_invalid_pattern_and_missing_file_fail_clearly(sheet, tmp_path):
    with pytest.raises(ValueError, match="regular"):
        read_texts(sheet, pattern="(")
    with pytest.raises(ValueError, match="No se puede leer"):
        read_texts(tmp_path / "no-existe.dxf")


def test_structure_counts_layers_bounds_and_inserts(sheet):
    result = structure(sheet)
    assert result["insunits"] == units.M
    assert result["inserts"] == {"ROTULO_COL": 3}
    assert result["layers"]["A-VENT"]["entities"] == {"LINE": 48}
    assert result["layers"]["A-MURO"]["entities"] == {"LWPOLYLINE": 6}
    assert result["layers"]["A-VENT"]["bounds"] == [0.0, 30.0, 7.5, 32.5]
    window = structure(sheet, window=(-0.1, 29.9, 1.6, 30.6))
    assert window["layers"] == {"A-VENT": {"entities": {"LINE": 12},
                                           "bounds": [0.0, 30.0, 1.5, 30.5]}}


def test_search_reports_the_whole_folder(sheet, tmp_path):
    for name, text in (("a.dxf", "ESCALERA TIPO 2"), ("b.dxf", "PLANTA")):
        document = ezdxf.new("R2018")
        document.modelspace().add_text(text, dxfattribs={"insert": (3, 4)})
        document.modelspace().add_text(text, dxfattribs={"insert": (9, 9)})
        document.saveas(tmp_path / name)
    (tmp_path / "c.dxf").write_text("esto no es un DXF", encoding="utf-8")
    (tmp_path / "notas.txt").write_text("ESCALERA", encoding="utf-8")
    result = search_folder(tmp_path, "escalera")
    assert result["files"] == 3
    assert result["with_matches"] == [{"file": "a.dxf", "matches": [
        {"text": "ESCALERA TIPO 2", "count": 2, "x": 3.0, "y": 4.0, "layer": "0",
         "space": "Model"}], "warnings": []}]
    assert result["without_matches"] == ["b.dxf"] and result["incomplete"] == []
    assert [item["file"] for item in result["unreadable"]] == ["c.dxf"]
    with pytest.raises(ValueError, match="carpeta"):
        search_folder(sheet, "x")


@pytest.mark.parametrize("text,decimals_only,expected", [
    ("3.00", True, 3.0), (" 3,05 ", True, 3.05), ("12", True, None), ("12", False, 12.0),
    ("3.00 m", True, None), ("2½", False, None), ("C1", False, None)])
def test_parse_number(text, decimals_only, expected):
    assert parse_number(text, decimals_only=decimals_only) == expected


def test_native_dimensions_report_label_against_geometry(sheet):
    result = read_dimensions(sheet, origin="dimension")
    assert result["count"] == 6 and result["mismatches"] == 1
    wrong = [row for row in result["rows"] if row["mismatch"]]
    assert wrong[0]["label"] == "2.50" and wrong[0]["value"] == 2.5
    assert wrong[0]["measured"] == pytest.approx(3.0)
    assert sorted(row["measured"] for row in result["rows"]) == pytest.approx(
        [0.4, 0.4, 3.0, 4.6, 4.6, 10.0])
    assert read_dimensions(sheet, origin="dimension", tolerance=0.6)["mismatches"] == 0


def test_native_chain_sums_and_closes_with_the_overall_dimension(sheet):
    result = dimension_chains(sheet, origin="dimension")
    assert result["count"] == 1
    chain = result["chains"][0]
    assert chain["orientation"] == "horizontal" and chain["line"] == -1.0
    assert chain["values"] == pytest.approx([0.4, 4.6, 0.4, 4.6])
    assert chain["sum"] == pytest.approx(10.0)
    assert chain["closes_with"] == pytest.approx([10.0])
    assert chain["coherent"] and chain["drawing_scale"] == pytest.approx(1.0)


def test_text_chains_split_by_gap_and_follow_text_rotation(sheet):
    chains = dimension_chains(sheet, origin="texto")["chains"]
    assert [(c["orientation"], c["line"], c["values"]) for c in chains] == [
        ("horizontal", 20.0, [0.4, 4.6, 0.4, 4.6]),
        ("horizontal", 20.0, [1.2, 1.2, 1.2]),
        ("vertical", -3.0, [3.0, 3.0, 2.5])]
    assert [c["sum"] for c in chains] == pytest.approx([10.0, 3.6, 8.5])
    assert all(c["coherent"] for c in chains)
    assert all(row["exploded_dimension"]
               for row in read_dimensions(sheet, origin="texto")["rows"])


def test_dimension_style_scale_separates_label_from_drawing_units(tmp_path):
    document = ezdxf.new("R2018", setup=True)
    document.dimstyles.new("EJ_CM", dxfattribs={"dimlfac": 100.0})
    for start, end in ((0.0, 0.4), (0.4, 5.0), (5.0, 5.4)):  # dibujado en m, rotulado en cm
        document.modelspace().add_linear_dim(base=(start, 3), p1=(start, 0), p2=(end, 0),
                                             dimstyle="EJ_CM").render()
    path = tmp_path / "en-centimetros.dxf"
    document.saveas(path)
    rows = read_dimensions(path, decimals_only=False)["rows"]
    assert [row["geometry"] for row in rows] == pytest.approx([0.4, 4.6, 0.4])
    assert [row["measured"] for row in rows] == pytest.approx([40.0, 460.0, 40.0])
    chain = dimension_chains(path)["chains"][0]
    assert chain["sum"] == pytest.approx(540.0)
    assert chain["drawing_scale"] == pytest.approx(0.01) and chain["coherent"]


def test_vertical_native_dimensions_form_a_vertical_chain(tmp_path):
    document = ezdxf.new("R2018", setup=True)
    document.dimstyles.new("EJ_METROS", dxfattribs={"dimlfac": 1.0})
    for start, end in ((0.0, 2.6), (2.6, 3.0), (3.0, 5.6)):
        document.modelspace().add_linear_dim(base=(-2, start), p1=(0, start), p2=(0, end),
                                             angle=90, dimstyle="EJ_METROS").render()
    path = tmp_path / "alturas.dxf"
    document.saveas(path)
    chain = dimension_chains(path)["chains"][0]
    assert chain["orientation"] == "vertical" and chain["line"] == -2.0
    assert chain["values"] == pytest.approx([2.6, 0.4, 2.6]) and chain["coherent"]


def test_chain_options(sheet):
    assert dimension_chains(sheet, origin="texto", minimum=4)["count"] == 1
    assert dimension_chains(sheet, origin="texto", window=(29, 19, 34, 21))["count"] == 1
    with pytest.raises(ValueError, match="al menos 2"):
        dimension_chains(sheet, minimum=1)
    with pytest.raises(ValueError, match="origen"):
        read_dimensions(sheet, origin="otra")


def test_chain_is_not_coherent_when_drawing_does_not_follow_labels(tmp_path):
    document = ezdxf.new("R2018")
    for x, value in ((1.0, "2.00"), (3.0, "2.00"), (4.0, "2.00")):  # el tercero está corrido
        document.modelspace().add_text(value, dxfattribs={"insert": (x, 0), "height": 0.1})
    path = tmp_path / "corrida.dxf"
    document.saveas(path)
    chain = dimension_chains(path)["chains"][0]
    assert chain["sum"] == pytest.approx(6.0) and not chain["coherent"]


def test_rectangles_by_size_flag_overlapping_duplicates(sheet):
    result = find_rectangles(sheet, layers=["A-MURO"], length=(2.3, 2.5), width=(0.0, 0.35))
    assert result["count"] == 4 and result["unique"] == 3
    assert result["duplicates"] == [[0, 1]]
    assert sorted(row["angle"] for row in result["rows"]) == [0.0, 0.0, 0.0, 90.0]
    assert {row["source"] for row in result["rows"]} == {"polyline"}
    everything = find_rectangles(sheet, layers=["A-MURO"])
    assert everything["count"] == 5  # el triángulo no es un rectángulo


def test_rectangles_assembled_from_loose_lines_and_grouped_in_runs(sheet):
    result = find_rectangles(sheet, layers=["A-VENT"], sides=(0.5, 0.5))
    assert result["count"] == 12 and result["unique"] == 12 and result["duplicates"] == []
    assert {row["source"] for row in result["rows"]} == {"segments"}
    assert result["rows_of_runs"] == [
        {"y": 30.25, "count": 6, "runs": [{"from": 0.25, "count": 3},
                                          {"from": 6.25, "count": 3}],
         "steps": [0.5, 0.5, 5.0, 0.5, 0.5]},
        {"y": 32.25, "count": 6, "runs": [{"from": 0.25, "count": 3},
                                          {"from": 6.25, "count": 3}],
         "steps": [0.5, 0.5, 5.0, 0.5, 0.5]}]
    assert find_rectangles(sheet, layers=["A-VENT"], sides=(0.6, 0.6))["count"] == 0
    columns = find_rectangles(sheet, layers=["A-VENT"], sides=(0.5, 0.5), axis="y")
    assert len(columns["rows_of_runs"]) == 6
    assert {line["count"] for line in columns["rows_of_runs"]} == {2}


def test_rotated_rectangle_is_recognised(tmp_path):
    document = ezdxf.new("R2018")
    document.modelspace().add_lwpolyline([(0, 0), (3, 4), (2.2, 4.6), (-0.8, 0.6)], close=True)
    path = tmp_path / "girado.dxf"
    document.saveas(path)
    row = find_rectangles(path)["rows"][0]
    assert (row["length"], row["width"]) == pytest.approx((5.0, 1.0))
    assert row["angle"] == pytest.approx(53.1301, abs=1e-3)


def test_segments_by_length_direction_and_histogram(sheet):
    result = find_segments(sheet, layers=["A-VENT"], length=(0.5, 0.5), direction="vertical")
    assert result["count"] == 24
    assert result["histogram"] == [{"length": 0.5, "count": 24}]
    walls = find_segments(sheet, layers=["A-MURO"], length=(2.4, 2.41))
    assert walls["count"] == 8
    assert find_segments(sheet, layers=["A-MURO"], direction="oblique")["count"] == 2
    with pytest.raises(ValueError, match="direccion"):
        find_segments(sheet, direction="diagonal")


def test_crop_writes_a_png_of_the_window_and_never_overwrites(sheet, tmp_path):
    from matplotlib.image import imread

    output = tmp_path / "recorte.png"
    result = crop(sheet, output, (-1, 29, 8, 33.5), width_px=900,
                  colors={"A-VENT": "#1f77b4"})
    assert result["pixels"] == [900, 450]
    image = imread(output)
    assert image.shape[:2] == (450, 900)
    assert image[..., :3].min() < 0.9  # hay trazo, no solo fondo blanco
    with pytest.raises(FileExistsError):
        crop(sheet, output, (-1, 29, 8, 33.5))
    empty = tmp_path / "vacio.png"
    crop(sheet, empty, (100, 100, 110, 105), width_px=400)
    assert imread(empty)[..., :3].min() > 0.99  # fuera del dibujo no hay nada


@pytest.mark.parametrize("name,window,width,message", [
    ("a.jpg", (0, 0, 1, 1), 900, "png"), ("a.png", (0, 0, 0, 1), 900, "ventana"),
    ("a.png", (0, 0, 1, 1), 50, "ancho_px"), ("a.png", (0, 0, 1, 900), 12000, "millones")])
def test_crop_rejects_bad_requests_without_leaving_files(sheet, tmp_path, name, window, width,
                                                         message):
    with pytest.raises(ValueError, match=message):
        crop(sheet, tmp_path / name, window, width_px=width)
    assert not (tmp_path / name).exists()


def _nested(depth: int, tmp_path: Path) -> Path:
    """Un texto metido en ``depth`` bloques, uno dentro de otro."""
    document = ezdxf.new("R2018")
    document.blocks.new("N0").add_text("ESCALERA", dxfattribs={"insert": (0, 0), "height": 1})
    for level in range(1, depth):
        document.blocks.new(f"N{level}").add_blockref(f"N{level - 1}", (0, 0))
    document.modelspace().add_blockref(f"N{depth - 1}", (0, 0))
    path = tmp_path / f"anidado-{depth}.dxf"
    document.saveas(path)
    return path


def test_search_separates_half_read_sheets_from_sheets_without_matches(tmp_path):
    assert read_texts(_nested(4, tmp_path), pattern="ESCALERA")["count"] == 1
    deep = _nested(7, tmp_path)
    assert read_texts(deep, pattern="ESCALERA")["warnings"]
    result = search_folder(tmp_path, "ESCALERA")
    assert [item["file"] for item in result["with_matches"]] == ["anidado-4.dxf"]
    assert result["without_matches"] == []
    assert [item["file"] for item in result["incomplete"]] == ["anidado-7.dxf"]


def test_mirrored_block_content_lands_on_the_mirrored_side(tmp_path):
    document = ezdxf.new("R2018")
    block = document.blocks.new("ESPEJO")
    block.add_text("ROTULO", dxfattribs={"insert": (5, 0), "height": 0.2})
    block.add_lwpolyline([(1, 0), (3, 0), (3, 1), (1, 1)], close=True)
    block.add_line((1, 2), (3, 2))
    document.modelspace().add_blockref("ESPEJO", (0, 0), dxfattribs={"xscale": -1})
    path = tmp_path / "espejado.dxf"
    document.saveas(path)
    assert [row["x"] for row in read_texts(path)["rows"]] == [-5.0]
    assert find_rectangles(path)["rows"][0]["box"] == [-3.0, 0.0, -1.0, 1.0]
    assert sorted(row["x"] for row in find_segments(path, length=(2, 2))["rows"]) == [
        -2.0, -2.0, -2.0]


def test_block_array_is_opened_copy_by_copy(tmp_path):
    document = ezdxf.new("R2018")
    document.blocks.new("SILLA").add_text("S", dxfattribs={"insert": (0, 0), "height": 0.2})
    document.modelspace().add_blockref("SILLA", (0, 0), dxfattribs={
        "column_count": 4, "column_spacing": 2.0, "row_count": 1})
    path = tmp_path / "matriz.dxf"
    document.saveas(path)
    assert [row["x"] for row in read_texts(path)["rows"]] == [6.0, 4.0, 2.0, 0.0] or sorted(
        row["x"] for row in read_texts(path)["rows"]) == [0.0, 2.0, 4.0, 6.0]


def test_open_and_crossed_outlines_are_not_rectangles(tmp_path):
    document = ezdxf.new("R2018")
    space = document.modelspace()
    space.add_lwpolyline([(0, 0), (3, 0), (3, 1), (0, 1)])  # tres lados, sin cerrar
    space.add_lwpolyline([(10, 0), (13, 0), (10, 1), (13, 1)], close=True)  # moño
    space.add_lwpolyline([(20, 0), (23, 0), (24, 1), (21, 1)], close=True)  # romboide
    space.add_lwpolyline([(30, 0), (33, 0), (33, 1), (30, 1), (30, 0)])  # cerrado a mano
    path = tmp_path / "figuras.dxf"
    document.saveas(path)
    assert [row["x"] for row in find_rectangles(path)["rows"]] == [31.5]


def test_duplicates_group_chains_and_ignore_crossed_bars(tmp_path):
    document = ezdxf.new("R2018")
    space = document.modelspace()
    for shift in (0.0, 0.02, 0.04):  # tres copias casi encima: un solo grupo
        _box(space, shift, 0, 3, 1)
    space.add_lwpolyline([(10, 0), (14, 4), (13.3, 4.7), (9.3, 0.7)], close=True)
    space.add_lwpolyline([(14, 0), (10, 4), (9.3, 3.3), (13.3, -0.7)], close=True)
    path = tmp_path / "duplicados.dxf"
    document.saveas(path)
    result = find_rectangles(path)
    assert result["count"] == 5 and result["duplicates"] == [[0, 1, 2]]
    assert result["unique"] == 3  # el grupo cuenta una vez; las barras en cruz son dos


def _box(space, x, y, width, height):
    space.add_lwpolyline([(x, y), (x + width, y), (x + width, y + height), (x, y + height)],
                         close=True)


def test_dimension_scale_from_entity_override_and_negative_style(tmp_path):
    document = ezdxf.new("R2018", setup=True)
    document.dimstyles.new("EJ_PAPEL", dxfattribs={"dimlfac": -100.0})
    document.dimstyles.new("EJ_UNO", dxfattribs={"dimlfac": 1.0})
    space = document.modelspace()
    space.add_linear_dim(base=(0, 5), p1=(0, 0), p2=(3, 0), dimstyle="EJ_UNO",
                         override={"dimlfac": 100.0}).render()
    for start in (10.0, 13.0, 16.0):
        space.add_linear_dim(base=(start, 2), p1=(start, 0), p2=(start + 3, 0),
                             dimstyle="EJ_PAPEL").render()
    path = tmp_path / "factores.dxf"
    document.saveas(path)
    rows = read_dimensions(path, decimals_only=False)["rows"]
    assert sorted(row["measured"] for row in rows) == pytest.approx([3.0, 3.0, 3.0, 300.0])
    chain = dimension_chains(path)["chains"][0]
    assert chain["values"] == pytest.approx([3.0, 3.0, 3.0])  # el factor negativo no es del modelo


def test_handwritten_labels_with_units_or_without_a_number(tmp_path):
    document = ezdxf.new("R2018", setup=True)
    document.dimstyles.new("EJ_UNO", dxfattribs={"dimlfac": 1.0})
    space = document.modelspace()
    for start, text in ((0.0, "2.50 m"), (10.0, "VAR."), (20.0, "<> aprox."), (30.0, "3,00")):
        space.add_linear_dim(base=(start, 2), p1=(start, 0), p2=(start + 3, 0), text=text,
                             dimstyle="EJ_UNO").render()
    path = tmp_path / "rotulos.dxf"
    document.saveas(path)
    result = read_dimensions(path)
    by_label = {row["label"]: row for row in result["rows"]}
    assert by_label["2.50 m"]["value"] == 2.5 and by_label["2.50 m"]["mismatch"]
    assert by_label["VAR."]["unreadable_label"] and not by_label["VAR."]["mismatch"]
    assert not by_label["<> aprox."]["unreadable_label"]
    assert by_label["3,00"]["value"] == 3.0 and not by_label["3,00"]["mismatch"]
    assert (result["mismatches"], result["unreadable_labels"]) == (1, 1)


@pytest.mark.parametrize("call", [
    lambda path: find_rectangles(path, sides=(0.5, 0.5), tolerance=0),
    lambda path: find_segments(path, tolerance=-1),
    lambda path: dimension_chains(path, line_tolerance=-0.1)])
def test_zero_or_negative_tolerances_are_rejected(sheet, call):
    with pytest.raises(ValueError):
        call(sheet)


def test_crop_colors_follow_the_layer_of_the_inserted_block(tmp_path):
    from matplotlib.image import imread

    document = ezdxf.new("R2018")
    document.layers.new("A-X")
    document.blocks.new("TRAZO").add_lwpolyline([(1, 5), (9, 5)],
                                                dxfattribs={"const_width": 1.0})
    document.modelspace().add_blockref("TRAZO", (0, 0), dxfattribs={"layer": "A-X"})
    path = tmp_path / "capa-heredada.dxf"
    document.saveas(path)
    crop(path, tmp_path / "rojo.png", (0, 0, 10, 10), width_px=200, colors={"A-X": "#ff0000"})
    red, green, blue = imread(tmp_path / "rojo.png")[100, 100, :3]
    assert red > 0.9 and green < 0.2 and blue < 0.2  # rojo, no el gris de «otras capas»


def _cli(*args):
    return subprocess.run([sys.executable, "-X", "utf8", "-m", "cdcrd_local.cli", *args],
                          capture_output=True, text=True, encoding="utf-8",
                          env={**os.environ, "PYTHONPATH": str(SRC)})


def test_cli_json_and_compact_table(sheet):
    result = _cli("lamina", "textos", str(sheet), "--patron", "puertas")
    assert result.returncode == 0, result.stderr
    assert json.loads(result.stdout)["rows"][0]["text"].startswith("TABLA DE PUERTAS")
    table = _cli("lamina", "cadenas", str(sheet), "--origen", "texto", "--tabla")
    assert table.returncode == 0, table.stderr
    lines = table.stdout.splitlines()
    assert lines[0].startswith("# dimensions=10  mismatches=0  unreadable_labels=0  count=3")
    assert "path=" in lines[0]
    assert lines[1].split("\t")[:3] == ["orientation", "line", "from"]
    assert lines[2].endswith("0.4 | 4.6 | 0.4 | 4.6")
    runs = _cli("lamina", "rectangulos", str(sheet), "--capa", "a-vent", "--lados", "0.5",
                "0.5", "--tabla")
    assert "# rows_of_runs: y=30.25  count=6" in runs.stdout


def test_cli_reports_errors_as_json_with_exit_code_2(tmp_path):
    result = _cli("lamina", "textos", str(tmp_path / "falta.dxf"))
    assert result.returncode == 2
    assert json.loads(result.stderr)["ok"] is False
    bad = _cli("lamina", "recorte", str(tmp_path / "falta.dxf"), str(tmp_path / "x.png"),
               "--ventana", "0", "0", "1", "1", "--color", "sin-igual")
    assert bad.returncode == 2 and "CAPA=COLOR" in bad.stderr


def test_cli_starts_without_loading_ezdxf():
    code = ("import sys; import cdcrd_local.cli as cli; cli.parser(); "
            "assert 'ezdxf' not in sys.modules, 'la CLI no debe exigir ezdxf al arrancar'")
    result = subprocess.run([sys.executable, "-c", code], capture_output=True, text=True,
                            env={**os.environ, "PYTHONPATH": str(SRC)})
    assert result.returncode == 0, result.stderr
