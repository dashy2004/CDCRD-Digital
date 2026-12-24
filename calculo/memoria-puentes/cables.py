"""Tendones de trazado parabolico en una viga de un solo vano: altura, pendiente y fuerza.

La fuerza lleva friccion y, si se pide, acortamiento elastico tensando todos a la vez. Sin cuna ni
perdidas diferidas. x se mide desde el apoyo inicial; y desde el fondo de la viga.
"""
from __future__ import annotations

import math


def utiles(tendones: list, viga: int) -> list:
    """Los de la viga, solo si todos tienen trazado y se tensan por un extremo; si no, lista vacia."""
    suyos = [t for t in tendones or [] if t.get("viga") == viga]
    if any("y_centro" not in t or t.get("tesado") not in ("inicio", "fin") for t in suyos):
        return []
    return suyos


def altura(t: dict, x: float, luz: float) -> float:
    flecha = t["y_anclaje"] - t["y_centro"]
    return t["y_anclaje"] - 4 * flecha * (x / luz) * (1 - x / luz)


def pendiente(t: dict, x: float, luz: float) -> float:
    return abs(4 * (t["y_anclaje"] - t["y_centro"]) / luz * (1 - 2 * x / luz))


def friccion(t: dict, x: float, luz: float) -> float:
    """Fuerza en x tras la friccion, medida desde el gato."""
    s = x if t["tesado"] == "inicio" else luz - x
    alfa = 8 * (t["y_anclaje"] - t["y_centro"]) * s / luz**2
    return t["tension_gato"] * t["area"] * math.exp(-(t["mu"] * alfa + t["k"] * s))


def centro(tendones: list, x: float, luz: float) -> float:
    """Altura del grupo, ponderada por la fuerza."""
    f = [friccion(t, x, luz) for t in tendones]
    return sum(fi * altura(t, x, luz) for fi, t in zip(f, tendones)) / sum(f)


def acortamiento(tendones: list, x: float, luz: float, props: dict, n: float) -> float:
    """k de la perdida elastica: P = P friccion / (1 + k)."""
    aps = sum(t["area"] for t in tendones)
    e = props["yb"] - centro(tendones, x, luz)
    return n * aps / props["area"] * (1 + e * e * props["area"] / props["inercia"])
