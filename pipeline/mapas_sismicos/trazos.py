"""Trazos vectoriales de los mapas del R-001 y su paso a longitud y latitud.

Los mapas 1, 6, 7 y 11 del Reglamento R-001 están dibujados con vectores dentro del PDF
oficial. Aquí se leen tal como están, sin calcar píxeles, y se georreferencian con las marcas
de grado del propio marco de cada mapa.
"""
from __future__ import annotations

import hashlib
import math
from dataclasses import dataclass
from pathlib import Path

import numpy as np

SHA256_R001 = "79a4e85c4e9783a15ba2301c2f9ec9fbf3aba1c19e129df1ebaead97c5983535"
KM_POR_GRADO_LAT = 110.7
KM_POR_GRADO_LON = 104.9  # a 18.8° N, latitud media del país

NEGRO, AZUL, ROJO, GRIS = (0.0, 0.0, 0.0), (0.0, 0.0, 1.0), (1.0, 0.0, 0.0), (0.52, 0.52, 0.52)


@dataclass(frozen=True)
class Trazo:
    tipo: str  # «s» trazo, «f» relleno, «fs» ambos
    color: tuple
    puntos: tuple


@dataclass(frozen=True)
class Marco:
    """Marcas de grado de un mapa: (posición en puntos PDF, grados)."""

    pagina: int  # página del PDF, desde 1
    lon: tuple
    lat: tuple

    def ajuste(self):
        x, gx = np.array(self.lon).T
        y, gy = np.array(self.lat).T
        return np.polyfit(x, gx, 1), np.polyfit(y, gy, 1)

    def a_grados(self, puntos):
        px, py = self.ajuste()
        return [(float(np.polyval(px, x)), float(np.polyval(py, y))) for x, y in puntos]

    def dentro(self, puntos, margen_x=0.5, margen_y=0.5):
        xs, ys = [m[0] for m in self.lon], [m[0] for m in self.lat]
        return all(
            min(xs) + margen_x < x < max(xs) - margen_x and min(ys) + margen_y < y < max(ys) - margen_y
            for x, y in puntos
        )

    def error_km(self):
        """Residuo del ajuste lineal sobre las marcas: (rms, máximo) en km."""
        px, py = self.ajuste()
        x, gx = np.array(self.lon).T
        y, gy = np.array(self.lat).T
        rx = (np.polyval(px, x) - gx) * KM_POR_GRADO_LON
        ry = (np.polyval(py, y) - gy) * KM_POR_GRADO_LAT
        r = np.concatenate([rx, ry])
        return float(np.sqrt((r**2).mean())), float(np.abs(r).max())


def _marcas(posiciones, primero, paso=0.5):
    return tuple((p, primero + i * paso) for i, p in enumerate(posiciones))


# Posiciones medidas sobre las marcas del marco de cada mapa (centro del trazo de la marca).
MAPA_SS = Marco(
    51,
    _marcas((130.74, 155.22, 179.88, 204.12, 228.8, 253.08, 277.7, 301.98, 326.64, 350.88,
             375.6, 400.08, 424.5, 449.04, 473.4, 498.24), -74.5),
    _marcas((90.78, 118.62, 146.64, 174.48, 202.41, 230.22, 258.12, 285.96), 20.5, -0.5),
)
MAPA_S1 = Marco(
    52,
    _marcas((120.15, 145.26, 170.58, 195.42, 220.74, 245.58, 270.93, 295.8, 321.09, 345.96,
             371.28, 396.36, 421.44, 446.58, 471.63, 497.1), -74.5),
    _marcas((90.48, 118.38, 145.92, 173.64, 201.3, 228.96, 256.56, 284.28), 20.5, -0.5),
)
MAPA_FALLAS = Marco(
    56,
    ((109.56, -74.5),) + _marcas((135.96, 188.88, 241.8, 294.6, 347.52, 400.44, 453.24, 506.04), -74.0, 1.0),
    ((80.04, 20.5),) + _marcas((107.64, 162.84, 218.04, 273.24), 20.0, -1.0),
)
MAPA_ZONAS = Marco(
    11,
    _marcas((143.52, 174.84, 206.16, 237.6, 269.04, 300.48, 331.92, 363.24), -72.0),
    _marcas((170.88, 201.96, 233.16, 264.24, 295.44), 20.0, -0.5),
)


def abrir(ruta: Path):
    """Abre el PDF del R-001 y comprueba que es el mismo que registra el corpus."""
    import fitz

    huella = hashlib.sha256(Path(ruta).read_bytes()).hexdigest()
    if huella != SHA256_R001:
        raise SystemExit(f"{ruta} no es el R-001 registrado (sha256 {huella})")
    return fitz.open(ruta)


def trazos(documento, pagina: int) -> list[Trazo]:
    """Polilíneas de una página, en puntos PDF, en el orden en que se dibujan."""
    salida = []
    for d in documento[pagina - 1].get_drawings():
        color = tuple(round(v, 2) for v in (d["color"] or d["fill"] or ()))
        tramos, actual = [], []
        for item in d["items"]:
            if item[0] == "l":
                puntos = [item[1], item[2]]
            elif item[0] == "c":
                puntos = list(item[1:5])
            elif item[0] == "re":
                r = item[1]
                puntos = [r.tl, r.tr, r.br, r.bl, r.tl]
            else:
                q = item[1]
                puntos = [q.ul, q.ur, q.lr, q.ll, q.ul]
            puntos = [(p.x, p.y) for p in puntos]
            if actual and math.dist(actual[-1], puntos[0]) < 1e-3:
                actual += puntos[1:]
            else:
                if actual:
                    tramos.append(actual)
                actual = puntos
        if actual:
            tramos.append(actual)
        salida += [Trazo(d["type"], color, tuple(t)) for t in tramos]
    return salida


def rotulos(documento, pagina: int) -> list[tuple[str, float, float]]:
    """Textos de la página con el centro de su caja: (texto, x, y)."""
    return [
        (w[4], (w[0] + w[2]) / 2, (w[1] + w[3]) / 2)
        for w in documento[pagina - 1].get_text("words")
    ]


def encadenar(tramos, tolerancia):
    """Une tramos cuyos extremos coinciden, conservando el orden de aparición."""
    tramos = [list(t) for t in tramos]
    hubo = True
    while hubo:
        hubo = False
        for i in range(len(tramos)):
            for j in range(i + 1, len(tramos)):
                mejor = None
                for ra in (0, 1):
                    for rb in (0, 1):
                        a = tramos[i][::-1] if ra else tramos[i]
                        b = tramos[j][::-1] if rb else tramos[j]
                        d = math.dist(a[-1], b[0])
                        if d < tolerancia and (mejor is None or d < mejor[0]):
                            mejor = (d, a, b)
                if mejor:
                    tramos[i] = mejor[1] + mejor[2][1:]
                    del tramos[j]
                    hubo = True
                    break
            if hubo:
                break
    return tramos


def longitud_km(puntos) -> float:
    return sum(distancia_km(a, b) for a, b in zip(puntos[:-1], puntos[1:]))


def distancia_km(a, b) -> float:
    return math.hypot((a[0] - b[0]) * KM_POR_GRADO_LON, (a[1] - b[1]) * KM_POR_GRADO_LAT)
