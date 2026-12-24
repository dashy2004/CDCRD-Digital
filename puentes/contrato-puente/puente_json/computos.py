"""Computos de la superestructura desde un puente.json: hormigon de vigas y losa, y acero de tendones.

Cada partida lleva su cuenta escrita (base) para repetirla a mano. No usa CSiBridge. Lo que el contrato no
permite medir se lista en no_computado con su motivo: no se estima.
"""
from __future__ import annotations

from .validar import area_viga_i, validar

GRAVEDAD = 9.80665               # m/s2, para pasar de kN a toneladas


def _partida(partida: str, elemento: str, material: str | None, cantidad: float, unidad: str, base: str) -> dict:
    return {"partida": partida, "elemento": elemento, "material": material, "cantidad": cantidad, "unidad": unidad,
            "base": base}


def _area_viga(seccion: dict) -> tuple[float, str]:
    """Area de la seccion: la del programa si viene; si no, por partes desde las medidas."""
    if seccion["propiedades"]:
        return seccion["propiedades"]["area"], "area del programa"
    if seccion["medidas"]:
        return area_viga_i(seccion["medidas"]), "area por partes"
    raise ValueError("la seccion de viga '%s' no trae ni propiedades ni medidas" % seccion["nombre"])


def _superestructura(puente: dict, partidas: list, no_computado: list) -> None:
    vigas = {v["nombre"]: v for v in puente["secciones"]["vigas"]}
    tableros = {t["nombre"]: t for t in puente["secciones"]["tableros"]}
    for luz in puente["luces"]:
        t, largo = tableros[luz["tablero"]], luz["longitud"]
        donde = "%s (%g m)" % (luz["nombre"], largo)
        if luz.get("seccion_variable"):
            no_computado.append({"elemento": "losa y vigas de " + luz["nombre"],
                                 "motivo": "el tablero varia a lo largo de la luz y la foto solo trae el de partida"})
            continue
        if None in (t["ancho_total"], t["espesor_losa"]):
            no_computado.append({"elemento": "losa de " + luz["nombre"], "motivo": "el tablero no trae ancho o espesor de losa"})
        else:
            partidas.append(_partida("Hormigon de losa", donde, t["material_losa"],
                                     t["ancho_total"] * t["espesor_losa"] * largo, "m3",
                                     "%g m x %g m x %g m" % (t["ancho_total"], t["espesor_losa"], largo)))
        if t["tipo"] == "vigas-i-prefabricadas" and t["vigas"]:
            for nombre in sorted(set(t["vigas"])):
                n, (area, origen) = t["vigas"].count(nombre), _area_viga(vigas[nombre])
                partidas.append(_partida("Hormigon de vigas", "%s, seccion %s" % (donde, nombre), vigas[nombre]["material"],
                                         n * area * largo, "m3", "%d vigas x %.6f m2 (%s) x %g m" % (n, area, origen, largo)))
        elif t["tipo"] == "vigas-t" and None not in (t["canto_total"], t["espesor_losa"], t["n_vigas"]) and t.get("alma"):
            alto = t["canto_total"] - t["espesor_losa"]
            ancho = 2 * t["alma"]["exterior"] + (t["n_vigas"] - 2) * t["alma"]["interior"]
            partidas.append(_partida("Hormigon de vigas", "%s, almas bajo la losa" % donde,
                                     t.get("material_vigas") or t["material_losa"], ancho * alto * largo, "m3",
                                     "(2 x %g + %d x %g) m x %g m x %g m" % (
                                         t["alma"]["exterior"], t["n_vigas"] - 2, t["alma"]["interior"], alto, largo)))
        else:
            no_computado.append({"elemento": "vigas de " + luz["nombre"],
                                 "motivo": "el tablero '%s' (%s) no trae las medidas de sus vigas" % (t["nombre"], t["tipo"])})


def _tendones(puente: dict, partidas: list, no_computado: list) -> None:
    for t in puente["tendones"]:
        partidas.append(_partida("Tendones, longitud", t["nombre"], t["material"], t["longitud"], "m",
                                 "suma de los tramos del perfil tabulado"))
        if t["area"] is None:
            no_computado.append({"elemento": "acero del tendon " + t["nombre"], "motivo": "el tendon no trae area"})
        else:
            partidas.append(_partida("Tendones, acero", t["nombre"], t["material"], t["longitud"] * t["area"], "m3",
                                     "%.6f m x %.6f m2" % (t["longitud"], t["area"])))


def computar(puente: dict) -> dict:
    """Partidas, totales por material y lo que no se pudo computar. Exige un puente.json valido."""
    r = validar(puente)
    if not r.valido:
        raise ValueError("el puente.json no es valido: " + "; ".join(r.errores[:5]))
    partidas: list = []
    no_computado: list = []
    _superestructura(puente, partidas, no_computado)
    _tendones(puente, partidas, no_computado)
    if puente["diafragmas"]:
        no_computado.append({"elemento": "%d diafragmas" % len(puente["diafragmas"]),
                             "motivo": "el contrato no trae el alto ni el ancho del diafragma"})
    if puente["pilas"] or puente["estribos"]:
        no_computado.append({"elemento": "subestructura (estribos y pilas)",
                             "motivo": "el contrato trae nombres de seccion y cotas, no las medidas de las secciones"})
    pesos = {m["nombre"]: m["peso_especifico"] for m in puente["materiales"]}
    por_material: dict = {}
    for p in partidas:
        if p["unidad"] == "m3":
            por_material[p["material"]] = por_material.get(p["material"], 0.0) + p["cantidad"]
    totales = []
    for material, volumen in sorted(por_material.items(), key=lambda x: str(x[0])):
        peso = pesos.get(material)
        con_peso = peso is not None and peso > 0
        totales.append({"material": material, "volumen_m3": volumen, "peso_especifico_kN_m3": peso,
                        "peso_kN": volumen * peso if con_peso else None,
                        "masa_t": volumen * peso / GRAVEDAD if con_peso else None})
    hormigon = [p for p in partidas if p["partida"].startswith("Hormigon")]
    peso_hormigon = [p["cantidad"] * pesos[p["material"]] for p in hormigon if pesos.get(p["material"])]
    return {"id": puente["id"], "huella_modelo": (puente["origen"]["huella"] or {}).get("valor"),
            "partidas": partidas, "por_material": totales,
            "resumen": {"hormigon_m3": sum(p["cantidad"] for p in hormigon),
                        "peso_hormigon_kN": sum(peso_hormigon) if len(peso_hormigon) == len(hormigon) else None,
                        "tendones_m": sum(t["longitud"] for t in puente["tendones"]),
                        "numero_tendones": len(puente["tendones"])},
            "no_computado": no_computado}


def a_csv(computo: dict) -> str:
    """Partidas en CSV con ';' y coma decimal, como lo abre Excel en espanol."""
    def celda(v) -> str:
        if isinstance(v, float):
            return ("%.6f" % v).replace(".", ",")
        return "" if v is None else str(v).replace(";", ",")
    filas = ["partida;elemento;material;cantidad;unidad;base"]
    filas += [";".join(celda(p[k]) for k in ("partida", "elemento", "material", "cantidad", "unidad", "base"))
              for p in computo["partidas"]]
    return "\n".join(filas) + "\n"
