"""Fallas y área de campo cercano (Mapa 11), zonas y contorno del país (Mapa 1) del R-001."""
from __future__ import annotations

import math

from shapely.geometry import LineString, MultiPolygon, Point, Polygon
from shapely.ops import polygonize, unary_union

from trazos import AZUL, GRIS, MAPA_FALLAS, MAPA_ZONAS, NEGRO, ROJO, encadenar, longitud_km, trazos

LARGO_MINIMO_KM = 3.0  # por debajo, un trazo de varios puntos es un diente del símbolo
RAYA_MINIMA_KM = 0.5   # raya más corta de una línea discontinua
TOLERANCIA_BORDE = 0.005  # grados, unos 500 m: un trazo así de pegado al borde de un área es ese borde
FRACCION_EN_BORDE = 0.8
ANCHO_FRONTERA = 1.2   # ancho máximo de los cuadros que dibujan el límite de zonas, en puntos
TOLERANCIA_CONTORNO = 0.002  # grados, unos 200 m


def _es_flecha(puntos):
    """Flecha de sentido de movimiento: un trazo de tres puntos que vuelve sobre sí mismo."""
    if len(puntos) != 3:
        return False
    a, b, c = puntos
    u, v = (b[0] - a[0], b[1] - a[1]), (c[0] - b[0], c[1] - b[1])
    norma = math.hypot(*u) * math.hypot(*v)
    return norma > 0 and (u[0] * v[0] + u[1] * v[1]) / norma < -0.7


def fallas(documento):
    """Trazas de falla del Mapa 11, en grados. Las líneas de trazos quedan como tramos sueltos.

    Se descartan los símbolos: flechas de sentido y dientes de cabalgamiento (trazos cortos de
    tres o más puntos). Los trazos de dos puntos son rayas de una línea discontinua y se quedan.
    También se descartan los bordes de las áreas de campo cercano, que el PDF dibuja en el mismo
    rojo que las fallas, a 5 km a cada lado de la traza.
    """
    bordes = [LineString(a) for a in areas_de_campo_cercano(documento)]
    salida = []
    for t in trazos(documento, MAPA_FALLAS.pagina):
        if t.tipo != "s" or t.color != ROJO or not MAPA_FALLAS.dentro(t.puntos, -1.0, -1.0):
            continue
        if _es_flecha(t.puntos):
            continue
        g = MAPA_FALLAS.a_grados(t.puntos)
        largo = longitud_km(g)
        if not (largo >= LARGO_MINIMO_KM or (len(g) == 2 and largo >= RAYA_MINIMA_KM)):
            continue
        en_borde = [min(b.distance(Point(v)) for b in bordes) < TOLERANCIA_BORDE for v in g]
        if sum(en_borde) < FRACCION_EN_BORDE * len(g):
            salida.append(g)
    return salida


def areas_de_campo_cercano(documento):
    """Polígonos rayados del Mapa 11 («Área de campo cercano»), en grados."""
    salida = []
    for t in trazos(documento, MAPA_FALLAS.pagina):
        cerrado = len(t.puntos) > 3 and math.dist(t.puntos[0], t.puntos[-1]) < 0.05
        if t.tipo == "s" and t.color == GRIS and cerrado and MAPA_FALLAS.dentro(t.puntos, 0.1, 0.1):
            salida.append(MAPA_FALLAS.a_grados(t.puntos))
    return salida


def frontera_de_zonas(documento):
    """Línea gruesa del Mapa 1 que separa la Zona I de la Zona II, de oeste a este."""
    ejes = []
    for t in trazos(documento, MAPA_ZONAS.pagina):
        p = t.puntos
        if t.tipo != "s" or t.color != NEGRO or len(p) != 5:
            continue
        lados = [math.dist(p[i], p[i + 1]) for i in range(4)]
        if not (2 < max(lados) < 7 and min(lados) < ANCHO_FRONTERA):
            continue
        k = 0 if lados[0] + lados[2] < lados[1] + lados[3] else 1
        ejes.append([((p[i][0] + p[i + 1][0]) / 2, (p[i][1] + p[i + 1][1]) / 2) for i in (k, k + 2)])
    cadenas = sorted(encadenar(ejes, 2.5), key=len, reverse=True)
    linea = MAPA_ZONAS.a_grados(cadenas[0])
    return linea if linea[0][0] < linea[-1][0] else linea[::-1]


def pais(documento):
    """`(contorno de tierra firme, islas, límites de provincia)` del Mapa 1, simplificados."""
    lineas = [
        LineString(MAPA_ZONAS.a_grados(t.puntos))
        for t in trazos(documento, MAPA_ZONAS.pagina)
        if t.tipo == "s" and t.color == AZUL and len(t.puntos) > 1
    ]
    red = unary_union(lineas)
    union = unary_union(list(polygonize(red)))
    partes = sorted(union.geoms if isinstance(union, MultiPolygon) else [union], key=lambda g: -g.area)
    firme = Polygon(partes[0].exterior).simplify(TOLERANCIA_CONTORNO)
    islas = [Polygon(g.exterior).simplify(TOLERANCIA_CONTORNO) for g in partes[1:]]
    interiores = red.difference(firme.exterior.buffer(TOLERANCIA_CONTORNO * 2)).simplify(TOLERANCIA_CONTORNO)
    provincias = [list(g.coords) for g in getattr(interiores, "geoms", [interiores]) if g.length > 0.02]
    return list(firme.exterior.coords), [list(i.exterior.coords) for i in islas], provincias
