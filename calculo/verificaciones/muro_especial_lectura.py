# -*- coding: utf-8 -*-
"""Piezas de lectura de la entrada del muro especial: tipos, rangos de cordura y claves admitidas.

Un dato opcional ausente queda en None. Un dato presente pero invalido (texto, logico donde va un
numero, no finito, negativo donde no cabe, fuera de rango o clave desconocida) detiene la lectura
con EntradaInvalida.
"""

import math

# Limites de cordura, no de norma: detectan mm, cm, kg/cm2, porcentajes y N.
RANGOS = {
    "lw": (0.3, 100.0), "bw": (0.08, 3.0), "hw": (0.3, 1000.0), "hw_muro": (0.3, 1000.0),
    "lw_muro": (0.3, 300.0), "hwcs": (0.3, 1000.0), "hn": (1.0, 1000.0), "hu": (0.3, 50.0),
    "fc": (10.0, 150.0), "fy": (200.0, 690.0), "fyt": (200.0, 690.0), "lambda": (0.75, 1.0),
    "rho_l": (0.0, 0.06), "rho_t": (0.0, 0.06), "rho_extremo": (0.0, 0.08), "rho_borde": (0.0, 0.08),
    "s_l": (0.03, 2.0), "s_t": (0.03, 2.0), "db": (0.005, 0.06), "db_l": (0.005, 0.06), "db_t": (0.005, 0.06),
    "db_long": (0.005, 0.06),
    "omega_v": (1.0, 5.0), "omega_0": (1.0, 5.0), "delta_u": (0.0, 20.0), "c": (0.005, 100.0),
    "d_extremo": (0.01, 50.0), "As_extremo_mm2": (0.0, 1e6), "As_mm2": (0.0, 1e6), "x": (0.0, 100.0),
    "l_be": (0.05, 50.0), "b": (0.08, 10.0), "bc1": (0.03, 50.0), "bc2": (0.03, 10.0),
    "s": (0.03, 1.0), "hx": (0.03, 2.0), "Ash1_mm2": (0.0, 1e5), "Ash2_mm2": (0.0, 1e5),
    "extension_vertical": (0.0, 1000.0), "s_borde": (0.03, 1.0), "longitud_estribada": (0.0, 50.0),
    "dc": (0.0, 100.0), "ancho_en_ala": (0.08, 50.0),
    "espesor": (0.08, 3.0), "vuelo_a": (0.0, 50.0), "vuelo_b": (0.0, 50.0),
    "alma_vecina_a": (0.1, 300.0), "alma_vecina_b": (0.1, 300.0),
    "cota_arranque": (-200.0, 9000.0), "cota": (-200.0, 9000.0), "x_referencia_momentos": (0.0, 100.0),
}
RANGO_CARGA = (-1e7, 1e7)        # kN y kN m
ELEMENTO = {"l_be", "b", "bc1", "bc2", "s", "hx", "db_long", "Ash1_mm2", "Ash2_mm2", "extension_vertical",
            "ancho_en_ala"}
SIN_ELEMENTO = {"ganchos_o_estribos_U", "rho_borde", "s_borde", "hx", "db_long", "zona_critica",
                "longitud_estribada"}
ALA = {"espesor", "vuelo_a", "vuelo_b", "alma_vecina_a", "alma_vecina_b", "sin_alma_vecina_a",
       "sin_alma_vecina_b", "rho_l", "db_l", "s_l", "capas"}
CLAVES = {
    "": {"id", "alcance", "muro", "materiales", "refuerzo", "seccion", "cortante", "seccion_critica", "nivel",
         "borde", "flexocompresion"},
    "alcance": {"vaciado_en_sitio", "seccion_rectangular", "vigas_de_acople", "continuo_base_a_tope",
                "seccion_critica_unica"},
    "muro": {"lw", "bw", "hw", "hw_muro", "lw_muro", "hwcs", "hn", "hu", "cota_arranque"},
    "materiales": {"fc", "fy", "fyt", "lambda"},
    "refuerzo": {"rho_l", "rho_t", "s_l", "s_t", "capas", "db", "db_l", "db_t", "rho_extremo"},
    "seccion": {"ala_1", "ala_2", "concentrado"},
    "ala_1": ALA, "ala_2": ALA,
    "concentrado": {"x", "As_mm2"},
    "cortante": {"analisis", "VuEh", "Vu_no_sismico", "Ve_no_lineal", "fuente_Ve", "omega_v", "fuente_omega_v",
                 "omega_0", "Vn_menor_que_cortante_de_Mn", "fuente_Mn", "conjunto"},
    "conjunto": {"Ve_total", "otros"},
    "otros": {"id", "lw", "bw", "hw", "rho_t", "Pu_min"},
    "seccion_critica": {"cota", "Mu", "Vu", "Pu", "Pu_min", "combinaciones", "x_referencia_momentos"},
    "combinaciones": {"id", "Pu", "Mu", "Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh"},
    "nivel": {"cota", "Mu", "Vu", "Pu", "Pu_min", "elemento_especial_en_seccion_critica", "fuente"},
    "borde": {"metodo", "delta_u", "c", "fuente_c", "armado_para_c", "elemento", "sin_elemento", "extremo_1",
              "extremo_2"},
    "extremo_1": {"elemento", "sin_elemento"}, "extremo_2": {"elemento", "sin_elemento"},
    "armado_para_c": {"As_extremo_mm2", "d_extremo"},
    "elemento": ELEMENTO, "sin_elemento": SIN_ELEMENTO,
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
    """Objeto JSON hijo con claves conocidas; None si falta y no es obligatorio."""
    hijo = padre.get(clave)
    if hijo is None:
        if obligatoria:
            raise EntradaInvalida("falta " + clave + " o no es un objeto JSON")
        return None
    if not isinstance(hijo, dict):
        raise EntradaInvalida(clave + " debe ser un objeto JSON")
    claves(hijo, clave)
    return hijo


def lista(padre, clave, nombre_claves):
    """Lista de objetos JSON con claves conocidas; None si falta."""
    bruta = padre.get(clave)
    if bruta is None:
        return None
    if not isinstance(bruta, list):
        raise EntradaInvalida(clave + " debe ser una lista")
    for objeto in bruta:
        if not isinstance(objeto, dict):
            raise EntradaInvalida("cada elemento de " + clave + " debe ser un objeto JSON")
        claves(objeto, nombre_claves)
    return bruta


def claves(objeto, nombre):
    sobran = sorted(set(objeto) - CLAVES[nombre])
    if sobran:
        raise EntradaInvalida("clave desconocida en %s: %s" % (nombre or "la entrada", ", ".join(sobran)))


def capas(seccion_json, nombre):
    valor = seccion_json.get("capas")
    if valor is not None and (isinstance(valor, bool) or valor not in (1, 2, 3, 4)):
        raise EntradaInvalida(nombre + ".capas debe ser un entero de 1 a 4")
    return valor
