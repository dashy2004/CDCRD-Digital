"""Vistas de un puente de varios vanos sobre su eje: planta, elevacion desarrollada y secciones.

La planta va en coordenadas reales (este, norte). En la elevacion y en las secciones la Y del dibujo es
la cota real; en la elevacion la X avanza con la estacion.
"""
from __future__ import annotations

import math

from functools import partial

from ezdxf.enums import TextEntityAlignment as Alinea

from .eje import CERCA
from .lienzo import Lienzo, LienzoGirado, cifra, estacion
from .obra import Obra, Soporte
from .vistas import Vista, _vista

APOYO = 0.40                # m: ancho con que se representa el conjunto de apoyo y pedestal
FILAS = ("ESTACIÓN", "RASANTE EN EL EJE (m)", "PERALTE IZQUIERDO (%)", "PERALTE DERECHO (%)", "BORDE IZQUIERDO DE LOSA (m)",
         "BORDE DERECHO DE LOSA (m)")
ALTO_FILA, ROTULO_FILA = 14.0, 58.0     # mm


def peralte(valor: float) -> str:
    """Pendiente transversal en %, con signo: positiva si sube hacia afuera."""
    p = round(100 * valor, 2) + 0.0
    return f"{p:+.2f}" if p else "0.00"


def grados(rad: float) -> str:
    return f"{round(math.degrees(rad), 4) + 0.0:.4f}°"


def acimut(rad: float) -> str:
    return f"{round(math.degrees(rad) % 360, 4) % 360:.4f}°"


def se_rotula(giro: float) -> bool:
    """Si el esviaje se lee con dos decimales de grado."""
    return round(abs(math.degrees(giro)), 4) >= 0.005


# ---- planta -----------------------------------------------------------------------
def _paralela(o: Obra, d: float) -> list[tuple[float, float]]:
    """Paralela al eje a la distancia d, de la primera a la ultima linea de apoyo."""
    a, b = (o.eje.cruce(s.estacion, s.giro, d)[0] for s in (o.soportes[0], o.soportes[-1]))
    return [o.eje.punto(s, d) for s in o.eje.recorrido(a, b)]


def rumbo_general(o: Obra) -> float:
    """Grados, desde el este, de la recta entre los dos estribos."""
    (x0, y0), (x1, y1) = (o.eje.punto(s.estacion) for s in (o.soportes[0], o.soportes[-1]))
    return math.degrees(math.atan2(y1 - y0, x1 - x0))


def planta(doc, o: Obra, n: int) -> Vista:
    li, borde, t = LienzoGirado(doc, n, rumbo_general(o)), o.tablero.ancho / 2, o.tablero
    li.poli([*_paralela(o, -borde), *reversed(_paralela(o, borde))], "P-LOSA", cerrada=True, clave="planta:losa")
    a, b = o.soportes[0].estacion, o.soportes[-1].estacion
    li.poli([o.eje.punto(s) for s in o.eje.recorrido(a, b)], "P-EJE", clave="planta:eje")
    for i, (d, ancho) in enumerate(zip(t.ejes, t.anchos), 1):
        for lado, y in (("izq", d - ancho / 2), ("der", d + ancho / 2)):
            li.poli(_paralela(o, y), "P-VIGA-OCULTA", clave=f"planta:viga:{i}:{lado}")
    _calzada(li, o)
    for i, s in enumerate(o.soportes, 1):
        _soporte_en_planta(li, o, s, i)
    _estaciones(li, o, a, b)
    _luces_en_planta(li, o)
    medio = a + 0.3 * (o.soportes[1].estacion - a)
    for lado, d in (("izq", -borde), ("der", borde)):
        li.cota_entre(o.eje.punto(medio, min(d, 0)), o.eje.punto(medio, max(d, 0)), f"planta:ancho:{lado}")
    _, _, x1, y1 = li.rango
    _norte(li, li.girar(x1 - li.mm(6), y1 - li.mm(2)))
    x0, y0, x1, y1 = li.rango
    (mi, mb, md, ma), mm = (14, 14, 14, 8), li.mm
    return Vista("PLANTA", f"1:{n}", n, (x0 - mm(mi), y0 - mm(mb), x1 + mm(md), y1 + mm(ma)), -li.giro)


def _calzada(li: LienzoGirado, o: Obra) -> None:
    media = o.calzada / 2
    for lado, d in (("izq", -media), ("der", media)):
        li.poli(_paralela(o, d), "P-CALZADA", clave=f"planta:calzada:{lado}")
    for k, d in enumerate(lineas_de_carril(o), 1):
        li.poli(_paralela(o, d), "P-CARRIL", clave=f"planta:carril:{k}")


def lineas_de_carril(o: Obra) -> list[float]:
    """Bordes de carril que no caen ya en el borde de la calzada ni en el eje."""
    bordes = {round(d + lado * a / 2, 4) + 0.0 for d, a in o.carriles for lado in (-1, 1)}
    return sorted(d for d in bordes if abs(d) > 1e-3 and abs(abs(d) - o.calzada / 2) > 1e-3)


def _soporte_en_planta(li: LienzoGirado, o: Obra, s: Soporte, i: int) -> None:
    en, borde = partial(o.en_apoyo, s), o.tablero.ancho / 2
    a, b, medio = s.centro - s.largo / 2, s.centro + s.largo / 2, s.ancho / 2
    li.poli([en(a, -medio), en(b, -medio), en(b, medio), en(a, medio)], "P-PILA-OCULTA", cerrada=True, clave=f"planta:apoyo:{i}")
    for j, c in enumerate(s.columnas, 1):
        if c.circular:
            li.circulo(en(c.x), c.ancho / 2, "P-PILA-OCULTA", clave=f"planta:columna:{i}:{j}")
        else:
            esquinas = [en(c.x + p * c.ancho / 2, q * c.fondo / 2) for p, q in ((-1, -1), (1, -1), (1, 1), (-1, 1))]
            li.poli(esquinas, "P-PILA-OCULTA", cerrada=True, clave=f"planta:columna:{i}:{j}")
    izq = min(a, o.eje.cruce(s.estacion, s.giro, -borde)[1]) - li.mm(12)
    der = max(b, o.eje.cruce(s.estacion, s.giro, borde)[1]) + li.mm(14)
    li.poli([en(izq), en(der)], "P-EJE", clave=f"planta:linea:{i}")
    centro = en(izq - li.mm(5.5))
    li.circulo(centro, li.mm(5.5), "P-TEXTO")
    li.texto(s.nombre, centro, alto=3.0, clave=f"planta:rotulo:{i}")
    li.texto(estacion(s.estacion), en(der), dy=-3, clave=f"planta:apoyo-estacion:{i}")
    if se_rotula(s.giro):
        li.texto(f"ESVIAJE {math.degrees(s.giro):.2f}°", en(der), dy=-7, clave=f"planta:esviaje:{i}")


def _tangente(li: LienzoGirado, o: Obra, s: float) -> float:
    """Grados que el eje se aparta de la horizontal del papel."""
    return math.remainder(90 - math.degrees(o.eje.acimut(s)) - li.giro, 360)


def _estaciones(li: LienzoGirado, o: Obra, a: float, b: float) -> None:
    paso = next(p for p in (10, 20, 50, 100, 200, 500) if p * 1000 / li.escala >= 40)
    borde, k = o.tablero.ancho / 2, 0
    lineas = [o.eje.cruce(q.estacion, q.giro, -borde)[0] for q in o.soportes]
    for m in range(math.ceil(a / paso), math.floor(b / paso) + 1):
        s = m * paso
        if min(abs(s - q) for q in lineas) * 1000 / li.escala < 14 or not lineas[0] < s < lineas[-1]:
            continue                                # la linea de apoyo ya lleva su estacion, o ahi no hay losa
        k += 1
        li.linea(o.eje.punto(s, -borde), o.eje.punto(s, -borde - li.mm(2)), "P-COTA")
        li.texto(estacion(s), o.eje.punto(s, -borde - li.mm(4)), alto=2.0, giro=_tangente(li, o, s), clave=f"planta:estacion:{k}")


def _luces_en_planta(li: LienzoGirado, o: Obra) -> None:
    d, eje = o.tablero.ancho / 2 + li.mm(9), o.eje.prolongado()          # con esviaje, la linea de cota pasa del primer apoyo
    for i, (a, b) in enumerate(zip(o.soportes, o.soportes[1:]), 1):
        sa, sb = (eje.cruce(s.estacion, s.giro, d)[0] for s in (a, b))
        li.poli([eje.punto(s, d) for s in eje.recorrido(sa, sb)], "P-COTA", clave=f"planta:luz-linea:{i}")
        medio = (sa + sb) / 2
        li.texto(f"{cifra(b.estacion - a.estacion)} m SOBRE EL EJE", o.eje.punto(medio, d + li.mm(2.6)), giro=_tangente(li, o, medio),
                 clave=f"planta:luz:{i}")


def _norte(li: LienzoGirado, p) -> None:
    alto = li.mm(16)
    li.poli([p, (p[0], p[1] + alto)], "P-TEXTO", clave="planta:norte")
    li.poli([(p[0] - alto / 6, p[1] + alto * 0.6), (p[0], p[1] + alto), (p[0] + alto / 6, p[1] + alto * 0.6)], "P-TEXTO")
    li.texto("N", (p[0], p[1] + alto + li.mm(3.5)), alto=3.5)


# ---- elevacion ----------------------------------------------------------------------
def _huella(o: Obra, s: Soporte, u: float, medio_u: float, medio_v: float) -> tuple[float, float]:
    """Estaciones entre las que se ve, desde un costado, un rectangulo puesto sobre la linea de apoyo."""
    est = [proyectar(o, o.en_apoyo(s, u + p * medio_u, q * medio_v), s.estacion) for p in (-1, 1) for q in (-1, 1)]
    return min(est), max(est)


def proyectar(o: Obra, p, s: float) -> float:
    """Estacion del pie de la normal al eje que pasa por p, buscada desde la estacion s."""
    eje = o.eje.prolongado()                    # el cuerpo de un estribo puede quedar antes de donde empieza el eje
    for _ in range(30):
        (este, norte), a = eje.punto(s), eje.acimut(s)
        de, dn = p[0] - este, p[1] - norte
        avance = (de * math.sin(a) + dn * math.cos(a)) / (1 - eje.curvatura(s) * (de * math.cos(a) - dn * math.sin(a)))
        s += avance
        if abs(avance) < CERCA:
            return s
    raise ValueError(f"no se pudo proyectar sobre el eje un punto cercano a la estacion {s:.3f}")


def _tablero_en_elevacion(li: Lienzo, o: Obra) -> list[float]:
    """Dibuja losa y viga. Devuelve las estaciones de sus extremos."""
    t, a, b = o.tablero, o.soportes[0], o.soportes[-1]
    tramo = lambda d: o.eje.recorrido(*(o.eje.cruce(s.estacion, s.giro, d)[0] for s in (a, b)))
    d, borde = t.ejes[-1], t.ancho / 2
    arriba = lambda s: min(o.eje.superficie(s, borde), o.eje.superficie(s, d)) - t.losa
    xs = tramo(d)
    li.poli([*((s, arriba(s)) for s in xs), *((s, o.fondo(s, d)) for s in reversed(xs))], "P-VIGA", cerrada=True, clave="elevacion:viga")
    for k, z in enumerate(sorted({z for _, z in t.contorno})[1:-1], 1):
        li.poli([(s, o.fondo(s, d) + z) for s in xs], "P-VIGA", clave=f"elevacion:quiebre:{k}")
    extremos, xs = [xs[0], xs[-1]], tramo(borde)
    li.poli([*((s, o.eje.superficie(s, borde)) for s in xs), *((s, o.eje.superficie(s, borde) - t.losa) for s in reversed(xs))],
            "P-LOSA", cerrada=True, clave="elevacion:losa", relleno=True)
    li.poli([(s, o.eje.cota(s)) for s in o.eje.recorrido(a.estacion, b.estacion)], "P-EJE", clave="elevacion:rasante")
    return [*extremos, xs[0], xs[-1]]


def _soporte_en_elevacion(li: Lienzo, o: Obra, s: Soporte, i: int, techo: float) -> tuple[float, float]:
    """Dibuja la pila o el estribo. Devuelve las estaciones entre las que se ve."""
    x0, x1 = _huella(o, s, s.centro, s.largo / 2, s.ancho / 2)
    caja = lambda a, b, z0, z1: [(a, z0), (b, z0), (b, z1), (a, z1)]
    li.poli(caja(x0, x1, s.abajo, s.arriba), "P-PILA", cerrada=True, clave=f"elevacion:apoyo:{i}")
    for j, c in enumerate(s.columnas, 1):
        if c.circular:
            medio = proyectar(o, o.en_apoyo(s, c.x), s.estacion)
            a, b = medio - c.ancho / 2, medio + c.ancho / 2
        else:
            a, b = _huella(o, s, c.x, c.ancho / 2, c.fondo / 2)
        li.poli(caja(a, b, c.base, s.abajo), "P-PILA", cerrada=True, clave=f"elevacion:columna:{i}:{j}")
    est, _ = o.eje.cruce(s.estacion, s.giro, o.tablero.ejes[-1])
    li.poli(caja(est - APOYO / 2, est + APOYO / 2, s.arriba, o.fondo(est, o.tablero.ejes[-1])), "P-APOYO", cerrada=True,
            clave=f"elevacion:aparato:{i}")
    li.poli([(s.estacion, s.base - li.mm(4)), (s.estacion, techo + li.mm(8))], "P-EJE", clave=f"elevacion:eje:{i}")
    li.circulo((s.estacion, techo + li.mm(13.5)), li.mm(5.5), "P-TEXTO")
    li.texto(s.nombre, (s.estacion, techo), dy=13.5, alto=3.0, clave=f"elevacion:rotulo:{i}")
    derecha = max([x1, *(proyectar(o, o.en_apoyo(s, c.x), s.estacion) + c.ancho / 2 for c in s.columnas)])
    li.cota_v(s.base, s.arriba, derecha, 7, clave=f"elevacion:alto:{i}")
    li.nivel(x0, s.base, -8, "", f"elevacion:nivel:base:{i}", absoluta=True)
    return x0, derecha


def columnas_de_banda(o: Obra, n: int) -> list[float]:
    """Estaciones de la banda: los apoyos y un paso redondo que quepa escrito."""
    paso = next(p for p in (1, 2, 5, 10, 20, 50, 100, 200) if p * 1000 / n >= 12)
    fijas = [s.estacion for s in o.soportes]
    libres = [m * paso for m in range(math.ceil(fijas[0] / paso), math.floor(fijas[-1] / paso) + 1)]
    return sorted(fijas + [s for s in libres if min(abs(s - f) for f in fijas) * 1000 / n > 4.5])


def valores_de_banda(o: Obra, s: float) -> tuple[str, ...]:
    izq, der = o.eje.peralte(s)
    borde = o.tablero.ancho / 2
    return (estacion(s), f"{o.eje.cota(s):.3f}", peralte(izq), peralte(der), f"{o.eje.superficie(s, -borde):.3f}",
            f"{o.eje.superficie(s, borde):.3f}")


def _banda(li: Lienzo, o: Obra, y: float) -> None:
    a, b = o.soportes[0].estacion - li.mm(5), o.soportes[-1].estacion + li.mm(5)
    alto, inicio = li.mm(ALTO_FILA), a - li.mm(ROTULO_FILA)
    for i in range(len(FILAS) + 1):
        li.linea((inicio, y - i * alto), (b, y - i * alto), "P-TABLA")
    for x in (inicio, a, b):
        li.linea((x, y), (x, y - len(FILAS) * alto), "P-TABLA")
    for i, nombre in enumerate(FILAS):
        li.texto(nombre, (inicio, y - (i + 0.5) * alto), dx=2, alto=2.2, alinea=Alinea.MIDDLE_LEFT, clave=f"banda:titulo:{i}")
    for k, s in enumerate(columnas_de_banda(o, li.escala), 1):
        li.linea((s, y), (s, y + li.mm(1.5)), "P-TABLA")
        for i, valor in enumerate(valores_de_banda(o, s)):
            li.texto(valor, (s, y - (i + 0.5) * alto), alto=2.0, giro=90, clave=f"banda:{i}:{k}")


def elevacion(doc, o: Obra, ox: float, n: int) -> Vista:
    li = Lienzo(doc, (ox, 0.0), n)
    a, b = o.soportes[0].estacion, o.soportes[-1].estacion
    borde = o.tablero.ancho / 2
    techo = max(o.eje.superficie(s, d) for s in o.eje.recorrido(a, b) for d in (0.0, borde))
    suelo = min(s.base for s in o.soportes)
    vistas = [a, b, *_tablero_en_elevacion(li, o)]
    for i, s in enumerate(o.soportes, 1):
        vistas += _soporte_en_elevacion(li, o, s, i, techo)
    ejes = [s.estacion for s in o.soportes]
    li.cadena_h(ejes, suelo, -11, [f"elevacion:luz:{i}" for i in range(1, len(ejes))])
    li.cota_h(a, b, suelo, -19, clave="elevacion:total")
    _banda(li, o, suelo - li.mm(26))
    return _vista(li, "ELEVACIÓN DESARROLLADA SOBRE EL EJE, VISTA DESDE LA DERECHA", (min(vistas), suelo, max(vistas), techo),
                  (ROTULO_FILA + 10, 26 + len(FILAS) * ALTO_FILA + 3, 26, 21))


# ---- secciones ------------------------------------------------------------------------
class Corte:
    """Corte vertical por una recta que cruza el eje en `s0`; x se mide sobre ella, a la derecha."""

    def __init__(self, o: Obra, s0: float, giro: float = 0.0):
        self.o, self.s0, self.giro = o, s0, giro

    def x(self, d: float) -> float:
        return self.o.eje.cruce(self.s0, self.giro, d)[1]

    def arriba(self, d: float) -> tuple[float, float]:
        s, x = self.o.eje.cruce(self.s0, self.giro, d)
        return x, self.o.eje.superficie(s, d)

    def bajo_losa(self, d: float) -> tuple[float, float]:
        x, z = self.arriba(d)
        return x, z - self.o.tablero.losa

    def en_viga(self, eje: float, d: float, z: float = 0.0) -> tuple[float, float]:
        """Punto de la viga a z metros de su fondo, que sigue la pendiente de su propio eje."""
        s, x = self.o.eje.cruce(self.s0, self.giro, d)
        return x, self.o.fondo(s, eje) + z

    def entre(self, a: float, b: float) -> list[float]:
        """Desfases con los que una polilinea sigue la losa entre a y b."""
        partes = 1 if abs(self.giro) < 1e-9 else max(1, math.ceil((b - a) / 0.4))
        puntos = [a + (b - a) * i / partes for i in range(partes + 1)]
        if a < 0 < b:                                       # el quiebre del eje, sin repetir un punto que ya caiga ahi
            puntos = sorted([p for p in puntos if abs(p) > 0.001] + [0.0])
        return puntos


def seccion(doc, o: Obra, origen: float, n: int, corte: Corte, titulo: str, pre: str, soporte: Soporte | None = None) -> Vista:
    li, t, borde = Lienzo(doc, (origen, 0.0), n), o.tablero, o.tablero.ancho / 2
    ds = corte.entre(-borde, borde)
    arriba = [corte.arriba(d) for d in ds]
    li.poli([*arriba, *(corte.bajo_losa(d) for d in reversed(ds))], "P-LOSA", cerrada=True, clave=f"{pre}:losa", relleno=True)
    for i, (d, ancho) in enumerate(zip(t.ejes, t.anchos), 1):
        _viga_cortada(li, o, corte, d, ancho, f"{pre}:viga:{i}", f"{pre}:cartela:{i}")
        x, z = corte.en_viga(d, d, (t.canto - t.losa) / 2)
        alma = min([ancho, *(2 * y for y, _ in t.contorno if y > 0)])
        li.texto(f"V-{i}", (x + alma / 2, z), dx=6, clave=f"{pre}:rotulo:{i}")
        if soporte is None:
            x, z = corte.en_viga(d, d)
            li.texto(f"{z:.3f}", (x, z), dy=-3.5, clave=f"{pre}:fondo:{i}")
    techo = max(z for _, z in arriba)
    x0, x1 = arriba[0][0], arriba[-1][0]
    fondo = min(corte.en_viga(d, d)[1] for d in t.ejes)
    _cotas_de_tablero(li, o, corte, pre, techo, (x0, x1))
    if soporte:
        x0, x1, fondo = _soporte_en_seccion(li, o, corte, soporte, pre, (x0, x1))
    li.poli([(0, fondo - li.mm(4)), (0, techo + li.mm(8))], "P-EJE", clave=f"{pre}:eje")
    li.texto(f"RASANTE EN EL EJE {o.eje.cota(corte.s0):.3f}", (0, techo), dy=34, clave=f"{pre}:nivel:eje")
    return _vista(li, titulo, (x0, fondo, x1, techo), (28, 24 if soporte else 8, 28, 38))


def _viga_cortada(li: Lienzo, o: Obra, corte: Corte, d: float, ancho: float, clave: str, clave_cartela: str) -> None:
    t, a, b = o.tablero, d - ancho / 2, d + ancho / 2
    if t.tipo == "vigas-t":
        puntos = [corte.bajo_losa(a), *([corte.bajo_losa(0.0)] if a < 0 < b else []), corte.bajo_losa(b), corte.en_viga(d, b), corte.en_viga(d, a)]
        li.poli(puntos, "P-VIGA", cerrada=True, clave=clave, relleno=True)
        return
    li.poli([corte.en_viga(d, d + y, z) for y, z in t.contorno], "P-VIGA", cerrada=True, clave=clave, relleno=True)
    alto = max(z for _, z in t.contorno)
    centro = [corte.bajo_losa(0.0)] if a < 0 < b else []
    li.poli([corte.en_viga(d, a, alto), corte.bajo_losa(a), *centro, corte.bajo_losa(b), corte.en_viga(d, b, alto)], "P-LOSA",
            cerrada=True, clave=clave_cartela, relleno=True)


def _cotas_de_tablero(li: Lienzo, o: Obra, corte: Corte, pre: str, techo: float, bordes) -> None:
    t, borde, media = o.tablero, o.tablero.ancho / 2, o.calzada / 2
    xs = [corte.x(d) for d in (-borde, *t.ejes, borde)]
    li.cadena_h(xs, techo, 11, [f"{pre}:voladizo-izq", *(f"{pre}:separacion:{i}" for i in range(1, t.n)), f"{pre}:voladizo-der"])
    li.cota_h(corte.x(-media), corte.x(media), techo, 19, clave=f"{pre}:calzada")
    li.cota_h(*bordes, techo, 27, clave=f"{pre}:ancho")
    x, z = corte.bajo_losa(borde)
    li.texto(f"LOSA {cifra(t.losa)}", (x, z), dy=-4, clave=f"{pre}:losa-e")
    x, z = corte.en_viga(t.ejes[-1], t.ejes[-1])
    alma = corte.x(t.ejes[-1]) - corte.x(t.ejes[-1] - t.anchos[-1] / 2)
    li.cota_v(z, z + t.canto, x, -alma * 1000 / li.escala - 7, clave=f"{pre}:canto")
    for lado, d, sep in (("izq", -borde, -8), ("der", borde, 8)):
        x, z = corte.arriba(d)
        li.nivel(x, z, sep, "", f"{pre}:nivel:{lado}", absoluta=True)
    for lado, d in (("izq", -borde), ("der", borde)):
        x, z = corte.arriba(d)
        subida = (z - o.eje.cota(corte.s0)) / x                 # con esviaje suma parte de la pendiente del eje
        li.texto(f"{peralte(subida if d > 0 else -subida)} %{' EN EL CORTE' if se_rotula(corte.giro) else ''}", corte.arriba(_entre_vigas(t.ejes, d / 2)), dy=4,
                 giro=math.degrees(math.atan(subida)), clave=f"{pre}:peralte:{lado}")


def _entre_vigas(ejes: tuple[float, ...], d: float) -> float:
    """El centro entre dos vigas mas cercano a d y de su mismo lado; ahi no baja ninguna linea de cota."""
    centros = [(a + b) / 2 for a, b in zip(ejes, ejes[1:])]
    return min((c for c in centros if c * d > 0.25 * d * d), key=lambda c: abs(c - d), default=d)


def _soporte_en_seccion(li: Lienzo, o: Obra, corte: Corte, s: Soporte, pre: str, bordes) -> tuple[float, float, float]:
    """Dibuja la pila o el estribo de frente. Devuelve (izquierda, derecha, fondo) de todo el corte."""
    a, b = s.centro - s.largo / 2, s.centro + s.largo / 2
    caja = lambda x0, x1, z0, z1: [(x0, z0), (x1, z0), (x1, z1), (x0, z1)]
    li.poli(caja(a, b, s.abajo, s.arriba), "P-PILA", cerrada=True, clave=f"{pre}:apoyo")
    for i, d in enumerate(o.tablero.ejes, 1):
        x, z = corte.en_viga(d, d)
        li.poli(caja(x - APOYO / 2, x + APOYO / 2, s.arriba, z), "P-APOYO", cerrada=True, clave=f"{pre}:aparato:{i}")
    for j, c in enumerate(s.columnas, 1):
        li.poli(caja(c.x - c.ancho / 2, c.x + c.ancho / 2, c.base, s.abajo), "P-PILA", cerrada=True, clave=f"{pre}:columna:{j}")
        medida = f"DIÁM. {cifra(c.ancho)}" if c.circular else f"{cifra(c.ancho)} x {cifra(c.fondo)}"
        li.texto(medida, (c.x - c.ancho / 4, (c.base + s.abajo) / 2), giro=90, clave=f"{pre}:medida:{j}")
    izq, der = min(a, bordes[0]), max(b, bordes[1])
    alturas = [s.base, s.abajo, s.arriba] if s.columnas else [s.abajo, s.arriba]
    li.cadena_v(alturas, b, (der - b) * 1000 / li.escala + 8, [f"{pre}:alto:{k}" for k in range(1, len(alturas))])
    corrido = (a - izq) * 1000 / li.escala + 8
    for nombre, z in [("arriba", s.arriba), *((f"base:{k}", z) for k, z in enumerate(sorted({c.base for c in s.columnas} or {s.abajo}), 1))]:
        li.nivel(a, z, -corrido, "", f"{pre}:nivel:{nombre}", absoluta=True)
    if s.columnas:
        li.cadena_h([a, *(c.x for c in s.columnas), b], s.base, -9, [f"{pre}:reparto:{k}" for k in range(1, len(s.columnas) + 2)])
    li.cota_h(a, b, s.base, -17, clave=f"{pre}:largo")
    return izq, der, s.base
