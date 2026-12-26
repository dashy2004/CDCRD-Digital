# -*- coding: utf-8 -*-
"""Convierte una foto del contrato puente 1.0 (puente.json) en los datos del generador.

La foto trae la geometria del analisis; lo que el analisis no modela (medidas de apoyos,
estribos, pilas, barandas, holgura de viga, ruta de salida) llega en `complementos`.
Se supone que el eje del puente va por la cara superior de la losa. Compatible con
IronPython 2.7 y 3.4 (sin f-strings).

Uso sin Revit: python puente_contrato.py foto.puente.json complementos.json datos.json
"""
from __future__ import division  # IronPython 2.7: entero/entero no trunca
import copy
import io
import json
import sys

COMPLEMENTOS = ("salida", "apoyo", "estribo", "baranda", "area_cordon_m2")
MEDIDAS = (("canto", "canto"), ("ancho_ala", "ala_sup"), ("espesor_ala", "t_ala_sup"),
           ("cartela_superior", "cartela_sup"), ("espesor_alma", "alma"), ("cartela_inferior", "cartela_inf"),
           ("ancho_bulbo", "bulbo"), ("espesor_bulbo", "t_bulbo"))
TOL = 1e-3
TOL_PARABOLA = 0.01


def _exigir(condicion, mensaje):
    if not condicion:
        raise ValueError("no se puede modelar: " + mensaje)


def _tablero(doc):
    nombres = set(luz["tablero"] for luz in doc["luces"])
    _exigir(len(nombres) == 1, "las luces usan tableros distintos (%s)" % ", ".join(sorted(nombres)))
    nombre = nombres.pop()
    tablero = [t for t in doc["secciones"]["tableros"] if t["nombre"] == nombre]
    _exigir(len(tablero) == 1, "falta el tablero '%s'" % nombre)
    t = tablero[0]
    _exigir(t["tipo"] == "vigas-i-prefabricadas", "tablero de tipo %s; solo vigas I" % t["tipo"])
    for campo in ("ancho_total", "espesor_losa", "n_vigas", "separaciones", "vigas"):
        _exigir(t.get(campo) is not None, "el tablero no trae '%s'" % campo)
    _exigir(abs(t.get("desfase_eje") or 0.0) <= TOL, "tablero desfasado del eje")
    seps = t["separaciones"]
    _exigir(not seps or max(seps) - min(seps) <= TOL, "separacion entre vigas no uniforme")
    izq, der = t.get("voladizo_izquierdo"), t.get("voladizo_derecho")
    _exigir(izq is None or der is None or abs(izq - der) <= TOL, "voladizo distinto a cada lado")
    return t


def _seccion(doc, tablero):
    nombres = set(tablero["vigas"])
    _exigir(len(nombres) == 1, "vigas con secciones distintas")
    nombre = nombres.pop()
    vigas = [v for v in doc["secciones"]["vigas"] if v["nombre"] == nombre]
    _exigir(len(vigas) == 1 and vigas[0].get("medidas"), "la viga '%s' no trae medidas" % nombre)
    medidas = vigas[0]["medidas"]
    return dict((destino, medidas[origen]) for origen, destino in MEDIDAS)


def _cable(tendon, z_fondo, area_cordon):
    """(cable, desviacion maxima respecto de la parabola simetrica que lo sustituye)."""
    perfil = tendon["perfil"]
    x0, x1 = perfil[0]["x"], perfil[-1]["x"]
    _exigir(x1 - x0 > TOL, "tendon %s sin desarrollo en x" % tendon["nombre"])
    _exigir(tendon.get("area") is not None, "el tendon %s no trae area" % tendon["nombre"])
    medio = (x0 + x1) / 2.0
    anclaje = (perfil[0]["z"] + perfil[-1]["z"]) / 2.0 - z_fondo
    centro = min(perfil, key=lambda p: abs(p["x"] - medio))["z"] - z_fondo
    desvio = 0.0
    for p in perfil:
        u = (p["x"] - x0) / (x1 - x0)
        ideal = z_fondo + centro + (anclaje - centro) * (2 * u - 1) ** 2
        desvio = max(desvio, abs(p["z"] - ideal))
    cable = {"nombre": tendon["nombre"], "cordones": int(round(tendon["area"] / area_cordon)),
             "centro_m": round(centro, 4), "anclaje_m": round(anclaje, 4)}
    return cable, desvio


def _cables(doc, n_vigas, z_fondo, area_cordon, fin_luz_1):
    """Cables tipicos (viga 1, primera luz) y avisos de lo que se simplifica."""
    por_viga, avisos = {}, []
    for tendon in doc.get("tendones", []):
        if tendon.get("viga") is None:
            avisos.append("tendon %s sin viga asignada; se omite" % tendon["nombre"])
        elif tendon["perfil"][0]["x"] < fin_luz_1:
            por_viga.setdefault(tendon["viga"], []).append(tendon)
    cables = []
    for tendon in por_viga.get(1, []):
        cable, desvio = _cable(tendon, z_fondo, area_cordon)
        if desvio > TOL_PARABOLA:
            avisos.append("%s se aparta %.3f m de la parabola simetrica" % (tendon["nombre"], desvio))
        cables.append(cable)
    for viga in range(2, n_vigas + 1):
        if len(por_viga.get(viga, [])) != len(cables):
            avisos.append("la viga %d no lleva los mismos cables que la viga 1" % viga)
    return cables, avisos


def desde_contrato(doc, complementos):
    """(datos para puente_datos.Puente, lista de avisos). No modifica las entradas."""
    _exigir(doc.get("formato") == "puente" and doc.get("version") == "1.0", "no es puente 1.0")
    faltan = [c for c in COMPLEMENTOS if c not in complementos]
    _exigir(not faltan, "faltan complementos: %s" % ", ".join(faltan))
    eje = doc["eje"]
    _exigir(eje.get("planta") and eje["planta"]["recta"], "planta curva o no leida")
    _exigir(eje.get("rasante") and eje["rasante"]["horizontal"], "rasante inclinada o no leida")

    tablero = _tablero(doc)
    seccion = _seccion(doc, tablero)
    luces = [luz["longitud"] for luz in doc["luces"]]
    z_fondo = eje["punto_inicial"]["z"] - tablero["espesor_losa"] - seccion["canto"]
    cables, avisos = _cables(doc, tablero["n_vigas"], z_fondo, complementos["area_cordon_m2"],
                             eje["punto_inicial"]["x"] + luces[0])

    datos = copy.deepcopy(complementos)
    holgura = datos.pop("holgura_extremo_m", 0.0)
    datos.update({
        "nombre": doc["id"],
        "luces_m": luces,
        "vigas": {"n": tablero["n_vigas"],
                  "separacion_m": tablero["separaciones"][0] if tablero["separaciones"] else 1.0,
                  "holgura_extremo_m": holgura, "seccion": seccion},
        "losa": {"espesor_m": tablero["espesor_losa"], "ancho_m": tablero["ancho_total"]},
        "cables": cables,
    })
    return datos, avisos


def _lee_json(ruta):
    with io.open(ruta, encoding="utf-8") as f:
        return json.load(f)


def main(argumentos):
    """foto, complementos y ruta de salida; escribe los datos del generador e imprime los avisos."""
    if len(argumentos) != 3:
        print("uso: python puente_contrato.py foto.puente.json complementos.json datos.json")
        return 2
    foto, complementos, salida = argumentos
    try:
        datos, avisos = desde_contrato(_lee_json(foto), _lee_json(complementos))
    except (IOError, ValueError, KeyError) as error:
        print("error: %s" % error)
        return 1
    with io.open(salida, "w", encoding="utf-8") as f:
        f.write(json.dumps(datos, ensure_ascii=False, indent=1))
    for aviso in avisos:
        print("aviso: %s" % aviso)
    print("escrito %s" % salida)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
