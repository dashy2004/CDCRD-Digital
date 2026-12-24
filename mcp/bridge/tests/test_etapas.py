"""Etapas constructivas con COM simulado."""
import pytest

from test_etapa2 import bm  # noqa: F401  (fixture)
from test_tendones import analizado, fila, viga_i  # noqa: F401  (fixtures)

ETAPAS = [
    {"nombre": "E1", "agregar": ["VIGAS"], "cargar": [["VIGAS", "DEAD", 1.0]]},
    {"nombre": "E2", "agregar": ["CABLES"], "cargar": [["CABLES", "PRE", 1.0]]},
    {"nombre": "E3", "cargar": [["VIGAS", "LOSA-FRESCA", 1.0]]},
    {"nombre": "E4", "agregar": ["LOSA"]},
]


@pytest.fixture
def con_grupos(viga_i):
    b, m = viga_i
    for r in (b.crear_grupo_etapa("P", "VIGAS", ["vigas", "apoyos"]), b.crear_grupo_etapa("P", "CABLES", ["tendones"]),
              b.crear_grupo_etapa("P", "LOSA", ["losa"]), b.cargar_losa_fresca("P", "VIGAS", "LOSA-FRESCA")):
        assert r["ok"], r
    return b, m


def test_grupos_de_etapa(viga_i):
    b, m = viga_i
    r = b.crear_grupo_etapa("P", "VIGAS", ["vigas", "apoyos"])
    assert r["grupo_de_objetos"] == "<P>VIGAS"
    banderas = m.argumentos("AddNewMixed")[2]
    assert banderas == (1, 5, 8, 10, 11)                    # vigas, apoyos de estribo y de pila, cimentacion
    assert b.crear_grupo_etapa("P", "LOSA", ["losa"])["ok"] and m.veces("AddNewTopSlab") == 1
    assert "ya existe" in b.crear_grupo_etapa("P", "VIGAS", ["vigas"])["error"]


@pytest.mark.parametrize("componentes", [[], ["losa", "vigas"], ["vigas", "vigas"], ["techo"]])
def test_grupo_componentes_malos(viga_i, componentes):
    b, m = viga_i
    assert not b.crear_grupo_etapa("P", "G", componentes)["ok"]
    assert m.veces("AddNewMixed") == 0


def test_grupo_que_no_se_guarda(viga_i):
    b, m = viga_i
    m.no_guarda = {"AddNewMixed"}
    assert "no aparece" in b.crear_grupo_etapa("P", "G", ["vigas"])["error"]


def test_losa_fresca_reparte_por_ancho_tributario(viga_i):
    """5 vigas a 2 m, voladizo de 1 m, losa de 0.2 m y 24 kN/m3: interiores 9.6 kN/m y exteriores igual (1+1 m)."""
    b, m = viga_i
    assert b.crear_grupo_etapa("P", "VIGAS", ["vigas", "apoyos"])["ok"]
    r = b.cargar_losa_fresca("P", "VIGAS", "LOSA-FRESCA")
    assert r["ok"], r
    assert r["vigas"] == 5 and r["barras"] == 20
    assert r["carga_total_kN"] == pytest.approx(10.0 * 0.2 * 40.0 * 24.0)
    assert {c[0] for c in m.cargas_barra.values()} == {"LOSA-FRESCA"}
    assert [c[1] for c in m.cargas_barra.values()] == pytest.approx([2.0 * 0.2 * 24.0] * 20)
    assert "ya existe" in b.cargar_losa_fresca("P", "VIGAS", "LOSA-FRESCA")["error"]


def test_losa_fresca_grupo_sin_vigas_o_inexistente(viga_i):
    b, _ = viga_i
    assert b.crear_grupo_etapa("P", "CABLES", ["tendones"])["ok"]
    assert "lineas" in b.cargar_losa_fresca("P", "CABLES", "LF")["error"]
    assert "actualice el puente" in b.cargar_losa_fresca("P", "NO", "LF")["error"]


def test_losa_fresca_que_no_se_guarda(viga_i):
    b, m = viga_i
    assert b.crear_grupo_etapa("P", "VIGAS", ["vigas"])["ok"]
    m.no_guarda = {"SetLoadDistributed"}
    r = b.cargar_losa_fresca("P", "VIGAS", "LF")
    assert not r["ok"] and r["a_medias"] == ["patron 'LF'"]


def test_caso_por_etapas_usa_los_grupos_generados(con_grupos):
    b, m = con_grupos
    r = b.crear_caso_por_etapas("ETAPAS", "P", ETAPAS)
    assert r["ok"], r
    sc = m.LoadCases.StaticNonlinearStaged
    k, ops, tipos, objetos, _edades, _mt, patrones, factores = sc.datos[("StageData_2", "ETAPAS", 1)]
    assert (k, ops, objetos, patrones) == (2, [1, 3], ["<P>VIGAS", "<P>VIGAS"], ["", "DEAD"])
    assert sc.datos[("StageData_2", "ETAPAS", 3)][1] == [4]          # cargar lo que ya estaba: operacion 4
    assert sc.datos[("ResultsSaved", "ETAPAS")][0] == 1
    assert "ya existe" in b.crear_caso_por_etapas("ETAPAS", "P", ETAPAS)["error"]


@pytest.mark.parametrize("etapas,texto", [
    ([], "al menos una"), ([{"nombre": "E", "agregar": ["NO"]}], "<P>NO"),
    ([{"nombre": "E", "agregar": ["VIGAS"], "cargar": [["VIGAS", "VIENTO", 1.0]]}], "patron VIENTO"),
    ([{"nombre": "E"}], "no agrega"), ([{"nombre": "", "agregar": ["VIGAS"]}], "obligatorio"),
    ([{"nombre": "E", "cargar": [["VIGAS", "DEAD", 1.0]]}], "aun no se agregaron"),
    ([{"nombre": "E", "agregar": ["VIGAS"], "cargar": [["VIGAS", "DEAD", float("nan")]]}], "finito"),
    ([{"nombre": "E", "agregar": ["VIGAS"], "cargar": [["VIGAS", "DEAD", 0]]}], "factor 0"),
    ([{"nombre": "E", "agregar": ["VIGAS", "VIGAS"]}], "repetido"),
    ([{"nombre": "E", "agregar": ["VIGAS"]}, {"nombre": "E", "agregar": ["LOSA"]}], "repetidos"),
    (["E1"], "cada etapa es"), ([{"nombre": "E", "agregar": ["VIGAS"], "cargar": [["VIGAS", "DEAD"]]}], "cada etapa es")])
def test_caso_por_etapas_entradas_malas(con_grupos, etapas, texto):
    b, m = con_grupos
    r = b.crear_caso_por_etapas("X", "P", etapas)
    assert not r["ok"] and texto in r["error"]
    assert m.veces("SetCase") == 0


@pytest.mark.parametrize("metodo", ["SetStageDefinitions_2", "SetStageData_2", "SetResultsSaved"])
@pytest.mark.parametrize("modo", ["no guarda", "codigo 1"])
def test_caso_devuelve_0_sin_guardar_o_codigo_1(con_grupos, metodo, modo):
    b, m = con_grupos
    m.no_guarda, m.fallas = ({metodo}, {}) if modo == "no guarda" else (set(), {metodo: 1})
    r = b.crear_caso_por_etapas("ETAPAS", "P", ETAPAS)
    assert not r["ok"] and r["a_medias"] == ["caso 'ETAPAS'"]


def test_factor_de_carga_distinto_al_leer_es_error(con_grupos):
    b, m = con_grupos
    sc = m.LoadCases.StaticNonlinearStaged
    real = sc.GetStageData_2
    sc.GetStageData_2 = lambda n, e: [*real(n, e)[:8], tuple(9.0 for _ in real(n, e)[8]), 0]
    assert "factores de la etapa" in b.crear_caso_por_etapas("ETAPAS", "P", ETAPAS)["error"]


def test_componentes_del_grupo_distintos_al_leer_son_error(viga_i):
    b, m = viga_i
    m.no_guarda = {"GetAssignsMixed"}
    assert "componentes del grupo" in b.crear_grupo_etapa("P", "G", ["vigas"])["error"]


def test_losa_fresca_lee_todas_las_barras_y_rechaza_lo_que_no_cubre(viga_i):
    b, m = viga_i
    assert b.crear_grupo_etapa("P", "VIGAS", ["vigas", "apoyos"])["ok"]
    m.factor_carga_barra = {"b3@8": 0.5}                    # una sola barra, la ultima, guarda otra carga
    assert "carga leida en la barra b3@8" in b.cargar_losa_fresca("P", "VIGAS", "LF1")["error"]
    m.factor_carga_barra, m.esviaje = {}, 0.3
    assert "eje X global" in b.cargar_losa_fresca("P", "VIGAS", "LF2")["error"]
    m.esviaje, m.tablero_varia = 0.0, True
    assert "cambia a lo largo" in b.cargar_losa_fresca("P", "VIGAS", "LF3")["error"]
    assert "LF2" not in m.LoadPatterns.nombres and "LF3" not in m.LoadPatterns.nombres


def test_resultados_por_paso_en_un_caso_por_etapas(analizado):
    b, m = analizado
    assert b.crear_grupo_etapa("P", "LOSA", ["losa"])["ok"]
    assert b.crear_caso_por_etapas("ETAPAS", "P", [{"nombre": "E1", "agregar": ["LOSA"]}])["ok"]
    m.estados["ETAPAS"] = 4
    pasos = [2, ("ETAPAS",) * 2, ("Step", "Step"), (1.0, 2.0), (0.0, -50.0), (0.0, 0.0), (0.0,) * 2, (0.0,) * 2,
             (0.0,) * 2, (10.0, -4.0), 0]
    m.fuerzas_viga, m.fuerzas = [pasos] * 3, {1: pasos}
    total = [2, ("ETAPAS",) * 2, ("Step", "Step"), (1.0, 2.0), (0.0, -150.0), (0.0, 0.0), (0.0,) * 2, (0.0,) * 2,
             (0.0,) * 2, (30.0, -12.0), 0]
    m.fuerzas = {1: total}
    r = b.leer_fuerzas_por_viga("P", "ETAPAS", 20.0)
    assert r["pasos"] == [1.0, 2.0] and r["vigas"][0]["N_por_paso"] == [0.0, -50.0]
    assert "M_max" not in r["vigas"][0] and r["total"]["M_por_paso"] == [30.0, -12.0] and r["suma_igual_al_total"]
    assert "un valor por etapa" in b.leer_fuerzas_tablero("P", "ETAPAS")["error"]
    m.fuerzas = {1: [*total[:9], (30.0, -99.0), 0]}         # la suma falla solo en el segundo paso
    assert "no da el total" in b.leer_fuerzas_por_viga("P", "ETAPAS", 20.0)["error"]
    assert m.argumentos("SetOptionNLStatic") == (2,) and m.opcion_pasos == 2
    m.no_guarda = {"SetOptionNLStatic"}
    m.opcion_pasos = 1                                      # la instancia arranca en envolvente
    assert "opcion de salida por pasos" in b.leer_fuerzas_por_viga("P", "ETAPAS", 20.0)["error"]
    m.no_guarda = set()
    m.fuerzas_viga, m.fuerzas = [fila(-10.0, 100.0)] * 3, {1: fila(-30.0, 300.0)}
    assert "N_por_paso" not in b.leer_fuerzas_por_viga("P", "DEAD", 20.0)["vigas"][0]
