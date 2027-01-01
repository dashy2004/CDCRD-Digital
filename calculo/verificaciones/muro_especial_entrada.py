# -*- coding: utf-8 -*-
"""Lectura y validacion de la entrada de verificacion_muro_especial. Sin calculo normativo.

Devuelve un diccionario plano en las unidades de la entrada (kN, m, MPa, mm2). Un dato
opcional ausente queda en None y el chequeo que lo necesita responde INCOMPLETO. Un dato
presente pero invalido (texto, logico donde va un numero, no finito, negativo donde no
cabe, fuera de rango o clave desconocida) detiene la lectura con EntradaInvalida.
"""

import math

from muro_especial_coherencia import incoherencia

# Limites de cordura, no de norma: detectan mm, cm, kg/cm2, porcentajes y N.
RANGOS = {
    "lw": (0.3, 100.0), "bw": (0.08, 3.0), "hw": (0.3, 1000.0), "hw_muro": (0.3, 1000.0),
    "lw_muro": (0.3, 300.0), "hwcs": (0.3, 1000.0), "hn": (1.0, 1000.0), "hu": (0.3, 50.0),
    "fc": (10.0, 150.0), "fy": (200.0, 690.0), "fyt": (200.0, 690.0), "lambda": (0.75, 1.0),
    "rho_l": (0.0, 0.06), "rho_t": (0.0, 0.06), "rho_extremo": (0.0, 0.08), "rho_borde": (0.0, 0.08),
    "s_l": (0.03, 2.0), "s_t": (0.03, 2.0), "db": (0.005, 0.06), "db_long": (0.005, 0.06),
    "omega_v": (1.0, 5.0), "omega_0": (1.0, 5.0), "delta_u": (0.0, 20.0), "c": (0.005, 100.0),
    "d_extremo": (0.01, 50.0), "As_extremo_mm2": (0.0, 1e6),
    "l_be": (0.05, 50.0), "b": (0.08, 10.0), "bc1": (0.03, 50.0), "bc2": (0.03, 10.0),
    "s": (0.03, 1.0), "hx": (0.03, 2.0), "Ash1_mm2": (0.0, 1e5), "Ash2_mm2": (0.0, 1e5),
    "extension_vertical": (0.0, 1000.0), "s_borde": (0.03, 1.0), "longitud_estribada": (0.0, 50.0),
    "dc": (0.0, 100.0),
}
RANGO_CARGA = (-1e7, 1e7)        # kN y kN m
CLAVES = {
    "": {"id", "alcance", "muro", "materiales", "refuerzo", "cortante", "seccion_critica", "borde",
         "flexocompresion"},
    "alcance": {"vaciado_en_sitio", "seccion_rectangular", "vigas_de_acople", "continuo_base_a_tope",
                "seccion_critica_unica"},
    "muro": {"lw", "bw", "hw", "hw_muro", "lw_muro", "hwcs", "hn", "hu"},
    "materiales": {"fc", "fy", "fyt", "lambda"},
    "refuerzo": {"rho_l", "rho_t", "s_l", "s_t", "capas", "db", "rho_extremo"},
    "cortante": {"analisis", "VuEh", "Vu_no_sismico", "Ve_no_lineal", "fuente_Ve", "omega_v", "fuente_omega_v",
                 "omega_0", "Vn_menor_que_cortante_de_Mn", "fuente_Mn", "conjunto"},
    "conjunto": {"Ve_total", "otros"},
    "otros": {"id", "lw", "bw", "hw", "rho_t", "Pu_min"},
    "seccion_critica": {"Mu", "Vu", "Pu", "Pu_min"},
    "borde": {"metodo", "delta_u", "c", "fuente_c", "armado_para_c", "elemento", "sin_elemento"},
    "armado_para_c": {"As_extremo_mm2", "d_extremo"},
    "elemento": {"l_be", "b", "bc1", "bc2", "s", "hx", "db_long", "Ash1_mm2", "Ash2_mm2",
                 "extension_vertical"},
    "sin_elemento": {"ganchos_o_estribos_U", "rho_borde", "s_borde", "hx", "db_long", "zona_critica",
                     "longitud_estribada"},
    "flexocompresion": {"dc", "fuente"},
}


class EntradaInvalida(ValueError):
    """Dato presente pero imposible de usar."""


def numero(seccion, clave, signo="positivo", obligatorio=False):
    """Numero finito de la entrada, o None si falta. `signo`: positivo, no_negativo o libre."""
    valor = seccion.get(clave)
    if valor is None:
        if obligatorio:
            raise EntradaInvalida("falta " + clave)
        return None
    try:
        leido = math.nan if isinstance(valor, (bool, str)) else float(valor)
    except (TypeError, ValueError, OverflowError):
        leido = math.nan
    if not math.isfinite(leido):
        raise EntradaInvalida(clave + " no es un numero finito")
    if signo == "positivo" and leido <= 0:
        raise EntradaInvalida(clave + " debe ser mayor que cero")
    if signo == "no_negativo" and leido < 0:
        raise EntradaInvalida(clave + " no puede ser negativo")
    menor, mayor = RANGOS.get(clave, RANGO_CARGA)
    if not menor <= leido <= mayor:
        raise EntradaInvalida("%s = %g esta fuera de %g a %g: revise las unidades (kN, m, MPa, mm2; "
                              "cuantias como razon, no en porcentaje)" % (clave, leido, menor, mayor))
    return leido


def logico(seccion, clave):
    """True, False o None (desconocido). Cualquier otra cosa es un error."""
    valor = seccion.get(clave)
    if valor is not None and not isinstance(valor, bool):
        raise EntradaInvalida(clave + " debe ser true, false o null")
    return valor


def texto(seccion, clave):
    """Texto no vacio o None."""
    valor = seccion.get(clave)
    if valor is None:
        return None
    if not isinstance(valor, str):
        raise EntradaInvalida(clave + " debe ser un texto")
    return valor.strip() or None


def seccion(padre, clave, obligatoria=False):
    """Objeto JSON hijo con claves conocidas; {} si falta y no es obligatorio."""
    hijo = padre.get(clave)
    if hijo is None:
        if obligatoria:
            raise EntradaInvalida("falta " + clave + " o no es un objeto JSON")
        return None
    if not isinstance(hijo, dict):
        raise EntradaInvalida(clave + " debe ser un objeto JSON")
    _claves(hijo, clave)
    return hijo


def _claves(objeto, nombre):
    sobran = sorted(set(objeto) - CLAVES[nombre])
    if sobran:
        raise EntradaInvalida("clave desconocida en %s: %s" % (nombre or "la entrada", ", ".join(sobran)))


def _conjunto(cortante):
    """Otros segmentos verticales que comparten la fuerza lateral (18.10.4.4)."""
    bruto = seccion(cortante, "conjunto")
    if bruto is None:
        return None
    otros = bruto.get("otros")
    if not isinstance(otros, list) or not otros:
        raise EntradaInvalida("conjunto.otros debe ser una lista con al menos un segmento")
    leidos = []
    for otro in otros:
        if not isinstance(otro, dict):
            raise EntradaInvalida("cada segmento de conjunto.otros debe ser un objeto JSON")
        _claves(otro, "otros")
        leidos.append({"id": otro.get("id"),
                       **{k: numero(otro, k, obligatorio=True) for k in ("lw", "bw", "hw")},
                       "rho_t": numero(otro, "rho_t", "no_negativo", obligatorio=True),
                       "Pu_min": numero(otro, "Pu_min", "libre")})
    return {"Ve_total": numero(bruto, "Ve_total", "no_negativo", obligatorio=True), "otros": leidos}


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
    elemento = seccion(borde, "elemento")
    v["elemento"] = None if elemento is None else {
        **{k: numero(elemento, k) for k in ("l_be", "b", "bc1", "bc2", "s", "hx", "db_long")},
        **{k: numero(elemento, k, "no_negativo") for k in ("Ash1_mm2", "Ash2_mm2", "extension_vertical")}}
    sin = seccion(borde, "sin_elemento")
    v["sin_elemento"] = None if sin is None else {
        "ganchos_o_estribos_U": logico(sin, "ganchos_o_estribos_U"),
        "zona_critica": logico(sin, "zona_critica"),
        "rho_borde": numero(sin, "rho_borde", "no_negativo"),
        "longitud_estribada": numero(sin, "longitud_estribada", "no_negativo"),
        **{k: numero(sin, k) for k in ("s_borde", "hx", "db_long")}}


def leer(e):
    """Valida la entrada y la aplana. Lanza EntradaInvalida con el dato que falla."""
    if not isinstance(e, dict):
        raise EntradaInvalida("la entrada debe ser un objeto JSON")
    _claves(e, "")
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

    refuerzo = seccion(e, "refuerzo") or {}
    for clave in ("rho_l", "rho_t", "rho_extremo"):
        v[clave] = numero(refuerzo, clave, "no_negativo")
    for clave in ("s_l", "s_t", "db"):
        v[clave] = numero(refuerzo, clave)
    v["capas"] = refuerzo.get("capas")
    if v["capas"] is not None and (isinstance(v["capas"], bool) or v["capas"] not in (1, 2, 3, 4)):
        raise EntradaInvalida("refuerzo.capas debe ser un entero de 1 a 4")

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
    flexo = seccion(e, "flexocompresion")
    v["dc"] = None if flexo is None else numero(flexo, "dc", "no_negativo")
    v["fuente_dc"] = None if flexo is None else texto(flexo, "fuente")
    motivo = incoherencia(v)
    if motivo:
        raise EntradaInvalida(motivo)
    return v
