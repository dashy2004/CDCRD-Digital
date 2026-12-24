"""Area, centro de gravedad e inercia de un poligono, y volumenes del tablero."""
from __future__ import annotations

from .modelo import Puente


def seccion_poligono(puntos) -> tuple[float, float, float]:
    """(area, z del centro de gravedad, inercia respecto al eje horizontal por ese centro)."""
    a = sz = iz = 0.0
    for (x0, z0), (x1, z1) in zip(puntos, [*puntos[1:], puntos[0]]):
        c = x0 * z1 - x1 * z0
        a += c / 2
        sz += c * (z0 + z1) / 6
        iz += c * (z0 * z0 + z0 * z1 + z1 * z1) / 12
    if abs(a) < 1e-12:
        raise ValueError("el poligono no encierra area")
    cg = sz / a
    return abs(a), cg, abs(iz - a * cg * cg)


def volumenes(p: Puente) -> tuple[float, float]:
    """(losa, vigas) en m3, por area de la seccion y luz."""
    return (seccion_poligono(p.losa.puntos)[0] * p.luz,
            sum(seccion_poligono(v.puntos)[0] for v in p.vigas) * p.luz)
