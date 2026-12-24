"""Foto del modelo (puente.json) y volcado de tablas, con el modelo simulado de foto_falso.py."""
import csv
import json
from pathlib import Path

import pytest

import Bridge as modulo
import foto
from Bridge import Bridge
from foto_falso import PUENTE, ModeloFoto

NO_LEIDO_DE_SIEMPRE = {"materiales[ARMADURA].E", "carga_viva.clases"}


@pytest.fixture
def mesa(tmp_path, monkeypatch):
    monkeypatch.setattr(modulo, "CARPETA_SEGURA", str(tmp_path))
    archivo = tmp_path / "puente-prueba.bdb"
    archivo.write_bytes(b"modelo de prueba")

    def nuevo(**kw):
        m = ModeloFoto(str(archivo), **kw)
        b = Bridge(turno=None)
        b._model = m
        return b, m
    nuevo.tmp = tmp_path
    return nuevo


def exportar(b, tmp, **kw) -> tuple[dict, dict]:
    ruta = str(tmp / ("foto-%d.puente.json" % len(list(tmp.glob("*.json")))))
    r = b.exportar_puente_json(PUENTE, ruta, **kw)
    assert r["ok"], r.get("error")
    return r, json.loads(Path(ruta).read_text(encoding="utf-8"))


def test_la_foto_cumple_el_contrato_y_trae_lo_leido(mesa):
    b, m = mesa()
    r, f = exportar(b, mesa.tmp, descripcion="prueba")
    pj = foto.contrato()
    assert pj.validar(f).valido
    jsonschema = pytest.importorskip("jsonschema")
    jsonschema.Draft202012Validator(pj.cargar_esquema()).validate(f)           # el validador propio no se aparta del esquema
    assert {x["campo"] for x in f["no_leido"]} == NO_LEIDO_DE_SIEMPRE and r["no_leido"] == f["no_leido"]
    o = f["origen"]
    assert (o["programa"], o["version"], o["nivel"], o["archivo"], o["puente"], o["bloqueado"]) == (
        "CSiBridge", "27.1.0", "Advanced with Rating", "puente-prueba.bdb", PUENTE, True)
    assert o["huella"] == pj.huella_de(m.archivo) and r["huella"] == o["huella"]["valor"] and o["huella"]["bytes"] == 16
    assert pj.foto_al_dia(f) == (True, "el modelo es el de la foto")
    e = f["eje"]
    assert (e["nombre"], e["estacion_final"], e["acimut_inicial_deg"], e["peraltes"]) == ("EJE", 30.0, 90.0, [])
    assert e["planta"]["recta"] and e["rasante"]["horizontal"] and len(e["planta"]["tramos"]) == 2
    assert f["luces"] == [{"nombre": "LUZ-1", "estacion_inicial": 0.0, "estacion_final": 30.0, "longitud": 30.0,
                           "tablero": "TAB", "seccion_variable": False}]
    assert f["id"] == "puente-prueba" and f["descripcion"] == "prueba" and f["pilas"] == []


def test_secciones_materiales_y_apoyos(mesa):
    b, _ = mesa()
    _, f = exportar(b, mesa.tmp, con_resultados=False)
    t, v = f["secciones"]["tableros"][0], f["secciones"]["vigas"]
    assert (t["tipo"], t["n_vigas"], t["ancho_total"], t["espesor_losa"], t["cartela_losa"], t["desfase_eje"]) == (
        "vigas-i-prefabricadas", 3, 7.5, 0.2, 0.0, 0.0)
    assert t["separaciones"] == [2.5, 2.5] and t["vigas"] == ["VIGA-160"] * 3 and t["voladizo_izquierdo"] == 1.25
    assert t["canto_total"] == pytest.approx(1.8)                             # losa 0.2 + cartela 0 + viga 1.6
    assert [c["poligono"] for c in t["contornos"]] == [1, 2] and t["contornos"][1]["puntos"][2] == [1.25, 0.0]
    assert len(v) == 1                                                        # la seccion no se repite por cada viga
    assert v[0]["medidas"] == {"canto": 1.6, "ancho_ala": 1.0, "espesor_ala": 0.12, "cartela_superior": 0.08,
                               "espesor_alma": 0.2, "cartela_inferior": 0.2, "ancho_bulbo": 0.6, "espesor_bulbo": 0.2}
    assert v[0]["propiedades"] == {"area": 0.568, "inercia_33": 0.19, "inercia_22": 0.014, "torsion": 0.008,
                                   "modulo_superior": 0.25, "modulo_inferior": 0.22}
    mat = {x["nombre"]: x for x in f["materiales"]}
    assert (mat["H-VIGA"]["tipo"], mat["H-VIGA"]["fc"], mat["H-VIGA"]["peso_especifico"]) == ("hormigon", 35000.0, 24.0)
    assert (mat["TORON"]["tipo"], mat["TORON"]["fy"], mat["TORON"]["fu"]) == ("toron", 1690000.0, 1860000.0)
    assert mat["ARMADURA"]["E"] is None and mat["ARMADURA"]["fy"] == 420000.0
    assert f["apoyos"][1] == {"nombre": "AP-MOVIL", "rigideces": [0.0] * 6, "grados": {
        "U1": "fijo", "U2": "fijo", "U3": "libre", "R1": "libre", "R2": "libre", "R3": "libre"}}
    assert f["estribos"][1] == {"lado": "fin", "estacion": 30.0, "definicion": "ESTRIBO", "cota_cabezal": -1.9,
                                "desfase": 0.0, "apoyo": "AP-MOVIL", "cota_apoyo": -1.8, "giro_apoyo_deg": 0.0,
                                "n_apoyos": 0, "direccion": "Default", "esviaje_deg": 0.0}
    assert f["diafragmas"] == [{"luz": "LUZ-1", "distancia": 15.0, "estacion": 15.0, "definicion": "DIA", "espesor": 0.25}]
    assert f["resultados"] is None


def test_tendones_cargas_y_casos(mesa):
    b, _ = mesa()
    _, f = exportar(b, mesa.tmp, con_resultados=False)
    t = f["tendones"][0]
    assert (t["nombre"], t["viga"], t["material"], t["area"], t["tesado_desde"], t["modelado"]) == (
        "T1", 1, "TORON", 0.0014, "inicio", "elementos")
    assert t["perfil"][1] == {"x": 15.0, "y": 2.5, "z": -1.7, "distancia_cable": 15.03, "estacion": 15.0}
    assert t["longitud"] == pytest.approx(2 * (15.0**2 + 0.9**2) ** 0.5)
    assert t["cargas"] == [{"patron": "PRETENSADO", "tipo": "tension", "valor": 1395000.0}]
    assert t["perdidas"]["mu"] == 0.2 and t["perdidas"]["k"] == 0.0007 and t["perdidas"]["cuna"] == 0.006
    assert t["trazado"][1] == {"tipo_csibridge": 5, "tipo_distancia_csibridge": 2, "distancia": 15.0, "altura": -1.6,
                               "pendiente": 0.0}
    assert t["trazado_referencia_z"] == pytest.approx(-0.1)                   # -0.8 del perfil menos -0.7 del trazado
    carpeta, generada, baranda = f["cargas"]
    assert (carpeta["clase"], carpeta["valor"], carpeta["ancho"], carpeta["generada"]) == ("superficie", 1.5, 6.5, False)
    assert generada["generada"] and (baranda["clase"], baranda["valor"]) == ("linea", 6.0)
    v = f["carga_viva"]["vehiculos"][0]
    assert v["nombre"] == "CAMION" and [x["carga_eje"] for x in v["tramos"]] == [35.0, 145.0, 0.0]
    assert v["tramos"][1]["distancia_minima"] == 4.3 and v["tramos"][0]["carga_carril"] == 9.3
    casos = {c["nombre"]: c for c in f["casos"]}
    assert [casos[c]["tipo"] for c in ("DEAD", "ETAPAS", "VIVA", "MODAL")] == ["estatico", "etapas", "movil", "modal"]
    assert not casos["MODAL"]["analizado"] and casos["DEAD"]["etapas"] is None
    assert casos["ETAPAS"]["etapas"][0] == {"nombre": "E1-VIGA", "operaciones": [
        {"operacion": "agregar", "operacion_csibridge": 1, "objeto": "<PTE>VIGAS", "patron": None, "factor": None},
        {"operacion": "cargar_lo_nuevo", "operacion_csibridge": 3, "objeto": "<PTE>VIGAS", "patron": "DEAD", "factor": 1.0}]}
    assert f["extra"]["diagnostico"] == []


def test_resultados_por_caso_corte_y_viga(mesa):
    b, m = mesa()
    m.combos["SERVICIO"] = [("DEAD", 1.0)]
    r, f = exportar(b, mesa.tmp)
    res = f["resultados"]
    assert [c["estacion"] for c in res["cortes"]] == [0.0, 15.0, 15.0, 30.0] and res["cortes"][0]["lado"] == "despues"
    base = {(x["caso"], x["paso"]): x["FZ"] for x in res["reacciones_base"]}
    assert base == {("DEAD", 0.0): 3000.0, ("ETAPAS", 1.0): 3000.0, ("ETAPAS", 2.0): 6000.0}      # la movil no da base
    assert len(res["fuerzas_tablero"]) == 4 * (1 + 2 + 2) == r["resumen"]["filas_de_fuerzas"]
    viva = [x for x in res["fuerzas_tablero"] if x["caso"] == "VIVA" and x["corte"] == 1]
    assert [(x["tipo_paso"], x["M3"]) for x in viva] == [("Max", 900.0), ("Min", -300.0)]
    por_viga = {(x["caso"], x["viga"]): x["valores"] for x in res["fuerzas_viga"]}
    assert por_viga[("DEAD", 2)]["M_max"] == 100.0 and por_viga[("ETAPAS", 3)]["M_por_paso"] == [100.0, 200.0]
    assert por_viga[("ETAPAS", 1)]["N_por_paso"] == [-10.0, -20.0] and ("SERVICIO", 1) in por_viga
    assert {x["estacion"] for x in res["fuerzas_viga"]} == {15.0} and len(res["fuerzas_viga"]) == 4 * 3
    t = [x for x in res["tensiones"] if x["caso"] == "ETAPAS" and x["viga"] == 2]
    assert [(x["parte"], x["borde"], x["valores"]) for x in t] == [
        ("viga", "BOTTOM", {"tension_por_paso": [1000.0, 2000.0]}), ("losa", "TOP", {"tension_por_paso": [1000.0, 2000.0]})]
    assert len(res["tensiones"]) == 4 * 3 * 2 == r["resumen"]["puntos_de_tension"]
    assert f["combinaciones"] == [{"nombre": "SERVICIO", "tipo": "suma", "tipo_csibridge": 0, "terminos": [
        {"nombre": "DEAD", "es_combinacion": False, "factor": 1.0}]}]


def test_con_pila_salen_la_pila_y_sus_secciones(mesa):
    b, _ = mesa(pila=True)
    _, f = exportar(b, mesa.tmp, con_resultados=False)
    assert [x["longitud"] for x in f["luces"]] == [30.0, 30.0] and f["eje"]["estacion_final"] == 60.0
    assert f["pilas"] == [{"luz_anterior": "LUZ-1", "estacion": 30.0, "definicion": "PILA", "apoyo": "AP-MOVIL",
                           "cota_apoyo": -1.8, "cota_cabezal": -1.9, "desfase": 0.0, "direccion": "Default",
                           "esviaje_deg": 0.0, "giro_apoyo_deg": 0.0, "cabezal": {"seccion": "CABEZAL", "longitud": 6.0},
                           "columnas": [{"seccion": "COLUMNA", "distancia": 1.5, "altura": 8.0},
                                        {"seccion": "COLUMNA", "distancia": 4.5, "altura": 8.0}]}]
    assert f["secciones"]["marcos"] == [
        {"nombre": "CABEZAL", "forma": "rectangular", "material": "H-VIGA", "h": 1.2, "b": 1.5, "diametro": None},
        {"nombre": "COLUMNA", "forma": "circular", "material": "H-VIGA", "h": None, "b": None, "diametro": 1.0}]
    assert f["estribos"][1]["estacion"] == 60.0


def test_tablas_crudas_van_en_extra(mesa):
    b, _ = mesa()
    r, f = exportar(b, mesa.tmp, con_resultados=False,
                    tablas_crudas=["Bridge Object Definitions 06 - Abutments", "Tabla Rota"])
    crudas = f["extra"]["tablas_csibridge"]
    assert crudas["Bridge Object Definitions 06 - Abutments"][1] == {"BridgeObj": PUENTE, "Location": "End", "BearingDir": "Default"}
    assert crudas["Tabla Rota"] is None and "extra.tablas_csibridge[Tabla Rota]" in {x["campo"] for x in f["no_leido"]}
    assert r["resumen"]["tablas_crudas"] == 2


def test_lo_que_falla_al_leer_queda_en_no_leido_y_no_detiene_la_foto(mesa):
    b, m = mesa()
    m.fallas |= {"BridgeModeler_1.BridgeObject.PrestressTendonAssign.Count",
                 "BridgeModeler_1.BridgeObject.SuperelevationAssign.GetOption", "GetProgramInfo"}
    m.viga_b = [1.0, 0.6, 0.3, 0.1]                                           # reparto de medidas no comprobado
    _, f = exportar(b, mesa.tmp, con_resultados=False)
    faltan = {x["campo"] for x in f["no_leido"]}
    assert {"tendones", "eje.peraltes", "origen.nivel", "secciones.vigas[VIGA-160].medidas"} <= faltan
    assert f["tendones"] == [] and f["eje"]["peraltes"] is None and f["origen"]["nivel"] is None
    assert f["secciones"]["vigas"][0]["medidas"] is None and f["secciones"]["vigas"][0]["propiedades"]["area"] == 0.568
    assert f["secciones"]["tableros"][0]["canto_total"] is None               # sin canto de viga no se calcula


def test_modelo_sin_analizar_no_trae_resultados(mesa):
    b, m = mesa()
    m.bloqueado = False
    _, f = exportar(b, mesa.tmp)
    assert f["resultados"] is None and not f["origen"]["bloqueado"]
    assert {"campo": "resultados", "motivo": "ErrorApi: el modelo no esta analizado"} in f["no_leido"]


def test_no_escribe_fuera_de_la_carpeta_ni_sobre_un_archivo_ni_en_otras_unidades(mesa, tmp_path_factory):
    b, m = mesa()
    fuera = tmp_path_factory.mktemp("fuera") / "foto.puente.json"
    assert "solo se escribe dentro de" in b.exportar_puente_json(PUENTE, str(fuera))["error"]
    assert "debe terminar en .json" in b.exportar_puente_json(PUENTE, str(mesa.tmp / "foto.txt"))["error"]
    existe = mesa.tmp / "ya.json"
    existe.write_text("{}", encoding="utf-8")
    assert "no se sobrescribe" in b.exportar_puente_json(PUENTE, str(existe))["error"] and existe.read_text() == "{}"
    assert "no existe el puente" in b.exportar_puente_json("OTRO", str(mesa.tmp / "a.json"))["error"]
    m.unidades = 5
    assert "kN, m, C" in b.exportar_puente_json(PUENTE, str(mesa.tmp / "b.json"))["error"]
    assert not fuera.exists() and not (mesa.tmp / "a.json").exists() and not (mesa.tmp / "b.json").exists()


def test_una_foto_que_no_cumple_el_contrato_no_se_escribe(mesa):
    b, m = mesa()
    m.r["BridgeModeler_1.BridgeObject.GetSpanLayout"] = lambda p: [0.0, ("LUZ-1",), (30.0,), (25.0,), 0]   # largo incoherente
    r = b.exportar_puente_json(PUENTE, str(mesa.tmp / "mala.json"))
    assert not r["ok"] and "no cumple el contrato y no se escribe" in r["error"] and "luces[0]" in r["error"]
    assert not (mesa.tmp / "mala.json").exists()


def test_la_foto_solo_lee(mesa):
    b, m = mesa()
    exportar(b, mesa.tmp)
    escrituras = {r.rsplit(".", 1)[-1] for r in m.llamadas if not r.rsplit(".", 1)[-1].startswith(("Get", "Count"))}
    # Lo unico que no es lectura: elegir el caso de salida y la opcion de pasos. No cambian el modelo ni el archivo,
    # pero si lo que CSiBridge deja seleccionado para la salida de resultados (lo dice la herramienta).
    assert escrituras == {"DeselectAllCasesAndCombosForOutput", "SetCaseSelectedForOutput", "SetOptionNLStatic",
                          "BaseReact", "BridgeSuperCutForces", "BridgeSuperCutForcesGirder",
                          "BridgeSuperCutLongitStressGirder"}


@pytest.mark.parametrize("rumbo, acimut", [("N900000E", 90.0), ("N000000E", 0.0), ("N450000W", 315.0),
                                             ("S300000E", 150.0), ("S103000W", 190.5), ("NORTE", None), ("", None)])
def test_acimut_de_un_rumbo(rumbo, acimut):
    if acimut is None:
        with pytest.raises(ValueError):
            foto.acimut_de(rumbo)
    else:
        assert foto.acimut_de(rumbo) == pytest.approx(acimut)


def test_exportar_tablas_de_definicion_con_indice(mesa):
    b, m = mesa()
    carpeta = mesa.tmp / "tablas"
    r = b.exportar_tablas(str(carpeta))
    assert r["ok"] and r["tablas"] == 1 and r["filas"] == 2
    # De las cuatro: una vacia y una de resultados (no importable) no se piden; la rota queda anotada.
    assert r["fallidas"] == [{"clave": "Tabla Rota", "motivo": "ErrorApi: tabla Tabla Rota devolvio 1"}]
    with open(carpeta / "Frame_Section_Properties_01_-_General.csv", encoding="utf-8-sig", newline="") as f:
        assert list(csv.reader(f)) == [["SectionName", "Shape", "S33Top", "S33Bot"],
                                       ["BRD1", "Bridge Section", "7.3", "4.9"],
                                       ["VIGA-160", "PC Conc I Girder", "0.25", "0.22"]]
    indice = json.loads((carpeta / "indice.json").read_text(encoding="utf-8"))
    assert indice["huella"] == foto.contrato().huella_de(m.archivo) and indice["tablas"][0]["filas"] == 2
    assert indice["fallidas"] == r["fallidas"] and indice["formato"] == "tablas-csibridge"


def test_exportar_tablas_pedidas_y_sin_pisar(mesa):
    b, _ = mesa()
    carpeta = mesa.tmp / "t"
    assert "tablas que no existen" in b.exportar_tablas(str(carpeta), ["No Existe"])["error"] and not carpeta.exists()
    assert b.exportar_tablas(str(carpeta), ["Frame Section Properties 01 - General"])["tablas"] == 1
    assert "ya existe" in b.exportar_tablas(str(carpeta))["error"]
    assert "solo se escribe dentro de" in b.exportar_tablas(str(mesa.tmp.parent / "fuera-de-la-carpeta"))["error"]
