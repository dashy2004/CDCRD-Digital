# -*- coding: utf-8 -*-
"""Filas de chequeo de los elementos de borde del muro especial (ACI 318-25 SI 18.10.6).

Decide si hace falta elemento especial de borde, por desplazamiento (18.10.6.2) o por
esfuerzo (18.10.6.3), y revisa 18.10.6.4 si hace falta o 18.10.6.5 si no.
"""

import muro_especial_calculo as mc
from muro_especial_coherencia import c_minimo_por_axial
from muro_especial_chequeos import ACI, REMISION, declarado, dos_lecturas, faltan, fila, incompleto

NECESIDAD = "Necesidad de elemento de borde"
SIN = "Borde sin elemento especial: "


def eje_neutro(v, k):
    """(c en mm o None, origen). Dado con su fuente o calculado por equilibrio; nunca supuesto."""
    if v["c"] is not None:
        if v["fuente_c"] is None or v["Pu"] is None:
            return None, "borde.c se acepta con borde.fuente_c y con seccion_critica.Pu para contrastarlo"
        minimo = c_minimo_por_axial(v["Pu"], v["bw"], v["fc"], mc.beta_1(v["fc"]))
        if v["c"] < v["lw"] / 2.0 and not mc.no_mayor(minimo, v["c"]):
            return None, ("borde.c = %g m no concuerda con Pu: con armado simetrico el hormigon solo ya pide "
                          "%.3f m (Pu / (0.85 f'c bw beta1))" % (v["c"], minimo))
        return v["c"] * 1000.0, "dato: " + v["fuente_c"]
    armado = v["armado_para_c"]
    if armado is None or v["Pu"] is None or v["rho_l"] is None:
        return None, "sin dato: declare borde.c, o borde.armado_para_c con seccion_critica.Pu y refuerzo.rho_l"
    c = mc.eje_neutro_por_equilibrio(v["Pu"] * 1000.0, k["lw"], k["bw"], v["fc"], v["fy"], v["rho_l"],
                                     armado["As_extremo_mm2"], armado["d_extremo"] * 1000.0)
    if c is None:
        return None, "el equilibrio no tiene solucion con el eje neutro dentro de la seccion"
    return c, "equilibrio con Pu, bloque de 0.85 f'c y acero elastoplastico (ACI 318-25 22.2, p. 438)"


def _por_desplazamiento(v, k, c, origen):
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


def _por_esfuerzo(v, k):
    """18.10.6.3, p. 357: hace falta si la compresion en la fibra extrema supera 0.2 f'c."""
    if v["Pu"] is None or v["Mu"] is None:
        return None, None, None, "Faltan seccion_critica.Pu o seccion_critica.Mu de la combinacion con sismo."
    esfuerzo = mc.esfuerzo_fibra_extrema(v["Pu"] * 1000.0, v["Mu"] * 1e6, k["lw"], k["bw"])
    limite = 0.2 * v["fc"]
    return not mc.no_mayor(esfuerzo, limite), esfuerzo, limite, None


def _deriva_o_ancho(v, k, c, ve, elemento):
    """18.10.6.2(b)(ii) o (iii), p. 356: basta con una de las dos."""
    nombre, clausula = "Borde: ancho o capacidad de deriva", REMISION + ACI + "18.10.6.2(b)(ii) y (iii), p. 356"
    if elemento is None or elemento["b"] is None:
        return incompleto(nombre, None, None, "", clausula, "Falta borde.elemento.b.")
    b = elemento["b"] * 1000.0
    minimo = mc.ancho_minimo_por_estabilidad(c, k["lw"])
    detalle = {"b_minimo_ii_m": round(minimo / 1000.0, 6), "b_m": elemento["b"]}
    if mc.no_mayor(minimo, b):
        return fila(nombre, minimo / 1000.0, b / 1000.0, "m", clausula, detalle=detalle, via="(ii)")
    if ve is None:
        return incompleto(nombre, None, None, "", clausula, "b no alcanza por (ii) y sin cortante de diseno "
                          "no se puede evaluar la capacidad de deriva de (iii).")
    demanda = 1.5 * mc.deriva_de_diseno(v["delta_u"], v["hwcs"])
    capacidad = mc.capacidad_deriva(k["lw"], b, c, ve, v["fc"], k["acv"])
    return fila(nombre, demanda, capacidad, "", clausula, detalle=detalle, via="(iii)")


def _altura_confinada(v, k, ve, elemento):
    """Mu y Vu son los de la combinacion en la seccion critica, sin amplificar (Fig. R18.10.3.3, p. 352)."""
    nombre, clausula = "Borde: altura confinada", REMISION + ACI + "18.10.6.2(b)(i), p. 356"
    if ve is None or (v["Vu"] is not None and not mc.no_mayor(v["Vu"] * 1000.0, ve)):
        return incompleto(nombre, None, None, "m", clausula, "seccion_critica.Vu no concuerda con el cortante "
                          "del muro: es el de la combinacion, sin amplificar, y no puede pasar del cortante de "
                          "diseno amplificado" + ("." if ve is not None else ", que falta."))
    if v["Mu"] is None or v["Vu"] is None or elemento is None or elemento["extension_vertical"] is None:
        return incompleto(nombre, None, None, "m", clausula,
                          "Faltan seccion_critica.Mu, seccion_critica.Vu o borde.elemento.extension_vertical.")
    minima = mc.altura_confinada_minima(k["lw"], v["Mu"] * 1e6, v["Vu"] * 1000.0)
    return fila(nombre, minima / 1000.0, elemento["extension_vertical"], "m", clausula)


def _geometria_especial(v, k, c, el):
    filas = []
    nombre, clausula = "Borde: longitud del elemento", REMISION + ACI + "18.10.6.4(a), p. 357"
    if c is None or el["l_be"] is None:
        filas.append(incompleto(nombre, None, None, "m", clausula, "Faltan el eje neutro c o borde.elemento.l_be."))
    else:
        filas.append(fila(nombre, mc.longitud_borde_minima(c, k["lw"]) / 1000.0, el["l_be"], "m", clausula))
    nombre, clausula = "Borde: ancho por altura libre", REMISION + ACI + "18.10.6.4(b), p. 357"
    if v["hu"] is None or el["b"] is None:
        filas.append(incompleto(nombre, None, None, "m", clausula, "Faltan muro.hu o borde.elemento.b."))
    else:
        filas.append(fila(nombre, v["hu"] / 16.0, el["b"], "m", clausula))
    # 18.10.6.4(c): con una condicion sin declarar se aplica, que es lo exigente.
    if k["razon_vn"] >= 2.0 and v["continuo_base_a_tope"] is not False and v["seccion_critica_unica"] is not False:
        nombre, clausula = "Borde: ancho minimo de 300 mm", REMISION + ACI + "18.10.6.4(c), p. 357"
        if c is None or el["b"] is None:
            filas.append(incompleto(nombre, None, None, "m", clausula, "Faltan el eje neutro c o borde.elemento.b."))
        elif mc.no_mayor(0.375 * k["lw"], c):
            filas.append(fila(nombre, 0.300, el["b"], "m", clausula))
    return filas


def _transversal_especial(v, el):
    filas = []
    nombre = "Borde: separacion del refuerzo transversal"
    clausula = REMISION + ACI + "18.10.6.4(e), p. 357; 18.7.5.3, p. 338; Tabla 18.10.6.5(b), p. 363"
    falta = faltan(el, nombre, "m", clausula, "s", "hx", "db_long", "l_be", "b")
    if falta:
        filas.append(falta)
    else:
        maxima = mc.separacion_maxima_borde_especial(min(el["l_be"], el["b"]) * 1000.0, el["db_long"] * 1000.0,
                                                     v["fy"], el["hx"] * 1000.0)
        filas.append(fila(nombre, el["s"], maxima / 1000.0, "m", clausula))
    nombre, clausula = "Borde: separacion entre barras soportadas", REMISION + ACI + "18.10.6.4(f), p. 357"
    falta = faltan(el, nombre, "m", clausula, "hx", "b")
    filas.append(falta or fila(nombre, el["hx"], mc.hx_maximo_borde_especial(el["b"] * 1000.0) / 1000.0, "m", clausula))
    clausula = REMISION + ACI + "18.10.6.4(g), Tabla 18.10.6.4(g), p. 358"
    nombre = "Borde: confinamiento, ramas que cruzan "
    falta = faltan(el, nombre + "bc1 y bc2", "mm2", clausula, "l_be", "b", "bc1", "bc2", "s", "Ash1_mm2", "Ash2_mm2")
    if falta:
        return filas + [falta]
    cuantia = mc.confinamiento_requerido(el["l_be"] * el["b"], el["bc1"] * el["bc2"], v["fc"], v["fyt"])
    for clave, dimension in (("Ash1_mm2", "bc1"), ("Ash2_mm2", "bc2")):
        requerido = cuantia * el["s"] * 1000.0 * el[dimension] * 1000.0
        filas.append(fila(nombre + dimension, requerido, el[clave], "mm2", clausula,
                          detalle={"Ash_sobre_s_bc": round(cuantia, 6)}))
    return filas


def _sin_elemento(v, k, c, ve):
    """18.10.6.5, p. 363: lo que se exige cuando no hace falta elemento especial."""
    sin = v["sin_elemento"]
    clausula_a = REMISION + ACI + "18.10.6.5(a), p. 363"
    clausula_b = REMISION + ACI + "18.10.6.5(b) y Tabla 18.10.6.5(b), p. 363; 18.7.5.2(e), p. 336"
    if sin is None:
        return [incompleto(SIN + "ganchos y estribos", None, None, "", clausula_a,
                           "No hace falta elemento especial: declare borde.sin_elemento para revisar 18.10.6.5.")]
    filas = []
    nombre = SIN + "ganchos del refuerzo horizontal"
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
    nombre = SIN + "estribos"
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
        limites = [mc.separacion_tabla_borde(v["fy"], sin["db_long"] * 1000.0, zona) / 1000.0
                   for zona in (sin["zona_critica"] is not False, sin["zona_critica"] is True)]
        filas.append(dos_lecturas(fila(nombre, sin["s_borde"], limites[0], "m", clausula_b, detalle=detalle),
                                  fila(nombre, sin["s_borde"], limites[1], "m", clausula_b, detalle=detalle),
                                  "Declare borde.sin_elemento.zona_critica: dentro del mayor de lw y Mu/(4 Vu) "
                                  "desde la seccion critica la separacion maxima es menor."))
    nombre = SIN + "barras soportadas"
    filas.append(faltan(sin, nombre, "m", clausula_b, "hx") or fila(nombre, sin["hx"], 0.350, "m", clausula_b))
    nombre = SIN + "longitud estribada"
    if c is None or sin["longitud_estribada"] is None:
        filas.append(incompleto(nombre, None, None, "m", clausula_b,
                                "Faltan el eje neutro c o borde.sin_elemento.longitud_estribada."))
    else:
        filas.append(fila(nombre, mc.longitud_borde_minima(c, k["lw"]) / 1000.0, sin["longitud_estribada"], "m",
                          clausula_b))
    return filas


def borde(v, k, ve):
    """(datos, filas) de 18.10.6. `ve` es el cortante de diseno en N, o None."""
    c, origen = eje_neutro(v, k)
    datos = {"metodo": v["metodo"], "requiere_elemento_especial": None, "demanda": None, "limite": None,
             "c_m": None if c is None else round(c / 1000.0, 6), "origen_c": origen}
    clausula = REMISION + ACI + "18.10.6.1 a 18.10.6.3, p. 355-357"
    if v["metodo"] is None:
        return datos, [incompleto(NECESIDAD, None, None, "", clausula,
                                  "Declare borde.metodo: \"desplazamiento\" (18.10.6.2) o \"esfuerzo\" (18.10.6.3).")]
    por_desplazamiento = v["metodo"] == "desplazamiento"
    requiere, demanda, limite, motivo = _por_desplazamiento(v, k, c, origen) if por_desplazamiento else _por_esfuerzo(v, k)
    if requiere is None:
        return datos, [incompleto(NECESIDAD, None, None, "", clausula, motivo)]
    datos.update(requiere_elemento_especial=requiere, demanda=round(demanda, 6), limite=round(limite, 6),
                 unidad="" if por_desplazamiento else "MPa")
    if not requiere:
        return datos, _sin_elemento(v, k, c, ve)
    elemento = v["elemento"]
    filas = []
    if por_desplazamiento:
        filas += [_deriva_o_ancho(v, k, c, ve, elemento), _altura_confinada(v, k, ve, elemento)]
    if elemento is None:
        return datos, filas + [incompleto("Borde: elemento especial", None, None, "", REMISION + ACI +
                                          "18.10.6.4, p. 357-358", "Hace falta elemento especial de borde y no "
                                          "se declaro borde.elemento.")]
    return datos, filas + _geometria_especial(v, k, c, elemento) + _transversal_especial(v, elemento)
