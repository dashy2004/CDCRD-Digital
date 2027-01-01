# -*- coding: utf-8 -*-
"""Generador de muros estructurales especiales para paridad_verificaciones.py.

Muros rectangulares y con ala, con combinaciones (con o sin su parte sismica), conjunto,
nivel por encima de la seccion critica, momentos dados en otro eje y datos ausentes. Las
mutaciones de paridad_verificaciones_casos.py anaden los no finitos y los de tipo equivocado.
Todos los muros son inventados: no salen de ningun proyecto.
"""

import copy
import json
import math
from pathlib import Path
from random import Random
from typing import Any

EJEMPLOS = Path(__file__).resolve().parents[2] / "calculo" / "verificaciones" / "ejemplos"
MN_30 = 43739.074                # Mn del sentido 1 con Pu = 5000 kN en el muro en L del ejemplo, kN m


def _ejemplo(nombre: str) -> dict:
    return json.loads((EJEMPLOS / nombre).read_text(encoding="utf-8"))


def _con_cortante(muro: dict, factor: float) -> None:
    """Todos los cortantes del muro multiplicados por `factor`."""
    muro["cortante"]["VuEh"] *= factor
    muro["seccion_critica"]["Vu"] *= factor
    for comb in muro["seccion_critica"].get("combinaciones", []):
        if "Vu" in comb:
            comb["Vu"], comb["Vu_Eh"] = comb["Vu"] * factor, comb["Vu_Eh"] * factor


def _bajo(rng: Random) -> dict:
    """Muro bajo y largo por esfuerzo, sin elemento especial de borde; a veces en doble T."""
    muro = _ejemplo("muro_especial.json")
    muro["muro"].update(lw=8.0, bw=0.25, hw=6.0, hwcs=6.0, hn=6.0)
    muro["refuerzo"].update(rho_l=0.0030, rho_t=0.0030, rho_extremo=None)
    muro["cortante"]["VuEh"] = 1200.0
    muro["seccion_critica"].update(Mu=4000.0, Vu=1200.0, Pu=1500.0, Pu_min=800.0)
    muro["borde"] = {"metodo": "esfuerzo", "c": 0.80, "fuente_c": "dato del ejemplo",
                     "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.004}}
    if rng.random() < 0.5:
        return muro
    ala = {"espesor": 0.25, "vuelo_a": 1.0, "vuelo_b": 1.0, "alma_vecina_a": 4.0, "sin_alma_vecina_b": True,
           "rho_l": 0.0030}
    for clave in ("rho_l", "rho_t", "rho_extremo"):
        del muro["refuerzo"][clave]
    del muro["flexocompresion"], muro["cortante"]["Vn_menor_que_cortante_de_Mn"], muro["cortante"]["fuente_Mn"]
    muro["alcance"]["seccion_rectangular"] = False
    muro["seccion"] = {"ala_1": dict(ala), "ala_2": dict(ala), "concentrado": []}
    muro["borde"] = {"metodo": "esfuerzo", "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.0045}}
    muro["seccion_critica"]["combinaciones"] = [
        {"id": "Pu + E", "Pu": 1500.0, "Mu": 4000.0, "Mu_Eh": 4000.0, "Pu_Eh": 0.0, "Vu": 1200.0, "Vu_Eh": 1200.0},
        {"id": "Pu_min - E", "Pu": 800.0, "Mu": -4000.0, "Mu_Eh": -4000.0, "Pu_Eh": 0.0, "Vu": -1200.0, "Vu_Eh": -1200.0}]
    return muro


def _de_plantilla(rng: Random) -> dict:
    """Muro coherente, de los que cumplen: los dos ejemplos y sus variantes de las pruebas del motor."""
    tirada = rng.random()
    if tirada < 0.25:
        muro = _ejemplo("muro_especial.json")
        muro["cortante"]["VuEh"] = rng.choice([1200.0, 1500.0, 1500.0, 1735.0, 2000.0])
        muro["borde"]["delta_u"] = rng.choice([0.30, 0.30, 0.12, 0.40])
        if rng.random() < 0.3:          # la misma seccion 12 m por encima del arranque
            muro["cortante"]["VuEh"] = 1100.0
            muro["nivel"] = {"cota": rng.choice([10.5, 3.0]), "Mu": 15000.0, "Vu": 1100.0, "Pu": 4000.0,
                             "Pu_min": 1800.0, "elemento_especial_en_seccion_critica": rng.choice([True, True, False]),
                             "fuente": "revision de la seccion critica"}
            muro["borde"] = {"metodo": rng.choice(["desplazamiento", "esfuerzo"]), "delta_u": 0.30, "c": 1.20,
                             "fuente_c": "dato del ejemplo",
                             "sin_elemento": {"ganchos_o_estribos_U": True, "rho_borde": 0.010, "s_borde": 0.15,
                                              "db_long": 0.01905, "hx": 0.30, "longitud_estribada": 0.65}}
        return muro
    if tirada < 0.45:
        return _bajo(rng)
    muro = _ejemplo("muro_especial_ala.json")
    combinaciones = muro["seccion_critica"]["combinaciones"]
    lam = rng.choice([None, None, 2.5, 2.99, 3.01, 4.0])
    if lam is not None:                 # una combinacion de otra direccion: poco sismo en el plano del muro
        m_e = round((MN_30 + 6000.0) / lam, 3)
        combinaciones.append({"id": "30 %", "Pu": 5000.0, "Mu": m_e - 6000.0, "Mu_Eh": m_e, "Pu_Eh": 450.0,
                              "Vu": 1500.0, "Vu_Eh": 1500.0})
    # Con 1.9 el cortante de Mn y su contraste caen a lados distintos de Vn; con 1.15 solo cumple con phi = 0.75.
    _con_cortante(muro, rng.choice([1.0, 1.0, 0.9, 1.05, 1.15, 1.9, 16.0 / 15.0]))
    variante = rng.random()
    if variante < 0.10:
        combinaciones[0]["Mu_Eh"] = 290.0                 # casi nulo frente a Mn: no concluyente
    elif variante < 0.20:                               # la combinacion ya supera Mn: lambda < 1
        muro["seccion_critica"]["Mu"] = 38500.0
        combinaciones[1].update(Mu=-38500.0, Mu_Eh=-37500.0)
    elif variante < 0.30:                               # los momentos dados en otro eje
        x = rng.choice([3.0, 0.0])
        for comb in combinaciones:
            comb["Mu"] -= comb["Pu"] * (5.5125 / 2.55 - x)
            comb["Mu_Eh"] -= comb["Pu_Eh"] * (5.5125 / 2.55 - x)
        muro["seccion_critica"].update(x_referencia_momentos=x, Mu=max(abs(c["Mu"]) for c in combinaciones))
    elif variante < 0.38:
        muro["cortante"].update(Vn_menor_que_cortante_de_Mn=rng.choice([True, False]), fuente_Mn="programa")
    elif variante < 0.45:
        for comb in combinaciones:
            for clave in ("Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh"):
                del comb[clave]
    return copy.deepcopy(muro)


def _cuantia(db: Any, separacion: Any, capas: Any, espesor: float) -> Any:
    """La que dan las barras, como en el motor; None si falta algo."""
    if None in (db, separacion, capas):
        return None
    return capas * math.pi * db ** 2 / 4.0 / (espesor * separacion)


def _declarada(rng: Random, calculada: Any, sueltas: list) -> float:
    """Cuantia declarada: casi siempre la de las barras o algo menos; a veces, mas de la que dan."""
    if calculada is None:
        return rng.choice(sueltas)
    return round(calculada * rng.choice([1.0, 1.0, 0.9, 0.6, 1.25]), 5)


def _de_borde(rng: Random, rho: float, sueltas: list) -> float:
    """Cuantia de borde o de extremo: no menor que la distribuida, salvo alguna vez."""
    if rng.random() < 0.06:
        return round(rho * 0.5, 5)
    return round(max(rng.choice(sueltas), rho) + 1e-5, 5)


def _quitar(rng: Random, destino: dict, p: float) -> None:
    """Deja sin declarar, o en nulo, algun dato del objeto."""
    if destino and rng.random() < p:
        clave = rng.choice(sorted(destino))
        if rng.random() < 0.5:
            del destino[clave]
        else:
            destino[clave] = None


def _ala(rng: Random) -> dict:
    ala: dict = {"espesor": rng.choice([0.25, 0.30, 0.40]),
                 "vuelo_a": rng.choice([0.0, 0.8, 1.5, 2.5]), "vuelo_b": rng.choice([0.0, 0.0, 1.0, 2.0])}
    if ala["vuelo_a"] + ala["vuelo_b"] == 0.0:
        ala["vuelo_a"] = 1.2
    for lado in "ab":
        tirada = rng.random()
        if tirada < 0.55:
            ala["alma_vecina_" + lado] = rng.choice([3.0, 5.0, 9.0])
        elif tirada < 0.9:
            ala["sin_alma_vecina_" + lado] = True
    if rng.random() < 0.7:
        ala.update(db_l=rng.choice([0.0127, 0.0159]), s_l=rng.choice([0.20, 0.25]), capas=rng.choice([2, 2, 1, 2.0]))
    if rng.random() < 0.5:
        calculada = _cuantia(ala.get("db_l"), ala.get("s_l"), ala.get("capas"), ala["espesor"])
        ala["rho_l"] = _declarada(rng, calculada, [0.0025, 0.003, 0.002, 0.0045])
    return ala


def _elemento(rng: Random, bw: float, ala: Any) -> dict:
    l_be = rng.choice([0.45, 0.65, 0.90, 1.30])
    b = rng.choice([bw, bw, bw + 0.10]) if ala else bw
    elemento: dict = {"l_be": l_be, "b": b, "bc1": round(l_be - 0.04, 3), "bc2": round(b - 0.08, 3),
                      "s": rng.choice([0.10, 0.10, 0.125, 0.15]), "hx": rng.choice([0.15, 0.20, 0.30]),
                      "db_long": rng.choice([0.0159, 0.01905, 0.0254]),
                      "Ash1_mm2": rng.choice([400.0, 645.0, 1290.0]), "Ash2_mm2": rng.choice([142.0, 258.0, 400.0]),
                      "extension_vertical": rng.choice([3.0, 6.0, 9.0])}
    if ala and rng.random() < 0.6:
        ancho = bw + ala["vuelo_a"] + ala["vuelo_b"]
        elemento["ancho_en_ala"] = round(ancho * rng.choice([1.0, 1.0, 0.5, 1.2]), 3)
    _quitar(rng, elemento, 0.12)
    return elemento


def _sin_elemento(rng: Random, rho: float) -> dict:
    sin: dict = {"ganchos_o_estribos_U": rng.choice([True, True, False, None]),
                 "rho_borde": _de_borde(rng, rho, [0.0, 0.0, 0.006, 0.012, 0.016]),
                 "s_borde": rng.choice([0.10, 0.15, 0.20]),
                 "db_long": rng.choice([0.0159, 0.01905, 0.0254]), "hx": rng.choice([0.20, 0.30, 0.40]),
                 "longitud_estribada": rng.choice([0.30, 0.65, 1.0])}
    if rng.random() < 0.5:
        sin["zona_critica"] = rng.choice([True, False, None])
    _quitar(rng, sin, 0.15)
    return sin


def _detalle(rng: Random, bw: float, ala: Any, rho: float) -> dict:
    detalle: dict = {}
    if rng.random() < 0.8:
        detalle["elemento"] = _elemento(rng, bw, ala)
    if rng.random() < 0.8:
        detalle["sin_elemento"] = _sin_elemento(rng, rho)
    return detalle


def _borde(rng: Random, bw: float, lw: float, alas: dict, rho: float) -> dict:
    borde: dict = {"metodo": rng.choice(["desplazamiento"] * 5 + ["esfuerzo"] * 3 + [None]),
                   "delta_u": rng.choice([0.05, 0.12, 0.30, 0.45, None])}
    if rng.random() < 0.3:
        borde["c"] = rng.choice([0.25, 0.8, 1.2, round(lw * 0.45, 2)])
        if rng.random() < 0.85:
            borde["fuente_c"] = "dato del ejemplo"
    if alas or rng.random() < 0.3:
        for n in (1, 2):
            if rng.random() < 0.9:
                borde["extremo_%d" % n] = _detalle(rng, bw, alas.get("ala_%d" % n), rho)
    else:
        borde.update(_detalle(rng, bw, None, rho))
    return borde


def _separacion(rng: Random, comb: dict, vu_eh: float, vu_g: float) -> None:
    """Parte sismica de una combinacion: coherente casi siempre, o con una contradiccion."""
    signo = 1.0 if comb["Mu"] >= 0 else -1.0
    gravedad = rng.choice([0.0, 0.0, -0.05, 0.1, 0.3]) * abs(comb["Mu"])
    # Un sismo pequeno en el plano lleva a lambda mayor que 3; uno casi nulo, a no concluyente.
    parte = rng.choice([1.0] * 6 + [0.3, 0.2, 0.005, 1.6])
    comb["Mu_Eh"] = round(signo * parte * (abs(comb["Mu"]) - gravedad), 1)
    comb["Pu_Eh"] = round(signo * rng.choice([0.0, 0.0, 0.1, 0.25, -0.2]) * comb["Pu"], 1)
    comb["Vu_Eh"] = round(signo * vu_eh, 1)
    comb["Vu"] = round(signo * vu_eh + rng.choice([1.0, 1.0, 1.0, -1.0]) * vu_g, 1)
    tirada = rng.random()
    if tirada < 0.05:
        comb["Vu_Eh"] = -comb["Vu_Eh"]                    # signo suelto
    elif tirada < 0.09:
        comb["Vu_Eh"] = 0.0
    elif tirada < 0.12:
        comb["Mu_Eh"] *= 40.0                             # otra unidad
    elif tirada < 0.15:
        comb["Pu_Eh"] = round(comb["Pu"] * 3.0, 1)
    elif tirada < 0.17:
        del comb[rng.choice(["Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh"])]


def _combinaciones(rng: Random, critica: dict, cortante: dict) -> list:
    pu, pu_min, mu = critica["Pu"], critica.get("Pu_min") or critica["Pu"] * 0.5, critica["Mu"]
    lista = [{"id": "1.2D + L + E", "Pu": pu, "Mu": round(mu * rng.choice([1.0, 1.0, 0.9, 1.3]), 1)},
             {"id": rng.choice(["0.9D - E", 7, 2.5, None, True]), "Pu": pu_min,
              "Mu": -round(mu * rng.choice([1.0, 1.0, 0.95, 0.4]), 1)}]
    for i in range(rng.choice([0, 0, 0, 1, 2, 6])):
        lista.append({"id": "C%d" % (i + 3), "Pu": round(rng.uniform(pu_min, pu), 1),
                      "Mu": round(rng.choice([1.0, -1.0]) * mu * rng.uniform(0.3, 1.0), 1)})
    tirada = rng.random()
    if tirada < 0.06:
        lista = [c for c in lista if c["Mu"] >= 0]         # falta un sentido
    elif tirada < 0.10:
        lista[0]["Pu"] = round(pu_min * 0.5, 1)           # por debajo de Pu_min
    if rng.random() < 0.65:
        vu_eh, vu_g = cortante.get("VuEh") or 1000.0, abs(cortante.get("Vu_no_sismico") or 0.0)
        con_todas = rng.random() < 0.9
        for comb in lista:
            if con_todas or rng.random() < 0.5:
                _separacion(rng, comb, vu_eh, vu_g)
    return lista


def _cortante(rng: Random, fuerte: float) -> dict:
    vu_eh = round(rng.choice([300.0, 600.0, 900.0, 1500.0, 2200.0]) * fuerte, 1)
    cortante: dict = {"analisis": rng.choice(["lineal"] * 8 + ["no_lineal", None]), "VuEh": vu_eh,
                      "Vu_no_sismico": rng.choice([0.0, 0.0, 50.0, -120.0, 300.0])}
    if cortante["analisis"] == "no_lineal":
        cortante.update(Ve_no_lineal=round(vu_eh * 1.6, 1), fuente_Ve=rng.choice(["analisis no lineal", None]))
    tirada = rng.random()
    if tirada < 0.12:
        cortante.update(omega_v=rng.choice([1.2, 1.5, 1.8]), fuente_omega_v=rng.choice(["Mpr del ejemplo", None]))
    elif tirada < 0.22:
        cortante["omega_0"] = rng.choice([2.5, 3.0])
    if rng.random() < 0.45:
        cortante["Vn_menor_que_cortante_de_Mn"] = rng.choice([True, False, False, None])
        if rng.random() < 0.8:
            cortante["fuente_Mn"] = "diagrama del ejemplo"
    if rng.random() < 0.25:
        otros = [{"id": "M%d" % i, "lw": rng.choice([3.0, 5.0, 8.0]), "bw": rng.choice([0.25, 0.30]),
                  "hw": rng.choice([6.0, 30.0]), "rho_t": rng.choice([0.0025, 0.004]),
                  "Pu_min": rng.choice([500.0, -300.0, None])} for i in range(rng.randint(1, 3))]
        total = vu_eh * rng.choice([2.0, 3.0, 6.0, 0.5])
        cortante["conjunto"] = {"Ve_total": round(total * rng.choice([1.0, 2.0]), 1), "otros": otros}
    _quitar(rng, cortante, 0.06)
    return cortante


def _refuerzo(rng: Random, bw: float) -> tuple:
    """(refuerzo, cuantia vertical de referencia para que la del borde no quede por debajo)."""
    refuerzo: dict = {"s_l": rng.choice([0.20, 0.25, 0.30, 0.50]), "s_t": rng.choice([0.15, 0.20, 0.25, 0.48]),
                      "capas": rng.choice([2, 2, 2, 1, 2.0, 3])}
    tirada = rng.random()
    if tirada > 0.3:
        if rng.random() < 0.5:
            refuerzo["db"] = rng.choice([0.0127, 0.0159])
        else:
            refuerzo.update(db_l=rng.choice([0.0127, 0.0159]), db_t=rng.choice([0.0095, 0.0127, 0.0159]))
    calculadas = [_cuantia(refuerzo.get(clave, refuerzo.get("db")), refuerzo[s], refuerzo["capas"], bw)
                  for clave, s in (("db_l", "s_l"), ("db_t", "s_t"))]
    if tirada < 0.45:
        refuerzo.update(rho_l=_declarada(rng, calculadas[0], [0.00344, 0.0025, 0.002, 0.004]),
                        rho_t=_declarada(rng, calculadas[1], [0.00344, 0.0025, 0.002, 0.005]))
    rho = refuerzo.get("rho_l") or calculadas[0] or 0.0035
    refuerzo["rho_extremo"] = rng.choice([_de_borde(rng, rho, [0.004, 0.008, 0.012, 0.02])] * 5 + [None])
    _quitar(rng, refuerzo, 0.08)
    return refuerzo, rho


def _seccion(rng: Random, lw: float, alas: dict) -> dict:
    seccion: dict = dict(alas)
    tirada = rng.random()
    if tirada < 0.6:
        seccion["concentrado"] = rng.choice([
            [], [{"x": 0.15, "As_mm2": 4000.0}, {"x": round(lw - 0.3, 2), "As_mm2": 8000.0}],
            [{"x": 0.2, "As_mm2": 3000.0}, {"x": round(lw - 0.2, 2), "As_mm2": 3000.0}],
            [{"x": 0.3, "As_mm2": 6000.0}, {"x": round(lw / 2, 2), "As_mm2": 0.0}, {"x": round(lw - 0.3, 2), "As_mm2": 6000.0}]])
    return seccion


def muro(rng: Random) -> dict:
    """Muro especial valido o casi: lo que no concuerda entre si tambien se ejercita."""
    if rng.random() < 0.35:
        return _de_plantilla(rng)
    bajo = rng.random() < 0.3
    lw = rng.choice([8.0, 10.0]) if bajo else rng.choice([4.0, 6.0, 6.0, 7.5])
    bw = rng.choice([0.25, 0.30, 0.30, 0.40])
    alto = rng.choice([6.0, 9.0]) if bajo else rng.choice([18.0, 30.0, 30.0, 45.0])
    alas = {"ala_%d" % n: _ala(rng) for n in (1, 2) if rng.random() < 0.22}
    fuerte = rng.choice([0.5, 1.0, 1.0, 1.0, 1.6, 2.4])
    area = lw * bw + sum(a["espesor"] * (a["vuelo_a"] + a["vuelo_b"]) for a in alas.values())
    pu = round(rng.choice([0.04, 0.08, 0.12, 0.2]) * 28000.0 * area, 0)
    cortante = _cortante(rng, fuerte)
    vu = round((cortante.get("VuEh") or 900.0) + abs(cortante.get("Vu_no_sismico") or 0.0), 1)
    # Mu/(Vu h) entre 0.05 y 2: lo que sale de ahi es otro muro u otra unidad, y tambien se prueba.
    mu = round(vu * alto * rng.choice([0.15, 0.3, 0.5, 0.67, 0.9] * 3 + [2.5]), 0)
    refuerzo, rho = _refuerzo(rng, bw)
    critica: dict = {"cota": -1.5, "Mu": mu, "Vu": vu, "Pu": pu,
                     "Pu_min": rng.choice([round(pu * 0.45, 0), round(pu * 0.7, 0), -round(pu * 0.05, 0), None])}
    if rng.random() < 0.12:
        critica["cota"] = rng.choice([0.0, -1.495, None])
    if rng.random() < 0.25:
        critica["x_referencia_momentos"] = rng.choice([round(lw / 2, 2), 0.0, round(lw * 0.36, 3)])
    entrada: dict = {
        "id": "MURO-%d" % rng.randint(1, 999),
        "alcance": {"vaciado_en_sitio": rng.choice([True] * 38 + [False, None]), "seccion_rectangular": not alas,
                    "vigas_de_acople": rng.choice([False] * 38 + [True, None]),
                    "continuo_base_a_tope": rng.choice([True] * 8 + [False, None]),
                    "seccion_critica_unica": rng.choice([True] * 8 + [False, None])},
        "muro": {"lw": lw, "bw": bw, "hw": alto, "hwcs": alto, "hn": rng.choice([alto, alto, alto + 6.0]),
                 "hu": rng.choice([2.7, 3.5, 5.5]), "cota_arranque": -1.5},
        "materiales": {"fc": rng.choice([28.0, 28.0, 35.0, 42.0, 90.0]), "fy": rng.choice([420.0, 420.0, 550.0, 690.0]),
                       "fyt": rng.choice([420.0, 420.0, 550.0])},
        "refuerzo": refuerzo,
        "cortante": cortante,
        "seccion_critica": critica,
        "borde": _borde(rng, bw, lw, alas, rho),
    }
    if rng.random() < 0.2:
        entrada["muro"].update(hw_muro=alto, lw_muro=lw * 2, hw=rng.choice([3.0, alto]))
    if rng.random() < 0.15:
        entrada["materiales"]["lambda"] = rng.choice([0.75, 0.85, 1.0])
    if alas or rng.random() < 0.7:
        entrada["seccion"] = _seccion(rng, lw, alas)
    elif rng.random() < 0.3:
        zona = 0.15 * lw * bw * 1e6 * (refuerzo.get("rho_extremo") or 0.01)
        entrada["borde"]["armado_para_c"] = {"As_extremo_mm2": round(zona * rng.choice([0.9, 0.9, 1.0, 0.3]), 0),
                                             "d_extremo": 0.3}
    if rng.random() < 0.5:
        entrada["flexocompresion"] = {"dc": rng.choice([0.6, 0.82, 1.0, 1.2]), "fuente": rng.choice(["programa", None])}
    tirada = rng.random()
    if tirada < 0.45:
        critica["combinaciones"] = _combinaciones(rng, critica, cortante)
    elif tirada < 0.57:
        cota = rng.choice([1.5, round(alto * 0.2, 1), round(alto * 0.6, 1)] * 4 + [alto + 3.0])
        entrada["nivel"] = {"cota": cota, "Mu": round(mu * 0.4, 0), "Vu": round(vu * 0.8, 1),
                            "Pu": round(pu * 0.7, 0), "Pu_min": rng.choice([round(pu * 0.3, 0), None]),
                            "elemento_especial_en_seccion_critica": rng.choice([True, False, None]),
                            "fuente": rng.choice(["revision de la seccion critica", None])}
    for clave in ("muro", "seccion_critica"):
        _quitar(rng, entrada[clave], 0.05)
    return entrada


def tipo_de_fila(nombre: Any) -> str:
    """Nombre de la fila sin el extremo ni la rama: asi se cuentan los tipos de fila."""
    texto = str(nombre).split(" [extremo ")[0]
    for rama in ("bc1 y bc2", "bc1", "bc2"):
        if texto.endswith("ramas que cruzan " + rama):
            return texto[:-len(rama)] + ("bc1 y bc2" if rama == "bc1 y bc2" else "bc")
    return texto


TIPOS_DE_FILA = [
    "Entrada", "Alcance", "Resistencia minima del concreto", "Cota de la seccion critica",
    "Cuantia longitudinal distribuida", "Cuantia longitudinal no menor que la transversal",
    "Cuantia transversal distribuida", "Separacion del refuerzo longitudinal", "Separacion del refuerzo transversal",
    "Capas de refuerzo", "Refuerzo longitudinal en los extremos", "Cortante de diseno",
    "Cortante de la seccion critica", "Resistencia al cortante del segmento", "Resistencia al cortante del conjunto",
    "Necesidad de elemento de borde", "Borde: ancho o capacidad de deriva", "Borde: altura confinada",
    "Borde: elemento especial", "Borde: longitud del elemento", "Borde: ancho por altura libre",
    "Borde: ancho minimo de 300 mm", "Borde: el elemento entra 300 mm en el alma",
    "Borde: el elemento abarca el ancho efectivo del ala", "Borde: separacion del refuerzo transversal",
    "Borde: separacion entre barras soportadas", "Borde: confinamiento, ramas que cruzan bc1 y bc2",
    "Borde: confinamiento, ramas que cruzan bc", "Borde sin elemento especial: ganchos y estribos",
    "Borde sin elemento especial: ganchos del refuerzo horizontal", "Borde sin elemento especial: estribos",
    "Borde sin elemento especial: barras soportadas", "Borde sin elemento especial: longitud estribada",
    "Ala: ancho efectivo", "Ala: cuantia longitudinal", "Flexocompresion", "Flexocompresion (dato externo)",
    "Compresion axial maxima",
]
VEREDICTOS = ["CUMPLE", "NO CUMPLE", "INCOMPLETO"]
