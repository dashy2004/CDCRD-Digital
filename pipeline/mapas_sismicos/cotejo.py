"""Cotejo de lo digitalizado contra las figuras del CDCRD, que vienen como imagen.

Las Figuras 3, 4, 5 y 6 del Tomo I reproducen los mapas 1, 6, 7 y 11 del R-001. Aquí se sitúa
el marco de cada imagen, se proyecta encima lo digitalizado y se mide cuánto se separa de la
tinta de la figura.
"""
from __future__ import annotations

import cv2
import numpy as np

from trazos import KM_POR_GRADO_LON

# Figura → (página del PDF del Tomo I, límites del marco: oeste, este, sur, norte).
FIGURAS = {
    "fig3": (45, (-72.0, -68.0, 18.0, 20.0)),
    "fig4": (46, (-74.5, -67.0, 17.0, 20.5)),
    "fig5": (47, (-74.5, -67.0, 17.0, 20.5)),
    "fig6": (48, (-74.5, -67.0, 17.0, 20.5)),
}
OSCURO = 110


def imagen_de(documento, pagina):
    """La imagen mayor de la página, en RGB."""
    import fitz

    hoja = documento[pagina - 1]
    mayor = max(hoja.get_image_info(xrefs=True), key=lambda i: i["width"] * i["height"])
    mapa = fitz.Pixmap(documento, mayor["xref"])
    if mapa.n > 3:
        mapa = fitz.Pixmap(fitz.csRGB, mapa)
    return np.frombuffer(mapa.samples, np.uint8).reshape(mapa.height, mapa.width, mapa.n)[:, :, :3].copy()


def _lineas_largas(tinta, eje, fraccion):
    cuenta = tinta.sum(axis=eje)
    return np.flatnonzero(cuenta > fraccion * tinta.shape[eje])


def marco_de(imagen, figura):
    """Transformación grados → píxel a partir de las líneas del marco de la figura.

    En la Figura 3 el marco es una retícula de medio grado: se usan sus líneas de 72° y 68° O
    y de 18° y 20° N. En las demás, el recuadro exterior.
    """
    gris = imagen.mean(axis=2)
    tinta = gris < OSCURO
    columnas, filas = _lineas_largas(tinta, 0, 0.5), _lineas_largas(tinta, 1, 0.5)
    grupos = lambda v: [g.mean() for g in np.split(v, np.flatnonzero(np.diff(v) > 3) + 1)]
    xs, ys = grupos(columnas), grupos(filas)
    oeste, este, sur, norte = FIGURAS[figura][1]
    if figura == "fig3":
        # Retícula de 72.5° a 68° O cada medio grado y de 17.5° a 20.5° N.
        x0, x1 = xs[1], xs[-1]
        y1, y0 = ys[1], ys[-2]
    else:
        # Debajo del mapa puede venir el recuadro de la leyenda: el borde inferior del marco
        # es la línea que da la proporción del mapa (55.2 puntos por grado de latitud y 52.87
        # por grado de longitud en el original).
        x0, x1, y1 = xs[0], xs[-1], ys[0]
        alto = (x1 - x0) * (norte - sur) / (este - oeste) * 55.2 / 52.87
        y0 = min(ys[1:], key=lambda y: abs(y - y1 - alto))
    ax, ay = (x1 - x0) / (este - oeste), (y1 - y0) / (norte - sur)
    return lambda lon, lat: (x0 + (lon - oeste) * ax, y0 + (lat - sur) * ay), abs(1 / ax)


def separacion_km(imagen, a_pixel, grados_por_pixel, lineas, color=None):
    """Distancia de cada vértice digitalizado a la tinta más cercana: (mediana, p95, máximo) en km."""
    if color is None:
        tinta = imagen.mean(axis=2) < OSCURO
    else:
        r, g, b = (imagen[:, :, k].astype(int) for k in range(3))
        tinta = (r > g + 50) & (r > b + 50) if color == "rojo" else (b > r + 50) & (b > g + 50)
    lejos = cv2.distanceTransform((~tinta).astype(np.uint8), cv2.DIST_L2, 5)
    alto, ancho = tinta.shape
    d = []
    for linea in lineas:
        for lon, lat in linea:
            x, y = a_pixel(lon, lat)
            if 0 <= x < ancho - 1 and 0 <= y < alto - 1:
                d.append(lejos[int(round(y)), int(round(x))])
    d = np.array(d) * grados_por_pixel * KM_POR_GRADO_LON
    return float(np.median(d)), float(np.percentile(d, 95)), float(d.max()), len(d)


def superponer(imagen, a_pixel, capas, escala=2):
    """Dibuja capas `(líneas, color BGR, grosor)` sobre la figura ampliada."""
    lienzo = cv2.resize(cv2.cvtColor(imagen, cv2.COLOR_RGB2BGR), None, fx=escala, fy=escala,
                        interpolation=cv2.INTER_CUBIC)
    for lineas, color, grosor in capas:
        for linea in lineas:
            puntos = np.array([a_pixel(lon, lat) for lon, lat in linea]) * escala
            cv2.polylines(lienzo, [puntos.round().astype(np.int32)], False, color, grosor, cv2.LINE_AA)
    return lienzo
