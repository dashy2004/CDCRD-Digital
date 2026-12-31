"""Curvas de isoaceleración de los mapas 6 (Ss) y 7 (S1) del R-001.

Las curvas del PDF salen de una malla regular de 100 × 47 nodos: sus vértices caen sobre las
líneas de esa malla. Dentro de cada celda la curva es recta, así que la posición de dos curvas
sobre un mismo lado de celda guarda la proporción de sus niveles. Eso permite ordenar las
curvas sin rótulo (`rangos`) y comprobar los niveles asignados (`saltos`).
"""
from __future__ import annotations

import math

import numpy as np
import scipy.sparse as sp
import scipy.sparse.linalg as spl

from trazos import NEGRO, Marco, encadenar, trazos

# Malla con la que se trazaron las curvas (se deduce de sus vértices).
ORIGEN = (-74.5, 17.0)
NODOS = (100, 47)
PASO = (7.5 / 99, 3.5 / 46)
ANCHO_GRUESA = 0.7  # ancho con que se dibujan las curvas maestras, en puntos PDF
FRANJA_DE_HAITI = (-72.15, 18.25, -71.60, 19.60)  # oeste, sur, este, norte: sin mar dentro


def curvas(documento, marco: Marco) -> list[tuple[bool, list]]:
    """Piezas de curva `(gruesa, puntos en grados)`, gruesas primero, en orden de dibujo."""
    finas, cuadros = [], []
    for t in trazos(documento, marco.pagina):
        if t.tipo != "s" or t.color != NEGRO or not marco.dentro(t.puntos, 0.5, 0.6):
            continue
        p = t.puntos
        if len(p) == 5 and math.dist(p[0], p[-1]) < 0.02:
            cuadros.append(_eje(p))
        else:
            finas.append(p)
    gruesas = [c for c in encadenar(cuadros, 0.25) if len(c) > 1]
    piezas = [(True, c) for c in gruesas] + [(False, c) for c in encadenar(finas, 0.02)]
    return [(g, marco.a_grados(c)) for g, c in piezas]


def _eje(cuadro):
    """Las curvas maestras son cuadriláteros estrechos: se toma su eje."""
    medios = [((cuadro[i][0] + cuadro[i + 1][0]) / 2, (cuadro[i][1] + cuadro[i + 1][1]) / 2) for i in range(4)]
    lados = [math.dist(cuadro[i], cuadro[i + 1]) for i in range(4)]
    cortos_pares = abs((lados[0] + lados[2]) / 2 - ANCHO_GRUESA) <= abs((lados[1] + lados[3]) / 2 - ANCHO_GRUESA)
    return [medios[0], medios[2]] if cortos_pares else [medios[1], medios[3]]


def cruces(puntos, origen=ORIGEN, paso=PASO):
    """Cortes de una polilínea con las líneas de una malla: `(i, j, t, eje)`.

    `eje` 0 es un lado vertical, entre los nodos (i, j) y (i, j+1); `eje` 1, uno horizontal,
    entre (i, j) y (i+1, j). `t` es la fracción del lado, desde el primer nodo.
    """
    hallados = set()
    s = np.asarray(puntos, dtype=float)
    for a, b in zip(s[:-1], s[1:]):
        for eje in (0, 1):
            ua, ub = (a[eje] - origen[eje]) / paso[eje], (b[eje] - origen[eje]) / paso[eje]
            if abs(ub - ua) < 1e-12:
                continue
            for k in range(math.ceil(min(ua, ub) - 1e-9), math.floor(max(ua, ub) + 1e-9) + 1):
                f = (k - ua) / (ub - ua)
                if not -1e-6 <= f <= 1 + 1e-6:
                    continue
                otro = 1 - eje
                u = ((a + f * (b - a))[otro] - origen[otro]) / paso[otro]
                m = math.floor(u)
                hallados.add((k, m, round(u - m, 4), 0) if eje == 0 else (m, k, round(u - m, 4), 1))
    return sorted(hallados)


def rangos(piezas, anclas, suavidad=0.03):
    """Nivel de cada pieza en unidades de paso uniforme, fijando las piezas de `anclas`.

    Resuelve a la vez los nodos de la malla de origen y el nivel de cada pieza: cada corte de
    una curva con un lado de celda es una ecuación lineal entre los dos nodos del lado.
    """
    nx, ny = NODOS
    n = nx * ny
    filas, cols, vals, b = [], [], [], []

    def ecuacion(terminos, valor):
        fila = len(b)
        for c, v in terminos:
            filas.append(fila)
            cols.append(c)
            vals.append(v)
        b.append(valor)

    for c, (_, puntos) in enumerate(piezas):
        for i, j, t, eje in cruces(puntos):
            i2, j2 = (i, j + 1) if eje == 0 else (i + 1, j)
            if 0 <= i and i2 < nx and 0 <= j and j2 < ny:
                ecuacion([(i * ny + j, 1 - t), (i2 * ny + j2, t), (n + c, -1.0)], 0.0)
    for i in range(nx):
        for j in range(ny):
            for di, dj in ((1, 0), (0, 1)):
                if i - di >= 0 and j - dj >= 0 and i + di < nx and j + dj < ny:
                    centro = i * ny + j
                    ecuacion([((i - di) * ny + j - dj, suavidad), (centro, -2 * suavidad),
                              ((i + di) * ny + j + dj, suavidad)], 0.0)
    for c, v in anclas.items():
        ecuacion([(n + c, 50.0)], 50.0 * v)
    a = sp.csr_matrix((vals, (filas, cols)), shape=(len(b), n + len(piezas)))
    return spl.lsqr(a, np.array(b), atol=1e-10, btol=1e-10, iter_lim=20000)[0][n:]


def saltos(piezas, niveles, orden):
    """Pares de curvas vecinas en un mismo lado de celda cuyos niveles no son consecutivos.

    `orden` es la lista creciente de niveles del mapa. Dentro de un lado la superficie es
    lineal: dos curvas seguidas deben ocupar puestos seguidos de esa lista.
    """
    puesto = {round(v, 3): k for k, v in enumerate(orden)}
    por_lado = {}
    for c, (_, puntos) in enumerate(piezas):
        if niveles.get(c) is None:
            continue
        for i, j, t, eje in cruces(puntos):
            por_lado.setdefault((i, j, eje), []).append((t, c))
    malos = {}
    for lado, lista in por_lado.items():
        lista.sort()
        pasos = [puesto[round(niveles[c2], 3)] - puesto[round(niveles[c1], 3)]
                 for (_, c1), (_, c2) in zip(lista[:-1], lista[1:])]
        for k, d in enumerate(pasos):
            if abs(d) != 1 or (k and d != pasos[0]):
                par = tuple(sorted((lista[k][1], lista[k + 1][1])))
                malos[par] = malos.get(par, 0) + 1
    return malos


def tierra(documento, marco: Marco, holgura=0.03):
    """Tierra donde se resuelve la superficie: el país con unos 3 km de holgura y una franja de Haití.

    El mapa solo cierra los polígonos de las provincias dominicanas. La franja al oeste de la
    frontera, toda en tierra, evita que la frontera actúe como un borde de la superficie.
    """
    from shapely.geometry import LineString, Point, box
    from shapely.ops import polygonize, unary_union

    from trazos import AZUL

    lineas = [LineString(marco.a_grados(t.puntos)) for t in trazos(documento, marco.pagina)
              if t.tipo == "s" and t.color == AZUL and len(t.puntos) > 1 and marco.dentro(t.puntos, -1, -1)]
    union = unary_union(list(polygonize(unary_union(lineas))))
    isla = next(g for g in getattr(union, "geoms", [union]) if g.contains(Point(-70.0, 19.0)))
    return isla.buffer(holgura).union(box(*FRANJA_DE_HAITI))


def cortes_de_rotulo(piezas, niveles, isla, lineas, maximo_km=45.0, costa_km=7.0):
    """Tramos rectos que cierran el hueco que cada rótulo abre en su curva.

    Une dos extremos del mismo nivel cuando cada uno es el más cercano del otro, están tierra
    adentro y a menos de `maximo_km`. Un extremo junto a la costa es el fin de la curva, no un
    hueco de rótulo. Si la recta toca otra curva, el hueco se deja abierto: ahí las curvas
    vecinas ya acotan el valor y una recta mal puesta haría más daño que el hueco.
    """
    from shapely.geometry import LineString, Point

    from trazos import distancia_km

    costa = isla.exterior
    extremos = []
    for c, (_, puntos) in enumerate(piezas):
        if niveles.get(c) is None:
            continue
        for e in (puntos[0], puntos[-1]):
            if costa.distance(Point(e)) * 105 > costa_km and isla.contains(Point(e)):
                extremos.append((c, e))
    otras = [(nivel, LineString(puntos)) for nivel, puntos in lineas]

    def pareja(k):
        c, e = extremos[k]
        candidatos = [(distancia_km(e, f), j) for j, (d, f) in enumerate(extremos)
                      if j != k and abs(niveles[d] - niveles[c]) < 1e-9 and distancia_km(e, f) > 0.05]
        return min(candidatos, default=(None, None))

    puentes = []
    for k in range(len(extremos)):
        d, j = pareja(k)
        if j is None or j < k or d > maximo_km or pareja(j)[1] != k:
            continue
        nivel, recta = niveles[extremos[k][0]], LineString([extremos[k][1], extremos[j][1]])
        if not any(abs(n - nivel) > 1e-9 and recta.intersects(otra) for n, otra in otras):
            puentes.append((nivel, list(recta.coords)))
    return puentes


class Malla:
    """Malla regular de salida, en grados."""

    def __init__(self, lon0, lat0, paso, nx, ny):
        self.lon0, self.lat0, self.paso, self.nx, self.ny = lon0, lat0, paso, nx, ny

    def ajustar(self, piezas, niveles, isla=None, peso=10.0):
        """Superficie que pasa por las curvas y es armónica entre ellas.

        Entre dos curvas el valor queda siempre entre sus niveles: no hay sobrepasos ni
        máximos inventados. Más allá de la última curva se mantiene el nivel de esa curva.
        Con `isla`, el mar no une lo que la tierra separa: la superficie solo se resuelve en
        tierra, se cierran los huecos de los rótulos y fuera se copia el nodo de tierra más
        cercano.
        """
        from scipy import ndimage
        from shapely import contains_xy

        lon = self.lon0 + self.paso * np.arange(self.nx)
        lat = self.lat0 + self.paso * np.arange(self.ny)
        en_tierra = np.ones((self.nx, self.ny), bool)
        lineas = [(niveles[c], puntos) for c, (_, puntos) in enumerate(piezas) if niveles.get(c) is not None]
        if isla is not None:
            en_tierra = contains_xy(isla, *np.meshgrid(lon, lat, indexing="ij"))
            lineas += cortes_de_rotulo(piezas, niveles, isla, lineas)
        numero = -np.ones((self.nx, self.ny), int)
        numero[en_tierra] = np.arange(en_tierra.sum())
        filas, cols, vals, b = [], [], [], []

        def ecuacion(a, va, c, vc, valor):
            if a >= 0 and c >= 0:
                filas.extend((len(b), len(b)))
                cols.extend((a, c))
                vals.extend((va, vc))
                b.append(valor)

        for nivel, puntos in lineas:
            for i, j, t, eje in cruces(puntos, (self.lon0, self.lat0), (self.paso, self.paso)):
                i2, j2 = (i, j + 1) if eje == 0 else (i + 1, j)
                if 0 <= i and i2 < self.nx and 0 <= j and j2 < self.ny:
                    ecuacion(numero[i, j], peso * (1 - t), numero[i2, j2], peso * t, peso * nivel)
        for i in range(self.nx):
            for j in range(self.ny):
                for i2, j2 in ((i + 1, j), (i, j + 1)):
                    if i2 < self.nx and j2 < self.ny:
                        ecuacion(numero[i, j], 1.0, numero[i2, j2], -1.0, 0.0)
        n = int(en_tierra.sum())
        a = sp.csr_matrix((vals, (filas, cols)), shape=(len(b), n))
        # Un nodo de tierra sin vecinos (un islote) queda suelto: una pizca de regularización
        # lo deja en el valor medio sin tocar el resto.
        solucion = spl.spsolve((a.T @ a + 1e-9 * sp.identity(n)).tocsc(), a.T @ np.array(b))
        z = np.zeros((self.nx, self.ny))
        z[en_tierra] = solucion
        cercano = ndimage.distance_transform_edt(~en_tierra, return_distances=False, return_indices=True)
        return z[cercano[0], cercano[1]]

    def valor(self, z, lon, lat):
        """Interpolación bilineal, la misma que aplica el núcleo."""
        u, v = (lon - self.lon0) / self.paso, (lat - self.lat0) / self.paso
        i, j = min(int(u), self.nx - 2), min(int(v), self.ny - 2)
        s, t = u - i, v - j
        return ((1 - s) * (1 - t) * z[i, j] + s * (1 - t) * z[i + 1, j]
                + (1 - s) * t * z[i, j + 1] + s * t * z[i + 1, j + 1])

    def residuos(self, z, piezas, niveles, dentro_de=None):
        """Diferencia entre la superficie y el nivel de cada vértice de curva.

        Con `dentro_de` (un polígono) solo cuentan los vértices que caen en él.
        """
        from shapely.geometry import Point

        r = []
        for c, (_, puntos) in enumerate(piezas):
            if niveles.get(c) is None:
                continue
            for lon, lat in puntos:
                en_malla = (self.lon0 < lon < self.lon0 + self.paso * (self.nx - 1)
                            and self.lat0 < lat < self.lat0 + self.paso * (self.ny - 1))
                if en_malla and (dentro_de is None or dentro_de.contains(Point(lon, lat))):
                    r.append(self.valor(z, lon, lat) - niveles[c])
        return np.array(r)
