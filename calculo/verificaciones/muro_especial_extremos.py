# -*- coding: utf-8 -*-
"""Elementos de borde por extremo del muro especial (ACI 318-25 SI 18.10.6).

Un muro rectangular con armado simetrico tiene un solo eje neutro y se revisa una vez. Con ala,
con armado distinto en cada extremo o con `borde.extremo_1` y `borde.extremo_2`, cada extremo se
revisa con el eje neutro del sentido que lo comprime. Con `nivel`, la necesidad de elemento
especial sale de la seccion critica y de la altura del nivel sobre ella.
"""

import muro_especial_borde as mb
import muro_especial_calculo as mc
import muro_especial_demandas as md
import muro_especial_seccion as ms
from muro_especial_chequeos import ACI, REMISION, incompleto
from muro_especial_coherencia import c_minimo_por_axial

NECESIDAD = "Necesidad de elemento de borde"
DIFERENCIA_C = 0.05              # c declarado y calculado se avisan si difieren mas que esto
MARGEN_NECESIDAD = 0.05          # 18.10.6.2(a): demanda y limite mas cerca que esto, y la respuesta depende del armado
EQUILIBRIO = "equilibrio con Pu, bloque de 0.85 f'c y acero elastoplastico (ACI 318-25 22.2, p. 438)"
SIN_DATO = "sin dato: declare borde.c, o borde.armado_para_c con seccion_critica.Pu y refuerzo.rho_l"


def _c_declarado(v):
    """(c en mm o None, origen) del eje neutro declarado, contrastado con el axial de la seccion critica."""
    pu = v["Pu"] if v["critica"] is None else v["critica"]["Pu"]
    if v["fuente_c"] is None or pu is None:
        return None, "borde.c se acepta con borde.fuente_c y con seccion_critica.Pu para contrastarlo"
    minimo = c_minimo_por_axial(pu, v["bw"], v["fc"], mc.beta_1(v["fc"]))
    if v["c"] < v["lw"] / 2.0 and not mc.no_mayor(minimo, v["c"]):
        return None, ("borde.c = %g m no concuerda con Pu: con armado simetrico el hormigon solo ya pide "
                      "%.3f m (Pu / (0.85 f'c bw beta1))" % (v["c"], minimo))
    return v["c"] * 1000.0, "dato: " + v["fuente_c"]


def eje_neutro(v, k, m, flex, n, avisos):
    """(c en mm o None, origen) del sentido que comprime el extremo n. Calculado o dado con su fuente; nunca supuesto."""
    de_la_critica = v["nivel"] is not None and v["metodo"] == "desplazamiento"
    if flex is None or de_la_critica:
        if v["c"] is None:
            return None, ("revisando un nivel por desplazamiento, c es el de la seccion critica: declare borde.c "
                          "con borde.fuente_c" if de_la_critica else SIN_DATO if not m["con_ala"] else
                          "sin dato: " + (m["motivo"] or "falta seccion_critica.Pu"))
        if m["con_ala"] and not de_la_critica:
            return None, "en un muro con ala c depende del sentido: no basta borde.c; " + (m["motivo"] or "falta Pu")
        return _c_declarado(v)
    c = flex["c"][n]
    if c is None or c > k["lw"]:
        return None, "el equilibrio no tiene solucion con el eje neutro dentro de la seccion"
    if v["c"] is None:
        return c, EQUILIBRIO
    declarado, origen = _c_declarado(v)
    if declarado is None:
        return None, origen
    if abs(declarado - c) > DIFERENCIA_C * max(declarado, c):
        avisos.append("borde.c declarado (%.3f m) difiere del calculado al comprimir el extremo %d (%.3f m): se usa "
                      "el mayor." % (declarado / 1000.0, n, c / 1000.0))
    return max(c, declarado), EQUILIBRIO if c >= declarado else origen


def _extremos(v, k, m, flex, avisos):
    """Extremos que hay que revisar: uno solo si el muro es simetrico y los dos bordes se declaran iguales."""
    ejes = {n: eje_neutro(v, k, m, flex, n, avisos if n == 1 or m["con_ala"] else []) for n in (1, 2)}
    distintos = None not in (ejes[1][0], ejes[2][0]) and abs(ejes[1][0] - ejes[2][0]) > 1e-9 * k["lw"]
    if not (m["con_ala"] or v["extremos"] is not None or distintos):
        return [{"n": None, "c": ejes[1][0], "origen": ejes[1][1], "elemento": v["elemento"],
                 "sin": v["sin_elemento"], "ala": None, "vista": None, "sufijo": "", "m": m}]
    lista = []
    for n in (1, 2):
        propio = v["extremos"][n] if v["extremos"] is not None else {"elemento": v["elemento"], "sin_elemento": v["sin_elemento"]}
        vista = m["geometria"] if m["geometria"] is None or n == 1 else ms.espejo(k["lw"], m["geometria"], ())[0]
        lista.append({"n": n, "c": ejes[n][0], "origen": ejes[n][1], "elemento": propio["elemento"],
                      "sin": propio["sin_elemento"], "ala": m["alas"][n], "vista": vista if m["con_ala"] else None,
                      "sufijo": " [extremo %d]" % n, "indefinido": m["con_ala"] and m["geometria"] is None, "m": m})
    return lista


def _en_nivel(v, k, ext):
    """Necesidad de elemento especial en un nivel sobre la seccion critica: (requiere, demanda, limite, motivo, zona).

    Por desplazamiento (18.10.6.2(b)(i), p. 356) el elemento sigue hasta el mayor de lw y Mu/(4 Vu) sobre la
    seccion critica. Por esfuerzo (18.10.6.3, p. 357) hace falta sobre 0.2 f'c y puede dejarse bajo 0.15 f'c.
    """
    nivel = v["nivel"]
    declarado = nivel["especial_abajo"] if nivel["fuente"] is not None else None
    falta = ("Declare nivel.elemento_especial_en_seccion_critica con nivel.fuente: sale de revisar la seccion "
             "critica, y de ello depende si el elemento sigue en este nivel.")
    if v["metodo"] == "desplazamiento":
        critica = v["critica"]
        if critica["Mu"] is None or critica["Vu"] is None:
            return None, None, None, "Faltan seccion_critica.Mu y seccion_critica.Vu: con ellos se sabe si el nivel " \
                                     "queda dentro de la altura confinada.", None
        mayor = md.extremos_del_momento(critica["Mu"], [critica["Pu"], critica["Pu_min"]], ext["m"]["excentricidad"])[0]
        zona = mc.altura_confinada_minima(k["lw"], mayor * 1e6, critica["Vu"] * 1000.0) / 1000.0
        dentro = mc.no_mayor(nivel["altura"], zona)
        if declarado is None:
            return None, None, None, falta, dentro
        return declarado and dentro, nivel["altura"], zona, None, dentro
    esfuerzo = mb.esfuerzo_extremo(v, k, ext)
    if esfuerzo is None:
        return None, None, None, "Faltan nivel.Pu o nivel.Mu de la combinacion con sismo.", None
    if not mc.no_mayor(esfuerzo, 0.2 * v["fc"]):
        return True, esfuerzo, 0.2 * v["fc"], None, None
    if mc.no_mayor(0.15 * v["fc"], esfuerzo) and declarado is None:
        return None, None, None, "La compresion del nivel esta entre 0.15 f'c y 0.2 f'c. " + falta, None
    return mc.no_mayor(0.15 * v["fc"], esfuerzo) and declarado, esfuerzo, 0.15 * v["fc"], None, None


def _al_borde(v, k, ext, demanda, limite, requiere):
    """Aviso si 18.10.6.2(a) se decide por menos de MARGEN_NECESIDAD: el resultado depende del armado supuesto."""
    if abs(demanda - limite) > MARGEN_NECESIDAD * limite:
        return []
    c_limite = k["lw"] / (600.0 * demanda) / 1000.0
    return ["Necesidad de elemento de borde%s: 1.5 du/hwcs = %.5f y lw/(600 c) = %.5f difieren %.1f %%, menos del "
            "margen de %g %%. %s elemento especial con c = %.3f m y dejaria de ser asi con c %s %.3f m (%.1f %% de "
            "diferencia): c sale del armado supuesto, revise el del extremo traccionado y el del ala."
            % (ext["sufijo"], demanda, limite, 100.0 * abs(demanda - limite) / limite, 100.0 * MARGEN_NECESIDAD,
               "Hace falta" if requiere else "No hace falta", ext["c"] / 1000.0, "menor que" if requiere else
               "mayor o igual que", c_limite, 100.0 * abs(c_limite - ext["c"] / 1000.0) / (ext["c"] / 1000.0))]


def _un_extremo(v, k, ext, ve, avisos):
    """(datos, filas) de un extremo."""
    c, por_desplazamiento = ext["c"], v["metodo"] == "desplazamiento"
    datos = {"metodo": v["metodo"], "requiere_elemento_especial": None, "demanda": None, "limite": None,
             "c_m": None if c is None else round(c / 1000.0, 6), "origen_c": ext["origen"]}
    clausula = REMISION + ACI + "18.10.6.1 a 18.10.6.3, p. 355-357"
    nombre, zona = NECESIDAD + ext["sufijo"], None
    if ext.get("indefinido"):
        return datos, [incompleto(nombre, None, None, "", clausula, "La seccion con ala no quedo definida: "
                                  "sin el ancho efectivo no se revisa el borde.")]
    if v["nivel"] is not None:
        requiere, demanda, limite, motivo, zona = _en_nivel(v, k, ext)
    elif por_desplazamiento:
        requiere, demanda, limite, motivo = mb.por_desplazamiento(v, k, c, ext["origen"])
        if requiere is not None:
            avisos += _al_borde(v, k, ext, demanda, limite, requiere)
    else:
        requiere, demanda, limite, motivo = mb.por_esfuerzo(v, k, ext)
    if requiere is None:
        return datos, [incompleto(nombre, None, None, "", clausula, motivo)]
    datos.update(requiere_elemento_especial=requiere, demanda=round(demanda, 6), limite=round(limite, 6),
                 unidad="m" if v["nivel"] is not None and por_desplazamiento else "" if por_desplazamiento else "MPa")
    if not requiere:
        return datos, mb.sin_elemento(v, k, ext, ve, zona)
    filas = []
    if por_desplazamiento and v["nivel"] is None:
        filas += [mb.deriva_o_ancho(v, k, ext, ve), mb.altura_confinada(v, k, ext, ve)]
    if ext["elemento"] is None:
        return datos, filas + [incompleto("Borde: elemento especial" + ext["sufijo"], None, None, "", REMISION + ACI +
                                          "18.10.6.4, p. 357-358", "Hace falta elemento especial de borde y no "
                                          "se declaro borde.elemento.")]
    return datos, filas + mb.geometria_especial(v, k, ext) + mb.transversal_especial(v, ext)


def borde(v, k, ve, m, flex, avisos):
    """(datos, filas) de 18.10.6. `ve` es el cortante de diseno en N, o None."""
    if v["metodo"] is None:
        primero = _extremos(v, k, m, flex, [])[0]
        datos = {"metodo": None, "requiere_elemento_especial": None, "demanda": None, "limite": None,
                 "c_m": None if primero["c"] is None else round(primero["c"] / 1000.0, 6), "origen_c": primero["origen"]}
        return datos, [incompleto(NECESIDAD, None, None, "", REMISION + ACI + "18.10.6.1 a 18.10.6.3, p. 355-357",
                                  "Declare borde.metodo: \"desplazamiento\" (18.10.6.2) o \"esfuerzo\" (18.10.6.3).")]
    extremos = _extremos(v, k, m, flex, avisos)
    resultados = [_un_extremo(v, k, ext, ve, avisos) for ext in extremos]
    if len(extremos) == 1:
        return resultados[0]
    # El resumen es el del extremo con el eje neutro mayor; el detalle de los dos va en `extremos`.
    orden = sorted(range(2), key=lambda i: -(extremos[i]["c"] or 0.0))
    datos = dict(resultados[orden[0]][0])
    datos["extremos"] = [dict(resultados[i][0], extremo=i + 1) for i in range(2)]
    return datos, resultados[0][1] + resultados[1][1]
