"""Perdidas diferidas, armadura minima, flecha y fatiga. Todo con datos inventados."""
import pytest
from docx import Document

from test_memoria import archivo, cargar, cfg, datos  # noqa: F401  (tambien pone BASE en sys.path)
from test_criterios import con

import diferidas
import fatiga
import servicio
from calculos import CUMPLE, NO_CUMPLE, Memoria
from documento import generar
from entradas import EntradaIncompleta, validar_config
from nucleo import NO_EVALUADO


def memoria(datos, cfg, archivo):
    return Memoria(datos, cfg, archivo).calcular()


def test_retraccion_y_fluencia_a_mano():
    # ks = 1 (V/S 100 mm), khs = 2 - 0.014·75 = 0.95, kf = 35/35 = 1, ktd = 1000/(61 - 0.58·28 + 1000)
    ktd = 1000 / 1044.76
    assert diferidas.retraccion(1000, 28, 75, 100) == pytest.approx(0.95 * ktd * 0.48e-3)
    # khc = 1.56 - 0.008·75 = 0.96, cargado a los 28 dias
    assert diferidas.psi(1000, 28, 28, 75, 100) == pytest.approx(1.9 * 0.96 * ktd * 28 ** -0.118)


def test_metodo_aproximado_a_mano():
    # γh = 0.95, γst = 35/35 = 1; 10·1000·0.002/0.5·0.95 + 83·0.95 + 16
    assert diferidas.aproximado(1000.0, 0.002, 0.5, 28.0, 75.0) == pytest.approx(38 + 78.85 + 16)


def test_flecha_de_una_carga_en_el_centro():
    flecha = servicio.flecha_camion({"ejes": [100.0], "separaciones": []}, 20.0, 1.0e6, paso=0.5)
    assert flecha == pytest.approx(100 * 20 ** 3 / (48 * 1.0e6))


def test_momento_del_camion_de_fatiga_con_un_eje():
    camion = {"ejes_kN": [100.0], "separaciones_m": []}
    assert fatiga.momento_camion(camion, 20.0) == pytest.approx(100 * 20 / 4)


def test_perdidas_suman_y_bajan_la_compresion_del_fondo(datos, cfg, archivo):
    p = memoria(datos, cfg, archivo).servicio["diferidas"]
    assert p["motivo"] is None
    for tipo in ("int", "ext"):
        r = p["tipos"][tipo]["r"]
        assert r["id"] == pytest.approx(r["sr"] + r["cr"] + 8.0)
        assert r["total"] == pytest.approx(r["id"] + r["df"]) and r["total"] > 0
    for fila in p["vigas"]:
        m = fila["metodos"]
        assert m["refinado"]["S-C1 fondo"]["mpa"] > m["sin"]["S-C1 fondo"]["mpa"]
    assert any("optimistas y valen los del capítulo" in x for x in memoria(datos, cfg, archivo).pendientes)


def test_el_limite_con_perdidas_sale_del_archivo(datos, cfg, archivo):
    for lim in archivo["limites"]:
        if lim["id"] == "S-C1":
            lim["coeficiente"] = 0.001
    p = memoria(datos, cfg, archivo).servicio["diferidas"]
    assert p["vigas"][0]["metodos"]["refinado"]["S-C1 arriba"]["veredicto"] == NO_CUMPLE


def test_fci_declarado_manda_sobre_la_relacion(datos, cfg, archivo):
    assert memoria(datos, cfg, archivo).servicio["diferidas"]["supuestos"]["fci"] == pytest.approx(28.0)
    sin = memoria(datos, con(cfg, fci_MPa=None), archivo).servicio["diferidas"]["supuestos"]
    assert sin["fci"] == pytest.approx(0.8 * 35.0) and "0.80·f'c" in sin["fci_de"]


@pytest.mark.parametrize("bloque, clave", [("diferidas", "humedad_pct"), ("flecha", "divisor"),
                                          ("fatiga", "impacto_pct")])
def test_dato_sin_decidir_se_nombra(datos, cfg, archivo, bloque, clave):
    cambiado = {**cfg, bloque: {**cfg[bloque], clave: {"valor": None, "fuente": "sin decidir"}}}
    mem = memoria(datos, cambiado, archivo)
    assert "%s.%s" % (bloque, clave) in mem.servicio[bloque]["motivo"]
    assert any(clave in p for p in mem.pendientes)


def test_sin_bloques_nada_se_da_por_bueno(datos, cfg, archivo):
    mem = memoria(datos, {**cfg, "diferidas": {}, "flecha": {}, "fatiga": {}, "alternativas": []}, archivo)
    for clave in ("diferidas", "flecha", "fatiga"):
        assert mem.servicio[clave]["motivo"].startswith("falta")
    assert not mem.servicio["armadura"]["con_perdidas"]
    assert [bien for nombre, _, bien in servicio.resumen(mem.servicio) if nombre != "Armadura mínima"] == [False] * 3


def test_armadura_minima_no_se_cumple_con_hormigon_que_fisura_tarde(datos, cfg, archivo):
    for t in datos["tendones"]:
        t["area"] *= 0.05                                  # casi sin acero: φMn pequeno
    a = memoria(datos, cfg, archivo).servicio["armadura"]
    assert a["tipos"]["int"]["veredicto"] == NO_CUMPLE
    sin_reparto = memoria(datos, con(cfg, reparto_viva=None), archivo).servicio["armadura"]
    assert sin_reparto["tipos"]["int"]["veredicto"] == NO_EVALUADO


def test_flecha_contra_el_divisor_declarado(datos, cfg, archivo):
    assert memoria(datos, cfg, archivo).servicio["flecha"]["veredicto"] == CUMPLE
    duro = {**cfg, "flecha": {**cfg["flecha"], "divisor": {"valor": 5000, "fuente": "prueba"}}}
    datos["vehiculos"][0]["ejes"] = [x * 20 for x in datos["vehiculos"][0]["ejes"]]
    assert memoria(datos, duro, archivo).servicio["flecha"]["veredicto"] == NO_CUMPLE


def test_rango_del_cordon_crece_al_fisurar(datos, cfg, archivo):
    mem = Memoria(datos, cfg, archivo)
    serv = servicio.Servicio(mem, archivo)
    serv.res.preparar()
    v, tendones = diferidas.Viga(serv.res, "int"), serv.res.tendones["int"]
    estado = (-5.0, -3.0, -0.5)
    entero = fatiga.rango_cordon(v, mem.viga, tendones, estado, 0.3, False)
    assert entero > 0
    assert fatiga.rango_cordon(v, mem.viga, tendones, estado, 0.6, False) == pytest.approx(2 * entero)
    grande = fatiga.rango_cordon(v, mem.viga, tendones, estado, 3.0, False)
    assert fatiga.rango_cordon(v, mem.viga, tendones, estado, 3.0, True) > grande


def test_sin_limite_de_fatiga_no_hay_veredicto(datos, cfg, archivo):
    archivo["limites"] = [x for x in archivo["limites"] if x["id"] != "F-C"]
    assert "F-C" in memoria(datos, cfg, archivo).servicio["fatiga"]["motivo"]


@pytest.mark.parametrize("bloque, mal", [
    ("diferidas", {"humedad": {"valor": 75, "fuente": "x"}}), ("flecha", {"divisor": {"valor": 800}}),
    ("flecha", {"carriles": {"valor": "4", "fuente": "x"}}),
    ("fatiga", {"camiones": [{"nombre": "a", "ejes_kN": [1, 2], "separaciones_m": [], "fuente": "x"}]}),
    ("fatiga", {"camiones": [{"nombre": "a", "ejes_kN": [1], "separaciones_m": []}]}),
])
def test_bloque_mal_formado(bloque, mal):
    with pytest.raises(EntradaIncompleta):
        validar_config({bloque: mal})


def test_el_documento_trae_los_capitulos_y_el_resumen(tmp_path, datos, cfg, archivo):
    ruta = str(tmp_path / "m.docx")
    generar(datos, cfg, ruta, str(tmp_path), archivo)
    doc = Document(ruta)
    titulos = " | ".join(p.text for p in doc.paragraphs if p.style.name.startswith("Heading 1"))
    for que in ("Pérdidas diferidas", "Armadura mínima", "Flecha de sobrecarga", "Fatiga"):
        assert que in titulos
    resumen = [f.cells[0].text for f in doc.tables[1].rows]
    assert "Con pérdidas diferidas" in resumen and "Fatiga" in resumen
