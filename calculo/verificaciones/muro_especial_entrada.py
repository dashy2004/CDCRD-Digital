# -*- coding: utf-8 -*-
"""Lectura y validacion de la entrada de verificacion_muro_especial. Sin calculo normativo.

Devuelve un diccionario plano en las unidades de la entrada (kN, m, MPa, mm2). Un dato
opcional ausente queda en None y el chequeo que lo necesita responde INCOMPLETO. Un dato
presente pero invalido detiene la lectura con EntradaInvalida (muro_especial_lectura.py).
Alas, acero concentrado, cotas, combinaciones y nivel se leen en muro_especial_entrada_seccion.py.
"""

from muro_especial_coherencia import incoherencia
from muro_especial_entrada_seccion import cuantia_de_barras, leer_cotas_y_nivel, leer_seccion
from muro_especial_lectura import (CLAVES, EntradaInvalida, capas, claves, lista, logico, numero, seccion, texto)

__all__ = ["EntradaInvalida", "leer"]


def _conjunto(cortante):
    """Otros segmentos verticales que comparten la fuerza lateral (18.10.4.4)."""
    bruto = seccion(cortante, "conjunto")
    if bruto is None:
        return None
    otros = lista(bruto, "otros", "otros")
    if not otros:
        raise EntradaInvalida("conjunto.otros debe ser una lista con al menos un segmento")
    leidos = [{"id": otro.get("id"),
               **{k: numero(otro, k, obligatorio=True) for k in ("lw", "bw", "hw")},
               "rho_t": numero(otro, "rho_t", "no_negativo", obligatorio=True),
               "Pu_min": numero(otro, "Pu_min", "libre")} for otro in otros]
    return {"Ve_total": numero(bruto, "Ve_total", "no_negativo", obligatorio=True), "otros": leidos}


def _elemento(padre):
    elemento = seccion(padre, "elemento")
    return None if elemento is None else {
        **{k: numero(elemento, k) for k in ("l_be", "b", "bc1", "bc2", "s", "hx", "db_long", "ancho_en_ala")},
        **{k: numero(elemento, k, "no_negativo") for k in ("Ash1_mm2", "Ash2_mm2", "extension_vertical")}}


def _sin_elemento(padre):
    sin = seccion(padre, "sin_elemento")
    return None if sin is None else {
        "ganchos_o_estribos_U": logico(sin, "ganchos_o_estribos_U"),
        "zona_critica": logico(sin, "zona_critica"),
        "rho_borde": numero(sin, "rho_borde", "no_negativo"),
        "longitud_estribada": numero(sin, "longitud_estribada", "no_negativo"),
        **{k: numero(sin, k) for k in ("s_borde", "hx", "db_long")}}


def _borde(e, v):
    borde = seccion(e, "borde") or {}
    v["metodo"] = texto(borde, "metodo")
    if v["metodo"] not in (None, "desplazamiento", "esfuerzo"):
        raise EntradaInvalida("borde.metodo debe ser \"desplazamiento\" o \"esfuerzo\"")
    v["delta_u"] = numero(borde, "delta_u", "no_negativo")
    v["c"], v["fuente_c"] = numero(borde, "c"), texto(borde, "fuente_c")
    armado = seccion(borde, "armado_para_c")
    v["armado_para_c"] = None if armado is None else {
        "As_extremo_mm2": numero(armado, "As_extremo_mm2", "no_negativo", obligatorio=True),
        "d_extremo": numero(armado, "d_extremo", obligatorio=True)}
    v["elemento"], v["sin_elemento"] = _elemento(borde), _sin_elemento(borde)
    extremos = {n: seccion(borde, "extremo_%d" % n) for n in (1, 2)}
    v["extremos"] = None
    if extremos[1] is not None or extremos[2] is not None:
        if v["elemento"] is not None or v["sin_elemento"] is not None:
            raise EntradaInvalida("declare borde.elemento y borde.sin_elemento (los dos extremos iguales) o "
                                  "borde.extremo_1 y borde.extremo_2, no las dos formas")
        v["extremos"] = {n: {"elemento": _elemento(extremos[n] or {}), "sin_elemento": _sin_elemento(extremos[n] or {})}
                         for n in (1, 2)}


def _refuerzo(e, v):
    """Cuantias declaradas y calculadas con barra, separacion, capas y espesor; la barra puede cambiar por direccion."""
    refuerzo = seccion(e, "refuerzo") or {}
    for clave in ("rho_l", "rho_t"):
        v[clave + "_dato"] = numero(refuerzo, clave, "no_negativo")
    v["rho_extremo"] = numero(refuerzo, "rho_extremo", "no_negativo")
    for clave in ("s_l", "s_t"):
        v[clave] = numero(refuerzo, clave)
    comun = numero(refuerzo, "db")
    v["capas"] = capas(refuerzo, "refuerzo")
    for sentido in ("l", "t"):
        propia = numero(refuerzo, "db_" + sentido)
        v["db_" + sentido] = comun if propia is None else propia
        v["rho_%s_calc" % sentido] = cuantia_de_barras(v["db_" + sentido], v["s_" + sentido], v["capas"], v["bw"])
        dato = v["rho_%s_dato" % sentido]
        v["rho_" + sentido] = v["rho_%s_calc" % sentido] if dato is None else dato
    diametros = [d for d in (v["db_l"], v["db_t"]) if d is not None]
    v["db"] = max(diametros) if len(diametros) == 2 else None        # la barra distribuida mayor


def leer(e):
    """Valida la entrada y la aplana. Lanza EntradaInvalida con el dato que falla."""
    if not isinstance(e, dict):
        raise EntradaInvalida("la entrada debe ser un objeto JSON")
    claves(e, "")
    v = {}
    alcance = seccion(e, "alcance") or {}
    for clave in sorted(CLAVES["alcance"]):
        v[clave] = logico(alcance, clave)

    muro = seccion(e, "muro", obligatoria=True)
    for clave in ("lw", "bw", "hw"):
        v[clave] = numero(muro, clave, obligatorio=True)
    for clave in ("hw_muro", "lw_muro", "hwcs", "hn", "hu"):
        v[clave] = numero(muro, clave)
    if (v["hw_muro"] is None) != (v["lw_muro"] is None):
        raise EntradaInvalida("hw_muro y lw_muro van juntos: son la altura y la longitud del muro entero")
    if v["hw_muro"] is not None and (v["hw_muro"] < v["hw"] or v["lw_muro"] < v["lw"]):
        raise EntradaInvalida("el muro entero (hw_muro, lw_muro) no puede ser menor que el segmento (hw, lw)")
    if v["bw"] > v["lw"]:
        raise EntradaInvalida("bw es mayor que lw: el espesor no puede superar la longitud")

    materiales = seccion(e, "materiales", obligatoria=True)
    for clave in ("fc", "fy", "fyt"):
        v[clave] = numero(materiales, clave, obligatorio=True)
    lam = numero(materiales, "lambda")
    v["lambda"] = 1.0 if lam is None else lam
    _refuerzo(e, v)

    cortante = seccion(e, "cortante") or {}
    v["analisis"] = texto(cortante, "analisis")
    if v["analisis"] not in (None, "lineal", "no_lineal"):
        raise EntradaInvalida("cortante.analisis debe ser \"lineal\" o \"no_lineal\"")
    for clave in ("VuEh", "Vu_no_sismico", "Ve_no_lineal"):
        v[clave] = numero(cortante, clave, "libre" if clave == "Vu_no_sismico" else "no_negativo")
    v["omega_v_dato"], v["omega_0"] = numero(cortante, "omega_v"), numero(cortante, "omega_0")
    v["fuente_omega_v"], v["fuente_Mn"] = texto(cortante, "fuente_omega_v"), texto(cortante, "fuente_Mn")
    v["fuente_Ve"] = texto(cortante, "fuente_Ve")
    v["vn_menor"] = logico(cortante, "Vn_menor_que_cortante_de_Mn")
    if v["omega_v_dato"] is not None and v["omega_0"] is not None:
        raise EntradaInvalida("declare cortante.omega_v o cortante.omega_0, no los dos")
    v["conjunto"] = _conjunto(cortante)

    critica = seccion(e, "seccion_critica") or {}
    v["Mu"], v["Vu"] = numero(critica, "Mu", "no_negativo"), numero(critica, "Vu")
    v["Pu"], v["Pu_min"] = numero(critica, "Pu", "libre"), numero(critica, "Pu_min", "libre")
    if v["Pu"] is not None and v["Pu_min"] is not None and v["Pu_min"] > v["Pu"]:
        raise EntradaInvalida("Pu_min no puede ser mayor que Pu (compresion positiva)")

    _borde(e, v)
    leer_seccion(e, v)
    leer_cotas_y_nivel(e, muro, critica, v)
    flexo = seccion(e, "flexocompresion")
    v["dc"] = None if flexo is None else numero(flexo, "dc", "no_negativo")
    v["fuente_dc"] = None if flexo is None else texto(flexo, "fuente")
    motivo = incoherencia(v)
    if motivo:
        raise EntradaInvalida(motivo)
    return v
