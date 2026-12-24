"""Malla de los solidos y geometria sobre un eje (ejemplos inventados de planos-csibridge)."""
import collections
import json
import math
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import malla  # noqa: E402


def _aristas_sueltas(caras):
    usos = collections.Counter()
    for c in caras:
        for i in range(3):
            usos[(tuple(c[i]), tuple(c[(i + 1) % 3]))] += 1
    return [a for a, n in usos.items() if n != 1 or usos[(a[1], a[0])] != 1]


@pytest.mark.parametrize("al_reves", [False, True])
def test_una_caja_es_una_malla_cerrada_con_su_volumen(al_reves):
    base = [(0, 0, 0), (2, 0, 0), (2, 3, 0), (0, 3, 0)]
    secciones = [base, [(x, y, 4) for x, y, _ in base]]
    caras = malla.triangulos(secciones[::-1] if al_reves else secciones)

    assert _aristas_sueltas(caras) == []
    assert malla.volumen(caras) == pytest.approx(24.0)


def test_aplanar_deja_los_puntos_en_el_plano_sin_mover_cotas():
    seccion = [[0.0, 0.0, 1.0], [0.03, 4.5, 2.0], [0.0, 9.0, 3.0], [0.0, 9.0, 2.8], [0.03, 4.5, 1.8], [0.0, 0.0, 0.8]]
    plana = malla.aplanar(seccion)

    assert [p[2] for p in plana] == [p[2] for p in seccion]
    assert [p[0] for p in plana] == pytest.approx([0.0] * 6)


def test_rechaza_secciones_desiguales():
    with pytest.raises(ValueError):
        malla.triangulos([[(0, 0, 0)] * 4, [(0, 0, 1)] * 3])


@pytest.fixture(params=["curvo", "esviado"])
def puente(request):
    planos = pytest.importorskip("planos_csibridge")
    import puente_eje
    carpeta = os.path.join(os.path.dirname(planos.__file__), "..", "..", "ejemplos")
    docs = []
    for tipo in ("eje", "obra"):
        with open(os.path.join(carpeta, "%s-%s.json" % (request.param, tipo)), encoding="utf-8") as f:
            docs.append(json.load(f))
    return puente_eje.geometria(docs[0], docs[1], "C:/Temp/x.rvt")


def test_todos_los_solidos_cierran_y_tienen_volumen(puente):
    for s in puente["solidos"]:
        caras = malla.triangulos(s["secciones"])
        assert _aristas_sueltas(caras) == [], s["marca"]
        assert malla.volumen(caras) > 0.01, s["marca"]


def test_la_losa_mide_ancho_por_espesor_por_longitud(puente):
    losa = puente["solidos"][0]
    largo_cuerda = puente["apoyos"][-1]["centro"][0]

    assert malla.volumen(malla.triangulos(losa["secciones"])) == pytest.approx(puente["ancho"] * 0.2 * puente["longitud"], rel=0.01)
    assert puente["apoyos"][0]["centro"][:2] == [0.0, 0.0]
    assert puente["apoyos"][-1]["centro"][1] == pytest.approx(0.0, abs=1e-6)
    assert 0.9 * puente["longitud"] < largo_cuerda <= puente["longitud"] + 1e-6


def test_hay_una_viga_por_vano_y_por_eje(puente):
    marcas = [s["marca"] for s in puente["solidos"] if s["clase"] == "viga"]

    assert len(marcas) == puente["vigas"] * len(puente["luces"]) == len(set(marcas))


def test_el_hueco_bajo_las_vigas_no_es_negativo(puente):
    for a in puente["apoyos"]:
        assert 0.0 < a["hueco"][0] <= a["hueco"][1]


def test_los_controles_dan_el_peralte_de_cada_vano(puente):
    for j in range(len(puente["luces"])):
        izq, eje, der = puente["controles"][3 * j:3 * j + 3]
        corte = puente["centros"][j]
        paso = 0.4 * puente["ancho"]
        assert izq["z"] - eje["z"] == pytest.approx(corte["peralte_izq"] * paso, abs=1e-6)
        assert der["z"] - eje["z"] == pytest.approx(corte["peralte_der"] * paso, abs=1e-6)
