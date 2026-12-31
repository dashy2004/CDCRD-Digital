"""Nivel de cada curva de los mapas 6 y 7, a partir de los rótulos impresos.

Regla: cada curva rotulada vale lo que dice su rótulo. Las curvas se ordenan en «puestos» de
paso uniforme (`curvas.rangos`), y a cada puesto rotulado le corresponde un solo valor en todo
el mapa. Un puesto sin rótulo toma la interpolación lineal entre los puestos rotulados vecinos.

Los rótulos no avanzan al mismo ritmo que los puestos: en Ss saltan de 0.70 a 0.90 y de 1.10 a
1.30 con cuatro curvas finas en medio, igual que en los tramos de 0.10; en S1, de 0.30 a 0.50.
Los puestos (primera columna) son solo el orden de las curvas, no un valor de aceleración.
"""
from __future__ import annotations

import numpy as np

import curvas as C


def _familias(tabla):
    return {pieza: puesto for puesto, piezas in tabla.items() for pieza in piezas}


# Piezas con rótulo en su corte, por puesto. El número de pieza es su orden en `curvas.curvas`.
ANCLAS = {
    "ss": _familias({
        0.70: [1, 2], 0.80: [3, 4, 5, 6, 8, 9, 10], 0.90: list(range(11, 21)), 1.00: [21, 22, 23],
        1.10: [24, 25, 26], 1.20: [27, 28], 1.30: [29, 30, 31],
        0.72: [36], 1.12: [86], 0.94: [73, 74], 1.37: [105, 106, 107], 1.38: [108, 109],
    }),
    "s1": _familias({
        0.40: list(range(1, 10)), 0.50: list(range(10, 20)), 0.60: [20, 21, 22], 0.70: [23, 24],
        0.36: [26], 0.38: [30, 31],
    }),
}

# Puesto → valor rotulado (g). Entre paréntesis en el mapa, la pieza que lleva el rótulo.
ROTULOS = {
    "ss": {0.70: 0.60, 0.74: 0.62, 0.80: 0.70, 0.84: 0.80, 0.90: 0.90, 0.94: 0.94, 1.00: 1.00,
           1.10: 1.10, 1.12: 1.15, 1.20: 1.30, 1.30: 1.40, 1.37: 1.50, 1.38: 1.51},
    "s1": {0.36: 0.22, 0.38: 0.25, 0.40: 0.30, 0.42: 0.34, 0.44: 0.36, 0.46: 0.42, 0.48: 0.46,
           0.50: 0.50, 0.60: 0.60, 0.70: 0.70, 0.74: 0.76, 0.75: 0.77},
}

# Hasta este puesto las curvas van de 0.02 en 0.02; por encima, de 0.01 en 0.01.
CAMBIO_DE_PASO = {"ss": 1.30, "s1": 0.70}
APOYO_MINIMO = 2  # cortes con la malla para aceptar una pieza sin rótulo


def puestos_posibles(mapa):
    cambio = CAMBIO_DE_PASO[mapa]
    bajos = np.arange(0.20, cambio + 1e-9, 0.02)
    altos = np.arange(cambio + 0.01, cambio + 0.15, 0.01)
    return [round(float(v), 2) for v in np.concatenate([bajos, altos])]


def puestos(piezas, mapa):
    """Puesto de cada pieza; `None` si la pieza es demasiado corta para situarla."""
    anclas = ANCLAS[mapa]
    u = C.rangos(piezas, anclas)
    posibles = puestos_posibles(mapa)
    salida = {}
    for c, (_, puntos) in enumerate(piezas):
        apoyo = len(C.cruces(puntos))
        if c in anclas and apoyo:
            salida[c] = anclas[c]
        elif apoyo >= APOYO_MINIMO:
            salida[c] = min(posibles, key=lambda v: abs(v - u[c]))
        else:
            salida[c] = None
    return salida


def valor(puesto, mapa):
    """Valor en g de un puesto, por los rótulos y la interpolación entre ellos."""
    xs = sorted(ROTULOS[mapa])
    ys = [ROTULOS[mapa][x] for x in xs]
    if puesto < xs[0]:
        return round(ys[0] - (xs[0] - puesto), 4)
    if puesto > xs[-1]:
        return round(ys[-1] + (puesto - xs[-1]), 4)
    return round(float(np.interp(puesto, xs, ys)), 4)


def niveles(piezas, mapa):
    """`(nivel en g por pieza, puesto por pieza, saltos sin explicar)`."""
    p = puestos(piezas, mapa)
    malos = C.saltos(piezas, p, puestos_posibles(mapa))
    return {c: None if v is None else valor(v, mapa) for c, v in p.items()}, p, malos
