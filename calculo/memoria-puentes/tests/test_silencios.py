"""Un dato mal escrito o ausente no puede terminar en CUMPLE ni quitar una comprobacion."""
import pytest
from docx import Document

from test_memoria import archivo, cargar, cfg, datos  # noqa: F401  (tambien pone BASE en sys.path)
from test_criterios import con, una

from calculos import CUMPLE, Memoria
from capitulos import resumen_resistencia
from documento import generar
from entradas import EntradaIncompleta
from limites import validar_archivo
from nucleo import NO_EVALUADO


@pytest.mark.parametrize("cambio", [
    {"sentido": "tracción"}, {"punto": []}, {"punto": ["viga_abajo"]}, {"coeficiente": "0.5"},
    {"tope_Mpa": 1.38}, {"id": "T-C"},
])
def test_limite_mal_escrito_se_rechaza(archivo, cambio):
    archivo["limites"][1].update(cambio)
    with pytest.raises(EntradaIncompleta):
        validar_archivo(archivo)


def test_limite_sin_coeficiente_se_rechaza_pero_null_vale(archivo):
    archivo["limites"][0]["coeficiente"] = None
    validar_archivo(archivo)
    del archivo["limites"][0]["coeficiente"]
    with pytest.raises(EntradaIncompleta):
        validar_archivo(archivo)


def test_viga_sin_datos_no_cumple_por_las_demas(datos, cfg, archivo):
    del datos["resultados"]["fuerzas_viga"]["ETAPAS"]["1"]        # no se le puede hallar el tesado
    f = una(Memoria(datos, cfg, archivo).calcular(), "T-C", "viga_inf")
    assert f["veredicto"] == NO_EVALUADO and "sin datos de las vigas 1" in f["motivo"]


def con_moviles(datos):
    for nombre, m in (("MOVIL", 900.0), ("FATIGA", 100.0)):
        datos["casos"].append({"nombre": nombre, "clase": "Carga móvil", "tipo": 9})
        datos["resultados"]["fuerzas_viga"][nombre] = {v: {"M_max": m} for v in ("1", "2")}
    return datos


def test_la_fatiga_no_hace_de_carga_viva(datos, cfg, archivo):
    r = Memoria(con_moviles(datos), {**cfg, "casos": {"fatiga": "FATIGA"}}, archivo).calcular().resistencia
    assert r["viva"]["caso_modelo"] == "MOVIL"


def test_varios_moviles_sin_declarar_no_se_adivina(datos, cfg, archivo):
    mem = Memoria(con_moviles(datos), cfg, archivo).calcular()
    assert not mem.resistencia["viva"]["por_modelo"]
    assert any("casos.viva" in p for p in mem.pendientes)


def test_carga_viva_nula_no_da_veredicto(datos, cfg, archivo):
    datos["vehiculos"] = [{"nombre": "X", "ejes": [], "separaciones": [], "carril": []}]
    assert "peso mayor que cero" in Memoria(datos, cfg, archivo).calcular().resistencia["motivo"]


def test_cargas_posteriores_omitidas(datos, cfg, archivo):
    sin_dw = {k: v for k, v in cfg["resistencia"].items() if k != "cargas_DW"}
    mem = Memoria(datos, {**cfg, "resistencia": sin_dw}, archivo).calcular()
    assert "cargas_DW" in mem.resistencia["motivo"]
    mem = Memoria(datos, {**cfg, "resistencia": {**sin_dw, "cargas_DW": []}}, archivo).calcular()
    assert "sin contar" in resumen_resistencia(mem)
    assert any("no se suman" in p for p in mem.pendientes)


def test_fuera_de_rango_pide_revisar(datos, cfg, archivo):
    datos["puente"]["tablero"]["vigas"] = 3
    mem = Memoria(datos, cfg, archivo).calcular()
    assert "REVISAR" in resumen_resistencia(mem) and "interior " + CUMPLE not in resumen_resistencia(mem)
    assert any("FUERA DE SU RANGO" in p for p in mem.pendientes)


@pytest.mark.parametrize("clave, mala", [
    ("alternativas", [{"datos_diseno": {}}]), ("alternativas", [{"nombre": "x"}]),
    ("resistencia", {"cargas_dw": []}),
])
def test_config_mal_formada(datos, cfg, clave, mala):
    with pytest.raises(EntradaIncompleta):
        Memoria(datos, {**cfg, clave: mala})


def test_el_resumen_trae_el_minimo_y_cuenta_todo(datos, cfg, archivo, tmp_path):
    ruta = str(tmp_path / "m.docx")
    mem = generar(datos, con(cfg, fc_losa_MPa=24.0), ruta, str(tmp_path), archivo)
    resumen = {f.cells[0].text: f.cells[1].text for f in Document(ruta).tables[1].rows}
    assert "losa NO CUMPLE" in resumen["Resistencia mínima del hormigón"]
    cuerpo = Document(ruta).paragraphs
    inicio = max(i for i, p in enumerate(cuerpo) if "Lo no comprobado" in p.text)
    lista = [p for p in cuerpo[inicio + 1:] if p.text.strip()]
    assert int(resumen["Puntos sin comprobar"].split()[0]) == len(lista[1:])      # sin la frase de entrada
    assert mem.minimos
