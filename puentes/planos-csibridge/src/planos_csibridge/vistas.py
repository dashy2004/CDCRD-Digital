"""Las vistas del puente en el espacio modelo. Cada una devuelve la ventana que la encuadra."""
from __future__ import annotations

import math
from dataclasses import dataclass

from ezdxf.enums import TextEntityAlignment as Alinea

from .lienzo import Lienzo, cifra, estacion
from .modelo import Contorno, Puente


@dataclass(frozen=True)
class Vista:
    titulo: str
    escala: str                                 # rotulo
    n: int                                      # denominador de la ventana
    caja: tuple[float, float, float, float]     # x0, y0, x1, y1 en el espacio modelo, ya girado
    giro: float = 0.0                           # grados que la ventana gira el dibujo

    @property
    def papel(self) -> tuple[float, float]:
        x0, y0, x1, y1 = self.caja
        return (x1 - x0) * 1000 / self.n, (y1 - y0) * 1000 / self.n


def resumen_vigas(p: Puente) -> str:
    """Numero de vigas y su separacion, o la gama si no es una sola."""
    s = sorted({round(a.centro - b.centro, 4) for a, b in zip(p.vigas, p.vigas[1:])})
    return f"{len(p.vigas)} a {cifra(s[0])} m" if len(s) == 1 else f"{len(p.vigas)}, de {cifra(s[0])} a {cifra(s[-1])} m"


def _vista(li: Lienzo, titulo: str, rango, margen, escala: str = "") -> Vista:
    """Ventana = rango del dibujo mas un margen (izq, abajo, der, arriba) en mm de papel."""
    (x0, y0, x1, y1), (mi, mb, md, ma) = rango, margen
    a, b = li.pt(x0, y0), li.pt(x1, y1)
    return Vista(titulo, escala or f"1:{li.escala}", li.escala,
                 (a[0] - li.mm(mi), a[1] - li.mm(mb), b[0] + li.mm(md), b[1] + li.mm(ma)))


def _estaciones(p: Puente, paso: float = 5.0) -> list[float]:
    n = math.floor(p.luz / paso + 1e-9)
    xs = [i * paso for i in range(n + 1)]
    return xs if abs(xs[-1] - p.luz) < 1e-6 else [*xs, p.luz]


def planta(doc, p: Puente, origen, n: int = 100) -> Vista:
    li = Lienzo(doc, origen, n)
    yd, yi = p.losa.rango_y
    li.poli([(0, yd), (p.luz, yd), (p.luz, yi), (0, yi)], "P-LOSA", cerrada=True, clave="planta:losa")
    li.linea((-li.mm(8), 0), (p.luz + li.mm(8), 0), "P-EJE")
    li.texto("EJE DE TRAZO", (p.luz / 4, 0), dy=2.2)
    for i, v in enumerate(p.vigas, 1):
        li.linea((0, v.centro), (p.luz, v.centro), "P-EJE")
        medio = v.ancho_en(v.niveles[0]) / 2
        for lado in (-medio, medio):
            li.linea((0, v.centro + lado), (p.luz, v.centro + lado), "P-VIGA-OCULTA")
        li.texto(f"V-{i}", (0, v.centro), dx=8, dy=2.0, clave=f"planta:rotulo:{i}")
    for i, a in enumerate(p.apoyos, 1):
        li.linea((a.x, yd - li.mm(1.5)), (a.x, yi + li.mm(20)), "P-EJE")
        li.circulo((a.x, yi + li.mm(24)), li.mm(4), "P-TEXTO")
        li.texto(str(i), (a.x, yi), dy=24, alto=3.5)
    _marca_corte(li, p.luz / 2, yd - li.mm(7), yi + li.mm(4))
    for k, x in enumerate(_estaciones(p), 1):
        li.linea((x, yd), (x, yd - li.mm(1.5)), "P-COTA")
        li.texto(estacion(p.estacion + x), (x, yd), dy=-4, alto=2.0, clave=f"planta:estacion:{k}")
    li.cota_h(0, p.luz, yd - li.mm(6), -16, clave="planta:luz")
    ys = [yi, *(v.centro for v in p.vigas), yd]
    claves = ["planta:voladizo-izq", *(f"planta:separacion:{i}" for i in range(1, len(p.vigas))), "planta:voladizo-der"]
    li.cadena_v(ys, p.luz, 12, claves=claves)
    li.cota_v(yd, yi, p.luz, 22, clave="planta:ancho")
    return _vista(li, "PLANTA", (0, yd, p.luz, yi), (12, 28, 32, 30))


def _marca_corte(li: Lienzo, x: float, abajo: float, arriba: float, letra="A") -> None:
    largo = li.mm(6)
    for y, sentido in ((abajo, -1), (arriba, 1)):
        li.poli([(x, y), (x, y + sentido * largo)], "P-MARCO")
        li.poli([(x, y + sentido * largo), (x + largo * 0.7, y + sentido * largo)], "P-MARCO")
        li.texto(letra, (x, y + sentido * largo), dx=7, alto=3.5)


def _apoyos(li: Lienzo, p: Puente) -> None:
    for i, a in enumerate(p.apoyos, 1):
        medio = (a.z_apoyo - a.z_estribo) / 2 or li.mm(1)
        if a.libre_largo:
            li.circulo((a.x, a.z_apoyo - medio), medio, "P-APOYO", clave=f"elevacion:movil:{i}")
        else:
            li.poli([(a.x, a.z_apoyo), (a.x - 2 * medio, a.z_estribo), (a.x + 2 * medio, a.z_estribo)], "P-APOYO", cerrada=True,
                    clave=f"elevacion:fijo:{i}")
        li.linea((a.x - li.mm(6), a.z_estribo), (a.x + li.mm(6), a.z_estribo), "P-APOYO")
        lado = 1 if a.x < p.luz / 2 else -1
        li.texto(f"{a.propiedad} ({a.movimiento})", (a.x, a.z_estribo), dx=3 * lado, dy=-4,
                 alinea=Alinea.MIDDLE_LEFT if lado > 0 else Alinea.MIDDLE_RIGHT, clave=f"elevacion:apoyo:{i}")
        li.linea((a.x, a.z_estribo - li.mm(7)), (a.x, p.z_rasante + li.mm(8)), "P-EJE")
        li.circulo((a.x, p.z_rasante + li.mm(12)), li.mm(4), "P-TEXTO")
        li.texto(str(i), (a.x, p.z_rasante), dy=12, alto=3.5)


def _alma(li: Lienzo, p: Puente) -> None:
    """Contorno de la viga en alzado con las lineas de sus alas."""
    zs = p.vigas[0].niveles
    li.poli([(0, zs[0]), (p.luz, zs[0]), (p.luz, zs[-1]), (0, zs[-1])], "P-VIGA", cerrada=True)
    for z in zs[1:-1]:
        li.linea((0, z), (p.luz, z), "P-VIGA-OCULTA" if z not in (zs[1], zs[-2]) else "P-VIGA")


def elevacion(doc, p: Puente, origen, n: int = 100) -> Vista:
    li = Lienzo(doc, origen, n)
    z0, z1 = p.losa.niveles
    li.poli([(0, z0), (p.luz, z0), (p.luz, z1), (0, z1)], "P-LOSA", cerrada=True, clave="elevacion:losa", relleno=True)
    _alma(li, p)
    _apoyos(li, p)
    li.cota_h(0, p.luz, p.apoyos[0].z_estribo - li.mm(6), -10, clave="elevacion:luz")
    li.cota_v(p.z_fondo, p.z_rasante, p.luz, 12, clave="elevacion:canto")
    li.nivel(p.luz, p.z_rasante, 24, "N. ", "elevacion:nivel:rasante")
    li.nivel(p.luz, p.z_fondo, 24, "N. ", "elevacion:nivel:fondo")
    return _vista(li, "ELEVACIÓN", (0, p.apoyos[0].z_estribo, p.luz, p.z_rasante), (12, 20, 45, 18))


def _espejo(c: Contorno, cy: float = 0.0) -> list[tuple[float, float]]:
    """La seccion se ve mirando hacia adelante: la izquierda del puente queda a la izquierda."""
    return [(cy - y, z) for y, z in c.puntos]


def seccion(doc, p: Puente, origen, n: int, detalle: bool) -> Vista:
    li = Lienzo(doc, origen, n)
    pre = "seccion" if detalle else "seccion-general"
    li.poli(_espejo(p.losa), "P-LOSA", cerrada=True, clave=f"{pre}:losa", relleno=True)
    for i, v in enumerate(p.vigas, 1):
        li.poli(_espejo(v), "P-VIGA", cerrada=True, clave=f"{pre}:viga:{i}", relleno=True)
        li.texto(f"V-{i}", (-v.centro, (v.niveles[0] + v.niveles[1]) / 2), clave=f"{pre}:rotulo:{i}")
    borde = p.ancho / 2
    li.linea((0, p.z_fondo), (0, p.z_rasante + li.mm(8)), "P-EJE")
    li.texto("EJE DE TRAZO", (0, p.z_rasante), dy=10.5)
    xs = [-borde, *(-v.centro for v in p.vigas), borde]
    claves = [f"{pre}:voladizo-izq", *(f"{pre}:separacion:{i}" for i in range(1, len(p.vigas))), f"{pre}:voladizo-der"]
    li.cadena_h(xs, p.z_fondo, -9, claves=claves)
    li.cota_h(-borde, borde, p.z_fondo, -18, clave=f"{pre}:ancho")
    li.cota_v(p.z_fondo, p.z_rasante, borde, 18 if detalle else 9, clave=f"{pre}:canto")
    if detalle:
        li.cadena_v([p.z_fondo, *p.losa.niveles], borde, 9, claves=[f"{pre}:viga", f"{pre}:losa-e"])
    titulo = "SECCIÓN TRANSVERSAL TIPO A-A"
    return _vista(li, titulo, (-borde, p.z_fondo, borde, p.z_rasante), (12, 23, 26 if detalle else 16, 14))


def detalle_viga(doc, p: Puente, origen, n: int = 10) -> Vista:
    li = Lienzo(doc, origen, n)
    v = p.vigas[0]
    zs, medio = v.niveles, max(v.ancho_en(z) for z in v.niveles) / 2
    li.poli(_espejo(v, v.centro), "P-VIGA", cerrada=True, clave="viga:contorno", relleno=True)
    mitad, hueco = (zs[0] + zs[-1]) / 2, li.mm(5)              # el eje se corta para dejar leer la cota del alma
    li.linea((0, zs[0] - li.mm(5)), (0, mitad - hueco), "P-EJE")
    li.linea((0, mitad + hueco), (0, zs[-1] + li.mm(5)), "P-EJE")
    li.cadena_v(zs, -medio, -12, claves=[f"viga:nivel:{i}" for i in range(1, len(zs))])
    li.cota_v(zs[0], zs[-1], -medio, -22, clave="viga:canto")
    arriba, abajo = v.ancho_en(zs[-1]) / 2, v.ancho_en(zs[0]) / 2
    li.cota_h(-arriba, arriba, zs[-1], 10, clave="viga:ala-sup")
    li.cota_h(-abajo, abajo, zs[0], -10, clave="viga:ala-inf")
    alma = min(v.ancho_en(z) for z in zs) / 2
    li.cota_h(-alma, alma, mitad, 0, clave="viga:alma")
    return _vista(li, "SECCIÓN DE LA VIGA", (-medio, zs[0], medio, zs[-1]), (32, 18, 14, 18))


def corte_cables(doc, p: Puente, origen, x: float, titulo: str, n: int = 10) -> Vista:
    """Seccion de la viga en x con los cables y su altura sobre el fondo."""
    li = Lienzo(doc, origen, n)
    v = p.vigas[0]
    medio = max(v.ancho_en(z) for z in v.niveles) / 2
    li.poli(_espejo(v, v.centro), "P-VIGA", cerrada=True, clave=f"corte:{x:g}:viga", relleno=True)
    li.linea((0, p.z_fondo - li.mm(5)), (0, v.niveles[-1] + li.mm(5)), "P-EJE")
    for i, c in enumerate(p.cables_de(1), 1):
        z = c.z_en(x)
        li.circulo((0, z), math.sqrt(c.area / math.pi), "P-CABLE", clave=f"corte:{x:g}:circulo:{i}")
        li.altura(0, z, p.z_fondo, medio * 1000 / n + 14, clave=f"corte:{x:g}:cable:{i}")
        li.texto(f"C{i}", (0, z), dx=-(v.ancho_en(v.niveles[0]) * 500 / n + 6), clave=f"corte:{x:g}:rotulo:{i}")
    li.altura(medio, v.niveles[-1], p.z_fondo, 14, clave=f"corte:{x:g}:canto")
    li.texto("ALTURA SOBRE EL FONDO (m)", (medio, p.z_fondo), dy=-6, dx=-18, alto=2.0, alinea=Alinea.MIDDLE_LEFT)
    return _vista(li, titulo, (-medio, p.z_fondo, medio, v.niveles[-1]), (8, 14, 36, 10))


def perfil_cables(doc, p: Puente, origen, n: int = 100, ampliar: int = 5) -> Vista:
    li = Lienzo(doc, origen, n, ampliar)
    zs = p.vigas[0].niveles
    li.poli([(0, zs[0]), (p.luz, zs[0]), (p.luz, zs[-1]), (0, zs[-1])], "P-VIGA", cerrada=True, clave="perfil:viga")
    for i, c in enumerate(p.cables_de(1), 1):
        li.poli(_suavizar([(x, z) for x, _, z in c.puntos]), "P-CABLE", clave=f"perfil:cable:{i}")
        li.texto(f"C{i}", (p.luz * 0.12, _interpola(c.puntos, p.luz * 0.12)), dx=3, dy=2.8, clave=f"perfil:rotulo:{i}")
        for x, sep, lado in ((0.0, -12, "ini"), (p.luz, 12, "fin")):
            li.altura(x, c.z_en(x), p.z_fondo, sep, clave=f"perfil:{lado}:cable:{i}")
    for x, *_ in p.cables_de(1)[0].puntos:
        li.linea((x, zs[0]), (x, zs[-1]), "P-VIGA-OCULTA")
        li.texto(f"{x:.2f}", (x, zs[0]), dy=-4, alto=2.0)
    li.texto("DISTANCIA AL APOYO 1 (m)", (p.luz / 2, zs[0]), dy=-9, alto=2.0)
    li.cota_h(0, p.luz, zs[0] - li.mm(6) / ampliar, -10, clave="perfil:luz")
    li.cota_v(zs[0], zs[-1], 0, -30, clave="perfil:canto")
    li.cadena_h([0, p.luz / 2, p.luz], zs[-1], 8, claves=["perfil:mitad:1", "perfil:mitad:2"])
    return _vista(li, "TRAZADO DE LOS CABLES (IGUAL EN TODAS LAS VIGAS)", (0, zs[0], p.luz, zs[-1]), (38, 22, 30, 16),
                  f"H 1:{n}  V 1:{n // ampliar}")


def _suavizar(puntos, partes: int = 5) -> list[tuple[float, float]]:
    """Puntos intermedios sobre la parabola que pasa por cada tres puntos seguidos del modelo."""
    if len(puntos) % 2 == 0:                    # sin numero par de tramos no hay ternas completas
        return list(puntos)
    salida = [puntos[0]]
    for i in range(0, len(puntos) - 2, 2):
        (xa, za), (xb, zb), (xc, zc) = puntos[i:i + 3]
        for x0, x1, fin in ((xa, xb, (xb, zb)), (xb, xc, (xc, zc))):
            for k in range(1, partes):
                x = x0 + (x1 - x0) * k / partes
                salida.append((x, za * (x - xb) * (x - xc) / ((xa - xb) * (xa - xc))
                               + zb * (x - xa) * (x - xc) / ((xb - xa) * (xb - xc))
                               + zc * (x - xa) * (x - xb) / ((xc - xa) * (xc - xb))))
            salida.append(fin)
    return salida


def _interpola(puntos, x: float) -> float:
    for (x0, _, z0), (x1, _, z1) in zip(puntos, puntos[1:]):
        if x0 <= x <= x1:
            return z0 + (z1 - z0) * (x - x0) / (x1 - x0)
    raise ValueError(f"x = {x} queda fuera del cable")
