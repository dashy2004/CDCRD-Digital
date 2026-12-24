"""Datos de diseno, limites de tension, carga viva, flexion y cortante. Todo con datos inventados."""
import pytest

from test_memoria import archivo, cargar, cfg, datos  # noqa: F401  (tambien pone BASE en sys.path)

from calculos import CUMPLE, NO_CUMPLE, Memoria
from entradas import EntradaIncompleta, validar
from extraer import Lector
from limites import cambios
from nucleo import NO_APLICA, NO_EVALUADO, ancho_viga, integrar, propiedades_viga_i
from resistencia import envolvente_carril, palanca, reparto


def con(cfg, **valores):
    dd = dict(cfg["datos_diseno"])
    for clave, x in valores.items():
        dd[clave] = {"valor": x, "fuente": "prueba"}
    return {**cfg, "datos_diseno": dd, "alternativas": []}


def filas(mem, ident, punto=None):
    return [f for f in mem.limites if f["id"] == ident and punto in (None, f["punto"])]


def una(mem, ident, punto=None):
    return filas(mem, ident, punto)[0]


def test_los_cinco_datos_obligatorios_se_piden():
    with pytest.raises(EntradaIncompleta) as e:
        validar({})
    for clave in ("fc_viga_MPa", "fc_losa_MPa", "fci_MPa", "exposicion", "reparto_viva"):
        assert clave in str(e.value)


@pytest.mark.parametrize("clave, dato", [
    ("fci_MPa", {"valor": 30.0, "fuente": " "}), ("fci_MPa", {"valor": -1, "fuente": "x"}),
    ("exposicion", {"valor": "leve", "fuente": "x"}), ("ductos_inyectados", {"valor": "si", "fuente": "x"}),
    ("fc_vga_MPa", {"valor": 30.0, "fuente": "x"}),
])
def test_dato_sin_fuente_o_invalido(cfg, clave, dato):
    with pytest.raises(EntradaIncompleta):
        validar({**cfg["datos_diseno"], clave: dato})


def test_limite_y_uso_salen_del_archivo(datos, cfg, archivo):
    mem = Memoria(datos, cfg, archivo).calcular()
    f = una(mem, "S-C1", "viga_sup")
    assert f["limite"] == pytest.approx(-0.45 * 35.0 * 1000)
    assert f["veredicto"] == CUMPLE and f["uso"] == pytest.approx(5200 / 15750)
    next(x for x in archivo["limites"] if x["id"] == "S-C1")["coeficiente"] = 0.1
    assert una(Memoria(datos, cfg, archivo).calcular(), "S-C1", "viga_sup")["veredicto"] == NO_CUMPLE


def test_compresion_total_va_contra_060_y_no_contra_045(datos, cfg, archivo):
    datos["resultados"]["tensiones"]["SERVICIO-I"]["2"]["viga_sup"]["min_por_paso"] = [-18000.0]
    f = una(Memoria(datos, cfg, archivo).calcular(), "S-C2", "viga_sup")
    assert f["limite"] == pytest.approx(-21000) and f["veredicto"] == CUMPLE


def test_sin_fci_no_hay_veredicto_pero_dice_cuanto_haria_falta(datos, cfg, archivo):
    f = una(Memoria(datos, con(cfg, fci_MPa=None), archivo).calcular(), "T-C", "viga_inf")
    assert f["veredicto"] == NO_EVALUADO
    assert "f'ci ≥ 12.1 MPa" in f["motivo"]                   # 7283.3 kPa / 0.6


def test_traccion_al_transferir(datos, cfg, archivo):
    assert una(Memoria(datos, cfg, archivo).calcular(), "T-T2")["motivo"] == "no hay tracción"
    datos["resultados"]["tensiones"]["ETAPAS"]["2"]["viga_sup"]["por_paso"][1] = 2000.0
    f = una(Memoria(datos, cfg, archivo).calcular(), "T-T2")
    assert f["veredicto"] == NO_CUMPLE and f["limite"] == pytest.approx(0.25 * 28**0.5 * 1000)
    assert una(Memoria(datos, con(cfg, fci_MPa=None), archivo).calcular(), "T-T2")["veredicto"] == NO_CUMPLE


def test_la_etapa_de_losa_fresca_se_compara(datos, cfg, archivo):
    datos["resultados"]["tensiones"]["ETAPAS"]["2"]["viga_sup"]["por_paso"] = [-4600.0, -900.0, -20000.0, -5200.0]
    datos["resultados"]["fuerzas_viga"]["ETAPAS"]["2"]["N_por_paso"] = [0.0, -1650.0, -1650.0, -1650.0]
    datos["casos"][2]["etapas"] = ["E1", "E2", "E3-LOSA", "E4"]
    mem = Memoria(datos, cfg, archivo).calcular()
    media = [f for f in filas(mem, "S-C1", "viga_sup") if f["etapa"] == "E3-LOSA"]
    assert media and media[0]["veredicto"] == NO_CUMPLE


@pytest.mark.parametrize("exposicion, iny, aplica", [
    ("moderada", True, "S-T1"), ("severa", True, "S-T2"),
])
def test_la_exposicion_elige_el_limite_de_traccion(datos, cfg, archivo, exposicion, iny, aplica):
    mem = Memoria(datos, con(cfg, exposicion=exposicion, ductos_inyectados=iny), archivo).calcular()
    veredictos = {i: una(mem, i)["veredicto"] for i in ("S-T1", "S-T2")}
    assert veredictos.pop(aplica) == CUMPLE and list(veredictos.values()) == [NO_APLICA]


def test_sin_exposicion_no_se_elige(datos, cfg, archivo):
    mem = Memoria(datos, con(cfg, exposicion=None), archivo).calcular()
    assert una(mem, "S-T1")["veredicto"] == una(mem, "S-T2")["veredicto"] == NO_EVALUADO


def test_fatiga_sin_caso_y_con_caso(datos, cfg, archivo):
    assert una(Memoria(datos, cfg, archivo).calcular(), "F-C")["veredicto"] == NO_EVALUADO
    datos["resultados"]["tensiones"]["FATIGA"] = {v: {"viga_sup": {"max": 0.0, "min": -2000.0}} for v in ("1", "2")}
    f = una(Memoria(datos, {**cfg, "casos": {"fatiga": "FATIGA"}}, archivo).calcular(), "F-C")
    assert f["valor"] == pytest.approx(-2000 - 0.5 * 5200) and f["veredicto"] == CUMPLE


def test_acero(datos, cfg, archivo):
    mem = Memoria(datos, cfg, archivo).calcular()
    assert una(mem, "A-1")["valor"] == 1300000.0
    assert una(mem, "A-1")["limite"] == pytest.approx(0.9 * 1670 * 1000)
    assert 1200000 < una(mem, "A-2")["valor"] < 1300000           # gato menos acortamiento
    assert una(mem, "A-4")["veredicto"] == NO_EVALUADO
    dado = Memoria(datos, con(cfg, sigma_cable_servicio_MPa=1400.0), archivo).calcular()
    assert una(dado, "A-4")["veredicto"] == NO_CUMPLE


def test_minimo_de_fc(datos, cfg, archivo):
    mem = Memoria(datos, con(cfg, fc_losa_MPa=24.0), archivo).calcular()
    assert [m["veredicto"] for m in mem.minimos] == [CUMPLE, NO_CUMPLE]


def test_alternativas_dicen_que_cambia(datos, cfg, archivo):
    mem = Memoria(datos, cfg, archivo).calcular()
    alt = mem.alternativas[0]
    assert alt["nombre"] == "f'ci sin decidir"
    assert {(a["id"], b["veredicto"]) for a, b in alt["cambios"]} == {("T-C", NO_EVALUADO)}
    assert cambios(mem.limites, mem.limites) == []


def test_envolvente_de_un_eje():
    veh = [{"ejes": [100.0], "separaciones": [], "carril": [10.0]}]
    m, v = envolvente_carril(veh, 10.0, 20.0)
    assert m == pytest.approx(100 * 20 / 4 + 10 * 20**2 / 8)
    assert v == pytest.approx(100 * 0.5 + 10 * 10**2 / 40)


def test_envolvente_de_dos_ejes():
    # Con dos ejes iguales separados a, el maximo en el centro es P·(L/4 + (L/2 − a)/2).
    veh = [{"ejes": [50.0, 50.0], "separaciones": [2.0], "carril": []}]
    assert envolvente_carril(veh, 10.0, 20.0)[0] == pytest.approx(50 * 5 + 50 * 4)


def test_palanca_y_reparto():
    assert palanca(2.0, 0.6) == pytest.approx(1.2 * 0.5 * (2.0 + 0.2) / 2.0)   # rueda a 0.0 y a −1.8
    r = reparto(2.0, 20.0, 0.2, 0.2, 0.5)
    assert r["int"]["v"] == (pytest.approx(0.36 + 2 / 7.6), pytest.approx(0.2 + 2 / 3.6 - (2 / 10.7) ** 2))
    assert r["ext"]["m"][1] == pytest.approx((0.77 + 0.5 / 2.8) * r["int"]["m"][1])


def test_ancho_de_la_viga_integra_el_area():
    v = cargar("datos_demo.json")["puente"]["viga"]
    p = propiedades_viga_i(v)
    area, momento = integrar(lambda y: ancho_viga(v, y), 0.0, v["canto"])
    assert area == pytest.approx(p["area"], rel=1e-4)
    assert momento / area == pytest.approx(p["yb"], rel=1e-4)


def test_flexion_de_bloque_rectangular(datos, cfg, archivo):
    r = Memoria(datos, cfg, archivo).calcular().resistencia
    f = r["flexion"]["int"]
    cap = f["cap"]
    assert cap["a"] < 0.2                                          # el bloque queda en la losa
    c = 1.86e3 * 0.0015 / (0.85 * 28 * cap["beta1"] * 2.0 + cap["k"] * 0.0015 * 1860 / cap["dp"])
    assert cap["c"] == pytest.approx(c, rel=1e-6)
    fps = 1860 * (1 - cap["k"] * c / cap["dp"])
    assert cap["mn"] == pytest.approx(1000 * 0.0015 * fps * (cap["dp"] - cap["beta1"] * c / 2), rel=1e-5)
    m = f["metodos"]["formula"]
    assert m["mu"] == pytest.approx(1.25 * f["dc"] + 1.5 * f["dw"] + 1.75 * m["ll"])
    assert f["m"]["dw"] == pytest.approx(1.1 * 7 / 4 * 20**2 / 8)


def test_cortante(datos, cfg, archivo):
    r = Memoria(datos, cfg, archivo).calcular().resistencia
    filas_int = r["cortante"]["int"]
    assert filas_int[0]["x"] == pytest.approx(filas_int[0]["dv"])  # la primera es la seccion critica
    assert filas_int[-1]["x"] == pytest.approx(10.0) and filas_int[-1]["vp"] == pytest.approx(0.0)
    for s in filas_int:
        assert s["av"] == max(s["av_req"], s["av_min"]) and s["alma_basta"]
        assert s["av_min"] == pytest.approx(0.083 * 35**0.5 * s["bv"] / 420 * 1e6)


def test_sin_datos_de_resistencia_se_declara(datos, cfg, archivo):
    mem = Memoria(datos, {**cfg, "resistencia": {}}, archivo).calcular()
    assert "fy_estribos_MPa" in mem.resistencia["motivo"]
    assert any(p.startswith("Resistencia última") for p in mem.pendientes)


class _Etapas:
    def GetStageDefinitions_2(self, caso, *_):
        return [2, [0.0, 0.0], [True, True], ["E1", "E2"], ["", ""], 0]

    def GetStageData_2(self, caso, etapa, *_):
        if etapa == 1:
            return [1, 2, [1, 3], ["Group"] * 2, ["G"] * 2, [0.0] * 2, [None, "Load"], [None, "DEAD"], [0.0, 1.0], 0]
        return [2, 1, [4], ["Group"], ["G"], [0.0], ["Load"], ["LOSA"], [1.0], 0]


def test_lector_de_etapas():
    lector = Lector.__new__(Lector)
    lector.m = type("M", (), {"LoadCases": type("C", (), {"StaticNonlinearStaged": _Etapas()})()})()
    assert lector.etapas("ETAPAS") == {"etapas": ["E1", "E2"], "patrones": ["DEAD", "LOSA"]}
