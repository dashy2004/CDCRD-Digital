# -*- coding: utf-8 -*-
"""Solidos descritos por secciones consecutivas, como malla de triangulos cerrada.

Cada seccion es una lista par de puntos (x, y, z) que rodea la figura, de modo que el punto i
queda enfrentado al n-1-i. Compatible con IronPython 2.7 y 3.4 (sin f-strings).
"""
from __future__ import division  # IronPython 2.7: entero/entero no trunca


def _tapa(n):
    """Triangulos de una seccion: tiras entre los puntos enfrentados."""
    for i in range(n // 2 - 1):
        yield (i, i + 1, n - 2 - i)
        yield (i, n - 2 - i, n - 1 - i)


def triangulos(secciones):
    """Lista de triangulos (tres puntos) con la normal hacia afuera."""
    n = len(secciones[0])
    if n < 4 or n % 2 or len(secciones) < 2 or any(len(s) != n for s in secciones):
        raise ValueError("las secciones deben ser dos o mas, con el mismo numero par de puntos")
    caras = []
    for a, b in zip(secciones, secciones[1:]):
        for k in range(n):
            j = (k + 1) % n
            caras.append((a[k], a[j], b[j]))
            caras.append((a[k], b[j], b[k]))
    for i, j, k in _tapa(n):
        caras.append((secciones[0][i], secciones[0][k], secciones[0][j]))
        caras.append((secciones[-1][i], secciones[-1][j], secciones[-1][k]))
    # una seccion puede repetir un punto (quiebre nulo): esos triangulos no tienen area
    caras = [c for c in caras if len(set(tuple(p) for p in c)) == 3]
    if volumen(caras) < 0:
        caras = [(a, c, b) for a, b, c in caras]
    return caras


def aplanar(seccion):
    """La seccion llevada a un plano vertical (el de sus extremos en planta), sin cambiar cotas.

    En curva y esviaje los puntos de una seccion intermedia quedan a centimetros de una recta.
    """
    x0, y0 = seccion[0][0], seccion[0][1]
    lejos = max(seccion, key=lambda p: (p[0] - x0) ** 2 + (p[1] - y0) ** 2)
    ux, uy = lejos[0] - x0, lejos[1] - y0
    largo2 = ux * ux + uy * uy
    plana = []
    for x, y, z in seccion:
        t = ((x - x0) * ux + (y - y0) * uy) / largo2
        plana.append([x0 + t * ux, y0 + t * uy, z])
    return plana


def volumen(caras):
    """Volumen con signo de una malla cerrada (positivo con las normales hacia afuera)."""
    o = caras[0][0]
    total = 0.0
    for c in caras:
        (ax, ay, az), (bx, by, bz), (cx, cy, cz) = [[p[i] - o[i] for i in range(3)] for p in c]
        total += ax * (by * cz - bz * cy) - ay * (bx * cz - bz * cx) + az * (bx * cy - by * cx)
    return total / 6.0
