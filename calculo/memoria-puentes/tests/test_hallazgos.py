"""Hallazgos H22 a H29 de la revision de cifras, cada uno con su caso. Datos inventados."""
import pytest
from docx import Document

from test_memoria import archivo, cargar, cfg, datos  # noqa: F401  (tambien pone BASE en sys.path)
from test_criterios import con, filas, una

from calculos import CUMPLE, NO_CUMPLE, Memoria
from documento import generar
from nucleo import NO_APLICA, NO_EVALUADO


def texto(ruta) -> str:
    doc = Document(ruta)
    celdas = [c.text for t in doc.tables for f in t.rows for c in f.cells]
    return "\n".join([p.text for p in doc.paragraphs] + celdas)


def documento(tmp_path, datos, cfg, archivo):
    ruta = str(tmp_path / "m.docx")
    mem = generar(datos, cfg, ruta, str(tmp_path), archivo)
    return mem, texto(ruta)


# ---- H22: un peso de material cero no puede dar CUMPLE ----------------------
@pytest.mark.parametrize("material", ["H350", "H250"])
def test_peso_cero_no_da_resistencia(datos, cfg, archivo, material):
    datos["materiales"][material]["peso"] = 0.0
    r = Memoria(datos, cfg, archivo).calcular().resistencia
    assert "peso del hormigón" in r["motivo"]


@pytest.mark.parametrize("material", ["H350", "H250"])
def test_peso_cero_no_da_cumple_en_tensiones_del_hormigon(datos, cfg, archivo, material):
    datos["materiales"][material]["peso"] = 0.0
    mem = Memoria(datos, cfg, archivo).calcular()
    hormigon = [f for f in mem.limites if f["punto"] != "cable" and f["veredicto"] != NO_APLICA]
    assert hormigon and not any(f["veredicto"] == CUMPLE for f in hormigon)
    assert any("peso cero" in f["motivo"] for f in hormigon)


# ---- H23: una serie de etapas incompleta no es el estado final --------------
def test_serie_corta_no_se_toma_como_final(datos, cfg, archivo):
    punto = datos["resultados"]["tensiones"]["ETAPAS"]["1"]["viga_sup"]
    punto["por_paso"] = punto["por_paso"][:-1]
    mem = Memoria(datos, cfg, archivo).calcular()
    final = next(f for f in filas(mem, "S-C1", "viga_sup") if f["etapa"] == "final")
    assert final["veredicto"] == NO_EVALUADO and "sin datos de las vigas 1" in final["motivo"]
    assert any("incompleta" in p for p in mem.pendientes)


def test_serie_corta_sigue_mostrando_el_incumplimiento_intermedio(datos, cfg, archivo):
    next(c for c in datos["casos"] if c["nombre"] == "ETAPAS")["etapas"].append("E4-POSTERIOR")
    for por_viga in datos["resultados"]["tensiones"]["ETAPAS"].values():
        for punto in por_viga.values():
            punto["por_paso"].append(punto["por_paso"][-1])
    punto = datos["resultados"]["tensiones"]["ETAPAS"]["1"]["viga_sup"]
    punto["por_paso"] = punto["por_paso"][:2] + [-99000.0]        # falta la ultima etapa
    mem = Memoria(datos, cfg, archivo).calcular()
    intermedia = next(f for f in filas(mem, "S-C1", "viga_sup") if f["etapa"] != "final")
    assert intermedia["veredicto"] == NO_CUMPLE and intermedia["falla"] == [1]

# ---- H24: la alternativa dice el minimo de f'c y la flexion ------------------
def test_alternativa_trae_minimo_y_flexion(tmp_path, datos, cfg, archivo):
    bajo = {"nombre": "hormigón flojo", "datos_diseno": {
        "fc_viga_MPa": {"valor": 27.6, "fuente": "prueba"}, "fc_losa_MPa": {"valor": 27.6, "fuente": "prueba"}}}
    _, t = documento(tmp_path, datos, {**cfg, "alternativas": [bajo]}, archivo)
    despues = t[t.index("Alternativa: hormigón flojo"):]
    assert "f'c de la viga NO CUMPLE (27.6 MPa; mínimo 28.0)" in despues
    assert "Flexión con la alternativa" in t


# ---- H25: si falta un limite o el minimo, la comprobacion no desaparece -------
def test_limite_ausente_del_archivo_sale_sin_evaluar(datos, cfg, archivo):
    archivo["limites"] = [x for x in archivo["limites"] if x["id"] != "S-C2"]
    mem = Memoria(datos, cfg, archivo).calcular()
    f = una(mem, "S-C2")
    assert f["veredicto"] == NO_EVALUADO and "no trae" in f["motivo"]
    assert any("S-C2" in p for p in mem.pendientes)


def test_limite_ausente_que_no_toca_sale_no_aplica(datos, cfg, archivo):
    archivo["limites"] = [x for x in archivo["limites"] if x["id"] != "S-T3"]
    assert una(Memoria(datos, cfg, archivo).calcular(), "S-T3")["veredicto"] == NO_APLICA


def test_sin_bloque_de_minimo_no_desaparece(datos, cfg, archivo):
    del archivo["minimo_fc"]
    mem = Memoria(datos, cfg, archivo).calcular()
    assert [m["veredicto"] for m in mem.minimos] == [NO_EVALUADO, NO_EVALUADO]
    assert any("mínimo de f'c" in p.lower() for p in mem.pendientes)


# ---- H26: rangos de de y ducto ----------------------------------------------
@pytest.mark.parametrize("de", [-1.0, 2.5])
def test_de_fuera_de_rango_pide_revisar(datos, cfg, archivo, de):
    cfg = {**cfg, "resistencia": {**cfg["resistencia"], "de_m": de}}
    mem = Memoria(datos, cfg, archivo).calcular()
    assert any("de −0.30 a 1.70" in x for x in mem.resistencia["viva"]["fuera_de_rango"])
    assert any("FUERA DE SU RANGO" in p for p in mem.pendientes)


@pytest.mark.parametrize("ducto", [0, -60.0, 200.0])
def test_ducto_imposible_no_se_calcula(datos, cfg, archivo, ducto):
    cfg = {**cfg, "resistencia": {**cfg["resistencia"], "ducto_mm": ducto}}
    assert "ducto" in Memoria(datos, cfg, archivo).calcular().resistencia["motivo"]


# ---- H27: una carga de superficie sin ancho no vale 1 m ----------------------
@pytest.mark.parametrize("ancho", [None, 0.0])
def test_superficie_sin_ancho_no_se_supone(datos, cfg, archivo, ancho):
    if ancho is None:
        del datos["cargas"][0]["ancho"]
    else:
        datos["cargas"][0]["ancho"] = ancho
    mem = Memoria(datos, cfg, archivo).calcular()
    assert "ancho" in mem.resistencia["motivo"]
    assert any("sin ancho" in p for p in mem.pendientes)


# ---- H28 y H29: lo que la memoria tiene que decir ----------------------------
def test_la_memoria_dice_que_la_fatiga_viene_mayorada(tmp_path, datos, cfg, archivo):
    _, t = documento(tmp_path, datos, cfg, archivo)
    assert "ya multiplicado por 1.50" in t


def test_origen_de_los_factores_de_los_ejes(tmp_path, datos, cfg, archivo):
    _, t = documento(tmp_path, datos, {**cfg, "vehiculos_fuente": "Figura inventada 7, por 1.33"}, archivo)
    assert "Figura inventada 7, por 1.33" in t
    mem, t = documento(tmp_path, datos, {**cfg, "vehiculos_fuente": ""}, archivo)
    assert any("vehiculos_fuente" in p for p in mem.pendientes) and "no se declaró" in t


# ---- segunda revision de codigo: datos rotos que terminaban en CUMPLE --------
from entradas import EntradaIncompleta, validar_config  # noqa: E402
from nucleo import REVISAR  # noqa: E402


@pytest.mark.parametrize("malo", [float("nan"), float("inf")])
def test_no_finito_se_rechaza(datos, cfg, archivo, malo):
    datos["resultados"]["tensiones"]["ETAPAS"]["1"]["viga_sup"]["por_paso"][0] = malo
    with pytest.raises(EntradaIncompleta) as e:
        Memoria(datos, cfg, archivo)
    assert "por_paso" in str(e.value)


def test_peso_ausente_cuenta_como_cero(datos, cfg, archivo):
    del datos["materiales"]["H350"]["peso"]
    mem = Memoria(datos, cfg, archivo).calcular()
    assert not any(f["veredicto"] == CUMPLE for f in mem.limites if f["punto"] != "cable")


def test_retraccion_de_losa_que_hace_pasar_el_limite_pide_revisar(datos, cfg, archivo):
    p = Memoria(datos, cfg, archivo).calcular().servicio["diferidas"]
    q = p["vigas"][0]["metodos"]["refinado"]["S-T"]
    assert q["con_losa"] > q["mpa"]                                      # tracciona el fondo
    arriba = p["vigas"][0]["metodos"]["refinado"]["S-C1 arriba"]
    assert arriba["con_losa"] < arriba["mpa"]                            # comprime arriba
    lim = next(x for x in archivo["limites"] if x["id"] == "S-C1")
    lim["coeficiente"] = -(arriba["mpa"] + arriba["con_losa"]) / 2 / 35.0      # entre los dos valores
    p = Memoria(datos, cfg, archivo).calcular().servicio["diferidas"]
    assert p["vigas"][0]["metodos"]["refinado"]["S-C1 arriba"]["veredicto"] == REVISAR


def test_fatiga_mira_la_peor_viga_en_cada_cara(datos, cfg, archivo):
    for caso in datos["resultados"]["tensiones"].values():
        caso["3"] = {p: {k: list(x) if isinstance(x, list) else x for k, x in s.items()}
                     for p, s in caso["2"].items()}
    etapas = datos["resultados"]["tensiones"]["ETAPAS"]["3"]
    etapas["viga_sup"]["por_paso"][-1], etapas["viga_inf"]["por_paso"][-1] = -40000.0, -9000.0
    filas_ = Memoria(datos, cfg, archivo).calcular().servicio["fatiga"]["filas"]
    assert next(x for x in filas_ if x["tipo"] == "int")["compresion"] == NO_CUMPLE


@pytest.mark.parametrize("de", [-5.0, -3.0])
def test_reparto_nulo_no_da_cumple(datos, cfg, archivo, de):
    mem = Memoria(datos, {**cfg, "resistencia": {**cfg["resistencia"], "de_m": de}}, archivo).calcular()
    assert "reparto" in mem.servicio["fatiga"]["motivo"]


def test_fuera_de_rango_llega_a_la_fatiga(datos, cfg, archivo):
    mem = Memoria(datos, {**cfg, "resistencia": {**cfg["resistencia"], "de_m": 2.5}}, archivo).calcular()
    assert not any(x["acero"] == CUMPLE for x in mem.servicio["fatiga"]["filas"])


def test_el_resumen_no_pierde_filas(tmp_path, datos, cfg, archivo):
    datos["tendones"][0]["tension_gato"] = 0.0
    ruta = str(tmp_path / "m.docx")
    generar(datos, cfg, ruta, str(tmp_path), archivo)
    grupos = [f.cells[0].text for f in Document(ruta).tables[1].rows]
    for que in ("Con pérdidas diferidas", "Armadura mínima", "Flecha de sobrecarga", "Fatiga"):
        assert que in grupos


@pytest.mark.parametrize("cambio", [
    lambda d: d["puente"]["tablero"].update(ancho=-8.0),
    lambda d: d["vehiculos"][0].update(separaciones=[]),
    lambda d: d["vehiculos"][0].update(ejes=[40.0, -160.0, -160.0]),
])
def test_dato_imposible_no_da_flecha(datos, cfg, archivo, cambio):
    cambio(datos)
    assert Memoria(datos, cfg, archivo).calcular().servicio["flecha"]["motivo"]


def test_viga_ausente_se_dice_en_las_perdidas(datos, cfg, archivo):
    for caso in datos["resultados"]["tensiones"].values():
        del caso["2"]
    mem = Memoria(datos, cfg, archivo).calcular()
    assert mem.servicio["diferidas"]["faltan"] == [2]


@pytest.mark.parametrize("k", [-20.0, 0.0, 0.05, 2.0])
def test_k_de_fps_imposible(datos, cfg, archivo, k):
    mem = Memoria(datos, {**cfg, "resistencia": {**cfg["resistencia"], "k_fps": k}}, archivo).calcular()
    assert "k de fps" in mem.resistencia["motivo"]


def test_etapas_intermedias_sin_tesado_no_desaparecen(datos, cfg, archivo):
    del datos["resultados"]["fuerzas_viga"]["ETAPAS"]
    mem = Memoria(datos, cfg, archivo).calcular()
    intermedias = [f for f in mem.limites if f["id"] == "S-C1" and f["etapa"] == "intermedias"]
    assert intermedias and all(f["veredicto"] == NO_EVALUADO for f in intermedias)


@pytest.mark.parametrize("bloque, clave, mal", [
    ("diferidas", "fci_sobre_fc", 80), ("diferidas", "k_e", 15000), ("flecha", "divisor", 8),
    ("flecha", "presencia_multiple", 65),
])
def test_dato_fuera_de_su_intervalo(bloque, clave, mal):
    with pytest.raises(EntradaIncompleta):
        validar_config({bloque: {clave: {"valor": mal, "fuente": "x"}}})
