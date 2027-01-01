# -*- coding: utf-8 -*-
"""Momentos de demanda del muro especial llevados al centroide de la seccion, y su concordancia.

Los momentos de la entrada vienen dados respecto al eje `seccion_critica.x_referencia_momentos`
(m desde el extremo 1); sin ese dato se suponen en el centroide. La resistencia se calcula respecto
al centroide de la seccion bruta con anchos efectivos, asi que cada momento se traslada con su axial:

    M_centroide = M_referencia + Pu (x_centroide - x_referencia)

con Mu positivo si comprime el extremo 1 y Pu positivo en compresion: una compresion aplicada entre
el extremo 1 y el centroide comprime el extremo 1. Unidades: kN, kN m y m.
"""

import muro_especial_seccion as ms

CONCORDANCIA = 0.01              # holgura relativa entre seccion_critica y la envolvente de las combinaciones
SENTIDO_MINIMO = 0.5             # cordura: el mayor |Mu| de cada signo no baja de esta fraccion de seccion_critica.Mu


def trasladar(mu, pu, excentricidad):
    """Momento respecto al centroide. `excentricidad` = x_centroide - x_referencia."""
    return mu + pu * excentricidad


def _etiqueta(comb, i):
    return str(comb["id"] if comb["id"] is not None else "combinacion %d" % (i + 1))


def demandas(v, excentricidad):
    """Casos que la seccion debe resistir: origen, Pu, Mu declarado con signo, Mu en el centroide y sentido.

    Con combinaciones, solo ellas. Sin combinaciones, seccion_critica.Mu en los dos sentidos con Pu y Pu_min.
    """
    casos = []
    if v["combinaciones"] is not None:
        casos = [(_etiqueta(c, i), c["Pu"], c["Mu"]) for i, c in enumerate(v["combinaciones"])]
    elif v["Mu"] is not None:
        casos = [(nombre, v[nombre], signo * v["Mu"]) for nombre in ("Pu", "Pu_min") if v[nombre] is not None
                 for signo in (1.0, -1.0)]
    lista = []
    for origen, pu, mu in casos:
        centroide = trasladar(mu, pu, excentricidad)
        lista.append({"origen": origen, "Pu": pu, "Mu": mu, "Mu_centroide": centroide,
                      "sentido": 1 if centroide >= 0.0 else 2})
    return lista


def discordancia(v):
    """Motivo por el que las combinaciones no concuerdan con seccion_critica, o None. Todo en el eje de referencia.

    Las combinaciones sustituyen a seccion_critica.Mu en la flexocompresion: tienen que traer los dos signos
    y envolver el momento y los axiales de seccion_critica; si no, alguna combinacion falta o esta mal.
    """
    combinaciones = v["combinaciones"]
    if combinaciones is None:
        return None
    por_signo = {1: [abs(c["Mu"]) for c in combinaciones if c["Mu"] >= 0.0],
                 2: [abs(c["Mu"]) for c in combinaciones if c["Mu"] < 0.0]}
    for sentido, momentos in por_signo.items():
        if not momentos:
            return ("seccion_critica.combinaciones no trae ninguna con Mu %s: el sismo se invierte y hacen falta "
                    "los dos sentidos" % ("positivo (extremo 1 comprimido)" if sentido == 1 else
                                          "negativo (extremo 2 comprimido)"))
    if v["Mu"] is not None:
        mayor = max(por_signo[1] + por_signo[2])
        if mayor < v["Mu"] * (1.0 - CONCORDANCIA):
            return ("el mayor |Mu| de las combinaciones (%g kN m) queda por debajo de seccion_critica.Mu (%g kN m): "
                    "no concuerdan" % (mayor, v["Mu"]))
        for sentido, momentos in por_signo.items():
            if max(momentos) < SENTIDO_MINIMO * v["Mu"]:
                return ("el mayor |Mu| de las combinaciones que comprimen el extremo %d (%g kN m) no llega a %g de "
                        "seccion_critica.Mu (%g kN m): revise esa combinacion" % (sentido, max(momentos),
                                                                                 SENTIDO_MINIMO, v["Mu"]))
    axiales = [c["Pu"] for c in combinaciones]
    if v["Pu"] is not None and max(axiales) < v["Pu"] - CONCORDANCIA * abs(v["Pu"]):
        return ("el mayor Pu de las combinaciones (%g kN) queda por debajo de seccion_critica.Pu (%g kN): "
                "no concuerdan" % (max(axiales), v["Pu"]))
    if v["Pu_min"] is not None and min(axiales) > v["Pu_min"] + CONCORDANCIA * abs(v["Pu_min"]):
        return ("el menor Pu de las combinaciones (%g kN) queda por encima de seccion_critica.Pu_min (%g kN): "
                "no concuerdan" % (min(axiales), v["Pu_min"]))
    return None


def extremos_del_momento(mu, axiales, excentricidad):
    """(mayor, menor) de |Mu| en el centroide, con Mu en los dos sentidos y cada axial; menor es None si
    el traslado le cambia el signo. Con excentricidad cero, (mu, mu)."""
    if mu is None:
        return None, None
    axiales = [p for p in axiales if p is not None]
    if excentricidad == 0.0 or not axiales:
        return mu, mu
    valores = [trasladar(signo * mu, pu, excentricidad) * signo for pu in axiales for signo in (1.0, -1.0)]
    return max(abs(x) for x in valores), (min(valores) if min(valores) > 0.0 else None)


def preparar(v, k, m):
    """Completa el modelo `m` con el centroide, la excentricidad del eje de referencia y las demandas."""
    referencia = v["x_referencia"]
    m.update(xg=None, excentricidad=0.0, asimetrica=False, supuesto_centroide=False)
    if m["geometria"] is not None:
        m["xg"] = ms.propiedades(m["geometria"])[1] / 1000.0
        m["asimetrica"] = abs(m["xg"] - v["lw"] / 2.0) > 1e-9 * v["lw"]
        if referencia is not None:
            m["excentricidad"] = m["xg"] - referencia
            if abs(m["excentricidad"]) <= 1e-9 * v["lw"]:
                m["excentricidad"] = 0.0
        m["supuesto_centroide"] = referencia is None and m["asimetrica"]
    m["demandas"] = demandas(v, m["excentricidad"])
    m["Mu_mayor"], m["Mu_menor"] = extremos_del_momento(v["Mu"], [v["Pu"], v["Pu_min"]], m["excentricidad"])
    return m


def avisos(v, m):
    """Con que eje y sentido se usan los momentos."""
    if m["xg"] is None or (v["Mu"] is None and v["combinaciones"] is None):
        return []
    if m["supuesto_centroide"]:
        return ["No se declaro seccion_critica.x_referencia_momentos: los momentos se suponen dados en el centroide "
                "de la seccion con anchos efectivos, a %.3f m del extremo 1. Si el programa los da en otro eje "
                "(el centro de lw es %.3f m), declarelo." % (m["xg"], v["lw"] / 2.0)]
    if m["excentricidad"] == 0.0:
        return []
    texto = ("Los momentos se trasladan del eje x = %.3f m al centroide, x = %.3f m: M = M_ref + Pu x (%.3f m), con "
             "Mu positivo si comprime el extremo 1." % (v["x_referencia"], m["xg"], m["excentricidad"]))
    if v["Mu"] is not None and m["Mu_mayor"] is not None:
        texto += (" seccion_critica.Mu = %g kN m se aplica en los dos sentidos: la altura confinada usa el mayor "
                  "trasladado (%.1f kN m) y el cortante asociado a Mn, el menor (%s)."
                  % (v["Mu"], m["Mu_mayor"], "no se calcula: el traslado le cambia el signo"
                     if m["Mu_menor"] is None else "%.1f kN m" % m["Mu_menor"]))
    return [texto]
