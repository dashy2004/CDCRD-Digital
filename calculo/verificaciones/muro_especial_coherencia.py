# -*- coding: utf-8 -*-
"""Contraste de cada dato del muro especial con los demas: lo que se contradice no se calcula.

`incoherencia(v)` recibe la entrada ya leida (kN, m, MPa, mm2) y devuelve el primer motivo,
o None. Los topes marcados como cordura no son de norma: separan un dato posible de uno
que solo puede venir de otra unidad o de otro muro.
"""

PESO_HORMIGON = 23.5             # kN/m3, cordura
CUANTIA_MAXIMA = 0.08            # cordura: tope del acero total si no se declaran las cuantias
RECUBRIMIENTO = 0.020            # m por cara, cordura: el nucleo nunca llega a la cara
HOLGURA_BARRA = 1.05             # area nominal de la barra frente a pi d^2/4
BRAZO = (0.05, 2.0)              # cordura: Mu/(Vu h) con h la altura del muro sobre la seccion
CONFINAMIENTO_MAXIMO = 0.04     # cordura: Ash/(s bc); lo exigido ronda 0.01
OMEGA_0_MINIMO = 2.5             # CDCRD T2, tabla de sistemas: muros especiales de hormigon armado
OMEGA_V_MINIMO = 1.0 / 0.9       # Mpr >= Mn >= Mu/phi, con phi <= 0.90 (ACI 318-25 21.2.2)


def altura_del_muro(v):
    return v["hw"] if v["hw_muro"] is None else v["hw_muro"]


def bordes(v):
    """[(numero de extremo o None, elemento, sin_elemento)]: un par si los dos extremos se declaran iguales."""
    if v["extremos"] is None:
        return [(None, v["elemento"], v["sin_elemento"])]
    return [(n, v["extremos"][n]["elemento"], v["extremos"][n]["sin_elemento"]) for n in (1, 2)]


def cuantia_para_axial(v):
    """Mayor cuantia declarada si se declaran la del alma y la del borde; si no, el tope de cordura."""
    borde = [r for r in [v["rho_extremo"]] + [None if sin is None else sin["rho_borde"] for _, _, sin in bordes(v)]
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


def _cuantia_declarada(nombre, dato, calculada, detalle):
    """La cuantia declarada no puede pasar de la que dan las barras, la separacion, las capas y el espesor."""
    if dato is None or calculada is None or dato <= HOLGURA_BARRA * calculada:
        return None
    return ("%s = %g no sale de %s (da %.5f): la cuantia rho no concuerda con la barra, la separacion, las capas "
            "y el espesor" % (nombre, dato, detalle, calculada))


def _refuerzo(v):
    for sentido in ("l", "t"):
        motivo = _cuantia_declarada(
            "rho_" + sentido, v["rho_%s_dato" % sentido], v["rho_%s_calc" % sentido],
            "%s capas de barra de %s m cada %s m en %g m de espesor" % (v["capas"], v["db_" + sentido],
                                                                      v["s_" + sentido], v["bw"]))
        if motivo:
            return motivo
    for numero, ala in v["alas"].items():
        if ala is None:
            continue
        motivo = _cuantia_declarada("seccion.ala_%d.rho_l" % numero, ala["rho_l_dato"], ala["rho_l_calc"],
                                    "las barras del ala en %g m de espesor" % ala["espesor"])
        if motivo:
            return motivo
    return None


def cuantias_holgadas(v):
    """Avisos: cuantia declarada bastante menor que la que dan las barras. No invalida: es lo conservador."""
    pares = [("refuerzo.rho_" + s, v["rho_%s_dato" % s], v["rho_%s_calc" % s]) for s in ("l", "t")]
    pares += [("seccion.ala_%d.rho_l" % n, a["rho_l_dato"], a["rho_l_calc"]) for n, a in v["alas"].items() if a]
    return ["%s = %g es menor que la que dan la barra, la separacion, las capas y el espesor (%.5f): no concuerdan; "
            "se calcula con la declarada, que es la menor." % (nombre, dato, calc)
            for nombre, dato, calc in pares if None not in (dato, calc) and dato * HOLGURA_BARRA < calc]


def _cuantias_de_borde(v):
    """El extremo y el borde llevan al menos el refuerzo distribuido; las barras del extremo caben en su cuantia."""
    locales = [("rho_extremo", v["rho_extremo"])] + [("rho_borde", None if sin is None else sin["rho_borde"])
                                                      for _, _, sin in bordes(v)]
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


def _axial(v, nombre, pu, altura):
    area = v["area_bruta"] * 1000.0                    # kN/MPa
    acero = cuantia_para_axial(v) * v["fy"] * area
    if pu > 0.85 * v["fc"] * area + acero:
        return "%s = %g kN supera la resistencia axial de la seccion (%.0f kN)" % (nombre, pu, 0.85 * v["fc"] * area + acero)
    if pu < -acero:
        return "%s = %g kN es mas traccion de la que da el acero de la seccion (%.0f kN)" % (nombre, pu, acero)
    if altura is not None and nombre.endswith("Pu") and pu < 0.5 * PESO_HORMIGON * v["area_bruta"] * altura:
        return ("%s = %g kN es menos que medio peso propio del muro sobre la seccion (%.0f kN): "
                "revise las unidades" % (nombre, pu, 0.5 * PESO_HORMIGON * v["area_bruta"] * altura))
    return None


def _brazo(nombre, mu, vu, altura):
    if None in (mu, vu, altura):
        return None
    if altura <= 0.0:
        return "no queda muro por encima de %s: sin altura no se contrastan Mu y Vu" % nombre
    brazo = mu / (vu * altura)
    if not BRAZO[0] <= brazo <= BRAZO[1]:
        return ("Mu/(Vu h) = %.3g esta fuera de %g a %g: Mu y Vu de %s no concuerdan con la altura del muro sobre "
                "ella" % (brazo, BRAZO[0], BRAZO[1], nombre))
    return None


def _fuerzas(v):
    casos = [("Pu", v["Pu"], v["altura_sobre"]), ("Pu_min", v["Pu_min"], None)]
    if v["critica"] is not None:
        casos += [("seccion_critica.Pu", v["critica"]["Pu"], v["hwcs"]), ("seccion_critica.Pu_min", v["critica"]["Pu_min"], None)]
    for combinacion in v["combinaciones"] or []:
        casos.append(("combinaciones.Pu", combinacion["Pu"], None))
        if v["Pu_min"] is not None and combinacion["Pu"] < v["Pu_min"]:
            return "una combinacion trae Pu = %g kN, menor que Pu_min = %g kN: Pu_min es el axial menor" % (
                combinacion["Pu"], v["Pu_min"])
    for nombre, pu, altura in casos:
        motivo = None if pu is None else _axial(v, nombre, pu, altura)
        if motivo:
            return motivo
    motivo = _brazo("la seccion revisada", v["Mu"], v["Vu"], v["altura_sobre"])
    if motivo is None and v["critica"] is not None:
        motivo = _brazo("la seccion critica", v["critica"]["Mu"], v["critica"]["Vu"], v["hwcs"])
    if motivo:
        return motivo
    if v["omega_0"] is not None and v["omega_0"] < OMEGA_0_MINIMO:
        return "omega_0 = %g es menor que el 2.5 de la tabla de sistemas de CDCRD T2 para muros especiales" % v["omega_0"]
    if v["omega_v_dato"] is not None and v["omega_v_dato"] < OMEGA_V_MINIMO:
        return "omega_v = %g es menor que 1/0.9: Mpr no puede ser menor que Mu/phi" % v["omega_v_dato"]
    return None


def _elemento(v, el, media, alto):
    if el["b"] is not None and el["b"] < v["bw"]:
        return "borde.elemento.b es menor que bw"
    if el["l_be"] is not None and el["l_be"] > media:
        return "l_be = %g m pasa de lw/2: no caben los dos bordes" % el["l_be"]
    if el["extension_vertical"] is not None and el["extension_vertical"] > alto:
        return "extension_vertical pasa de la altura del muro"
    for nucleo, exterior, caras in (("bc1", "l_be", 1), ("bc2", "b", 2)):
        if None not in (el[nucleo], el[exterior]) and el[nucleo] > el[exterior] - caras * RECUBRIMIENTO + 1e-12:
            return "%s = %g m no deja recubrimiento dentro de %s = %g m" % (nucleo, el[nucleo], exterior, el[exterior])
    for ramas, nucleo in (("Ash1_mm2", "bc1"), ("Ash2_mm2", "bc2")):
        if None not in (el[ramas], el[nucleo], el["s"]) and \
                el[ramas] > CONFINAMIENTO_MAXIMO * el["s"] * el[nucleo] * 1e6:
            return "%s = %g mm2 no cabe en s x %s: revise las unidades" % (ramas, el[ramas], nucleo)
    return None


def _borde(v):
    media, alto = v["lw"] / 2.0, altura_del_muro(v)
    if v["c"] is not None and v["c"] > v["lw"]:
        return "c = %g m pasa de lw" % v["c"]
    armado = v["armado_para_c"]
    if armado is not None and armado["d_extremo"] >= media:
        return "d_extremo debe quedar en su mitad del muro"
    for numero, el, sin in bordes(v):
        motivo = None if el is None else _elemento(v, el, media, alto)
        if motivo:
            return motivo
        ala = None if numero is None else v["alas"][numero]
        if el is not None and el["ancho_en_ala"] is not None:
            if ala is None:
                return "ancho_en_ala se declara solo en el extremo que tiene ala (borde.extremo_1 o borde.extremo_2)"
            if el["ancho_en_ala"] > v["bw"] + ala["vuelo_a"] + ala["vuelo_b"] + 1e-12:
                return "ancho_en_ala = %g m pasa del ancho del ala" % el["ancho_en_ala"]
        if sin is not None and sin["longitud_estribada"] is not None and sin["longitud_estribada"] > media:
            return "longitud_estribada pasa de lw/2: no caben los dos bordes"
    return None


def incoherencia(v):
    """Primer dato que se contradice con los demas, o None."""
    return _alturas(v) or _refuerzo(v) or _cuantias_de_borde(v) or _fuerzas(v) or _borde(v)


def c_minimo_por_axial(pu_kn, bw_m, fc, beta):
    """Eje neutro (m) que pide el hormigon solo para equilibrar Pu.

    Con armado simetrico y c < lw/2 el acero en traccion no es menos que el comprimido, asi
    que el bloque de hormigon equilibra al menos Pu: c >= Pu / (0.85 f'c bw beta1).
    """
    return max(0.0, pu_kn) / (0.85 * fc * bw_m * 1000.0 * beta)
