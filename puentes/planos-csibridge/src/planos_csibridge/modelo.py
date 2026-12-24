"""De las tablas de CSiBridge a la geometria del puente que se dibuja.

Cubre un caso y rechaza los demas con un mensaje: una luz, eje recto y horizontal, apoyos sin
esviaje y tablero de vigas I prefabricadas de seccion constante. Un plano de un caso no previsto
seria un plano equivocado, asi que no se dibuja.

Ejes: x = distancia al apoyo inicial, y = distancia al eje de trazo (positiva a la izquierda),
z = cota. Longitudes en metros.
"""
from __future__ import annotations

import math
from collections import defaultdict
from dataclasses import dataclass

TOL = 1e-4


class NoSoportado(ValueError):
    """El modelo tiene algo que el generador todavia no sabe dibujar."""


@dataclass(frozen=True)
class Contorno:
    """Poligono de la seccion transversal, en (y, z)."""
    material: str
    puntos: tuple[tuple[float, float], ...]

    @property
    def niveles(self) -> tuple[float, ...]:
        """Cotas distintas de los vertices, de abajo hacia arriba."""
        return tuple(sorted(_distintos(z for _, z in self.puntos)))

    @property
    def rango_y(self) -> tuple[float, float]:
        ys = [y for y, _ in self.puntos]
        return min(ys), max(ys)

    @property
    def centro(self) -> float:
        a, b = self.rango_y
        return (a + b) / 2

    def ancho_en(self, z: float) -> float:
        """Ancho medido entre los vertices que estan en la cota z."""
        ys = [y for y, zz in self.puntos if abs(zz - z) < TOL]
        return max(ys) - min(ys)


@dataclass(frozen=True)
class Cable:
    nombre: str
    viga: int
    area: float                 # m2
    tension: float              # kPa, en el gato
    friccion: float
    desviacion: float           # 1/m
    puntos: tuple[tuple[float, float, float], ...]

    @property
    def fuerza(self) -> float:
        return self.area * self.tension

    def z_en(self, x: float) -> float:
        for px, _, pz in self.puntos:
            if abs(px - x) < TOL:
                return pz
        raise KeyError(f"el cable {self.nombre} no tiene un punto en x = {x}")


@dataclass(frozen=True)
class Apoyo:
    nombre: str
    x: float
    propiedad: str
    libre_largo: bool           # deja mover la viga a lo largo del puente (U3 en CSiBridge)
    libre_traves: bool          # y de lado a lado (U2)
    z_apoyo: float
    z_estribo: float

    @property
    def movimiento(self) -> str:
        return {(False, False): "FIJO", (True, False): "LIBRE A LO LARGO", (False, True): "LIBRE DE TRAVÉS",
                (True, True): "LIBRE EN HORIZONTAL"}[self.libre_largo, self.libre_traves]


@dataclass(frozen=True)
class Puente:
    nombre: str
    luz: float
    losa: Contorno
    vigas: tuple[Contorno, ...]     # de izquierda a derecha, mirando hacia adelante
    apoyos: tuple[Apoyo, ...]
    cables: tuple[Cable, ...]
    fc: dict[str, float]            # kPa por material de hormigon
    fpu: float                      # kPa
    estacion: float = 0.0           # estacion del eje en el primer apoyo
    cota: float = 0.0               # cota Z del modelo que en el plano es el nivel 0.00

    @property
    def ancho(self) -> float:
        a, b = self.losa.rango_y
        return b - a

    @property
    def z_fondo(self) -> float:
        return self.vigas[0].niveles[0]

    @property
    def z_rasante(self) -> float:
        return self.losa.niveles[-1]

    def cables_de(self, viga: int) -> tuple[Cable, ...]:
        """Cables de una viga, del mas bajo al mas alto en el anclaje."""
        return tuple(sorted((c for c in self.cables if c.viga == viga), key=lambda c: c.puntos[0][2]))


def _distintos(valores) -> list[float]:
    salida: list[float] = []
    for v in valores:
        if all(abs(v - s) > TOL for s in salida):
            salida.append(v)
    return salida


def _exige(condicion: bool, mensaje: str) -> None:
    if not condicion:
        raise NoSoportado(mensaje)


def _num(fila: dict, campo: str) -> float:
    valor = fila.get(campo)
    if valor in (None, ""):
        raise ValueError(f"falta el dato «{campo}» en la fila {fila}")
    return float(valor)


def rasante(t: dict) -> float:
    """Cota Z global del eje de trazo, que en el plano es el nivel 0.00."""
    return _num(t["Bridge Layout Line 3 - Vertical Layout Data"][0], "GlobalZ")


def _nombre_puente(t: dict) -> str:
    puentes = t["Bridge Object Definitions 01 - General"]
    _exige(len(puentes) == 1, f"el modelo tiene {len(puentes)} puentes; se dibuja uno")
    p = puentes[0]
    _exige(p["NumSpans"] == "1" and p["NumBents"] == "0", "solo se dibuja un puente de una luz, sin pilas")
    _exige(p["NumHinges"] == "0", "el puente tiene articulaciones")
    _exige(all(f["Variation"] == "No" for f in t["Bridge Object Definitions 03 - Spans 1 - General"]),
           "la seccion varia a lo largo de la luz")
    for f in t["Bridge Object Definitions 09 - Super Elevation 1 - General"]:
        _exige(f["IsConstant"] == "Yes" and abs(_num(f, "SuperElev")) < TOL, "el tablero tiene peralte")
    return p["BridgeObj"]


def eje_local(t: dict):
    """Funcion que pasa de (X, Y) globales a (x, y) del puente."""
    plano = t["Bridge Layout Line 2 - Horizontal Layout Data"]
    _exige(len(plano) == 2 and plano[1]["SegType"].startswith("Straight"), "el eje no es una sola recta")
    alzado = t["Bridge Layout Line 3 - Vertical Layout Data"]
    _exige(all(abs(float(f.get("Grade") or 0)) < TOL for f in alzado) and len(alzado) == 2,
           "el eje tiene pendiente longitudinal")
    x0, y0, x1, y1 = (_num(plano[i], c) for i in (0, 1) for c in ("GlobalX", "GlobalY"))
    largo = math.hypot(x1 - x0, y1 - y0)
    _exige(largo > TOL, "el eje no tiene longitud")
    cx, cy = (x1 - x0) / largo, (y1 - y0) / largo
    inicio = _num(t["Bridge Object Definitions 02 - Reference Line"][0], "Station") - _num(plano[0], "Station")

    def local(x: float, y: float) -> tuple[float, float]:
        dx, dy = x - x0, y - y0
        return dx * cx + dy * cy - inicio, -dx * cy + dy * cx
    return local


def _seccion(t: dict) -> tuple[Contorno, tuple[Contorno, ...]]:
    """Losa y vigas, del poligono que CSiBridge genero para el corte del tablero."""
    secciones = {f["Section"] for f in t["Bridge Section Cuts 01 - General"]}
    _exige(len(secciones) == 1, "el tablero usa mas de una seccion")
    filas = [f for f in t["Frame Section Properties 06 - Polygon Data"] if f["SectionName"] in secciones]
    grupos: dict[str, list[dict]] = defaultdict(list)
    for f in filas:
        grupos[f["Polygon"]].append(f)
    primero = grupos[min(grupos, key=int)][0]
    rx, ry = _num(primero, "RefPtX"), _num(primero, "RefPtY")
    contornos = []
    for clave in sorted(grupos, key=int):
        g = grupos[clave]
        _exige(g[0]["Opening"] == "No", "la seccion tiene huecos")
        contornos.append(Contorno(g[0]["Material"], _limpiar([(rx - _num(f, "X"), _num(f, "Y") - ry) for f in g])))
    losa, *vigas = contornos
    _exige(len(losa.niveles) == 2, "la losa no tiene espesor constante")
    _exige(len(vigas) >= 2, "el tablero tiene menos de dos vigas")
    _exige(all(v.material == vigas[0].material and _coincide(_centrada(v), _centrada(vigas[0])) for v in vigas),
           "las vigas no son iguales")
    _exige(_coincide(_centrada(vigas[0]), [(-y, z) for y, z in _centrada(vigas[0])]), "la viga no es simetrica")
    _exige(abs(vigas[0].niveles[-1] - losa.niveles[0]) < TOL, "hay acartelamiento entre la viga y la losa")
    return losa, tuple(sorted(vigas, key=lambda v: -v.centro))


def _centrada(c: Contorno) -> list[tuple[float, float]]:
    return [(y - c.centro, z) for y, z in c.puntos]


def _coincide(a, b) -> bool:
    """Los dos contornos tienen los mismos vertices, en cualquier orden."""
    cerca = lambda p, otros: any(math.dist(p, q) < 2 * TOL for q in otros)
    return len(a) == len(b) and all(cerca(p, b) for p in a) and all(cerca(q, a) for q in b)


def _limpiar(puntos: list[tuple[float, float]]) -> tuple[tuple[float, float], ...]:
    """Quita los vertices repetidos seguidos que deja CSiBridge."""
    salida: list[tuple[float, float]] = []
    for p in puntos:
        if not salida or math.dist(p, salida[-1]) > TOL:
            salida.append((round(p[0], 6), round(p[1], 6)))
    if math.dist(salida[0], salida[-1]) < TOL:
        salida.pop()
    return tuple(salida)


def _apoyos(t: dict, luz: float, z0: float, z_fondo: float) -> tuple[Apoyo, ...]:
    tipos = {f["Bearing"]: f for f in t["Bridge Bearing Definitions"]}
    salida = []
    for f in t["Bridge Object Definitions 06 - Abutments"]:
        _exige(f["BearingDir"] == "Default" and abs(_num(f, "BearAngle")) < TOL, "hay un apoyo con esviaje")
        _exige(abs(float(f.get("HorizOff") or 0)) < TOL, "hay un estribo corrido respecto al eje")
        nombre = f["BearProp"]
        _exige(nombre in tipos, f"falta la definicion del apoyo {nombre}")
        tipo = tipos[nombre]
        _exige(tipo["U1Type"] == "Fixed" and all(tipo[u] in ("Fixed", "Free") for u in ("U2Type", "U3Type")),
               f"el apoyo {nombre} no es simplemente fijo o libre (elastomerico, resorte...)")
        _exige(abs(_num(f, "BearElev") - z0 - z_fondo) < 10 * TOL, f"el apoyo {nombre} no esta en el fondo de la viga")
        _exige(_num(f, "SubElev") < _num(f, "BearElev") + TOL, "un estribo queda por encima de su apoyo")
        salida.append(Apoyo(f["SupportName"], 0.0 if f["Location"] == "Start" else luz, nombre, tipo["U3Type"] == "Free",
                            tipo["U2Type"] == "Free", _num(f, "BearElev") - z0, _num(f, "SubElev") - z0))
    _exige([f["Location"] for f in t["Bridge Object Definitions 06 - Abutments"]].count("Start") == 1 and len(salida) == 2,
           "se esperaban dos estribos, uno en cada extremo")
    return tuple(sorted(salida, key=lambda a: a.x))


TRAMOS = {"Parabola End Point and Final Slope": 1, "Parabola End Point and Initial Slope": 0}


def trazado(filas: list[dict], nombre: str):
    """Funcion con el desnivel del cable respecto a su anclaje inicial, segun su definicion.

    El dibujo no la usa (toma los puntos que discretiza CSiBridge): sirve para contrastarlo.
    """
    _exige(bool(filas) and filas[0]["SegType"] == "Start of Tendon", f"el cable {nombre} no tiene trazado vertical")
    tramos, xa, za = [], _num(filas[0], "TendonDist"), _num(filas[0], "VertOff")
    z_ini = za
    for f in filas[1:]:
        xb, zb = _num(f, "TendonDist"), _num(f, "VertOff")
        if xb - xa < TOL:
            continue
        _exige(f["SegType"] in TRAMOS, f"el cable {nombre} tiene un tramo que no es parabola: {f['SegType']}")
        cuerda, al_final = (zb - za) / (xb - xa), TRAMOS[f["SegType"]]
        curva = (_num(f, "Slope") - cuerda) / (xb - xa) * (1 if al_final else -1)
        tramos.append((xa, xb, za, cuerda, curva))
        xa, za = xb, zb
    _exige(bool(tramos), f"el cable {nombre} no tiene longitud")

    def desnivel(x: float) -> float:
        xi, xf, zi, m, k = next((s for s in tramos if x <= s[1] + TOL), tramos[-1])
        return zi + m * (x - xi) + k * (x - xi) * (x - xf) - z_ini
    return desnivel


def _cables(t: dict, local, z0: float) -> tuple[Cable, ...]:
    puntos: dict[str, list] = defaultdict(list)
    for f in t["Tendon Layout Data 02 - Segments"]:
        x, y = local(_num(f, "XGlobal"), _num(f, "YGlobal"))
        puntos[f["Tendon"]].append((round(x, 6), round(y, 6), _num(f, "ZGlobal") - z0))
    generales = t["Bridge Object Definitions 11 - Prestress 1 - General"]
    _exige({f["TendonObj"] for f in generales} == set(puntos), "hay cables sin datos de tesado o sin trazado")
    vertical: dict[str, list[dict]] = defaultdict(list)
    for f in t["Bridge Object Definitions 12 - Prestress 2 - Vertical Layout"]:
        vertical[f["Tendon"]].append(f)
    salida = []
    for f in generales:
        trazado(vertical[f["Tendon"]], f["Tendon"])
        _exige(f["LoadType"] == "Stress", f"el cable {f['Tendon']} no se tesa por tension")
        _exige(f["RefLine"].startswith("Girder "), f"el cable {f['Tendon']} no sigue a una viga")
        salida.append(Cable(f["Tendon"], int(f["RefLine"].split()[1]), _num(f, "TendonArea"), _num(f, "Stress"),
                            _num(f, "Curvature"), _num(f, "Wobble"), tuple(puntos[f["TendonObj"]])))
    return tuple(salida)


def _comprobar_cables(p: Puente) -> None:
    """Los cables van en su viga, dentro del hormigon e iguales en todas: basta dibujar una."""
    firma = lambda n: [(round(c.area, 8), round(c.tension, 1), c.friccion, c.desviacion, tuple((round(x, 4), round(z, 4)) for x, _, z in c.puntos))
                       for c in p.cables_de(n)]
    _exige({c.viga for c in p.cables} <= set(range(1, len(p.vigas) + 1)), "hay un cable en una viga que no existe")
    estaciones = [[x for x, *_ in c.puntos] for c in p.cables]
    for c, xs in zip(p.cables, estaciones):
        _exige(abs(xs[0]) < TOL and abs(xs[-1] - p.luz) < TOL, f"el cable {c.nombre} no va de apoyo a apoyo")
        _exige(len(xs) == len(estaciones[0]) and all(abs(a - b) < TOL for a, b in zip(xs, estaciones[0])),
               "los cables no estan divididos en los mismos puntos")
    for i, viga in enumerate(p.vigas, 1):
        _exige(firma(i) == firma(1), f"los cables de la viga {i} no son iguales a los de la viga 1")
        for c in p.cables_de(i):
            _exige(all(abs(y - viga.centro) < TOL for _, y, _ in c.puntos), f"el cable {c.nombre} se sale del alma")
            _exige(all(viga.niveles[0] < z < viga.niveles[-1] for *_, z in c.puntos),
                   f"el cable {c.nombre} se sale de la viga")


def desde_tablas(datos: dict) -> Puente:
    """Geometria del puente a partir de lo que devuelve lectura.leer_modelo."""
    if datos.get("unidades") != "kN, m, C":
        raise ValueError("los datos deben venir en kN, m, C")
    t = datos["tablas"]
    nombre = _nombre_puente(t)
    luz = _num(t["Bridge Object Definitions 02 - Reference Line"][-1], "Length")
    losa, vigas = _seccion(t)
    z0 = rasante(t)
    p = Puente(nombre, luz, losa, vigas, _apoyos(t, luz, z0, vigas[0].niveles[0]), _cables(t, eje_local(t), z0),
               {f["Material"]: _num(f, "Fc") for f in t["Material Properties 03b - Concrete Data"]},
               max((_num(f, "Fu") for f in t["Material Properties 03f - Tendon Data"]), default=0.0),
               _num(t["Bridge Object Definitions 02 - Reference Line"][0], "Station"), z0)
    _exige(abs(p.z_rasante) < TOL, "la losa no llega al nivel del eje de trazo")
    _comprobar_cables(p)
    return p
