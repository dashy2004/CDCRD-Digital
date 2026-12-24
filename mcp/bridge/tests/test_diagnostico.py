"""Diagnostico del modelo, con COM simulado."""
from test_etapa2 import armado, bm  # noqa: F401  (fixtures)
from test_tendones import CABLE, viga_i  # noqa: F401


def avisos(b):
    r = b.diagnosticar_modelo()
    assert r["ok"], r
    return [a["aviso"] for a in r["avisos"]], r


def test_modelo_bien_armado_sin_avisos_y_sin_escribir(armado):
    b, m = armado
    antes = len([x for x in m.llamadas if x[0].startswith(("Set", "Add"))])
    lista, r = avisos(b)
    assert lista == [] and r["puentes"] == ["PTE"] and "no significa" in r["nota"]
    assert len([x for x in m.llamadas if x[0].startswith(("Set", "Add"))]) == antes


def test_cotas_por_defecto_y_puente_pendiente(armado):
    b, m = armado
    bo = m.BridgeModeler_1.BridgeObject
    bo.AbutmentAssign.datos[("BearingAssignment", "PTE", 1)][3] = -1.8288
    bo.BentAssign.datos[("BentLocation", "PTE", "LUZ-1")][0] = -2.4384
    m.pendientes = ["PTE"]
    lista, r = avisos(b)
    assert lista.count("cota de apoyo por defecto") == 2 and "puente sin actualizar" in lista
    assert "estribo inicial" in r["avisos"][1]["donde"] or "estribo inicial" in r["avisos"][0]["donde"]


def test_carga_movil_sin_la_regla_en_puente_continuo(armado):
    b, m = armado
    for c in ("camion", "tandem"):
        assert b.crear_vehiculo("AASHTO", c)["ok"]
    assert b.crear_caso_movil("SIN", "AASHTO", ["C1"])["ok"]
    m.casos_moviles.add("SIN")
    lista, r = avisos(b)
    assert lista == ["carga movil sin la regla del 90 %"] and r["avisos"][0]["donde"] == "SIN"
    assert b.crear_vehiculo_dos_camiones("AASHTO")["ok"] and b.crear_caso_movil("CON", "AASHTO", ["C1"])["ok"]
    m.casos_moviles.add("CON")
    assert [a["donde"] for a in b.diagnosticar_modelo()["avisos"]] == ["SIN"]


def test_vehiculo_de_biblioteca(armado):
    b, m = armado
    assert b.crear_vehiculo("AASHTO", "camion")["ok"]
    m.altera["GetVerticalLoads"] = lambda s: [1.0, 1.33, *s[2:]]
    lista, r = avisos(b)
    assert lista == ["vehiculo con factores de escala"] and "1.33" in r["avisos"][0]["donde"]


def test_tendones_por_defecto_acortamiento_declarado_y_sin_etapas(viga_i):
    b, m = viga_i
    assert b.crear_tendon_parabolico(**{**CABLE, "perdida_acortamiento": 50e3})["ok"]
    ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
    ta.AddNew("P", "")                                     # un tendon nuevo, con lo que trae CSiBridge
    ta.t["TEN2"]["TendonLossParameters"] = [0.15, 0.0002 / 0.3048, 0.00635, 0.0, 34e3, 48e3, 34e3]
    ta.t["TEN2"]["GeneralParameters"] = [2, 2]
    lista, r = avisos(b)
    assert sorted(lista) == ["acortamiento elastico declarado en tendones modelados como elemento",
                             "pretensado sin caso por etapas", "tendon con las perdidas por defecto de CSiBridge"]
    assert r["tendones"] == 2 and not r["caso_por_etapas"]
    assert b.crear_grupo_etapa("P", "LOSA", ["losa"])["ok"]
    assert b.crear_caso_por_etapas("ETAPAS", "P", [{"nombre": "E1", "agregar": ["LOSA"]}])["ok"]
    assert "pretensado sin caso por etapas" not in avisos(b)[0]
