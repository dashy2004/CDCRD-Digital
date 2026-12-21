"""Tendones y resultados por viga, con COM simulado que copia las trampas vistas en vivo."""
import pytest

from test_etapa2 import armado, bm  # noqa: F401  (fixtures)

CABLE = dict(puente="P", nombre="CABLE-1", viga=1, material="TORON", area=0.0011, cota_centro=0.15,
             cota_anclaje=0.90, tension_gato=1.3e6, patron="PRE", tesado="inicio", mu=0.2, k=0.0003,
             hundimiento_cuna=0.0)


@pytest.fixture
def viga_i(bm):
    """Puente de una luz de 40 m con 5 vigas I de 1.5 m y losa de 0.2 m; eje a cota 10."""
    b, m = bm
    for r in (b.crear_eje("EJE", 40.0, 0.0, 0.0, 10.0),
              b.crear_seccion_viga_i("V", "H35", 1.5, 1.0, 0.12, 0.08, 0.2, 0.6, 0.2, 0.2),
              b.crear_tablero_vigas_i("T", "H25", "V", 5, 2.0, 1.0, 0.2),
              b.crear_apoyo("AP", ["fijo"] * 2 + ["libre"] * 4), b.crear_estribo("EST"),
              b.crear_puente("P", "EJE", "T", [40.0], "EST", "AP", "AP", 8.3, 8.2),
              b.crear_patron_pretensado("PRE")):
        assert r["ok"], r
    m.ref_tendon = 9.9                       # plano medio de la losa
    return b, m


def test_patron_de_pretensado(bm):
    b, m = bm
    assert b.crear_patron_pretensado("PRE") == {"ok": True, "patron": "PRE", "caso": "PRE"}
    assert m.argumentos("LoadPatterns.Add") == ("PRE", 34, 0.0, True)
    assert "ya existe" in b.crear_patron_pretensado("PRE")["error"]
    m.no_guarda = {"LoadPatterns.Add"}
    assert "no aparece" in b.crear_patron_pretensado("OTRO")["error"]


def test_tendon_usa_el_nombre_real_y_fija_las_cotas_desde_el_fondo(viga_i):
    b, m = viga_i
    r = b.crear_tendon_parabolico(**CABLE)
    assert r["ok"], r
    ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
    assert list(ta.t) == ["CABLE-1"]                       # AddNew lo llamo TEN1; se renombro
    fondo = 10.0 - 0.2 - 1.5
    assert ta.t["CABLE-1"]["Vertical"][3] == pytest.approx([fondo + 0.90 - 9.9, fondo + 0.15 - 9.9] + [fondo + 0.90 - 9.9] * 2)
    assert ta.t["CABLE-1"]["GeneralParameters"] == [1, 2] and ta.t["CABLE-1"]["TendonLoad"] == ["PRE", 1, 1.3e6]
    assert r["fuerza_gato_kN"] == pytest.approx(1430.0) and r["flecha_m"] == pytest.approx(0.75)
    assert r["error_perfil_m"] < 1e-9 and "acortamiento" in r["aviso"]
    assert r["perdidas_diferidas_kPa"] == {"acortamiento": 0.0, "fluencia": 0.0, "retraccion": 0.0, "relajacion": 0.0}
    assert ta.t["CABLE-1"]["TendonParameters"][3] == 1.0
    assert "ya existe" in b.crear_tendon_parabolico(**CABLE)["error"]


def test_perdidas_declaradas_y_aviso_de_doble_conteo(viga_i):
    b, m = viga_i
    r = b.crear_tendon_parabolico(**{**CABLE, "hundimiento_cuna": 0.006, "perdida_fluencia": 60e3, "perdida_relajacion": 20e3})
    ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
    assert ta.t["CABLE-1"]["TendonLossParameters"] == [0.2, 0.0003, 0.006, 0.0, 60e3, 0.0, 20e3]
    assert r["perdidas_diferidas_kPa"]["fluencia"] == 60e3 and "dos veces" not in r["aviso"]
    r = b.crear_tendon_parabolico(**{**CABLE, "nombre": "CABLE-2", "viga": 2, "perdida_acortamiento": 50e3})
    assert "dos veces" in r["aviso"]


def test_trazado_que_csibridge_recorta_se_detecta(viga_i):
    """Si la forma previa no deja 4 puntos, SetVerticalLayout recorta y devuelve 0."""
    b, m = viga_i
    ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
    ta.QuickStartVerticalLayout = lambda *a: 0             # no da forma: el tendon se queda con 2 puntos
    r = b.crear_tendon_parabolico(**CABLE)
    assert not r["ok"] and "forma del trazado" in r["error"] and r["a_medias"] == ["tendon 'CABLE-1'"]


def test_perfil_distinto_de_la_parabola_es_error(viga_i):
    b, m = viga_i
    veces = {"n": 0}

    def deformado(s):
        veces["n"] += 1
        return s if veces["n"] == 1 else [s[0], s[1], s[2], tuple(z + 0.05 * (i == 10) for i, z in enumerate(s[3])), *s[4:]]
    m.altera["GetTabulatedTendonProfile"] = deformado
    assert "se aparta" in b.crear_tendon_parabolico(**CABLE)["error"]


@pytest.mark.parametrize("metodo", ["SetGeneralParameters", "SetTendonParameters", "SetVerticalLayout",
                                    "SetTendonLossParameters", "SetTendonLoad"])
@pytest.mark.parametrize("modo", ["no guarda", "codigo 1"])
def test_tendon_devuelve_0_sin_guardar_o_codigo_1(viga_i, metodo, modo):
    b, m = viga_i
    m.no_guarda, m.fallas = ({metodo}, {}) if modo == "no guarda" else (set(), {metodo: 1})
    assert not b.crear_tendon_parabolico(**CABLE)["ok"]


@pytest.mark.parametrize("cambio,texto", [
    ({"tesado": "centro"}, "tesado"), ({"viga": 6}, "entero de 1 a 5"), ({"viga": 0}, "entero"),
    ({"cota_centro": 1.6}, "dentro del canto"), ({"cota_anclaje": 0.0}, "dentro del canto"), ({"mu": -0.1}, "negativos"),
    ({"area": 0}, "mayor que 0"), ({"patron": "NO"}, "crear_patron_pretensado"), ({"puente": "NO"}, "no existe el puente")])
def test_tendon_entradas_malas(viga_i, cambio, texto):
    b, m = viga_i
    r = b.crear_tendon_parabolico(**{**CABLE, **cambio})
    assert not r["ok"] and texto in r["error"]
    assert m.BridgeModeler_1.BridgeObject.PrestressTendonAssign.t == {}


def test_solo_tableros_de_vigas_i_y_una_luz(armado):
    b, _ = armado                                          # puente de vigas T y dos luces
    assert b.crear_patron_pretensado("PRE")["ok"]
    assert "una luz" in b.crear_tendon_parabolico(**{**CABLE, "puente": "PTE"})["error"]


def test_copiar_deja_un_tendon_por_viga_y_conserva_el_original(viga_i):
    b, m = viga_i
    assert b.crear_tendon_parabolico(**{**CABLE, "viga": 3})["ok"]
    r = b.copiar_tendon_a_las_demas_vigas("P", "CABLE-1")
    assert r["ok"], r
    ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
    assert len(r["copias"]) == 4 and r["tendones_en_el_puente"] == 5 and "CABLE-1" in ta.t
    assert sorted(v["GeneralParameters"][0] for v in ta.t.values()) == [1, 2, 3, 4, 5]
    assert not b.copiar_tendon_a_las_demas_vigas("P", "NO")["ok"]


def test_copia_que_no_copia_se_detecta(viga_i):
    b, m = viga_i
    assert b.crear_tendon_parabolico(**CABLE)["ok"]
    m.no_guarda = {"CopyToAllGirders"}
    assert "mismo numero de tendones" in b.copiar_tendon_a_las_demas_vigas("P", "CABLE-1")["error"]


def test_copiar_dos_veces_el_mismo_cable_se_rechaza(viga_i):
    b, m = viga_i
    assert b.crear_tendon_parabolico(**CABLE)["ok"] and b.copiar_tendon_a_las_demas_vigas("P", "CABLE-1")["ok"]
    r = b.copiar_tendon_a_las_demas_vigas("P", "CABLE-1")
    assert "ya se copio" in r["error"] and len(m.BridgeModeler_1.BridgeObject.PrestressTendonAssign.t) == 5
    assert b.crear_tendon_parabolico(**{**CABLE, "nombre": "CABLE-2"})["ok"]       # el segundo cable si se copia
    assert b.copiar_tendon_a_las_demas_vigas("P", "CABLE-2")["tendones_en_el_puente"] == 10


def test_copia_parcial_dice_que_quedo_a_medias(viga_i):
    b, m = viga_i
    assert b.crear_tendon_parabolico(**CABLE)["ok"]
    m.fallas = {"CopyToAllGirders": 1}                      # copia y ademas devuelve 1
    r = b.copiar_tendon_a_las_demas_vigas("P", "CABLE-1")
    assert not r["ok"] and len(r["a_medias"]) == 4


def test_limites_del_tendon_eje_con_pendiente_tablero_variable_material_y_caso(viga_i):
    b, m = viga_i
    assert "no existe el material" in b.crear_tendon_parabolico(**{**CABLE, "material": "NO"})["error"]
    m.pendiente_eje = 0.02
    assert "pendiente" in b.crear_tendon_parabolico(**CABLE)["error"]
    m.pendiente_eje, m.tablero_varia = 0.0, True
    assert "varia" in b.crear_tendon_parabolico(**CABLE)["error"]
    m.LoadCases.Moving.datos[("Case", "MOVIL")] = []
    assert "ya existe" in b.crear_patron_pretensado("MOVIL")["error"]


# ---- resultados por viga -------------------------------------------------------

def fila(n, m3):
    return [1, ("C",), (None,), (0.0,), (n,), (5.0,), (0.0,), (0.0,), (0.0,), (m3,), 0]


@pytest.fixture
def analizado(viga_i):
    b, m = viga_i
    m.estados = {"DEAD": 4}
    m.cortes = [(1, 0.0), (1, 20.0), (2, 20.0)]
    m.fuerzas_viga = [fila(-10.0, 100.0), fila(-20.0, 200.0), fila(-30.0, 300.0)]
    m.fuerzas = {1: fila(-60.0, 600.0)}
    return b, m


def test_fuerzas_por_viga_suman_el_total(analizado):
    b, m = analizado
    r = b.leer_fuerzas_por_viga("P", "DEAD", 20.0)
    assert r["ok"], r
    assert [v["M_max"] for v in r["vigas"]] == [100.0, 200.0, 300.0] and r["total"]["M_max"] == 600.0
    assert r["lado"] == "antes" and r["suma_igual_al_total"] and "tendones" in r["aviso"]
    m.fuerzas = {1: fila(-60.0, 650.0)}
    assert "no da el total" in b.leer_fuerzas_por_viga("P", "DEAD", 20.0)["error"]


def test_fuerzas_por_viga_estacion_y_caso(analizado):
    b, _ = analizado
    assert "las hay en: 0, 20" in b.leer_fuerzas_por_viga("P", "DEAD", 7.0)["error"]
    assert "no esta analizado" in b.leer_fuerzas_por_viga("P", "VIVA", 20.0)["error"]
    assert "no existe el puente" in b.leer_fuerzas_por_viga("NO", "DEAD", 20.0)["error"]


def test_tensiones_usan_la_opcion_promediada_y_separan_viga_y_losa(analizado):
    b, _ = analizado
    r = b.leer_tensiones_viga("P", "DEAD", 20.0, 2)
    assert r["ok"], r
    assert [(p["parte"], p["borde"], p["tension_max"]) for p in r["puntos"]] == [
        ("viga", "TOP", 210.0), ("viga", "BOTTOM", 211.0), ("losa", "TOP", 220.0), ("losa", "BOTTOM", 221.0)]
    assert not b.leer_tensiones_viga("P", "DEAD", 20.0, 4)["ok"]
