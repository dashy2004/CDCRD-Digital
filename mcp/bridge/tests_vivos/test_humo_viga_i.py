"""Humo vivo, OPCIONAL: viga I prefabricada postensada por las herramientas, con datos inventados.

    python -m pytest mcp/bridge/tests_vivos/test_humo_viga_i.py -m vivo -s

Puente de una luz de 30 m, 5 vigas I de 1.50 m a 2.00 m y losa de 0.20 m. Parte de un modelo NUEVO en blanco
dentro de la instancia abierta, lo guarda en copias\\ y al terminar reabre el que estaba. Tarda cerca de un minuto.
Recorre tambien las etapas constructivas (viga sola, tesado, losa fresca, seccion compuesta y carga posterior)
y la carga viva con y sin la rigidez del final de las etapas.
"""
import math
import os
import sys
import time
from pathlib import Path

import pytest

RAIZ = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(RAIZ / "src"))
CARPETA = r"C:\Documentos\AIQ-CSiBridge"
PESO, LUZ, VIGAS, SEP, VOL, LOSA, CANTO = 24.0, 30.0, 5, 2.0, 1.0, 0.20, 1.50
YV, YP, AREA, GATO, MU, K = 0.15, 0.90, 0.0014, 1.30e6, 0.20, 0.0007
pytestmark = pytest.mark.vivo


def bien(r: dict) -> dict:
    assert r["ok"], r.get("error")
    return r


@pytest.fixture(scope="module")
def b():
    from Bridge import Bridge
    from comthread import run_in_com
    from comun import llamar
    puente = Bridge()
    bien(puente.tomar_turno("tests_vivos", "recorrido vivo del MCP (cambia el modelo abierto medio minuto)"))
    previo = bien(puente.get_model_info())["archivo"] or ""
    if not previo.lower().startswith(CARPETA.lower() + os.sep) or not os.path.exists(previo):
        pytest.skip("el modelo abierto no es una copia guardada en %s: no se reemplaza" % CARPETA)

    def en_blanco():
        m = puente._modelo()
        llamar("InitializeNewModel", m.InitializeNewModel, 6)
        llamar("NewBlank", m.File.NewBlank)
        puente._refijar_modelo()             # el modelo del turno pasa a ser el nuevo, en blanco
        pm = m.PropMaterial
        for nombre, tipo, e in (("H-VIGA", 2, 30e6), ("H-LOSA", 2, 25e6), ("TORON", 7, 196.5e6)):
            llamar("SetMaterial", pm.SetMaterial, nombre, tipo, -1, "", "")
            llamar("SetMPIsotropic", pm.SetMPIsotropic, nombre, e, 0.2, 1.0e-5, 0.0)
            llamar("SetWeightAndMass", pm.SetWeightAndMass, nombre, 1, PESO if tipo == 2 else 0.0, 0.0)
    run_in_com(en_blanco)
    puente.sello = time.strftime("%m%d-%H%M%S")
    bien(puente.guardar_copia(os.path.join(CARPETA, "copias", "humo-viga-i-%s.bdb" % puente.sello)))
    yield puente
    r = puente.abrir_modelo(previo)
    if not r["ok"]:
        print("no se pudo reabrir %s: %s" % (previo, r["error"]))
    puente.soltar_turno()


def test_viga_i_postensada(b):
    v = bien(b.crear_seccion_viga_i("VIGA-I", "H-VIGA", CANTO, 1.0, 0.12, 0.08, 0.20, 0.60, 0.20, 0.20))
    t = bien(b.crear_tablero_vigas_i("TAB-I", "H-LOSA", "VIGA-I", VIGAS, SEP, VOL, LOSA))
    assert t["ancho"] == pytest.approx(10.0)
    bien(b.crear_eje("EJE", LUZ))
    bien(b.crear_apoyo("FIJO", ["fijo"] * 3 + ["libre"] * 3))
    bien(b.crear_apoyo("MOVIL", ["fijo"] * 2 + ["libre"] * 4))
    bien(b.crear_estribo("EST"))
    fondo = -(LOSA + CANTO)
    bien(b.crear_puente("P", "EJE", "TAB-I", [LUZ], "EST", "FIJO", "MOVIL", fondo, fondo - 0.1))
    bien(b.crear_patron_pretensado("PRE"))
    c = bien(b.crear_tendon_parabolico("P", "CABLE", 1, "TORON", AREA, YV, YP, GATO, "PRE", "inicio", MU, K, 0.0))
    assert c["error_perfil_m"] < 1e-6
    assert "ya existe" in b.crear_tendon_parabolico("P", "CABLE", 1, "TORON", AREA, YV, YP, GATO, "PRE", "inicio",
                                                    MU, K, 0.0)["error"]
    assert len(bien(b.copiar_tendon_a_las_demas_vigas("P", "CABLE"))["copias"]) == VIGAS - 1
    for grupo, partes in (("VIGAS", ["vigas", "apoyos"]), ("CABLES", ["tendones"]), ("LOSA", ["losa"])):
        bien(b.crear_grupo_etapa("P", grupo, partes))
    bien(b.crear_patron_carga_permanente("RODADURA", "DW"))
    bien(b.crear_patron_carga_permanente("BARANDAS", "DC"))
    carpeta = bien(b.cargar_tablero_superficie("P", "RODADURA", "CARPETA", 1.5, 0.5, 0.5))
    barandas = [bien(b.cargar_tablero_linea("P", "BARANDAS", "BARANDA-" + lado[:3].upper(), 6.0, lado, 0.25))
                for lado in ("izquierdo", "derecho")]
    bien(b.actualizar_puente("P", 1.0, 2.5))
    fresca = bien(b.cargar_losa_fresca("P", "VIGAS", "LOSA-FRESCA"))
    assert fresca["carga_total_kN"] == pytest.approx(t["area_losa_m2"] * LUZ * PESO)
    bien(b.crear_caso_por_etapas("ETAPAS", "P", [
        {"nombre": "VIGA", "agregar": ["VIGAS"], "cargar": [["VIGAS", "DEAD", 1.0]]},
        {"nombre": "TESADO", "agregar": ["CABLES"], "cargar": [["CABLES", "PRE", 1.0]]},
        {"nombre": "LOSA-FRESCA", "cargar": [["VIGAS", "LOSA-FRESCA", 1.0]]},
        {"nombre": "COMPUESTA", "agregar": ["LOSA"]},
        {"nombre": "POSTERIOR", "cargar": [["LOSA", "RODADURA", 1.0], ["LOSA", "BARANDAS", 1.0]]}]))
    for i, y in enumerate((-1.8, 1.8), 1):
        bien(b.crear_carril("C%d" % i, "EJE", 0.0, LUZ, y, 3.6))
    for componente in ("camion", "tandem"):
        bien(b.crear_vehiculo("AASHTO", componente))
    bien(b.crear_caso_movil("VIVA", "AASHTO", ["C1", "C2"]))
    assert bien(b.crear_caso_movil_sobre_etapas("VIVA-ETAPAS", "AASHTO", ["C1", "C2"], "ETAPAS"))["rigidez_de"] == "ETAPAS"
    bien(b.analizar(os.path.join(CARPETA, "copias", "humo-viga-i-%s-analisis.bdb" % b.sello),
                    ["DEAD", "PRE", "RODADURA", "BARANDAS", "ETAPAS", "VIVA", "VIVA-ETAPAS"]))

    peso = (VIGAS * v["area_m2"] + t["area_losa_m2"]) * LUZ * PESO
    fz = bien(b.leer_reaccion_base("DEAD"))["filas"][0]["FZ"]
    print("\nDEAD FZ=%.1f a mano=%.1f (%.3f %%)" % (fz, peso, 100 * (fz / peso - 1)))
    assert fz == pytest.approx(peso, rel=0.002)
    assert abs(bien(b.leer_reaccion_base("PRE"))["filas"][0]["FZ"]) < 1.0

    centro = bien(b.leer_fuerzas_por_viga("P", "PRE", LUZ / 2))
    assert centro["suma_igual_al_total"] and len(centro["vigas"]) == VIGAS
    alfa = 4 * (YP - YV) / LUZ
    sin_acortar = GATO * AREA * math.exp(-(K * LUZ / 2 + MU * alfa))
    n = -centro["vigas"][2]["N_min"]
    print("PRE N viga 3=%.1f kN; por friccion sola=%.1f (%.1f %%)" % (n, sin_acortar, 100 * (n / sin_acortar - 1)))
    assert 0.80 * sin_acortar < n < sin_acortar             # menos por el acortamiento elastico, nunca mas

    muerta = bien(b.leer_fuerzas_por_viga("P", "DEAD", LUZ / 2))
    assert muerta["total"]["M_max"] > 0.9 * peso * LUZ / 8  # los tendones se llevan una parte
    puntos = bien(b.leer_tensiones_viga("P", "DEAD", LUZ / 2, 3))["puntos"]
    fondo_viga = [p for p in puntos if p["parte"] == "viga" and p["borde"] == "BOTTOM"]
    cima_losa = [p for p in puntos if p["parte"] == "losa" and p["borde"] == "TOP"]
    print("DEAD viga 3: fondo=%.0f kPa, cara superior de la losa=%.0f kPa" % (
        fondo_viga[0]["tension_max"], cima_losa[0]["tension_max"]))
    assert all(p["tension_max"] > 0 for p in fondo_viga) and all(p["tension_max"] < 0 for p in cima_losa)


    # Por etapas: la viga sola con su peso, y la losa sin tension al final.
    etapas = bien(b.leer_tensiones_viga("P", "ETAPAS", LUZ / 2, 3))["puntos"]
    fondo = [p for p in etapas if p["parte"] == "viga" and p["borde"] == "BOTTOM"][1]["tension_por_paso"]
    losa = [p for p in etapas if p["parte"] == "losa"][0]["tension_por_paso"]
    a_mano = v["area_m2"] * PESO * LUZ**2 / 8 / v["modulo_inferior_m3"]
    print("ETAPAS fondo de la viga 3 por etapa=%s; viga sola a mano=%.0f kPa" % ([round(x) for x in fondo], a_mano))
    assert len(fondo) == 5 and fondo[0] == pytest.approx(a_mano, rel=0.005)
    assert fondo[1] < 0 < fondo[0] and fondo[2] > fondo[1] and fondo[3] == pytest.approx(fondo[2], abs=1.0)
    assert max(abs(x) for x in losa[:4]) < 1.0 and losa[4] < -50      # la losa solo trabaja con la carga posterior
    assert fondo[4] > fondo[3] + 100

    # Carga posterior: la reaccion es la carga puesta.
    for caso, total in (("RODADURA", carpeta["total_kN"]), ("BARANDAS", sum(x["total_kN"] for x in barandas))):
        fz = bien(b.leer_reaccion_base(caso))["filas"][0]["FZ"]
        print("%s FZ=%.2f; carga puesta=%.2f" % (caso, fz, total))
        assert fz == pytest.approx(total, rel=0.001)

    # Carga viva: con la rigidez del final de las etapas da lo mismo que sin ella (modelo elastico).
    sin, con = (bien(b.leer_fuerzas_por_viga("P", caso, LUZ / 2)) for caso in ("VIVA", "VIVA-ETAPAS"))
    print("VIVA M max por viga=%s" % [round(x["M_max"]) for x in sin["vigas"]])
    assert [x["M_max"] for x in con["vigas"]] == pytest.approx([x["M_max"] for x in sin["vigas"]], rel=1e-6)
    assert sin["vigas"][2]["M_max"] > 0 and not sin["suma_igual_al_total"]

    # Combinacion de servicio: el ultimo paso es la suma de las etapas y la carga viva; los anteriores no cuentan.
    bien(b.crear_combinacion("SERVICIO", [["ETAPAS", 1.0], ["VIVA-ETAPAS", 0.8]]))
    viva = [p for p in bien(b.leer_tensiones_viga("P", "VIVA-ETAPAS", LUZ / 2, 3))["puntos"]
            if p["parte"] == "viga" and p["borde"] == "BOTTOM"][1]["tension_max"]
    combo = [p for p in bien(b.leer_tensiones_viga("P", "SERVICIO", LUZ / 2, 3))["puntos"]
             if p["parte"] == "viga" and p["borde"] == "BOTTOM"][1]
    print("SERVICIO fondo de la viga 3: max por paso=%s; suma a mano del ultimo=%.0f" % (
        [round(x) for x in combo["tension_max_por_paso"]], fondo[4] + 0.8 * viva))
    assert len(combo["tension_max_por_paso"]) == 5
    assert combo["tension_max_por_paso"][-1] == pytest.approx(fondo[4] + 0.8 * viva, abs=2.0)
    assert "es una combinacion" in b.leer_reaccion_base("SERVICIO")["error"]

    # Diagnostico: este modelo no tiene ninguna de las trampas conocidas.
    d = bien(b.diagnosticar_modelo())
    print("diagnostico: %d avisos; tendones=%d; etapas=%s" % (len(d["avisos"]), d["tendones"], d["caso_por_etapas"]))
    assert d["avisos"] == [] and d["tendones"] == VIGAS and d["caso_por_etapas"]
