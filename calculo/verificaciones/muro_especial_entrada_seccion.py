# -*- coding: utf-8 -*-
"""Lectura de lo que describe la seccion y la cota: alas, acero concentrado, combinaciones, cotas y nivel.

Sin calculo normativo. Las distancias `x` se miden a lo largo de lw desde el extremo 1.
"""

import math

from muro_especial_lectura import EntradaInvalida, capas, lista, logico, numero, seccion, texto

TOLERANCIA_COTA = 0.01           # m: dos cotas mas cerca que esto son la misma seccion
VUELO_MINIMO = 0.05              # m, cordura: un vuelo menor suele ser otra unidad


def cuantia_de_barras(db, separacion, numero_capas, espesor):
    """Cuantia que dan `numero_capas` capas de barra db cada `separacion` en `espesor`; None si falta algo."""
    if None in (db, separacion, numero_capas, espesor):
        return None
    return numero_capas * math.pi * db ** 2 / 4.0 / (espesor * separacion)


def _ala(padre, clave):
    bruta = seccion(padre, clave)
    if bruta is None:
        return None
    ala = {"espesor": numero(bruta, "espesor", obligatorio=True)}
    for lado in ("a", "b"):
        ala["vuelo_" + lado] = numero(bruta, "vuelo_" + lado, "no_negativo", obligatorio=True)
        if 0.0 < ala["vuelo_" + lado] < VUELO_MINIMO:
            raise EntradaInvalida("%s.vuelo_%s = %g m es menor que %g m: revise las unidades, o declare 0 si a ese "
                                  "lado no hay ala" % (clave, lado, ala["vuelo_" + lado], VUELO_MINIMO))
        ala["alma_vecina_" + lado] = numero(bruta, "alma_vecina_" + lado)
        ala["sin_alma_vecina_" + lado] = logico(bruta, "sin_alma_vecina_" + lado)
        if ala["alma_vecina_" + lado] is not None and ala["sin_alma_vecina_" + lado]:
            raise EntradaInvalida("%s: declare alma_vecina_%s o sin_alma_vecina_%s = true, no los dos" % (clave, lado, lado))
    if ala["vuelo_a"] + ala["vuelo_b"] <= 0.0:
        raise EntradaInvalida(clave + " no tiene vuelo: sin vuelo_a ni vuelo_b no es un ala; quitela")
    ala["rho_l_dato"] = numero(bruta, "rho_l", "no_negativo")
    ala["db_l"], ala["s_l"], ala["capas"] = numero(bruta, "db_l"), numero(bruta, "s_l"), capas(bruta, clave)
    ala["rho_l_calc"] = cuantia_de_barras(ala["db_l"], ala["s_l"], ala["capas"], ala["espesor"])
    ala["rho_l"] = ala["rho_l_calc"] if ala["rho_l_dato"] is None else ala["rho_l_dato"]
    return ala


def leer_seccion(e, v):
    """Alas y acero concentrado. v["barras"]: lista de (x, As_mm2), o None si no se declaro el acero concentrado."""
    bruta = seccion(e, "seccion") or {}
    v["alas"] = {1: _ala(bruta, "ala_1"), 2: _ala(bruta, "ala_2")}
    for ala in v["alas"].values():
        if ala is not None and ala["espesor"] > v["lw"] / 2.0:
            raise EntradaInvalida("el espesor del ala pasa de lw/2: lw se mide de cara a cara, con las alas dentro")
    v["area_bruta"] = v["lw"] * v["bw"] + sum(a["espesor"] * (a["vuelo_a"] + a["vuelo_b"])
                                               for a in v["alas"].values() if a is not None)
    concentrado = lista(bruta, "concentrado", "concentrado")
    armado = v["armado_para_c"]
    if concentrado is not None and armado is not None:
        raise EntradaInvalida("declare seccion.concentrado o borde.armado_para_c, no los dos")
    if concentrado is not None:
        v["barras"] = [(numero(b, "x", "no_negativo", obligatorio=True),
                        numero(b, "As_mm2", "no_negativo", obligatorio=True)) for b in concentrado]
        if any(x > v["lw"] for x, _ in v["barras"]):
            raise EntradaInvalida("seccion.concentrado: x pasa de lw; se mide desde el extremo 1")
    elif armado is not None:
        v["barras"] = [(armado["d_extremo"], armado["As_extremo_mm2"]),
                       (v["lw"] - armado["d_extremo"], armado["As_extremo_mm2"])]
    else:
        v["barras"] = None
    if v["seccion_rectangular"] is True and any(a is not None for a in v["alas"].values()):
        raise EntradaInvalida("alcance.seccion_rectangular = true no concuerda con seccion.ala_1 o seccion.ala_2")


def _combinaciones(critica):
    brutas = lista(critica, "combinaciones", "combinaciones")
    if brutas is None:
        return None
    if not brutas:
        raise EntradaInvalida("seccion_critica.combinaciones no puede ser una lista vacia")
    leidas = []
    for b in brutas:
        if isinstance(b.get("id"), (list, dict)):
            raise EntradaInvalida("combinaciones.id debe ser un texto o un numero")
        comb = {"id": b.get("id"), "Pu": numero(b, "Pu", "libre", obligatorio=True),
                "Mu": numero(b, "Mu", "libre", obligatorio=True),
                **{clave: numero(b, clave, "libre") for clave in ("Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh")}}
        partes = [comb[clave] is not None for clave in ("Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh")]
        if any(partes) and not all(partes):
            raise EntradaInvalida("en una combinacion, Mu_Eh, Pu_Eh, Vu y Vu_Eh van juntos o no va ninguno")
        leidas.append(comb)
    return leidas


def leer_cotas_y_nivel(e, muro, critica, v):
    """Cotas de la seccion critica y, si se revisa un nivel por encima, sus fuerzas.

    Con `nivel`, v["Mu"], v["Vu"], v["Pu"] y v["Pu_min"] pasan a ser los del nivel y los de la seccion
    critica quedan en v["critica"]. v["altura_sobre"] es la altura del muro sobre la seccion revisada.
    """
    v["cota_arranque"], v["cota_critica"] = numero(muro, "cota_arranque", "libre"), numero(critica, "cota", "libre")
    v["combinaciones"] = _combinaciones(critica)
    v["x_referencia"] = numero(critica, "x_referencia_momentos", "no_negativo")
    if v["x_referencia"] is not None and v["x_referencia"] > v["lw"]:
        raise EntradaInvalida("seccion_critica.x_referencia_momentos pasa de lw; se mide desde el extremo 1")
    v["critica"], v["nivel"], v["altura_sobre"] = None, None, v["hwcs"]
    nivel = seccion(e, "nivel")
    if nivel is None:
        return
    if v["combinaciones"] is not None:
        raise EntradaInvalida("con nivel no se admite seccion_critica.combinaciones: la flexion se revisa con las "
                              "fuerzas del nivel")
    cota = numero(nivel, "cota", "libre", obligatorio=True)
    if v["cota_arranque"] is None or v["cota_critica"] is None:
        raise EntradaInvalida("nivel pide muro.cota_arranque y seccion_critica.cota")
    if cota <= v["cota_arranque"] + TOLERANCIA_COTA:
        raise EntradaInvalida("nivel.cota = %g m no esta por encima del arranque del muro (%g m): la seccion "
                              "critica se revisa sin nivel" % (cota, v["cota_arranque"]))
    if v["hwcs"] is not None:
        if cota >= v["cota_arranque"] + v["hwcs"]:
            raise EntradaInvalida("nivel.cota = %g m queda por encima del tope del muro" % cota)
        v["altura_sobre"] = v["hwcs"] - (cota - v["cota_arranque"])
    v["critica"] = {clave: v[clave] for clave in ("Mu", "Vu", "Pu", "Pu_min")}
    v["Mu"], v["Vu"] = numero(nivel, "Mu", "no_negativo", obligatorio=True), numero(nivel, "Vu", obligatorio=True)
    v["Pu"], v["Pu_min"] = numero(nivel, "Pu", "libre", obligatorio=True), numero(nivel, "Pu_min", "libre")
    if v["Pu"] is not None and v["Pu_min"] is not None and v["Pu_min"] > v["Pu"]:
        raise EntradaInvalida("nivel.Pu_min no puede ser mayor que nivel.Pu (compresion positiva)")
    v["nivel"] = {"cota": cota, "altura": cota - v["cota_arranque"],
                  "especial_abajo": logico(nivel, "elemento_especial_en_seccion_critica"),
                  "fuente": texto(nivel, "fuente")}
