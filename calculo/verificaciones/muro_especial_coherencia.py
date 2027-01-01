# -*- coding: utf-8 -*-
"""Contraste de cada dato del muro especial con los demas: lo que se contradice no se calcula.

`incoherencia(v)` recibe la entrada ya leida (kN, m, MPa, mm2) y devuelve el primer motivo,
o None. Los topes marcados como cordura no son de norma: separan un dato posible de uno
que solo puede venir de otra unidad o de otro muro.
"""

import math

PESO_HORMIGON = 23.5             # kN/m3, cordura
CUANTIA_MAXIMA = 0.08            # cordura: tope del acero total si no se declaran las cuantias
RECUBRIMIENTO = 0.020            # m por cara, cordura: el nucleo nunca llega a la cara
HOLGURA_BARRA = 1.05             # area nominal de la barra frente a pi d^2/4
BRAZO = (0.05, 2.0)              # cordura: Mu/(Vu hwcs) en la seccion critica
CONFINAMIENTO_MAXIMO = 0.04     # cordura: Ash/(s bc); lo exigido ronda 0.01
OMEGA_0_MINIMO = 2.5             # CDCRD T2, tabla de sistemas: muros especiales de hormigon armado
OMEGA_V_MINIMO = 1.0 / 0.9       # Mpr >= Mn >= Mu/phi, con phi <= 0.90 (ACI 318-25 21.2.2)


def altura_del_muro(v):
    return v["hw"] if v["hw_muro"] is None else v["hw_muro"]


def cuantia_para_axial(v, sin_elemento):
    """Mayor cuantia declarada si se declaran la del alma y la del borde; si no, el tope de cordura."""
    borde = [r for r in (v["rho_extremo"], None if sin_elemento is None else sin_elemento["rho_borde"])
             if r is not None]
    if v["rho_l"] is None or not borde:
        return CUANTIA_MAXIMA
    return max([v["rho_l"]] + borde)


def _alturas(v):
    alto = altura_del_muro(v)
    if v["hwcs"] is not None and v["hwcs"] > alto:
        return "hwcs = %g m pasa de la altura del muro entero (%g m)" % (v["hwcs"], alto)
    # ACI 318-25 cap. 2 (p. 21): hn llega al nivel mas alto del sistema sismico, del que el muro es parte.
    # No se exige hn >= hw: el muro puede seguir bajo la base sismica.
    if v["hn"] is not None and v["hwcs"] is not None and v["hn"] < v["hwcs"]:
        return "hn = %g m es menor que hwcs = %g m: la estructura no puede ser mas baja que el muro" % (
            v["hn"], v["hwcs"])
    if v["hu"] is not None and v["hu"] > alto:
        return "hu = %g m pasa de la altura del muro (%g m)" % (v["hu"], alto)
    return None


def _refuerzo(v):
    """La cuantia no puede pasar de la que dan las barras, la separacion y las capas declaradas."""
    if v["db"] is None or v["capas"] is None:
        return None
    barra = math.pi * v["db"] ** 2 / 4.0
    for cuantia, paso in (("rho_l", "s_l"), ("rho_t", "s_t")):
        if v[cuantia] is None or v[paso] is None:
            continue
        maxima = HOLGURA_BARRA * v["capas"] * barra / (v["bw"] * v[paso])
        if v[cuantia] > maxima:
            return ("%s = %g no sale de %d capas de barra de %g m cada %g m en %g m de espesor (da %.5f): "
                    "la cuantia rho no concuerda con db, la separacion y las capas"
                    % (cuantia, v[cuantia], v["capas"], v["db"], v[paso], v["bw"], maxima / HOLGURA_BARRA))
    return None


def _cuantias_de_borde(v):
    """El extremo y el borde llevan al menos el refuerzo distribuido; las barras del extremo caben en su cuantia."""
    sin = v["sin_elemento"]
    locales = (("rho_extremo", v["rho_extremo"]), ("rho_borde", None if sin is None else sin["rho_borde"]))
    for nombre, local in locales:
        if None not in (local, v["rho_l"]) and local < v["rho_l"]:
            return "%s = %g es menor que rho_l = %g: el borde lleva al menos el refuerzo distribuido" % (
                nombre, local, v["rho_l"])
    armado = v["armado_para_c"]
    if armado is None or v["rho_extremo"] is None:
        return None
    zona = 0.15 * v["lw"] * v["bw"] * 1e6          # mm2: 0.15 lw por el espesor (18.10.2.4(a))
    maximo = HOLGURA_BARRA * v["rho_extremo"] * zona
    minimo = (v["rho_extremo"] - (v["rho_l"] or 0.0)) * zona / HOLGURA_BARRA
    if not minimo <= armado["As_extremo_mm2"] <= maximo:
        return ("As_extremo_mm2 = %g no concuerda con rho_extremo: en 0.15 lw x bw deberia estar entre %.0f y "
                "%.0f mm2" % (armado["As_extremo_mm2"], minimo, maximo))
    return None


def _fuerzas(v, sin_elemento):
    area = v["lw"] * v["bw"] * 1000.0                  # kN/MPa
    acero = cuantia_para_axial(v, sin_elemento) * v["fy"] * area
    if v["Pu"] is not None:
        if v["Pu"] > 0.85 * v["fc"] * area + acero:
            return "Pu = %g kN supera la resistencia axial de la seccion (%.0f kN)" % (
                v["Pu"], 0.85 * v["fc"] * area + acero)
        if v["hwcs"] is not None and v["Pu"] < 0.5 * PESO_HORMIGON * v["lw"] * v["bw"] * v["hwcs"]:
            return ("Pu = %g kN es menos que medio peso propio del muro sobre la seccion critica (%.0f kN): "
                    "revise las unidades" % (v["Pu"], 0.5 * PESO_HORMIGON * v["lw"] * v["bw"] * v["hwcs"]))
    if v["Pu_min"] is not None and v["Pu_min"] < -acero:
        return "Pu_min = %g kN es mas traccion de la que da el acero de la seccion (%.0f kN)" % (v["Pu_min"], acero)
    if None not in (v["Mu"], v["Vu"], v["hwcs"]):
        brazo = v["Mu"] / (v["Vu"] * v["hwcs"])
        if not BRAZO[0] <= brazo <= BRAZO[1]:
            return ("Mu/(Vu hwcs) = %.3g esta fuera de %g a %g: Mu y Vu de la seccion critica no concuerdan"
                    % (brazo, BRAZO[0], BRAZO[1]))
    if v["omega_0"] is not None and v["omega_0"] < OMEGA_0_MINIMO:
        return "omega_0 = %g es menor que el 2.5 de la tabla de sistemas de CDCRD T2 para muros especiales" % v["omega_0"]
    if v["omega_v_dato"] is not None and v["omega_v_dato"] < OMEGA_V_MINIMO:
        return "omega_v = %g es menor que 1/0.9: Mpr no puede ser menor que Mu/phi" % v["omega_v_dato"]
    return None


def _borde(v):
    media, alto = v["lw"] / 2.0, altura_del_muro(v)
    if v["c"] is not None and v["c"] > v["lw"]:
        return "c = %g m pasa de lw" % v["c"]
    armado = v["armado_para_c"]
    if armado is not None and armado["d_extremo"] >= media:
        return "d_extremo debe quedar en su mitad del muro"
    el = v["elemento"]
    if el is not None:
        if el["b"] is not None and el["b"] < v["bw"]:
            return "borde.elemento.b es menor que bw"
        if el["l_be"] is not None and el["l_be"] > media:
            return "l_be = %g m pasa de lw/2: no caben los dos bordes" % el["l_be"]
        if el["extension_vertical"] is not None and el["extension_vertical"] > alto:
            return "extension_vertical pasa de la altura del muro"
        for nucleo, exterior, caras in (("bc1", "l_be", 1), ("bc2", "b", 2)):
            if None not in (el[nucleo], el[exterior]) and el[nucleo] > el[exterior] - caras * RECUBRIMIENTO + 1e-12:
                return "%s = %g m no deja recubrimiento dentro de %s = %g m" % (
                    nucleo, el[nucleo], exterior, el[exterior])
        for ramas, nucleo in (("Ash1_mm2", "bc1"), ("Ash2_mm2", "bc2")):
            if None not in (el[ramas], el[nucleo], el["s"]) and \
                    el[ramas] > CONFINAMIENTO_MAXIMO * el["s"] * el[nucleo] * 1e6:
                return "%s = %g mm2 no cabe en s x %s: revise las unidades" % (ramas, el[ramas], nucleo)
    sin = v["sin_elemento"]
    if sin is not None and sin["longitud_estribada"] is not None and sin["longitud_estribada"] > media:
        return "longitud_estribada pasa de lw/2: no caben los dos bordes"
    return None


def incoherencia(v):
    """Primer dato que se contradice con los demas, o None."""
    return _alturas(v) or _refuerzo(v) or _cuantias_de_borde(v) or _fuerzas(v, v["sin_elemento"]) or _borde(v)


def c_minimo_por_axial(pu_kn, bw_m, fc, beta):
    """Eje neutro (m) que pide el hormigon solo para equilibrar Pu.

    Con armado simetrico y c < lw/2 el acero en traccion no es menos que el comprimido, asi
    que el bloque de hormigon equilibra al menos Pu: c >= Pu / (0.85 f'c bw beta1).
    """
    return max(0.0, pu_kn) / (0.85 * fc * bw_m * 1000.0 * beta)
