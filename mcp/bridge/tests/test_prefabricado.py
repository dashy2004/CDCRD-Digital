"""Viga I prefabricada y su tablero, con COM simulado."""
import pytest

from prefabricado import propiedades_viga_i
from test_etapa2 import bm  # noqa: F401  (fixture)

VIGA = dict(nombre="V", material="H35", canto=1.5, ancho_ala=1.0, espesor_ala=0.12, cartela_superior=0.08, alma=0.2,
            ancho_bulbo=0.6, espesor_bulbo=0.2, cartela_inferior=0.2)
TABLERO = dict(nombre="T", material_losa="H25", seccion_viga="V", vigas=5, separacion=2.0, voladizo=1.0,
               espesor_losa=0.2)


def test_propiedades_por_partes_de_un_rectangulo_degenerado():
    """Con ala, alma y bulbo del mismo ancho quedan tres rectangulos apilados: b*h y b*h3/12."""
    p = propiedades_viga_i(1.2, 0.3, 0.2, 0.1, 0.3, 0.3, 0.2, 0.1)
    assert p["area"] == pytest.approx(0.36) and p["yb"] == pytest.approx(0.6)
    assert p["inercia"] == pytest.approx(0.3 * 1.2**3 / 12)


def test_propiedades_de_una_i_simetrica():
    p = propiedades_viga_i(1.0, 0.6, 0.2, 0.1, 0.2, 0.6, 0.2, 0.1)
    assert p["yb"] == pytest.approx(0.5)
    assert p["area"] == pytest.approx(2 * 0.12 + 2 * 0.02 + 0.12)


def test_seccion_codifica_y_lee_de_vuelta(bm):
    b, m = bm
    r = b.crear_seccion_viga_i(**VIGA)
    assert r["ok"], r
    _n, _mat, anchos, alturas, almas = m.argumentos("SetPrecastI_1")[:5]
    assert anchos == [1.0, 0.6, 0.4, 0.0] and alturas == [1.5, 0.12, 0.0, 0.08, 0.2, 0.2, 0.0] and almas == [0.2, 0.2]
    assert r["modulo_inferior_m3"] == pytest.approx(r["inercia_m4"] / r["yb_m"])
    assert "ya existe" in b.crear_seccion_viga_i(**VIGA)["error"]


@pytest.mark.parametrize("cambio", [{"alma": 0.6}, {"alma": 1.2}, {"canto": 0.5}, {"cartela_superior": 0},
                                    {"material": ""}, {"material": "NO-EXISTE"}, {"espesor_bulbo": float("inf")}])
def test_seccion_entradas_malas(bm, cambio):
    b, m = bm
    assert not b.crear_seccion_viga_i(**{**VIGA, **cambio})["ok"]
    assert m.veces("SetPrecastI_1") == 0


def test_seccion_con_propiedades_distintas_es_error(bm):
    b, m = bm
    m.altera["GetSectProps"] = lambda s: [s[0] * 1.02, *s[1:]]
    r = b.crear_seccion_viga_i(**VIGA)
    assert "por partes salen" in r["error"] and r["a_medias"] == ["seccion 'V'"]


def test_seccion_que_no_guarda_las_medidas(bm):
    b, m = bm
    m.no_guarda = {"SetPrecastI_1"}
    assert not b.crear_seccion_viga_i(**VIGA)["ok"]


def test_tablero_ancho_y_l3(bm):
    b, m = bm
    assert b.crear_seccion_viga_i(**VIGA)["ok"]
    r = b.crear_tablero_vigas_i(**TABLERO)
    assert r["ok"], r
    assert r["ancho"] == pytest.approx(10.0)
    assert m.argumentos("SetLeftOverhangDimensions") == ("T", 1.0, 0.5, 0.2)
    assert m.argumentos("SetGeneralData")[2:4] == (3, 10.0)
    assert "ya existe" in b.crear_tablero_vigas_i(**TABLERO)["error"]


@pytest.mark.parametrize("cambio,texto", [({"voladizo": 0.4}, "voladizo >="), ({"separacion": 0.9}, "separacion >="),
                                          ({"seccion_viga": "NO"}, "no existe la seccion"), ({"vigas": 1}, "entero"),
                                          ({"material_losa": "NO"}, "no existe el material"),
                                          ({"vigas": True}, "entero"), ({"espesor_losa": 0}, "mayor que 0")])
def test_tablero_entradas_malas(bm, cambio, texto):
    b, m = bm
    assert b.crear_seccion_viga_i(**VIGA)["ok"]
    r = b.crear_tablero_vigas_i(**{**TABLERO, **cambio})
    assert not r["ok"] and texto in r["error"]
    assert m.BridgeModeler_1.DeckSection.nombres == []


@pytest.mark.parametrize("metodo", ["SetGeneralData", "SetSlabThicknessData", "SetGirderSectionProperties",
                                    "SetGirderSpacingData", "SetLeftOverhangDimensions", "SetRightOverhangDimensions"])
@pytest.mark.parametrize("modo", ["no guarda", "codigo 1"])
def test_tablero_devuelve_0_sin_guardar_o_codigo_1(bm, metodo, modo):
    b, m = bm
    assert b.crear_seccion_viga_i(**VIGA)["ok"]
    m.no_guarda, m.fallas = ({metodo}, {}) if modo == "no guarda" else (set(), {metodo: 1})
    assert not b.crear_tablero_vigas_i(**TABLERO)["ok"]


def test_tablero_rechazado_por_csibridge(bm):
    b, m = bm
    assert b.crear_seccion_viga_i(**VIGA)["ok"]
    m.BridgeModeler_1.DeckSection.aviso = "The length L3 can not be less"
    assert "L3" in b.crear_tablero_vigas_i(**TABLERO)["error"]
