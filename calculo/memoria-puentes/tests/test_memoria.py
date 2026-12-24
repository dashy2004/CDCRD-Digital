"""Sin CSiBridge ni red: calculo, veredictos y documento con datos inventados."""
import json
import os
import shutil
import sys

import pytest
from docx import Document

BASE = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
EJEMPLO = os.path.join(BASE, "ejemplo")
sys.path.insert(0, BASE)

from calculos import COINCIDE, REVISAR, Memoria, propiedades_viga_i  # noqa: E402
import memoria_puente  # noqa: E402


def cargar(nombre):
    with open(os.path.join(EJEMPLO, nombre), encoding="utf-8") as f:
        return json.load(f)


@pytest.fixture
def datos():
    return cargar("datos_demo.json")


@pytest.fixture
def cfg():
    return {**memoria_puente.CFG_DEFECTO, **cargar("memoria_demo.json")}


@pytest.fixture
def archivo():
    return cargar("limites_demo.json")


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


def test_sin_archivo_de_limites_no_hay_veredictos(datos, cfg):
    mem = Memoria(datos, cfg).calcular()
    assert not mem.limites
    assert any("archivo de límites" in p for p in mem.pendientes)


def test_datos_incompletos_quedan_pendientes(datos, cfg, archivo):
    del datos["materiales"]["H350"]["peso"]
    datos["puente"]["luces"] = [20.0, 20.0]
    mem = Memoria(datos, cfg, archivo).calcular()
    assert mem.pendientes and not any(c["grupo"] == "Etapas" for c in mem.comprobaciones)
    assert "luz" in mem.resistencia["motivo"]


def texto_de(ruta):
    d = Document(ruta)
    celdas = [c.text for t in d.tables for f in t.rows for c in f.cells]
    return "\n".join([p.text for p in d.paragraphs] + celdas)


def test_documento_sin_csibridge(tmp_path):
    assert memoria_puente.main(["--datos", os.path.join(EJEMPLO, "datos_demo.json"), "--salida", str(tmp_path),
                                "--config", os.path.join(EJEMPLO, "memoria_demo.json"), "--sin-pdf"]) == 0
    texto = texto_de(tmp_path / "memoria-puente.docx")
    for esperado in ("Datos de diseño usados y su fuente", "Cumple / no cumple", "Resistencia última",
                     "Mu contra φMn", "Lo no comprobado", "Qué cambia con otros datos de diseño",
                     "RODADURA figuran en el modelo pero NO están en el caso por etapas",
                     "al centro de gravedad de la sección compuesta de todo el tablero",
                     "el medio del ancho del ala", "no descuentan los ductos", "todos los tendones a la vez"):
        assert esperado in texto, esperado


def test_config_sin_datos_de_diseno_no_genera(tmp_path, capsys):
    for nombre in ("datos_demo.json", "limites_demo.json"):
        shutil.copy(os.path.join(EJEMPLO, nombre), tmp_path)
    (tmp_path / "memoria.json").write_text("{}", encoding="utf-8")
    assert memoria_puente.main(["--datos", str(tmp_path / "datos_demo.json"), "--salida", str(tmp_path),
                                "--sin-pdf"]) == 1
    assert "fci_MPa" in capsys.readouterr().out
    assert not (tmp_path / "memoria-puente.docx").exists()
