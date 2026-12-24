"""Cargas permanentes sobre el tablero, con COM simulado."""
import pytest

from test_etapa2 import armado, bm  # noqa: F401  (fixtures)
from test_tendones import viga_i  # noqa: F401  (fixture)


@pytest.fixture
def con_patron(viga_i):
    b, m = viga_i
    assert b.crear_patron_carga_permanente("DW", "DW") == {"ok": True, "patron": "DW", "caso": "DW", "tipo": "DW"}
    return b, m


def test_patron_permanente(viga_i):
    b, m = viga_i
    assert b.crear_patron_carga_permanente("BARANDAS", "DC")["ok"]
    assert m.argumentos("LoadPatterns.Add") == ("BARANDAS", 2, 0.0, True)
    assert b.crear_patron_carga_permanente("RODADURA", "DW")["ok"] and m.argumentos("LoadPatterns.Add")[1] == 40
    assert "ya existe" in b.crear_patron_carga_permanente("BARANDAS", "DC")["error"]
    assert "ya existe" in b.crear_patron_carga_permanente("PRE", "DC")["error"]        # nombre de otro patron
    assert not b.crear_patron_carga_permanente("X", "viva")["ok"]


def test_carga_de_superficie_total_y_lectura(con_patron):
    """Tablero de 10 m y luz de 40 m: 1.5 kN/m2 con margenes de 0.5 m son 1.5 * 9 * 40 = 540 kN."""
    b, m = con_patron
    r = b.cargar_tablero_superficie("P", "DW", "CARPETA", 1.5, 0.5, 0.5)
    assert r["ok"], r
    assert r["total_kN"] == pytest.approx(540.0) and r["ancho_franja_m"] == pytest.approx(9.0)
    assert m.argumentos("SetLoadDistribution") == ("CARPETA", 1, "GLOBAL", 10, 1.5, 1.5, 1, 0.5, 2, 0.5)
    assert m.argumentos("LoadAssignArea") == ("DW", "CARPETA", 0.0, 40.0)
    assert "ya existe" in b.cargar_tablero_superficie("P", "DW", "CARPETA", 1.5, 0.5, 0.5)["error"]


def test_carga_de_linea(con_patron):
    b, m = con_patron
    r = b.cargar_tablero_linea("P", "DW", "BARANDA-D", 6.0, "derecho", 0.3)
    assert r["ok"] and r["total_kN"] == pytest.approx(240.0)
    assert m.argumentos("SetLoadDistribution") == ("BARANDA-D", 1, "GLOBAL", 10, 6.0, 2, 0.3)
    assert m.argumentos("LoadAssignLine") == ("DW", "BARANDA-D", 0.0, 40.0)


@pytest.mark.parametrize("args,texto", [
    (("P", "DW", "C", 0.0, 0.5, 0.5), "mayor que 0"), (("P", "DW", "C", -1.0, 0.5, 0.5), "mayor que 0"),
    (("P", "DW", "C", 1.0, 5.0, 5.0), "menos que el ancho"), (("P", "DW", "C", 1.0, -0.1, 0.5), "no negativos"),
    (("P", "NO", "C", 1.0, 0.5, 0.5), "no existe el patron"), (("NO", "DW", "C", 1.0, 0.5, 0.5), "no existe el puente"),
    (("P", "DW", "", 1.0, 0.5, 0.5), "obligatorio"), (("P", "DW", "C", float("nan"), 0.5, 0.5), "finito")])
def test_superficie_entradas_malas(con_patron, args, texto):
    b, m = con_patron
    r = b.cargar_tablero_superficie(*args)
    assert not r["ok"] and texto in r["error"]
    assert m.BridgeModeler_1.LoadDistribution.Area.nombres == []


@pytest.mark.parametrize("args", [("P", "DW", "L", 6.0, "centro", 0.3), ("P", "DW", "L", 6.0, "derecho", 10.5),
                                  ("P", "DW", "L", 0, "derecho", 0.3)])
def test_linea_entradas_malas(con_patron, args):
    b, m = con_patron
    assert not b.cargar_tablero_linea(*args)["ok"]
    assert m.BridgeModeler_1.LoadDistribution.Line.nombres == []


@pytest.mark.parametrize("metodo", ["SetLoadDistribution", "LoadAssignArea"])
@pytest.mark.parametrize("modo", ["no guarda", "codigo 1"])
def test_superficie_devuelve_0_sin_guardar_o_codigo_1(con_patron, metodo, modo):
    b, m = con_patron
    m.no_guarda, m.fallas = ({metodo}, {}) if modo == "no guarda" else (set(), {metodo: 1})
    r = b.cargar_tablero_superficie("P", "DW", "CARPETA", 1.5, 0.5, 0.5)
    assert not r["ok"] and r["a_medias"] == ["distribucion 'CARPETA'"]


@pytest.mark.parametrize("metodo", ["SetLoadDistribution", "LoadAssignLine"])
def test_linea_que_no_se_guarda(con_patron, metodo):
    b, m = con_patron
    m.no_guarda = {metodo}
    assert not b.cargar_tablero_linea("P", "DW", "B", 6.0, "izquierdo", 0.3)["ok"]


def test_tablero_variable_se_rechaza(con_patron):
    b, m = con_patron
    m.tablero_varia = True
    assert "cambia a lo largo" in b.cargar_tablero_superficie("P", "DW", "C", 1.5, 0.5, 0.5)["error"]


def test_tablero_de_vigas_t_y_dos_luces(armado):
    b, _ = armado                                          # dos luces de 25 m y 10 m de ancho
    assert b.crear_patron_carga_permanente("DW", "DW")["ok"]
    assert b.cargar_tablero_superficie("PTE", "DW", "C", 2.0, 0.0, 0.0)["total_kN"] == pytest.approx(1000.0)
