"""Combinaciones y su lectura, con COM simulado."""
import pytest

from test_etapa2 import bm  # noqa: F401  (fixture)
from test_tendones import analizado, fila, viga_i  # noqa: F401  (fixtures)


def test_combinacion_lineal_con_modelo_bloqueado(bm):
    b, m = bm
    m.casos_de_patron += ["ETAPAS", "VIVA"]
    m.bloqueado = True
    r = b.crear_combinacion("SERVICIO-III", [["ETAPAS", 1.0], ["VIVA", 0.8]])
    assert r["ok"] and r["bloqueado"] and "memoria" in r["aviso"]
    assert m.RespCombo.c["SERVICIO-III"] == {"tipo": 0, "casos": [(0, "ETAPAS", 1.0), (0, "VIVA", 0.8)]}
    assert "ya existe" in b.crear_combinacion("SERVICIO-III", [["ETAPAS", 1.0], ["VIVA", 0.8]])["error"]
    assert "ya existe" in b.crear_combinacion("VIVA", [["ETAPAS", 1.0], ["VIVA", 0.8]])["error"]


@pytest.mark.parametrize("casos", [[["ETAPAS", 1.0]], [["ETAPAS", 1.0], ["NO", 1.0]], [["ETAPAS", 1.0], ["ETAPAS", 0.5]],
                                   [["ETAPAS", 1.0], ["VIVA", 0.0]], [["ETAPAS", 1.0], ["VIVA", float("nan")]],
                                   [["ETAPAS"], ["VIVA", 1.0]], "ETAPAS"])
def test_combinacion_entradas_malas(bm, casos):
    b, m = bm
    m.casos_de_patron += ["ETAPAS", "VIVA"]
    assert not b.crear_combinacion("C", casos)["ok"]
    assert m.RespCombo.c == {}


def test_combinacion_que_no_guarda_los_casos(bm):
    b, m = bm
    m.casos_de_patron += ["ETAPAS", "VIVA"]
    m.no_guarda = {"SetCaseList"}
    r = b.crear_combinacion("C", [["ETAPAS", 1.0], ["VIVA", 0.8]])
    assert not r["ok"] and r["a_medias"] == ["combinacion 'C'"]


def test_lectura_de_una_combinacion_no_mezcla_etapas_ni_se_fia_de_las_etiquetas(analizado):
    """Como en vivo: 'Max Step' y 'Min Step' vienen cruzadas con los valores; el estado real es el ultimo par."""
    b, m = analizado
    m.casos_de_patron += ["ETAPAS", "VIVA"]
    m.estados.update(ETAPAS=4, VIVA=4)
    assert b.crear_combinacion("S3", [["ETAPAS", 1.0], ["VIVA", 0.8]])["ok"]
    tipos, valores = ("Max Step", "Min Step") * 2, (10962.0, 17918.0, -2684.0, 4272.0)
    m.fuerzas_viga = [[4, ("S3",) * 4, tipos, (1.0, 1.0, 2.0, 2.0), valores, valores, (0.0,) * 4, (0.0,) * 4, (0.0,) * 4,
                       valores, 0]] * 3
    m.fuerzas = {1: m.fuerzas_viga[0]}
    f = b.leer_fuerzas_por_viga("P", "S3", 20.0)
    assert f["ok"], f
    assert f["vigas"][0]["M_max_por_paso"] == [17918.0, 4272.0] and f["vigas"][0]["M_min_por_paso"] == [10962.0, -2684.0]
    assert f["pasos"] == [1.0, 2.0] and "M_max" not in f["vigas"][0] and not f["suma_igual_al_total"]
    assert (m.opcion_pasos, m.opcion_combo) == (2, 2)


def test_combinacion_con_miembros_sin_analizar_y_lecturas_que_no_la_admiten(analizado):
    b, m = analizado
    m.casos_de_patron += ["ETAPAS", "VIVA"]
    assert b.crear_combinacion("S3", [["ETAPAS", 1.0], ["VIVA", 0.8]])["ok"]
    assert "sin analizar" in b.leer_fuerzas_por_viga("P", "S3", 20.0)["error"]
    m.estados.update(ETAPAS=4, VIVA=4)
    for r in (b.leer_reaccion_base("S3"), b.leer_fuerzas_tablero("P", "S3"), b.leer_reacciones_apoyo("S3")):
        assert "es una combinacion" in r["error"]
    m.no_guarda = {"SetOptionMultiValuedCombo"}
    assert "valores multiples" in b.leer_fuerzas_por_viga("P", "S3", 20.0)["error"]
