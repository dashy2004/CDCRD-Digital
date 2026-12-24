"""Validacion de un puente.json: forma (esquema) y coherencia (referencias, sumas, estaciones).

validar() devuelve errores y avisos. Un error es algo que haria fallar a quien consume la foto; un aviso es
algo que conviene mirar y no impide usarla.
"""
from __future__ import annotations

import hashlib
import json
import math
import os
import time
from dataclasses import dataclass
from typing import Any

from .esquema import comprobar

TOL = 1e-6                       # m, para estaciones y sumas de longitudes
TOL_AREA = 5e-3                  # medidas de la viga frente al area que da el programa


@dataclass(frozen=True)
class Resultado:
    errores: tuple[str, ...]
    avisos: tuple[str, ...]

    @property
    def valido(self) -> bool:
        return not self.errores


def cargar(ruta: str) -> dict:
    with open(ruta, "r", encoding="utf-8") as f:
        dato = json.load(f)
    if not isinstance(dato, dict):
        raise ValueError("%s no contiene un objeto JSON" % ruta)
    return dato


def huella_de(ruta: str) -> dict:
    """Huella del archivo del modelo, con la forma de origen.huella."""
    h = hashlib.sha256()
    with open(ruta, "rb") as f:
        for trozo in iter(lambda: f.read(1 << 20), b""):
            h.update(trozo)
    s = os.stat(ruta)
    return {"algoritmo": "sha256", "valor": h.hexdigest(), "bytes": s.st_size,
            "modificado": time.strftime("%Y-%m-%dT%H:%M:%S", time.localtime(s.st_mtime))}


def foto_al_dia(puente: dict, ruta_modelo: str | None = None) -> tuple[bool, str]:
    """¿El modelo sigue siendo el de la foto? Compara la huella guardada con la del archivo."""
    guardada = puente["origen"].get("huella")
    ruta = ruta_modelo or puente["origen"].get("ruta")
    if not guardada or not ruta:
        return False, "la foto no trae huella o ruta del modelo"
    if not os.path.exists(ruta):
        return False, "no existe el modelo %s" % ruta
    actual = huella_de(ruta)
    if actual["valor"] != guardada["valor"]:
        return False, "el modelo cambio despues de la foto (modificado %s; la foto es de %s)" % (
            actual["modificado"], guardada["modificado"])
    return True, "el modelo es el de la foto"


def area_viga_i(m: dict) -> float:
    """Area por partes de la viga I descrita en secciones.vigas[].medidas."""
    alma = m["espesor_alma"]
    return (m["ancho_ala"] * m["espesor_ala"] + m["ancho_bulbo"] * m["espesor_bulbo"]
            + alma * (m["canto"] - m["espesor_ala"] - m["espesor_bulbo"])
            + (m["ancho_ala"] - alma) / 2 * m["cartela_superior"] + (m["ancho_bulbo"] - alma) / 2 * m["cartela_inferior"])


def longitud_perfil(perfil: list[dict]) -> float:
    return sum(math.dist((a["x"], a["y"], a["z"]), (b["x"], b["y"], b["z"])) for a, b in zip(perfil, perfil[1:]))


def validar(puente: Any) -> Resultado:
    errores = comprobar(puente)
    if errores:                          # sin la forma correcta no tiene sentido mirar la coherencia
        return Resultado(tuple(errores), ())
    errores, avisos = [], []
    _unicos(puente, errores)
    luces = _luces(puente, errores)
    _secciones(puente, errores, avisos)
    _subestructura(puente, luces, errores)
    _tendones(puente, errores, avisos)
    _cargas_y_casos(puente, luces, errores)
    _resultados(puente, errores)
    _eje_de_civil3d(puente, errores)
    _terreno(puente, errores)
    if puente["origen"]["programa"] == "CSiBridge" and puente["origen"]["huella"] is None:
        errores.append("origen.huella: una foto de CSiBridge debe traer la huella del modelo")
    for n in puente["no_leido"]:
        avisos.append("no leido: %s (%s)" % (n["campo"], n["motivo"]))
    return Resultado(tuple(errores), tuple(avisos))


def _nombres(lista: list, clave: str = "nombre") -> list:
    return [x[clave] for x in lista]


def _unicos(p: dict, errores: list) -> None:
    for donde, lista in (("luces", p["luces"]), ("materiales", p["materiales"]), ("secciones.vigas", p["secciones"]["vigas"]),
                         ("secciones.tableros", p["secciones"]["tableros"]), ("apoyos", p["apoyos"]),
                         ("tendones", p["tendones"]), ("patrones", p["patrones"]), ("casos", p["casos"]),
                         ("combinaciones", p["combinaciones"])):
        nombres = _nombres(lista)
        repetidos = sorted({n for n in nombres if nombres.count(n) > 1})
        if repetidos:
            errores.append("%s: nombres repetidos: %s" % (donde, ", ".join(repetidos)))


def _luces(p: dict, errores: list) -> dict:
    eje, tableros = p["eje"], set(_nombres(p["secciones"]["tableros"]))
    anterior = None
    for i, luz in enumerate(p["luces"]):
        donde = "luces[%d]" % i
        if abs(luz["estacion_final"] - luz["estacion_inicial"] - luz["longitud"]) > TOL:
            errores.append("%s: la longitud %g no es la diferencia de estaciones (%g)" % (
                donde, luz["longitud"], luz["estacion_final"] - luz["estacion_inicial"]))
        if anterior is not None and abs(luz["estacion_inicial"] - anterior) > TOL:
            errores.append("%s: empieza en %g y la luz anterior termina en %g" % (donde, luz["estacion_inicial"], anterior))
        if luz["tablero"] not in tableros:
            errores.append("%s: el tablero '%s' no esta en secciones.tableros" % (donde, luz["tablero"]))
        anterior = luz["estacion_final"]
    if p["luces"][0]["estacion_inicial"] < eje["estacion_inicial"] - TOL or anterior > eje["estacion_final"] + TOL:
        errores.append("luces: van de %g a %g y el eje de %g a %g" % (
            p["luces"][0]["estacion_inicial"], anterior, eje["estacion_inicial"], eje["estacion_final"]))
    return {luz["nombre"]: luz for luz in p["luces"]}


def _secciones(p: dict, errores: list, avisos: list) -> None:
    materiales, vigas = set(_nombres(p["materiales"])), set(_nombres(p["secciones"]["vigas"]))
    for i, v in enumerate(p["secciones"]["vigas"]):
        donde = "secciones.vigas[%d]" % i
        if v["material"] is not None and v["material"] not in materiales:
            errores.append("%s: el material '%s' no esta en materiales" % (donde, v["material"]))
        m, props = v["medidas"], v["propiedades"]
        if m:
            if m["espesor_alma"] >= min(m["ancho_ala"], m["ancho_bulbo"]):
                errores.append("%s: el alma no cabe en el ala o en el bulbo" % donde)
            if m["espesor_ala"] + m["cartela_superior"] + m["cartela_inferior"] + m["espesor_bulbo"] >= m["canto"]:
                errores.append("%s: ala, cartelas y bulbo no caben en el canto" % donde)
            elif props and abs(area_viga_i(m) / props["area"] - 1) > TOL_AREA:
                avisos.append("%s: el area por partes (%.5f m2) no coincide con la del programa (%.5f m2)" % (
                    donde, area_viga_i(m), props["area"]))
    for i, t in enumerate(p["secciones"]["tableros"]):
        donde = "secciones.tableros[%d]" % i
        for clave in ("material_losa", "material_vigas"):
            if t.get(clave) is not None and t[clave] not in materiales:
                errores.append("%s: el material '%s' no esta en materiales" % (donde, t[clave]))
        n, sep, en = t["n_vigas"], t["separaciones"], t["vigas"]
        if n is not None and sep is not None and len(sep) != n - 1:
            errores.append("%s: %d vigas piden %d separaciones y hay %d" % (donde, n, n - 1, len(sep)))
        if n is not None and en is not None and len(en) != n:
            errores.append("%s: %d vigas y %d secciones de viga" % (donde, n, len(en)))
        for s in sorted(set(en or ()) - vigas):
            errores.append("%s: la seccion de viga '%s' no esta en secciones.vigas" % (donde, s))
        completo = None not in (t["ancho_total"], sep, t["voladizo_izquierdo"], t["voladizo_derecho"])
        if t["tipo"] == "vigas-i-prefabricadas" and completo:
            suma = t["voladizo_izquierdo"] + sum(sep) + t["voladizo_derecho"]
            if abs(suma - t["ancho_total"]) > TOL:
                errores.append("%s: voladizos y separaciones suman %g m y el ancho es %g m" % (donde, suma, t["ancho_total"]))


def _subestructura(p: dict, luces: dict, errores: list) -> None:
    apoyos = set(_nombres(p["apoyos"]))
    inicio, fin = p["luces"][0]["estacion_inicial"], p["luces"][-1]["estacion_final"]
    for lado, estacion in (("inicio", inicio), ("fin", fin)):
        de_este_lado = [e for e in p["estribos"] if e["lado"] == lado]
        if len(de_este_lado) > 1:
            errores.append("estribos: hay %d en el lado '%s'" % (len(de_este_lado), lado))
        for e in de_este_lado:
            if abs(e["estacion"] - estacion) > TOL:
                errores.append("estribos: el de %s esta en %g y el puente %s en %g" % (
                    lado, e["estacion"], "empieza" if lado == "inicio" else "termina", estacion))
    for donde, lista in (("estribos", p["estribos"]), ("pilas", p["pilas"])):
        for i, x in enumerate(lista):
            if x["apoyo"] is not None and x["apoyo"] not in apoyos:
                errores.append("%s[%d]: el apoyo '%s' no esta en apoyos" % (donde, i, x["apoyo"]))
            if None not in (x["cota_apoyo"], x["cota_cabezal"]) and x["cota_cabezal"] > x["cota_apoyo"] + TOL:
                errores.append("%s[%d]: la cota del cabezal (%g) queda por encima del apoyo (%g)" % (
                    donde, i, x["cota_cabezal"], x["cota_apoyo"]))
    if len(p["pilas"]) != len(p["luces"]) - 1:
        errores.append("pilas: %d luces piden %d pilas y hay %d" % (len(p["luces"]), len(p["luces"]) - 1, len(p["pilas"])))
    for i, pila in enumerate(p["pilas"]):
        luz = luces.get(pila["luz_anterior"])
        if luz is None:
            errores.append("pilas[%d]: la luz '%s' no existe" % (i, pila["luz_anterior"]))
        elif abs(pila["estacion"] - luz["estacion_final"]) > TOL:
            errores.append("pilas[%d]: esta en %g y la luz '%s' termina en %g" % (
                i, pila["estacion"], luz["nombre"], luz["estacion_final"]))
    for i, d in enumerate(p["diafragmas"]):
        luz = luces.get(d["luz"])
        if luz is None:
            errores.append("diafragmas[%d]: la luz '%s' no existe" % (i, d["luz"]))
        elif not 0 < d["distancia"] < luz["longitud"] or abs(luz["estacion_inicial"] + d["distancia"] - d["estacion"]) > TOL:
            errores.append("diafragmas[%d]: distancia %g y estacion %g no cuadran con la luz '%s'" % (
                i, d["distancia"], d["estacion"], luz["nombre"]))


def _tendones(p: dict, errores: list, avisos: list) -> None:
    materiales, patrones = set(_nombres(p["materiales"])), set(_nombres(p["patrones"]))
    vigas = [t["n_vigas"] for t in p["secciones"]["tableros"] if t["n_vigas"] is not None]
    for i, t in enumerate(p["tendones"]):
        donde = "tendones[%d] '%s'" % (i, t["nombre"])
        if t["material"] is not None and t["material"] not in materiales:
            errores.append("%s: el material '%s' no esta en materiales" % (donde, t["material"]))
        if t["viga"] is not None and vigas and t["viga"] > max(vigas):
            errores.append("%s: esta en la viga %d y el tablero tiene %d" % (donde, t["viga"], max(vigas)))
        distancias = [q["distancia_cable"] for q in t["perfil"]]
        if any(b <= a for a, b in zip(distancias, distancias[1:])):
            errores.append("%s: las distancias del perfil no crecen" % donde)
        largo = longitud_perfil(t["perfil"])
        if abs(largo - t["longitud"]) > 1e-6 * max(1.0, largo):
            errores.append("%s: longitud %.6f y el perfil mide %.6f" % (donde, t["longitud"], largo))
        for c in t["cargas"]:
            if c["patron"] not in patrones:
                errores.append("%s: el patron '%s' no esta en patrones" % (donde, c["patron"]))
        if not t["cargas"]:
            avisos.append("%s: sin carga de tesado" % donde)


def _cargas_y_casos(p: dict, luces: dict, errores: list) -> None:
    patrones = set(_nombres(p["patrones"]))
    inicio, fin = p["luces"][0]["estacion_inicial"], p["luces"][-1]["estacion_final"]
    for i, c in enumerate(p["cargas"]):
        if c["patron"] not in patrones:
            errores.append("cargas[%d]: el patron '%s' no esta en patrones" % (i, c["patron"]))
        if not inicio - TOL <= c["estacion_inicial"] < c["estacion_final"] <= fin + TOL:
            errores.append("cargas[%d]: va de %g a %g y el puente de %g a %g" % (
                i, c["estacion_inicial"], c["estacion_final"], inicio, fin))
    casos, combos = set(_nombres(p["casos"])), set(_nombres(p["combinaciones"]))
    for i, c in enumerate(p["combinaciones"]):
        for t in c["terminos"]:
            if t["nombre"] not in (combos if t["es_combinacion"] else casos):
                errores.append("combinaciones[%d] '%s': '%s' no es %s definido" % (
                    i, c["nombre"], t["nombre"], "una combinacion" if t["es_combinacion"] else "un caso"))


def _eje_de_civil3d(p: dict, errores: list) -> None:
    """eje.eje_puente trae su propio esquema; aqui solo que sea ese formato y que cuadre con la foto."""
    doc = p["eje"].get("eje_puente")
    if doc is None:
        return
    if doc.get("formato") != "eje-puente" or doc.get("version") != "1.0":
        errores.append("eje.eje_puente: no es un documento eje-puente 1.0")
        return
    inicio = (doc.get("planta") or {}).get("estacion_inicial")
    if isinstance(inicio, (int, float)) and abs(inicio - p["eje"]["estacion_inicial"]) > TOL:
        errores.append("eje.eje_puente: su planta empieza en %g y el eje de la foto en %g" % (inicio, p["eje"]["estacion_inicial"]))
    apoyos = [a.get("estacion") for a in doc.get("apoyos") or ()]
    if apoyos:
        de_la_foto = [p["luces"][0]["estacion_inicial"]] + [luz["estacion_final"] for luz in p["luces"]]
        if len(apoyos) != len(de_la_foto) or any(abs(a - b) > TOL for a, b in zip(apoyos, de_la_foto)):
            errores.append("eje.eje_puente: sus apoyos estan en %s y las luces de la foto dan %s" % (apoyos, de_la_foto))


def _terreno(p: dict, errores: list) -> None:
    t = p.get("terreno")
    if t is None:
        return
    estaciones = [q["estacion"] for q in t["perfil_eje"]]
    if any(b <= a for a, b in zip(estaciones, estaciones[1:])):
        errores.append("terreno.perfil_eje: las estaciones no crecen")
    nombres = _nombres(t["cortes"])
    repetidos = sorted({n for n in nombres if nombres.count(n) > 1})
    if repetidos:
        errores.append("terreno.cortes: nombres repetidos: %s" % ", ".join(repetidos))
    eje = p["eje"]
    for i, c in enumerate(t["cortes"]):
        if not eje["estacion_inicial"] - TOL <= c["estacion"] <= eje["estacion_final"] + TOL:
            errores.append("terreno.cortes[%d] '%s': esta en %g y el eje va de %g a %g" % (
                i, c["nombre"], c["estacion"], eje["estacion_inicial"], eje["estacion_final"]))
        us = [q["u"] for q in c["puntos"]]
        if any(b <= a for a, b in zip(us, us[1:])):
            errores.append("terreno.cortes[%d] '%s': los puntos no van de izquierda a derecha" % (i, c["nombre"]))


def _resultados(p: dict, errores: list) -> None:
    r = p["resultados"]
    if r is None:
        return
    conocidos = set(_nombres(p["casos"])) | set(_nombres(p["combinaciones"]))
    analizados = {c["nombre"] for c in p["casos"] if c["analizado"]} | set(_nombres(p["combinaciones"]))
    cortes = {c["indice"]: c["estacion"] for c in r["cortes"]}
    if len(cortes) != len(r["cortes"]):
        errores.append("resultados.cortes: indices repetidos")
    for clave in ("reacciones_base", "fuerzas_tablero", "tensiones", "fuerzas_viga"):
        for nombre in sorted({f["caso"] for f in r.get(clave, ())}):
            if nombre not in conocidos:
                errores.append("resultados.%s: '%s' no es un caso ni una combinacion" % (clave, nombre))
            elif nombre not in analizados:
                errores.append("resultados.%s: el caso '%s' figura como no analizado" % (clave, nombre))
    for i, f in enumerate(r["fuerzas_tablero"]):
        if f["corte"] not in cortes:
            errores.append("resultados.fuerzas_tablero[%d]: el corte %d no esta en cortes" % (i, f["corte"]))
        elif abs(cortes[f["corte"]] - f["estacion"]) > TOL:
            errores.append("resultados.fuerzas_tablero[%d]: estacion %g y el corte %d esta en %g" % (
                i, f["estacion"], f["corte"], cortes[f["corte"]]))
