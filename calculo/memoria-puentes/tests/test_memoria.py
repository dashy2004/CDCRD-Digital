"""Sin CSiBridge ni red: calculo, veredictos y documento con datos inventados."""
import copy
import json
import os
import sys

import pytest
from docx import Document

BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
sys.path.insert(0, BASE)

from calculos import COINCIDE, CUMPLE, NO_CUMPLE, REVISAR, Memoria, propiedades_viga_i  # noqa: E402
import memoria_puente  # noqa: E402


def cargar(nombre):
    with open(os.path.join(BASE, "ejemplo", nombre), encoding="utf-8") as f:
        return json.load(f)


@pytest.fixture
def datos():
    return cargar("datos_demo.json")


@pytest.fixture
def cfg():
    return {**memoria_puente.CFG_DEFECTO, **cargar("memoria_demo.json")}


def buscar(mem, texto):
    return next(c for c in mem.comprobaciones if texto in c["que"])


def test_propiedades_de_rectangulo():
    # Con ala, alma y bulbo del mismo ancho y sin cartelas, es un rectangulo.
    v = dict(canto=1.0, ancho_ala=0.3, espesor_ala=0.2, cartela_superior=0.0, alma=0.3, ancho_bulbo=0.3,
             espesor_bulbo=0.2, cartela_inferior=0.0)
    p = propiedades_viga_i(v)
    assert p["area"] == pytest.approx(0.3)
    assert p["yb"] == pytest.approx(0.5)
    assert p["inercia"] == pytest.approx(0.3 / 12)


def test_peso_propio_y_carga(datos, cfg):
    mem = Memoria(datos, cfg).calcular()
    area = propiedades_viga_i(datos["puente"]["viga"])["area"]
    peso = buscar(mem, "peso propio")
    assert peso["esperado"] == pytest.approx((4 * area * 24 + 8 * 0.2 * 24) * 20)
    assert buscar(mem, "RODADURA")["esperado"] == pytest.approx(1.1 * 7 * 20)
    assert buscar(mem, "RODADURA")["veredicto"] == COINCIDE


def test_un_resultado_alterado_pide_revisar(datos, cfg):
    datos["resultados"]["reacciones_base"]["RODADURA"] *= 1.2
    assert buscar(Memoria(datos, cfg).calcular(), "RODADURA")["veredicto"] == REVISAR


def test_limites(datos, cfg):
    mem = Memoria(datos, cfg).calcular()
    assert [l["veredicto"] for l in mem.limites] == [CUMPLE, CUMPLE]
    datos["resultados"]["tensiones"]["ETAPAS"]["2"]["viga_inf"]["por_paso"][-1] = 500.0
    assert Memoria(datos, cfg).calcular().limites[1]["veredicto"] == NO_CUMPLE


def test_limite_sin_origen_no_se_evalua(datos, cfg):
    cfg = copy.deepcopy(cfg)
    for l in cfg["limites"]:
        l["fuente"] = ""
    mem = Memoria(datos, cfg).calcular()
    assert not mem.limites
    assert any("no dice de dónde sale" in p for p in mem.pendientes)


def test_datos_incompletos_quedan_pendientes(datos, cfg):
    del datos["materiales"]["H350"]["peso"]
    datos["puente"]["luces"] = [20.0, 20.0]
    mem = Memoria(datos, cfg).calcular()
    assert mem.pendientes and not any(c["grupo"] == "Etapas" for c in mem.comprobaciones)


def test_documento_sin_csibridge(tmp_path):
    assert memoria_puente.main(["--datos", os.path.join(BASE, "ejemplo", "datos_demo.json"), "--salida", str(tmp_path),
                                "--config", os.path.join(BASE, "ejemplo", "memoria_demo.json"), "--sin-pdf"]) == 0
    texto = "\n".join(p.text for p in Document(tmp_path / "memoria-puente.docx").paragraphs)
    for titulo in ("Datos de entrada", "Cumple / no cumple", "Lo no comprobado"):
        assert titulo in texto
