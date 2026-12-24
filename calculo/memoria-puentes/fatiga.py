"""Fatiga en el centro de la luz: compresion (F-C), seccion fisurada y rango de tension del cordon.

Fatiga I = 1.50 (Tabla 2 del borrador U2), un carril sin presencia multiple (Art. 67 c). El camion, el
impacto y el umbral del acero son datos declarados. Tensiones en MPa, traccion +.
"""
from __future__ import annotations

import math

import cables
from nucleo import CUMPLE, NO_CUMPLE, ancho_viga
from resistencia import envolvente_carril

FACTOR_FATIGA = 1.50
FIBRAS_VIGA, FIBRAS_LOSA = 900, 60


def momento_camion(camion: dict, luz: float) -> float:
    """Momento de un carril en el centro de la luz (kN·m), sin impacto."""
    return envolvente_carril([{"ejes": camion["ejes_kN"], "separaciones": camion["separaciones_m"], "carril": []}],
                             luz / 2, luz)[0]


def _fibras(v, viga: dict) -> list:
    """[(area, altura, E en MPa, es de la losa)] del hormigon."""
    dy = v.h_viga / FIBRAS_VIGA
    salida = [(ancho_viga(viga, (i + 0.5) * dy) * dy, (i + 0.5) * dy, v.ec, False) for i in range(FIBRAS_VIGA)]
    dt = v.ts / FIBRAS_LOSA
    return salida + [(v.ancho * dt, v.h_viga + (i + 0.5) * dt, v.ecd, True) for i in range(FIBRAS_LOSA)]


def rango_cordon(v, viga: dict, tendones: list, estado: tuple, momento: float, agrietada: bool) -> float:
    """Mayor aumento de tension (MPa) de un cordon al sumar `momento` (MN·m) a las tensiones permanentes.

    estado = (fondo, arriba de la viga, arriba de la losa). Seccion plana con fibras; si esta agrietada, el
    hormigon no toma traccion. Newton sobre la deformacion media y la curvatura.
    """
    inferior, superior, losa = estado
    y0 = v.yk
    fibras = [(a, z, e, losa * (z - v.h_viga) / v.ts if es_losa else inferior + (superior - inferior) * z / v.h_viga)
              for a, z, e, es_losa in _fibras(v, viga)]
    cordones = [(t["area"], cables.altura(t, v.luz / 2, v.luz)) for t in tendones]
    e0 = k = 0.0
    for _ in range(100):
        n = m = kee = kek = kkk = 0.0
        for a, z, e, s0 in fibras:
            brazo = z - y0
            s = s0 + e * (e0 - k * brazo)
            activa = s < 0 or not agrietada
            ds = (s if activa else 0.0) - s0
            n += ds * a
            m -= ds * a * brazo
            if activa:
                kee += e * a
                kek -= e * a * brazo
                kkk += e * a * brazo * brazo
        for a, y in cordones:
            brazo = y - y0
            ds = v.ep * (e0 - k * brazo)
            n += ds * a
            m -= ds * a * brazo
            kee += v.ep * a
            kek -= v.ep * a * brazo
            kkk += v.ep * a * brazo * brazo
        rn, rm = n, m - momento
        if abs(rn) < 1e-9 and abs(rm) < 1e-9:
            break
        det = kee * kkk - kek * kek
        e0, k = e0 - (rn * kkk - rm * kek) / det, k - (rm * kee - rn * kek) / det
    else:
        raise ArithmeticError("la seccion fisurada no converge")
    return max(v.ep * (e0 - k * (y - y0)) for _, y in cordones)


def comprobar(v, viga: dict, tendones: list, estado: tuple, g_carril: float, camion: dict, datos: dict) -> dict:
    """Una viga y un camion. datos: fc_viga, fc_losa, coef_fc, impacto, umbral, coef_fisura."""
    m_carril = momento_camion(camion, v.luz) * (1 + datos["impacto"] / 100)
    m = FACTOR_FATIGA * g_carril * m_carril / 1000                                  # MN·m
    inferior, superior, losa = estado
    fondo = inferior + m * v.yk / v.ik
    arriba = 0.5 * superior - m * (v.h_viga - v.yk) / v.ik
    en_losa = 0.5 * losa - m * (v.h_viga + v.ts - v.yk) / v.ik * v.ecd / v.ec
    fisura = datos["coef_fisura"] * math.sqrt(datos["fc_viga"])
    rango = rango_cordon(v, viga, tendones, estado, m, fondo > fisura)
    lim_viga, lim_losa = -datos["coef_fc"] * datos["fc_viga"], -datos["coef_fc"] * datos["fc_losa"]
    return {"m_carril": m_carril, "m": 1000 * m, "fondo": fondo, "fisura": fisura, "agrietada": fondo > fisura,
            "arriba": arriba, "losa": en_losa, "lim_viga": lim_viga, "lim_losa": lim_losa, "rango": rango,
            "compresion": CUMPLE if arriba >= lim_viga and en_losa >= lim_losa else NO_CUMPLE,
            "acero": CUMPLE if rango <= datos["umbral"] else NO_CUMPLE}
