# -*- coding: utf-8 -*-
"""Filas de flexocompresion y de alas del muro especial (ACI 318-25 SI 18.10.5, 22.2, 22.4 y 21.2.2).

Arma la seccion (alma, vuelos efectivos de las alas y acero) con la entrada leida, la resuelve
en los dos sentidos con muro_especial_seccion y devuelve las filas y lo que usan los demas
chequeos: el eje neutro c de cada sentido, el mayor Mn y el cortante asociado.
El extremo 1 esta en x = 0. El sentido n comprime el extremo n.
"""

import muro_especial_calculo as mc
import muro_especial_demandas as md
import muro_especial_seccion as ms
from muro_especial_chequeos import ACI, REMISION, dos_lecturas, fila, incompleto, sin_conformidad

D_ACERO_EXTREMO = 75.0           # mm: distancia supuesta de la cara al acero extremo si no hay barras concentradas
DIFERENCIA_DC = 0.10             # el dato externo de demanda/capacidad se avisa si difiere mas que esto
NOMBRE, NOMBRE_EXTERNO = "Flexocompresion", "Flexocompresion (dato externo)"
CLAUSULA = (REMISION + ACI + "18.10.5.1 y 18.10.5.2, p. 355; 22.2, p. 438-439; 22.4, p. 440; phi 21.2.2, "
            "p. 432-433 / CDCRD T5 5.5.3 y Tabla 21, p. 343")
CLAUSULA_ALA = REMISION + ACI + "18.10.5.2, p. 355"
MOTIVO_PHI = ("Con el phi de CDCRD T5, Tabla 21 (p. 343) cumple y con el de ACI 318-25 no. La Tabla 21 imprime "
              "0.75 + 0.15 (et - ety)/0.003 en la transicion con estribos, donde ACI 318-25, Tabla 21.2.2 (p. 432) "
              "da 0.65 + 0.25 (et - ety)/0.003, y no trae el tope de 21.2.2.3 (p. 433) para 0.1 f'c Ag <= Pn <= Pn,bal.")


def alas_efectivas(v):
    """({1: ala o None, 2: ala o None}, motivos). Cada ala: espesor, vuelo efectivo total y cuantia, en mm.

    Con algun motivo la seccion no queda definida y nada que dependa de ella se calcula.
    """
    alas, motivos = {1: None, 2: None}, []
    for n in (1, 2):
        ala = v["alas"][n]
        if ala is None:
            continue
        nombre, efectivos = "seccion.ala_%d" % n, {}
        if v["altura_sobre"] is None:
            motivos.append("falta muro.hwcs: el vuelo efectivo de %s no pasa del 25 %% de la altura del muro sobre "
                           "la seccion" % nombre)
            continue
        for lado in ("a", "b"):
            vuelo, vecina = ala["vuelo_" + lado], ala["alma_vecina_" + lado]
            if vuelo > 0.0 and vecina is None and ala["sin_alma_vecina_" + lado] is not True:
                motivos.append("declare %s.alma_vecina_%s (distancia al alma del muro vecino) o "
                               "%s.sin_alma_vecina_%s = true" % (nombre, lado, nombre, lado))
                break
            efectivos[lado] = ms.vuelo_efectivo(vuelo * 1000.0, None if vecina is None else vecina * 500.0,
                                                v["altura_sobre"] * 1000.0)
        else:
            alas[n] = {"tf": ala["espesor"] * 1000.0, "vuelo": efectivos["a"] + efectivos["b"], "rho": ala["rho_l"],
                       "vuelo_a": efectivos["a"], "vuelo_b": efectivos["b"]}
    return alas, motivos


def _piezas(k, alas, rho_alma):
    return ms.piezas(k["lw"], k["bw"], rho_alma, *[None if a is None else (a["tf"], a["vuelo"], a["rho"] or 0.0)
                                                   for a in (alas[1], alas[2])])


def modelo(v, k):
    """Seccion del muro: alas efectivas, geometria y, si el acero esta declarado, lo que hace falta para resolverla."""
    alas, motivos = alas_efectivas(v)
    m = {"alas": alas, "motivos_ala": motivos, "geometria": None, "piezas": None, "barras": None, "motivo": None,
         "con_ala": any(a is not None for a in v["alas"].values())}
    if motivos:
        m["motivo"] = "; ".join(motivos)
        return md.preparar(v, k, m)
    m["geometria"] = _piezas(k, alas, 0.0)
    if v["barras"] is None:
        m["motivo"] = ("no se declaro el acero concentrado: seccion.concentrado (lista de {x, As_mm2}, vacia si no "
                       "lo hay) o borde.armado_para_c")
    elif v["rho_l"] is None:
        m["motivo"] = "falta la cuantia vertical del alma: refuerzo.rho_l, o db_l, s_l y capas"
    elif any(a is not None and a["rho"] is None for a in alas.values()):
        m["motivo"] = "falta la cuantia vertical del ala: rho_l, o db_l, s_l y capas en seccion.ala_1 o ala_2"
    else:
        m["piezas"] = _piezas(k, alas, v["rho_l"])
        m["barras"] = tuple((x * 1000.0, area) for x, area in v["barras"])
    return md.preparar(v, k, m)


def _vista(m, lw, sentido):
    """(piezas, barras, dt) vistos desde el extremo que se comprime."""
    piezas, barras = (m["piezas"], m["barras"]) if sentido == 1 else ms.espejo(lw, m["piezas"], m["barras"])
    lejanas = [x for x, area in barras if x > lw / 2.0 and area > 0.0]
    return piezas, barras, (max(lejanas) if lejanas else lw - D_ACERO_EXTREMO)


def _casos(m):
    """(sentido, Pu en N, |Mu| en el centroide en N mm, demanda) que hay que resistir."""
    return [(d["sentido"], d["Pu"] * 1000.0, abs(d["Mu_centroide"]) * 1e6, d) for d in m["demandas"]]


def resolver(v, k, m):
    """Resuelve los dos sentidos. Devuelve None si la seccion no se puede resolver; si no, un diccionario con
    `c` (mm, por sentido, con el axial mayor), `mn_max` (N mm), `puntos` y `dt`."""
    if m["piezas"] is None or v["Pu"] is None:
        return None
    axiales = sorted({p * 1000.0 for p in [v["Pu"], v["Pu_min"]] + [c["Pu"] for c in v["combinaciones"] or []]
                      if p is not None})
    flex = {"c": {}, "puntos": {}, "dt": {}, "mn_max": None, "axiales": axiales}
    for sentido in (1, 2):
        piezas, barras, dt = _vista(m, k["lw"], sentido)
        puntos = ms.resolver(piezas, barras, v["fc"], v["fy"], k["lw"], dt, tuple(axiales))
        flex["puntos"][sentido], flex["dt"][sentido] = {p["pu"]: p for p in puntos}, dt
        mayor = puntos[-1]["nominal"]                                  # c crece con el axial
        flex["c"][sentido] = None if mayor is None else mayor["c"]
        for punto in puntos:
            if punto["nominal"] is not None:
                flex["mn_max"] = max(flex["mn_max"] or 0.0, punto["nominal"]["Mn"])
    return flex


def cortante_de_mn(v, m, flex):
    """Cortante asociado al desarrollo de Mn (21.2.4.1, p. 435; CDCRD T5 5.5.5.1, p. 344-345), en N, o None.

    Mn es el mayor de los calculados con los axiales mayorados de las combinaciones con sismo, en los dos
    sentidos. Se lleva a cortante con la relacion Mu/Vu de la seccion critica (Fig. R18.10.3.3, p. 352), con
    Mu en el centroide; si el traslado da dos valores, el menor, que es el que da mas cortante.
    """
    if flex is None or flex["mn_max"] is None or v["nivel"] is not None or None in (m["Mu_menor"], v["Vu"]) or \
            m["Mu_menor"] <= 0:
        return None
    return flex["mn_max"] * v["Vu"] * 1000.0 / (m["Mu_menor"] * 1e6)


def _razon(flex, caso, lectura):
    sentido, pu, mu, _ = caso
    punto = flex["puntos"][sentido][pu][lectura]
    capacidad = 0.0 if punto is None else punto["phiMn"]
    return (mu / capacidad if capacidad > 0.0 else float("inf")), punto


def _peor(m, flex, lectura):
    """(razon, caso, punto) de mayor demanda/capacidad en la lectura de phi dada."""
    peor = None
    for caso in _casos(m):
        razon, punto = _razon(flex, caso, lectura)
        if peor is None or razon > peor[0]:
            peor = (razon, caso, punto)
    return peor


def _sentidos_que_fallan(m, flex, lectura):
    return {caso[0] for caso in _casos(m) if _razon(flex, caso, lectura)[0] > 1.0 + mc.TOLERANCIA}


def _fila(m, flex, lectura):
    razon, (sentido, pu, mu, demanda), punto = _peor(m, flex, lectura)
    detalle = {"sentido": sentido, "comprime": "extremo %d" % sentido, "axial": demanda["origen"],
               "Pu_kN": round(pu / 1000.0, 3), "Mu_declarado_kNm": round(demanda["Mu"], 3),
               "excentricidad_m": round(m["excentricidad"], 6), "Mu_centroide_kNm": round(demanda["Mu_centroide"], 3)}
    if punto is not None:
        detalle.update(phi=round(punto["phi"], 6), c_m=round(punto["c"] / 1000.0, 6), et=round(punto["et"], 6))
    return fila(NOMBRE, mu / 1e6, 0.0 if punto is None else punto["phiMn"] / 1e6, "kN m", CLAUSULA, detalle=detalle)


def _externa(v):
    """Sin acero declarado la flexocompresion no se calcula: se acepta la relacion del programa, con su fuente."""
    clausula = REMISION + ACI + "18.10.5.1, p. 355; 22.4"
    if v["dc"] is None or v["fuente_dc"] is None:
        return incompleto(NOMBRE_EXTERNO, None, None, "", clausula, "Sin el acero de la seccion no se calcula la "
                          "flexocompresion: declare seccion.concentrado o borde.armado_para_c, o "
                          "flexocompresion.dc (demanda/capacidad) con flexocompresion.fuente.")
    return fila(NOMBRE_EXTERNO, v["dc"], 1.0, "", clausula, fuente=v["fuente_dc"],
                nota="Dato del programa de analisis, no calculado aqui.")


def _axial_maximo(v, m, flex):
    """22.4.2.1 y Tabla 22.4.2.1, p. 440: Pu <= phi 0.80 Po, con phi = 0.65 (Tabla 21.2.2 (b), p. 432)."""
    mayor = flex["axiales"][-1]
    if mayor <= 0.0:
        return []
    po, maximo = ms.axial_maximo(m["piezas"], m["barras"], v["fc"], v["fy"])
    return [fila("Compresion axial maxima", mayor / 1000.0, ms.PHI_COMPRESION * maximo / 1000.0, "kN",
                 REMISION + ACI + "18.10.5.1, p. 355; 22.4.2.1 y Tabla 22.4.2.1, p. 440; Tabla 21.2.2, p. 432",
                 detalle={"Po_kN": round(po / 1000.0, 3)})]


def filas(v, m, flex, avisos):
    """Filas de alas y de flexocompresion. `avisos` recibe el contraste con el dato externo."""
    salida = [incompleto("Ala: ancho efectivo", None, None, "m", CLAUSULA_ALA, motivo + ".")
              for motivo in m["motivos_ala"]]
    for n in (1, 2):
        # El ala es el alma del muro de la otra direccion: lleva al menos 0.0025 (18.10.2.1, p. 347).
        if m["alas"][n] is not None:
            nombre, clausula = "Ala: cuantia longitudinal [extremo %d]" % n, REMISION + ACI + "18.10.2.1, p. 347"
            rho = m["alas"][n]["rho"]
            salida.append(fila(nombre, 0.0025, rho, "", clausula) if rho is not None else incompleto(
                nombre, None, None, "", clausula, "Falta rho_l, o db_l, s_l y capas, en seccion.ala_%d." % n))
    if flex is None:
        if m["piezas"] is None and not m["con_ala"] and v["barras"] is None:
            return salida + [_externa(v)]
        motivo = m["motivo"] or "falta seccion_critica.Pu"
        return salida + [incompleto(NOMBRE, None, None, "kN m", CLAUSULA, "La seccion no se puede resolver: "
                                    + motivo + ".")]
    if not _casos(m):
        return salida + [incompleto(NOMBRE, None, None, "kN m", CLAUSULA, "Falta seccion_critica.Mu, o "
                                    "seccion_critica.combinaciones con Pu y Mu.")]
    ch = dos_lecturas(_fila(m, flex, "aci"), _fila(m, flex, "codigo"), MOTIVO_PHI)
    discordancia = md.discordancia(v)
    if discordancia:
        # Vale tambien si no cumple: con una combinacion que falta o esta mal no se sabe cual es la demanda.
        ch = {**ch, "estado": "INCOMPLETO", "motivo": "La flexocompresion sale solo de las combinaciones, y "
              + discordancia + "."}
    elif v["combinaciones"] is None and ch["estado"] == "NO CUMPLE" and len(_sentidos_que_fallan(m, flex, "codigo")) < 2:
        ch = {**ch, "estado": "INCOMPLETO", "motivo": "seccion_critica.Mu se aplico en los dos sentidos y solo no "
              "alcanza al comprimir el extremo %d. El momento de cada sentido no es el mismo: declare "
              "seccion_critica.combinaciones con Pu y Mu con signo." % ch["detalle"]["sentido"]}
    if v["Pu_min"] is None and v["combinaciones"] is None:
        ch = sin_conformidad(ch, "Falta seccion_critica.Pu_min: con menos axial la resistencia a momento suele bajar.")
    if v["dc"] is not None:
        if v["fuente_dc"] is None:
            avisos.append("flexocompresion.dc no trae fuente: no se contrasta con la relacion calculada.")
        elif ch["ratio"] is not None:
            if abs(v["dc"] - ch["ratio"]) > DIFERENCIA_DC * max(v["dc"], ch["ratio"]):
                avisos.append("La relacion demanda/capacidad declarada (%.3f, %s) difiere de la calculada (%.3f): "
                              "revise la seccion, el armado y la cota de las fuerzas."
                              % (v["dc"], v["fuente_dc"], ch["ratio"]))
            if ch["estado"] == "CUMPLE" and not mc.no_mayor(v["dc"], 1.0):
                ch = {**ch, "estado": "INCOMPLETO", "motivo": "La relacion declarada (%g, %s) no cumple y la calculada "
                      "si: no concuerdan." % (v["dc"], v["fuente_dc"])}
    return salida + [ch] + _axial_maximo(v, m, flex)


def datos(v, k, m, flex):
    """Resumen de la seccion y del diagrama para la salida."""
    r = {"calculada": flex is not None, "alas": [], "sentidos": [], "demandas": [],
         "x_referencia_momentos_m": v["x_referencia"], "excentricidad_m": round(m["excentricidad"], 6)}
    for d in m["demandas"]:
        # Cada demanda con su momento declarado, el trasladado al centroide y, si hay diagrama, su razon.
        caso = {"origen": d["origen"], "sentido": d["sentido"], "comprime": "extremo %d" % d["sentido"],
                "Pu_kN": d["Pu"], "Mu_declarado_kNm": d["Mu"], "excentricidad_m": round(m["excentricidad"], 6),
                "Mu_centroide_kNm": round(d["Mu_centroide"], 3)}
        if flex is not None:
            punto = flex["puntos"][d["sentido"]][d["Pu"] * 1000.0]["aci"]
            if punto is not None and punto["phiMn"] > 0.0:
                caso.update(phiMn_kNm=round(punto["phiMn"] / 1e6, 3),
                            ratio=round(abs(d["Mu_centroide"]) * 1e6 / punto["phiMn"], 6))
        r["demandas"].append(caso)
    for n in (1, 2):
        ala = m["alas"][n]
        if ala is not None:
            r["alas"].append({"extremo": n, "espesor_m": round(ala["tf"] / 1000.0, 6),
                              "vuelo_efectivo_a_m": round(ala["vuelo_a"] / 1000.0, 6),
                              "vuelo_efectivo_b_m": round(ala["vuelo_b"] / 1000.0, 6),
                              "ancho_efectivo_total_m": round((k["bw"] + ala["vuelo"]) / 1000.0, 6)})
    if m["geometria"] is not None:
        area, xg, inercia = ms.propiedades(m["geometria"])
        r.update(area_m2=round(area / 1e6, 6), centroide_desde_extremo_1_m=round(xg / 1000.0, 6),
                 inercia_m4=round(inercia / 1e12, 6))
    if flex is None:
        return r
    for sentido in (1, 2):
        casos = []
        for pu in flex["axiales"]:
            punto = flex["puntos"][sentido][pu]
            caso = {"Pu_kN": round(pu / 1000.0, 3)}
            for lectura, sufijo in (("aci", ""), ("codigo", "_codigo")):
                if punto[lectura] is not None:
                    caso["phi" + sufijo] = round(punto[lectura]["phi"], 6)
                    caso["phiMn%s_kNm" % sufijo] = round(punto[lectura]["phiMn"] / 1e6, 3)
            if punto["aci"] is not None:
                caso.update(c_m=round(punto["aci"]["c"] / 1000.0, 6), et=round(punto["aci"]["et"], 6))
            if punto["nominal"] is not None:
                caso.update(Mn_kNm=round(punto["nominal"]["Mn"] / 1e6, 3),
                            c_nominal_m=round(punto["nominal"]["c"] / 1000.0, 6))
            casos.append(caso)
        r["sentidos"].append({"sentido": sentido, "comprime": "extremo %d" % sentido,
                              "dt_m": round(flex["dt"][sentido] / 1000.0, 6), "casos": casos})
    r["Mn_max_kNm"] = None if flex["mn_max"] is None else round(flex["mn_max"] / 1e6, 3)
    return r
