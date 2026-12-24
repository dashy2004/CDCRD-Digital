"""Puente sintetico coherente: una luz de 30 m, cuatro vigas I a 2.5 m y dos tendones. Nombres inventados."""
import copy
import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1]))

MEDIDAS = {"canto": 1.6, "ancho_ala": 1.0, "espesor_ala": 0.12, "cartela_superior": 0.08, "espesor_alma": 0.2,
           "cartela_inferior": 0.2, "ancho_bulbo": 0.6, "espesor_bulbo": 0.2}
# Por partes: 1.0*0.12 + 0.6*0.2 + 0.2*(1.6-0.12-0.2) + 0.4*0.08 + 0.2*0.2 = 0.568 m2
AREA_VIGA = 0.568


def _perfil(y: float) -> list:
    """Parabola de 30 m con 0.9 m de flecha, cada 3 m."""
    puntos, distancia, anterior = [], 0.0, None
    for i in range(11):
        x = 3.0 * i
        z = -1.7 + 0.9 * ((x - 15.0) / 15.0) ** 2 - 0.0     # -1.7 en el centro, -0.8 en los anclajes
        if anterior:
            distancia += ((x - anterior[0]) ** 2 + (z - anterior[1]) ** 2) ** 0.5
        puntos.append({"x": x, "y": y, "z": z, "distancia_cable": distancia, "estacion": x})
        anterior = (x, z)
    return puntos


def puente_sintetico() -> dict:
    tendones = []
    for viga, y in ((1, 3.75), (2, 1.25)):
        perfil = _perfil(y)
        tendones.append({"nombre": "T%d" % viga, "viga": viga, "material": "TORON", "area": 0.0014,
                         "tesado_desde": "inicio", "modelado": "elementos", "perfil": perfil,
                         "longitud": perfil[-1]["distancia_cable"],
                         "cargas": [{"patron": "PRETENSADO", "tipo": "tension", "valor": 1395000.0}],
                         "perdidas": {"mu": 0.2, "k": 0.0007, "cuna": 0.006, "acortamiento_elastico": 0.0,
                                      "fluencia": 0.0, "retraccion": 0.0, "relajacion": 0.0}})
    return {
        "formato": "puente", "version": "1.0", "id": "puente-sintetico-viga-i",
        "descripcion": "Ejemplo inventado para pruebas",
        "unidades": {"longitud": "m", "fuerza": "kN", "angulo": "grados", "pendiente": "m/m", "tension": "kPa",
                     "peso_especifico": "kN/m3", "temperatura": "C"},
        "proyecto": None,
        "origen": {"programa": "sintetico", "version": None, "nivel": None, "archivo": "puente-sintetico.bdb",
                   "ruta": None, "huella": None, "extraido": "2026-12-24T12:00:00", "extractor": "sintetico",
                   "puente": "PTE", "bloqueado": True},
        "eje": {"nombre": "EJE", "estacion_inicial": 0.0, "estacion_final": 30.0,
                "punto_inicial": {"x": 0.0, "y": 0.0, "z": 0.0}, "rumbo_inicial": "N900000E",
                "acimut_inicial_deg": 90.0, "pendiente_inicial": 0.0,
                "planta": {"recta": True, "tramos": [{"estacion": 0.0, "tipo_csibridge": 1, "radio": 0.0, "rumbo": "N900000E"},
                                                     {"estacion": 30.0, "tipo_csibridge": 2, "radio": 0.0, "rumbo": "N900000E"}]},
                "rasante": {"horizontal": True, "tramos": [{"estacion": 0.0, "tipo_csibridge": 1, "pendiente": 0.0, "z": 0.0},
                                                           {"estacion": 30.0, "tipo_csibridge": 2, "pendiente": 0.0, "z": 0.0}]},
                "peraltes": [], "eje_puente": None},
        "luces": [{"nombre": "LUZ-1", "estacion_inicial": 0.0, "estacion_final": 30.0, "longitud": 30.0, "tablero": "TAB"}],
        "materiales": [
            {"nombre": "H-VIGA", "tipo": "hormigon", "tipo_csibridge": 2, "E": 30e6, "poisson": 0.2, "alfa": 1e-5,
             "peso_especifico": 24.0, "fc": 35000.0, "fy": None, "fu": None},
            {"nombre": "H-LOSA", "tipo": "hormigon", "tipo_csibridge": 2, "E": 25e6, "poisson": 0.2, "alfa": 1e-5,
             "peso_especifico": 24.0, "fc": 25000.0, "fy": None, "fu": None},
            {"nombre": "TORON", "tipo": "toron", "tipo_csibridge": 7, "E": 196.5e6, "poisson": 0.3, "alfa": 1.17e-5,
             "peso_especifico": 77.0, "fc": None, "fy": 1690000.0, "fu": 1860000.0}],
        "secciones": {
            "vigas": [{"nombre": "VIGA-160", "forma": "viga-i-prefabricada", "material": "H-VIGA", "medidas": dict(MEDIDAS),
                       "propiedades": {"area": AREA_VIGA, "inercia_33": 0.19, "inercia_22": 0.014, "torsion": 0.008}}],
            "tableros": [{"nombre": "TAB", "tipo": "vigas-i-prefabricadas", "tipo_csibridge": 11, "material_losa": "H-LOSA",
                          "material_vigas": None, "ancho_total": 10.0, "canto_total": None, "espesor_losa": 0.2,
                          "n_vigas": 4, "separaciones": [2.5, 2.5, 2.5], "vigas": ["VIGA-160"] * 4,
                          "voladizo_izquierdo": 1.25, "voladizo_derecho": 1.25, "alma": None}]},
        "apoyos": [{"nombre": "AP-FIJO", "rigideces": [0.0] * 6,
                    "grados": {"U1": "fijo", "U2": "fijo", "U3": "fijo", "R1": "libre", "R2": "libre", "R3": "libre"}},
                   {"nombre": "AP-MOVIL", "rigideces": [0.0] * 6,
                    "grados": {"U1": "fijo", "U2": "fijo", "U3": "libre", "R1": "libre", "R2": "libre", "R3": "libre"}}],
        "estribos": [{"lado": "inicio", "estacion": 0.0, "definicion": "EST", "apoyo": "AP-FIJO", "cota_apoyo": -1.8,
                      "cota_cabezal": -1.9, "n_apoyos": 0},
                     {"lado": "fin", "estacion": 30.0, "definicion": "EST", "apoyo": "AP-MOVIL", "cota_apoyo": -1.8,
                      "cota_cabezal": -1.9, "n_apoyos": 0}],
        "pilas": [], "diafragmas": [], "tendones": tendones,
        "patrones": [{"nombre": "DEAD", "tipo_csibridge": 1, "peso_propio": 1.0},
                     {"nombre": "PRETENSADO", "tipo_csibridge": 34, "peso_propio": 0.0},
                     {"nombre": "CARPETA", "tipo_csibridge": 40, "peso_propio": 0.0}],
        "cargas": [{"clase": "superficie", "patron": "CARPETA", "distribucion": "CARPETA", "estacion_inicial": 0.0,
                    "estacion_final": 30.0, "valor": 1.5, "ancho": 9.0, "generada": False, "detalle": None}],
        "carga_viva": {"carriles": ["C1", "C2"], "vehiculos": [{"nombre": "CAMION", "factor_carril": 1.0, "factor_ejes": 1.0, "tramos": [
                           {"tipo_csibridge": 1, "distancia_minima": 0.0, "distancia_maxima": 0.0, "carga_carril": 9.3,
                            "ancho_carril": 3.0, "carga_eje": 35.0, "ancho_eje": 1.8},
                           {"tipo_csibridge": 3, "distancia_minima": 4.3, "distancia_maxima": 0.0, "carga_carril": 9.3,
                            "ancho_carril": 3.0, "carga_eje": 145.0, "ancho_eje": 1.8},
                           {"tipo_csibridge": 2, "distancia_minima": 0.0, "distancia_maxima": 0.0, "carga_carril": 9.3,
                            "ancho_carril": 3.0, "carga_eje": 0.0, "ancho_eje": None}]}], "clases": []},
        "casos": [{"nombre": "DEAD", "tipo": "estatico", "tipo_csibridge": [1, 0], "analizado": True, "etapas": None},
                  {"nombre": "VIVA", "tipo": "movil", "tipo_csibridge": [9, 0], "analizado": True, "etapas": None},
                  {"nombre": "MODAL", "tipo": "modal", "tipo_csibridge": [3, 1], "analizado": False, "etapas": None}],
        "combinaciones": [{"nombre": "SERVICIO", "tipo": "suma", "tipo_csibridge": 0,
                           "terminos": [{"nombre": "DEAD", "es_combinacion": False, "factor": 1.0},
                                        {"nombre": "VIVA", "es_combinacion": False, "factor": 0.8}]}],
        "resultados": {
            "reacciones_base": [{"caso": "DEAD", "paso": 0.0, "FX": 0.0, "FY": 0.0, "FZ": 3075.84, "MX": 0.0, "MY": 0.0, "MZ": 0.0}],
            "cortes": [{"indice": 0, "estacion": 0.0, "lado": "despues"}, {"indice": 1, "estacion": 15.0, "lado": "antes"},
                       {"indice": 2, "estacion": 15.0, "lado": "despues"}, {"indice": 3, "estacion": 30.0, "lado": "antes"}],
            "fuerzas_tablero": [{"caso": "DEAD", "corte": 1, "estacion": 15.0, "tipo_paso": None, "paso": 0.0, "P": 0.0,
                                 "V2": 0.0, "V3": 0.0, "T": 0.0, "M2": 0.0, "M3": 11534.4}],
            "tensiones": [{"caso": "DEAD", "estacion": 15.0, "viga": 1, "parte": "viga", "borde": "BOTTOM", "x": 1.25, "y": 0.0,
                           "valores": {"tension_max": 5200.0, "tension_min": 5200.0}}]},
        "no_leido": []}


@pytest.fixture
def puente():
    return copy.deepcopy(puente_sintetico())
