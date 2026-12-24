"""Adaptador del contrato puente 1.0 a los datos del generador (datos inventados)."""
import json
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), ".."))

import puente_contrato  # noqa: E402
import puente_datos  # noqa: E402

SECCION = {"canto": 1.50, "ancho_ala": 1.00, "espesor_ala": 0.12, "cartela_superior": 0.08,
           "espesor_alma": 0.20, "cartela_inferior": 0.20, "ancho_bulbo": 0.60, "espesor_bulbo": 0.20}
# cara superior de la losa en z = 100: el fondo de viga queda en 100 - 0.20 - 1.50
Z_TOP = 100.0
Z_FONDO = Z_TOP - 0.20 - 1.50
LUZ = 30.0
HOLGURA = 0.05


def _perfil(y, centro, anclaje, n=10):
    largo = LUZ - 2 * HOLGURA
    puntos = []
    for k in range(n + 1):
        u = float(k) / n
        z = Z_FONDO + centro + (anclaje - centro) * (2 * u - 1) ** 2
        puntos.append({"x": HOLGURA + u * largo, "y": y, "z": z, "distancia_cable": u * largo})
    return puntos


def _foto():
    ys = [-4.5 + i * 1.8 for i in range(6)]
    tendones = []
    for i, y in enumerate(ys):
        for k, (centro, anclaje) in enumerate(((0.10, 0.30), (0.20, 0.80))):
            tendones.append({"nombre": "T%d-%d" % (i + 1, k + 1), "viga": i + 1, "area": 7 * 0.00014,
                             "perfil": _perfil(y, centro, anclaje)})
    return {
        "formato": "puente", "version": "1.0", "id": "SINTETICO",
        "eje": {"punto_inicial": {"x": 0.0, "y": 0.0, "z": Z_TOP},
                "planta": {"recta": True, "tramos": []}, "rasante": {"horizontal": True, "tramos": []}},
        "luces": [{"nombre": "L1", "longitud": LUZ, "tablero": "T1"}],
        "secciones": {
            "vigas": [{"nombre": "VI", "forma": "viga-i-prefabricada", "medidas": dict(SECCION)}],
            "tableros": [{"nombre": "T1", "tipo": "vigas-i-prefabricadas", "ancho_total": 11.0,
                          "espesor_losa": 0.20, "n_vigas": 6, "separaciones": [1.8] * 5, "vigas": ["VI"] * 6,
                          "voladizo_izquierdo": 1.0, "voladizo_derecho": 1.0}],
        },
        "tendones": tendones,
    }


def _complementos():
    return {
        "salida": "C:/Temp/x.rvt", "holgura_extremo_m": HOLGURA, "area_cordon_m2": 0.00014,
        "apoyo": {"largo_m": 0.40, "ancho_m": 0.45, "alto_m": 0.08},
        "baranda": {"ancho_m": 0.30, "alto_m": 1.00},
        "estribo": {"cuerpo_m": 1.0, "altura_m": 3.5, "espaldar_m": 0.3, "zapata_largo_m": 3.0,
                    "zapata_alto_m": 0.8, "sobreancho_m": 0.4},
    }


def test_convierte_una_foto_completa():
    datos, avisos = puente_contrato.desde_contrato(_foto(), _complementos())

    assert puente_datos.validar(datos) == []
    assert datos["nombre"] == "SINTETICO"
    assert datos["luces_m"] == [30.0]
    assert datos["vigas"]["n"] == 6
    assert datos["vigas"]["separacion_m"] == pytest.approx(1.8)
    assert datos["vigas"]["seccion"]["t_ala_sup"] == 0.12
    assert datos["losa"] == {"espesor_m": 0.20, "ancho_m": 11.0}
    assert avisos == []


def test_cables_salen_del_perfil_referidos_al_fondo_de_viga():
    datos, _ = puente_contrato.desde_contrato(_foto(), _complementos())

    primero, segundo = datos["cables"]
    assert primero["cordones"] == 7
    assert primero["centro_m"] == pytest.approx(0.10)
    assert primero["anclaje_m"] == pytest.approx(0.30)
    assert segundo["anclaje_m"] == pytest.approx(0.80)


def test_avisa_si_el_cable_no_es_una_parabola_simetrica():
    foto = _foto()
    foto["tendones"][0]["perfil"][3]["z"] += 0.05

    _, avisos = puente_contrato.desde_contrato(foto, _complementos())

    assert any("T1-1" in a and "parabola" in a for a in avisos)


def test_avisa_si_las_vigas_no_llevan_los_mismos_cables():
    foto = _foto()
    del foto["tendones"][-1]

    _, avisos = puente_contrato.desde_contrato(foto, _complementos())

    assert any("viga 6" in a for a in avisos)


@pytest.mark.parametrize("cambio, texto", [
    (lambda f: f["eje"]["planta"].update(recta=False), "planta"),
    (lambda f: f["eje"]["rasante"].update(horizontal=False), "rasante"),
    (lambda f: f["secciones"]["tableros"][0].update(separaciones=[1.8, 1.8, 2.0, 1.8, 1.8]), "separacion"),
    (lambda f: f["secciones"]["tableros"][0].update(voladizo_derecho=1.4), "voladizo"),
    (lambda f: f["secciones"]["tableros"][0].update(tipo="vigas-t"), "vigas-t"),
    (lambda f: f["secciones"]["vigas"][0].update(medidas=None), "medidas"),
])
def test_rechaza_lo_que_el_generador_no_modela(cambio, texto):
    foto = _foto()
    cambio(foto)

    with pytest.raises(ValueError, match=texto):
        puente_contrato.desde_contrato(foto, _complementos())


def test_rechaza_complementos_incompletos():
    complementos = _complementos()
    del complementos["estribo"]

    with pytest.raises(ValueError, match="estribo"):
        puente_contrato.desde_contrato(_foto(), complementos)


def test_no_modifica_la_entrada():
    foto, complementos = _foto(), _complementos()

    datos, _ = puente_contrato.desde_contrato(foto, complementos)
    datos["apoyo"]["alto_m"] = 9.9

    assert foto == _foto()
    assert complementos == _complementos()


def test_rechaza_un_tablero_desfasado_del_eje():
    foto = _foto()
    foto["secciones"]["tableros"][0]["desfase_eje"] = 0.5

    with pytest.raises(ValueError, match="desfasado"):
        puente_contrato.desde_contrato(foto, _complementos())


def test_la_linea_de_comandos_escribe_los_datos_del_generador(tmp_path, capsys):
    rutas = [str(tmp_path / n) for n in ("foto.json", "complementos.json", "datos.json")]
    for ruta, contenido in zip(rutas, (_foto(), _complementos())):
        with open(ruta, "w", encoding="utf-8") as f:
            json.dump(contenido, f)

    assert puente_contrato.main(rutas) == 0

    with open(rutas[2], encoding="utf-8") as f:
        datos = json.load(f)
    assert puente_datos.validar(datos) == []
    assert datos["luces_m"] == [30.0]
    assert "datos.json" in capsys.readouterr().out
