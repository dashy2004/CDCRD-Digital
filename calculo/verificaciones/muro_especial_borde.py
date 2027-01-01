# -*- coding: utf-8 -*-
"""Filas de chequeo de los elementos de borde del muro especial (ACI 318-25 SI 18.10.6).

Decide si hace falta elemento especial de borde, por desplazamiento (18.10.6.2) o por
esfuerzo (18.10.6.3), y revisa 18.10.6.4 si hace falta o 18.10.6.5 si no. Cada funcion
recibe `ext`, el extremo que se comprime: su eje neutro c, su elemento, su ala y la seccion
vista desde el. El reparto por extremos esta en muro_especial_extremos.py.
"""

import muro_especial_calculo as mc
import muro_especial_seccion as ms
from muro_especial_chequeos import ACI, REMISION, declarado, dos_lecturas, faltan, fila, incompleto

NECESIDAD = "Necesidad de elemento de borde"
SIN = "Borde sin elemento especial: "


def por_desplazamiento(v, k, c, origen):
    """18.10.6.2(a), p. 356. Devuelve (requiere, demanda, limite, motivo de no poder decidir)."""
    if v["hwcs"] is None or v["continuo_base_a_tope"] is None or v["seccion_critica_unica"] is None:
        return None, None, None, ("Faltan hwcs, alcance.continuo_base_a_tope o alcance.seccion_critica_unica: "
                                  "son las condiciones de 18.10.6.2.")
    if k["hwcs_lw"] < 2.0 or not v["continuo_base_a_tope"] or not v["seccion_critica_unica"]:
        return None, None, None, ("18.10.6.2 solo vale con hwcs/lw >= 2, muro continuo de la base al tope y "
                                  "una sola seccion critica: use borde.metodo = \"esfuerzo\" (18.10.6.3).")
    if v["delta_u"] is None or c is None:
        return None, None, None, "Faltan delta_u o el eje neutro c; c no se supone. " + origen
    demanda = 1.5 * mc.deriva_de_diseno(v["delta_u"], v["hwcs"])
    limite = mc.limite_por_desplazamiento(k["lw"], c)
    return mc.no_mayor(limite, demanda), demanda, limite, None


def esfuerzo_extremo(v, k, ext):
    """Mayor compresion (MPa) en la fibra extrema de `ext` con la seccion bruta, o None si faltan datos.

    En un muro con ala la seccion lleva el ancho efectivo de 18.10.5.2, como pide 18.10.6.3 (p. 357).
    """
    m = ext["m"]
    if v["combinaciones"] is None and (v["Pu"] is None or v["Mu"] is None):
        return None
    if ext["vista"] is None and v["combinaciones"] is None and m["excentricidad"] == 0.0:
        return mc.esfuerzo_fibra_extrema(v["Pu"] * 1000.0, v["Mu"] * 1e6, k["lw"], k["bw"])
    # Cada demanda con su momento en el centroide y su signo: con Pu_min la compresion no es mayor, pero no estorba.
    pares = [ms.esfuerzos_extremos(d["Pu"] * 1000.0, d["Mu_centroide"] * 1e6, m["geometria"], k["lw"])
             for d in m["demandas"]]
    return max(max(par) if ext["n"] is None else par[ext["n"] - 1] for par in pares)


def por_esfuerzo(v, k, ext):
    """18.10.6.3, p. 357: hace falta si la compresion en la fibra extrema supera 0.2 f'c."""
    esfuerzo = esfuerzo_extremo(v, k, ext)
    if esfuerzo is None:
        return None, None, None, "Faltan seccion_critica.Pu o seccion_critica.Mu de la combinacion con sismo."
    limite = 0.2 * v["fc"]
    return not mc.no_mayor(esfuerzo, limite), esfuerzo, limite, None


def deriva_o_ancho(v, k, ext, ve):
    """18.10.6.2(b)(ii) o (iii), p. 356: basta con una de las dos.

    En el extremo con ala, b es el ancho medio de la zona comprimida (R18.10.6.2, p. 356-357).
    """
    nombre, clausula = "Borde: ancho o capacidad de deriva" + ext["sufijo"], REMISION + ACI + "18.10.6.2(b)(ii) y (iii), p. 356"
    c, elemento = ext["c"], ext["elemento"]
    if ext["ala"] is not None:
        b = ms.ancho_medio(ext["vista"], c)
    elif elemento is None or elemento["b"] is None:
        return incompleto(nombre, None, None, "", clausula, "Falta borde.elemento.b.")
    else:
        b = elemento["b"] * 1000.0
    minimo = mc.ancho_minimo_por_estabilidad(c, k["lw"])
    detalle = {"b_minimo_ii_m": round(minimo / 1000.0, 6), "b_m": round(b / 1000.0, 6)}
    if mc.no_mayor(minimo, b):
        return fila(nombre, minimo / 1000.0, b / 1000.0, "m", clausula, detalle=detalle, via="(ii)")
    if ve is None:
        return incompleto(nombre, None, None, "", clausula, "b no alcanza por (ii) y sin cortante de diseno "
                          "no se puede evaluar la capacidad de deriva de (iii).")
    demanda = 1.5 * mc.deriva_de_diseno(v["delta_u"], v["hwcs"])
    capacidad = mc.capacidad_deriva(k["lw"], b, c, ve, v["fc"], k["acv"])
    return fila(nombre, demanda, capacidad, "", clausula, detalle=detalle, via="(iii)")


def altura_confinada(v, k, ext, ve):
    """Mu y Vu son los de la combinacion en la seccion critica, sin amplificar (Fig. R18.10.3.3, p. 352)."""
    nombre, clausula = "Borde: altura confinada" + ext["sufijo"], REMISION + ACI + "18.10.6.2(b)(i), p. 356"
    elemento = ext["elemento"]
    if ve is None or (v["Vu"] is not None and not mc.no_mayor(v["Vu"] * 1000.0, ve)):
        return incompleto(nombre, None, None, "m", clausula, "seccion_critica.Vu no concuerda con el cortante "
                          "del muro: es el de la combinacion, sin amplificar, y no puede pasar del cortante de "
                          "diseno amplificado" + ("." if ve is not None else ", que falta."))
    if v["Mu"] is None or v["Vu"] is None or elemento is None or elemento["extension_vertical"] is None:
        return incompleto(nombre, None, None, "m", clausula,
                          "Faltan seccion_critica.Mu, seccion_critica.Vu o borde.elemento.extension_vertical.")
    # Mu en el centroide; si el traslado desde el eje de referencia da dos valores, el mayor.
    minima = mc.altura_confinada_minima(k["lw"], ext["m"]["Mu_mayor"] * 1e6, v["Vu"] * 1000.0)
    return fila(nombre, minima / 1000.0, elemento["extension_vertical"], "m", clausula)


def _ancho_de_la_zona(k, ext):
    """b de 18.10.6.4(b) y (c), en m: el del elemento o, con ala, el menor ancho en la longitud de 18.10.6.4(a)."""
    if ext["ala"] is None:
        return ext["elemento"]["b"]
    if ext["c"] is None:
        return None
    return ms.ancho_minimo(ext["vista"], mc.longitud_borde_minima(ext["c"], k["lw"])) / 1000.0


def _ala_en_el_elemento(k, ext):
    """18.10.6.4(d), p. 357: el elemento abarca el ancho efectivo del ala comprimida y entra 300 mm en el alma."""
    el, ala, clausula = ext["elemento"], ext["ala"], REMISION + ACI + "18.10.6.4(d), p. 357"
    nombre = "Borde: el elemento entra 300 mm en el alma" + ext["sufijo"]
    filas = [faltan(el, nombre, "m", clausula, "l_be") or fila(nombre, ala["tf"] / 1000.0 + 0.300, el["l_be"], "m", clausula)]
    nombre = "Borde: el elemento abarca el ancho efectivo del ala" + ext["sufijo"]
    filas.append(faltan(el, nombre, "m", clausula, "ancho_en_ala") or
                 fila(nombre, (k["bw"] + ala["vuelo"]) / 1000.0, el["ancho_en_ala"], "m", clausula))
    return filas


def geometria_especial(v, k, ext):
    filas, c, el, sufijo = [], ext["c"], ext["elemento"], ext["sufijo"]
    nombre, clausula = "Borde: longitud del elemento" + sufijo, REMISION + ACI + "18.10.6.4(a), p. 357"
    if c is None or el["l_be"] is None:
        filas.append(incompleto(nombre, None, None, "m", clausula, "Faltan el eje neutro c o borde.elemento.l_be."))
    else:
        filas.append(fila(nombre, mc.longitud_borde_minima(c, k["lw"]) / 1000.0, el["l_be"], "m", clausula))
    b = _ancho_de_la_zona(k, ext)
    nombre, clausula = "Borde: ancho por altura libre" + sufijo, REMISION + ACI + "18.10.6.4(b), p. 357"
    if v["hu"] is None or b is None:
        filas.append(incompleto(nombre, None, None, "m", clausula, "Faltan muro.hu o borde.elemento.b."))
    else:
        filas.append(fila(nombre, v["hu"] / 16.0, b, "m", clausula))
    # 18.10.6.4(c): con una condicion sin declarar se aplica, que es lo exigente.
    if k["razon_vn"] >= 2.0 and v["continuo_base_a_tope"] is not False and v["seccion_critica_unica"] is not False:
        nombre, clausula = "Borde: ancho minimo de 300 mm" + sufijo, REMISION + ACI + "18.10.6.4(c), p. 357"
        if c is None or b is None:
            filas.append(incompleto(nombre, None, None, "m", clausula, "Faltan el eje neutro c o borde.elemento.b."))
        elif mc.no_mayor(0.375 * k["lw"], c):
            filas.append(fila(nombre, 0.300, b, "m", clausula))
    return filas + (_ala_en_el_elemento(k, ext) if ext["ala"] is not None else [])


def transversal_especial(v, ext):
    filas, el, sufijo = [], ext["elemento"], ext["sufijo"]
    nombre = "Borde: separacion del refuerzo transversal" + sufijo
    clausula = REMISION + ACI + "18.10.6.4(e), p. 357; 18.7.5.3, p. 338; Tabla 18.10.6.5(b), p. 363"
    falta = faltan(el, nombre, "m", clausula, "s", "hx", "db_long", "l_be", "b")
    if falta:
        filas.append(falta)
    else:
        menor = min([el["l_be"], el["b"]] + ([] if ext["ala"] is None else [ext["ala"]["tf"] / 1000.0]))
        maxima = mc.separacion_maxima_borde_especial(menor * 1000.0, el["db_long"] * 1000.0, v["fy"], el["hx"] * 1000.0)
        filas.append(fila(nombre, el["s"], maxima / 1000.0, "m", clausula))
    nombre, clausula = "Borde: separacion entre barras soportadas" + sufijo, REMISION + ACI + "18.10.6.4(f), p. 357"
    falta = faltan(el, nombre, "m", clausula, "hx", "b")
    filas.append(falta or fila(nombre, el["hx"], mc.hx_maximo_borde_especial(el["b"] * 1000.0) / 1000.0, "m", clausula))
    clausula = REMISION + ACI + "18.10.6.4(g), Tabla 18.10.6.4(g), p. 358"
    nombre = "Borde: confinamiento, ramas que cruzan "
    if ext["ala"] is not None:
        return filas + [incompleto(nombre + "bc1 y bc2" + sufijo, None, None, "mm2", clausula, "El elemento de borde "
                                   "abarca ala y alma: Ag, Ach y las ramas de cada tramo no se revisan aqui.")]
    falta = faltan(el, nombre + "bc1 y bc2" + sufijo, "mm2", clausula, "l_be", "b", "bc1", "bc2", "s", "Ash1_mm2", "Ash2_mm2")
    if falta:
        return filas + [falta]
    cuantia = mc.confinamiento_requerido(el["l_be"] * el["b"], el["bc1"] * el["bc2"], v["fc"], v["fyt"])
    for clave, dimension in (("Ash1_mm2", "bc1"), ("Ash2_mm2", "bc2")):
        requerido = cuantia * el["s"] * 1000.0 * el[dimension] * 1000.0
        filas.append(fila(nombre + dimension + sufijo, requerido, el[clave], "mm2", clausula,
                          detalle={"Ash_sobre_s_bc": round(cuantia, 6)}))
    return filas


def sin_elemento(v, k, ext, ve, zona=None):
    """18.10.6.5, p. 363: lo que se exige cuando no hace falta elemento especial.

    `zona` es True o False si ya se sabe que la seccion queda dentro o fuera de la zona critica.
    """
    sin, c, sufijo = ext["sin"], ext["c"], ext["sufijo"]
    clausula_a = REMISION + ACI + "18.10.6.5(a), p. 363"
    clausula_b = REMISION + ACI + "18.10.6.5(b) y Tabla 18.10.6.5(b), p. 363; 18.7.5.2(e), p. 336"
    if sin is None:
        return [incompleto(SIN + "ganchos y estribos" + sufijo, None, None, "", clausula_a,
                           "No hace falta elemento especial: declare borde.sin_elemento para revisar 18.10.6.5.")]
    filas = []
    nombre = SIN + "ganchos del refuerzo horizontal" + sufijo
    umbral = mc.esfuerzo_cortante(0.083, v["lambda"], v["fc"], k["acv"])
    if ve is not None and not mc.no_mayor(umbral, ve):
        filas.append({"chequeo": nombre, "demanda": round(ve / 1000.0, 6), "capacidad": round(umbral / 1000.0, 6),
                      "unidad": "kN", "ratio": None, "estado": "CUMPLE", "clausula": clausula_a,
                      "nota": "Cortante menor que 0.083 lambda raiz(f'c) Acv: no se exigen ganchos."})
    else:
        filas.append(declarado(nombre, sin["ganchos_o_estribos_U"], clausula_a,
                               "Declare borde.sin_elemento.ganchos_o_estribos_U" +
                               ("." if ve is not None else ": sin cortante de diseno se supone exigido."),
                               "El refuerzo horizontal debe terminar en gancho estandar que abrace el refuerzo "
                               "de borde, o el borde ir en estribos en U empalmados con el."))
    nombre = SIN + "estribos" + sufijo
    limite = mc.rho_borde_limite(v["fy"])
    detalle = {"rho_limite": round(limite, 6)}
    if sin["rho_borde"] is None:
        return filas + [incompleto(nombre, None, None, "", clausula_b, "Falta borde.sin_elemento.rho_borde.")]
    if mc.no_mayor(sin["rho_borde"], limite):
        return filas + [fila(nombre, sin["rho_borde"], limite, "", clausula_b, detalle=detalle,
                             nota="Cuantia de borde no mayor que 2.8/fy: no se exigen estribos.")]
    falta = faltan(sin, nombre, "m", clausula_b, "s_borde", "db_long")
    if falta:
        filas.append(falta)
    else:
        # Sin declarar la zona, la lectura exigente es la de la zona critica.
        critica = sin["zona_critica"] if zona is None else (zona or sin["zona_critica"] is True)
        limites = [mc.separacion_tabla_borde(v["fy"], sin["db_long"] * 1000.0, z) / 1000.0
                   for z in (critica is not False, critica is True)]
        filas.append(dos_lecturas(fila(nombre, sin["s_borde"], limites[0], "m", clausula_b, detalle=detalle),
                                  fila(nombre, sin["s_borde"], limites[1], "m", clausula_b, detalle=detalle),
                                  "Declare borde.sin_elemento.zona_critica: dentro del mayor de lw y Mu/(4 Vu) "
                                  "desde la seccion critica la separacion maxima es menor."))
    nombre = SIN + "barras soportadas" + sufijo
    filas.append(faltan(sin, nombre, "m", clausula_b, "hx") or fila(nombre, sin["hx"], 0.350, "m", clausula_b))
    nombre = SIN + "longitud estribada" + sufijo
    if c is None or sin["longitud_estribada"] is None:
        filas.append(incompleto(nombre, None, None, "m", clausula_b,
                                "Faltan el eje neutro c o borde.sin_elemento.longitud_estribada."))
    else:
        filas.append(fila(nombre, mc.longitud_borde_minima(c, k["lw"]) / 1000.0, sin["longitud_estribada"], "m",
                          clausula_b))
    return filas
