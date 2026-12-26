"""Pruebas de la geometria sin Revit. Datos inventados."""
import copy
import json
import math
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

import puente_datos as pd  # noqa: E402

EJEMPLO = json.loads((Path(__file__).resolve().parents[1] / "ejemplo.json").read_text(encoding="utf-8"))


def test_el_ejemplo_es_valido():
    assert pd.validar(EJEMPLO) == []


def test_area_de_la_seccion_coincide_con_la_suma_por_partes():
    sec = EJEMPLO["vigas"]["seccion"]
    bulbo = 0.60 * 0.20
    cartela_inf = (0.60 + 0.20) / 2 * 0.20
    alma = 0.20 * (1.50 - 0.12 - 0.08 - 0.40)
    cartela_sup = (0.20 + 1.00) / 2 * 0.08
    ala = 1.00 * 0.12
    assert pd.area_poligono(pd.perfil_viga_i(sec)) == pytest.approx(bulbo + cartela_inf + alma + cartela_sup + ala)


def test_parametros_de_la_familia_reconstruyen_los_anchos():
    sec = EJEMPLO["vigas"]["seccion"]
    p = pd.parametros_familia_i(sec)
    assert p["B3"] + 2 * p["B4"] + 2 * p["B5"] == pytest.approx(sec["ala_sup"])
    assert p["B3"] + 2 * p["B6"] == pytest.approx(sec["bulbo"])


def test_cotas_de_apilado():
    puente = pd.Puente(EJEMPLO)
    assert puente.z_viga_top == pytest.approx(-0.20)
    assert puente.z_fondo == pytest.approx(-1.70)
    assert puente.z_asiento == pytest.approx(-1.78)
    assert puente.z_cim == pytest.approx(-5.28)


def test_vigas_simetricas_respecto_al_eje():
    puente = pd.Puente(EJEMPLO)
    assert len(puente.ys) == 6
    assert puente.ys[0] == pytest.approx(-puente.ys[-1])


def test_un_apoyo_en_cada_extremo_de_cada_viga():
    puente = pd.Puente(EJEMPLO)
    apoyos = puente.apoyos()
    assert len(apoyos) == 2 * 6 * len(EJEMPLO["luces_m"])
    assert min(a[0] for a in apoyos) == pytest.approx(0.05 + 0.20)


def test_cable_parabolico_pasa_por_anclajes_y_centro():
    puente = pd.Puente(EJEMPLO)
    cable = EJEMPLO["cables"][0]
    pts = puente.puntos_cable(cable, 0, 0.0, n=12)
    assert pts[0][2] == pytest.approx(puente.z_fondo + cable["anclaje_m"])
    assert pts[6][2] == pytest.approx(puente.z_fondo + cable["centro_m"])
    assert pts[-1][2] == pytest.approx(pts[0][2])
    assert pts[-1][0] - pts[0][0] == pytest.approx(EJEMPLO["luces_m"][0] - 2 * 0.05)


def test_radio_del_cable_da_el_area_de_los_torones():
    puente = pd.Puente(EJEMPLO)
    cable = EJEMPLO["cables"][0]
    assert math.pi * puente.radio_cable(cable) ** 2 == pytest.approx(cable["cordones"] * EJEMPLO["area_cordon_m2"])


@pytest.mark.parametrize(
    "ruta, valor, texto",
    [
        (("losa", "ancho_m"), 5.0, "sobresalen"),
        (("vigas", "seccion", "alma"), 0.90, "alma"),
        (("vigas", "seccion", "canto"), 0.50, "canto"),
        (("luces_m",), [], "luces"),
    ],
)
def test_datos_imposibles_se_rechazan(ruta, valor, texto):
    datos = copy.deepcopy(EJEMPLO)
    nodo = datos
    for k in ruta[:-1]:
        nodo = nodo[k]
    nodo[ruta[-1]] = valor
    assert any(texto in e for e in pd.validar(datos))


def test_varias_luces_exigen_datos_de_pila():
    datos = copy.deepcopy(EJEMPLO)
    datos["luces_m"] = [30.0, 30.0]
    del datos["pila"]
    assert any("pila" in e for e in pd.validar(datos))


def test_cargar_rechaza_un_archivo_invalido(tmp_path):
    ruta = tmp_path / "malo.json"
    ruta.write_text(json.dumps({"luces_m": [10]}), encoding="utf-8")
    with pytest.raises(ValueError):
        pd.cargar(str(ruta))


@pytest.mark.parametrize("largo, escala", [(30.0, 100), (40.0, 100), (60.0, 125), (120.0, 250)])
def test_escala_general_cabe_en_la_lamina(largo, escala):
    assert pd.escala_general(largo) == escala


def test_fondo_del_dibujo_es_la_zapata_del_estribo_con_una_luz():
    puente = pd.Puente(EJEMPLO)
    assert puente.z_minimo() == pytest.approx(-5.28 - 0.80)


def test_fondo_del_dibujo_incluye_la_zapata_de_la_pila():
    datos = copy.deepcopy(EJEMPLO)
    datos["luces_m"] = [30.0, 30.0]
    # asiento -1.78, cabezal 1.20, columna 4.00, zapata 0.80
    assert pd.Puente(datos).z_minimo() == pytest.approx(-1.78 - 1.20 - 4.00 - 0.80)



def test_la_viga_1_va_a_la_izquierda_mirando_hacia_estaciones_crecientes():
    # con el eje hacia +X la izquierda es +Y, como numera el modelo de calculo
    ys = pd.Puente(EJEMPLO).ys
    assert ys[0] == pytest.approx(4.5)
    assert ys[-1] == pytest.approx(-4.5)
    assert ys == sorted(ys, reverse=True)


def _con_subestructura():
    """Puente inventado de una luz con vuelo, aletas, punta y talon y pilotes."""
    d = copy.deepcopy(EJEMPLO)
    d["vigas"].update({"n": 4, "separacion_m": 2.6, "holgura_extremo_m": -0.3,
                       "seccion": {"canto": 1.6, "ala_sup": 1.0, "t_ala_sup": 0.15, "cartela_sup": 0.10, "alma": 0.2,
                                   "cartela_inf": 0.2, "bulbo": 0.6, "t_bulbo": 0.25}})
    d.update({"losa": {"espesor_m": 0.2, "ancho_m": 10.0}, "vuelo_tablero_m": 0.3, "cables": [],
              "apoyo": {"largo_m": 0.5, "ancho_m": 0.4, "alto_m": 0.08, "retiro_m": 0.3},
              "baranda": {"ancho_m": 0.4, "alto_m": 0.9},
              "estribo": {"cuerpo_m": 1.2, "altura_m": 5.0, "espaldar_m": 0.35, "atras_m": 0.7, "zapata_alto_m": 1.2,
                          "zapata_talon_m": 1.6, "zapata_punta_m": 1.2, "zapata_ancho_m": 11.0,
                          "aleta": {"largo_m": 3.0, "espesor_m": 0.4},
                          "pilotes": {"diametro_m": 0.9, "largo_m": 12.0, "por_fila": 4, "separacion_m": 3.0,
                                      "borde_m": 0.8}}})
    return d


def test_cantidades_con_aletas_y_pilotes():
    d = _con_subestructura()
    assert pd.validar(d) == []
    q = pd.Puente(d).cantidades()
    esperado = {"vigas": (4, 75.888), "losa": (1, 61.2), "barreras": (2, 22.032), "apoyos": (8, 0.128),
                "estribos": (8, 166.184), "zapatas": (2, 105.6), "pilotes": (16, 16 * math.pi * 0.45 ** 2 * 12)}
    assert set(q) == set(esperado)
    for grupo, (n, v) in esperado.items():
        assert q[grupo][0] == n, grupo
        assert q[grupo][1] == pytest.approx(v, abs=1e-6), grupo


def test_estribos_simetricos_y_cotas():
    p = pd.Puente(_con_subestructura())
    inicio, fin = p.estribos()
    assert inicio["piezas"]["cuerpo"][:2] == pytest.approx((-0.7, 0.5))
    assert fin["piezas"]["cuerpo"][:2] == pytest.approx((29.5, 30.7))
    assert inicio["piezas"]["aleta-izq"][2:4] == pytest.approx((4.6, 5.0))
    assert p.z_minimo() == pytest.approx(-20.08)
    assert sorted(set(round(a[0], 6) for a in p.apoyos())) == [0.0, 30.0]


def test_pilotes_fuera_de_la_zapata():
    d = _con_subestructura()
    d["estribo"]["pilotes"]["separacion_m"] = 4.0
    assert any("pilotes" in e for e in pd.validar(d))


def test_estribo_sin_medidas_opcionales_no_cambia():
    p = pd.Puente(EJEMPLO)
    piezas = p.estribos()[0]["piezas"]
    assert set(piezas) == {"cuerpo", "espaldar", "zapata"}
    assert piezas["cuerpo"][:2] == pytest.approx((-0.5, 0.5))
    assert piezas["espaldar"][:2] == pytest.approx((-0.3, 0.0))
    assert piezas["zapata"][:4] == pytest.approx((-1.5, 1.5, -6.2, 6.2))
    assert p.estribos()[0]["pilotes"] == []
