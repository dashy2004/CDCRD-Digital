"""Puente de varios vanos sobre un eje: tablero, pilas y estribos, a partir de dos archivos.

`eje-puente` da el eje, la rasante, los peraltes, los anchos y la estacion de cada apoyo. `puente-obra`
da lo que el eje no trae: vigas, losa, esviaje, pilas y estribos. Ningun dato que falte se supone.

Convenciones: la rasante es la cara superior de la losa en el eje y el tablero va centrado en el eje;
las vigas van a plomo, paralelas al eje y con el canto medido en su propio eje; el esviaje es el
giro de la linea de apoyo respecto a la normal al eje, en grados, positivo en sentido horario.
"""
from __future__ import annotations

import math
from dataclasses import dataclass

from .eje import Eje, conocidos, lista, numero
from .modelo import NoSoportado

TOL = 1e-4
ESVIAJE_MAX = 60.0
SIN_DIBUJAR = {"zapata": "las zapatas", "pilotes": "los pilotes", "barandas": "las barandas", "aceras": "las aceras",
               "diafragmas": "los diafragmas", "tendones": "los cables", "aletas": "las aletas", "juntas": "las juntas",
               "capa_rodadura": "la capa de rodadura", "losa_aproximacion": "la losa de aproximacion"}


@dataclass(frozen=True)
class Tablero:
    tipo: str                                       # vigas-t | vigas-i-prefabricadas
    ancho: float
    losa: float                                     # espesor, vertical
    canto: float                                    # de la cara superior de la losa al fondo, en el eje de la viga
    ejes: tuple[float, ...]                         # desfase de cada viga, de izquierda a derecha
    anchos: tuple[float, ...]                       # alma (T) o ala superior (I)
    contorno: tuple[tuple[float, float], ...] = ()  # viga I: (y, z) desde el centro de su fondo
    cartela: float = 0.0                            # viga I: de la losa a la viga, en su eje

    @property
    def n(self) -> int:
        return len(self.ejes)


@dataclass(frozen=True)
class Columna:
    x: float                                        # a lo largo del cabezal, desde el eje del puente, + a la derecha
    ancho: float                                    # a lo largo del cabezal; diametro si es circular
    fondo: float                                    # en la otra direccion; diametro si es circular
    circular: bool
    base: float                                     # cota


@dataclass(frozen=True)
class Soporte:
    """Pila o estribo. `centro` y `largo` se miden sobre la linea de apoyo."""
    nombre: str
    tipo: str                                       # pila | estribo
    estacion: float
    giro: float                                     # rad
    largo: float
    ancho: float
    centro: float
    arriba: float
    abajo: float                                    # fondo del cabezal, o base del estribo
    columnas: tuple[Columna, ...] = ()

    @property
    def base(self) -> float:
        return min([self.abajo, *(c.base for c in self.columnas)])


@dataclass(frozen=True)
class Obra:
    eje: Eje
    tablero: Tablero
    soportes: tuple[Soporte, ...]
    calzada: float
    carriles: tuple[tuple[float, float], ...]       # desfase, ancho

    @property
    def luces(self) -> tuple[float, ...]:
        return tuple(b.estacion - a.estacion for a, b in zip(self.soportes, self.soportes[1:]))

    @property
    def esviada(self) -> bool:
        return any(abs(s.giro) > 1e-9 for s in self.soportes)

    def en_apoyo(self, s: Soporte, u: float, v: float = 0.0) -> tuple[float, float]:
        """(este, norte) del punto a u metros sobre la linea de apoyo, a la derecha, y v metros hacia adelante."""
        a, (este, norte) = self.eje.acimut(s.estacion) + s.giro, self.eje.punto(s.estacion)
        return este + u * math.cos(a) + v * math.sin(a), norte - u * math.sin(a) + v * math.cos(a)

    def fondo(self, s: float, d: float) -> float:
        """Cota del fondo de una viga cuyo eje va a la distancia d."""
        return self.eje.superficie(s, d) - self.tablero.canto


def _campos(d, donde: str, obligados: tuple, opcionales: tuple = ()) -> dict:
    """El objeto, si tiene todo lo obligado y nada que el plano fuera a callar."""
    if not isinstance(d, dict):
        raise ValueError(f"{donde}: se esperaba un objeto")
    faltan = [c for c in obligados if d.get(c) is None]
    if faltan:
        raise ValueError(f"{donde}: falta {', '.join(f'«{c}»' for c in faltan)}")
    for c in d:
        if c in SIN_DIBUJAR:
            raise NoSoportado(f"{donde}: todavia no se dibujan {SIN_DIBUJAR[c]}; quite «{c}» para dibujar el resto")
        if c not in obligados and c not in opcionales:
            raise ValueError(f"{donde}: no se reconoce «{c}»")
    return d


def _positivos(d: dict, donde: str, *campos: str) -> list[float]:
    return [numero(d, c, donde, 0, abierto=True) for c in campos]


MEDIDAS = ("canto", "ancho_ala", "espesor_ala", "cartela_superior", "espesor_alma", "cartela_inferior", "ancho_bulbo", "espesor_bulbo")


def _viga_i(m: dict) -> tuple[tuple[float, float], ...]:
    """Contorno de la viga I con una cartela arriba y otra abajo."""
    _campos(m, "viga", MEDIDAS)
    h, ala, t_ala, c_sup, alma, c_inf, bulbo, t_bulbo = (numero(m, c, "viga", 0, abierto=not c.startswith("cartela")) for c in MEDIDAS)
    if t_ala + c_sup + c_inf + t_bulbo > h - TOL or alma > min(ala, bulbo) + TOL:
        raise ValueError("viga: las medidas no forman una viga I")
    derecha = [(bulbo / 2, 0.0), (bulbo / 2, t_bulbo), (alma / 2, t_bulbo + c_inf), (alma / 2, h - t_ala - c_sup),
               (ala / 2, h - t_ala), (ala / 2, h)]
    limpia = [p for i, p in enumerate(derecha) if i == 0 or math.dist(p, derecha[i - 1]) > TOL]
    return tuple(limpia + [(-y, z) for y, z in reversed(limpia)])


def _tablero(d: dict) -> Tablero:
    comunes = ("tipo", "ancho_total", "espesor_losa", "separaciones", "voladizo_izquierdo", "voladizo_derecho", "vigas_en_planta")
    tipo = d.get("tipo") if isinstance(d, dict) else None
    if tipo not in ("vigas-t", "vigas-i-prefabricadas"):
        raise NoSoportado(f"tablero: no se sabe dibujar el tipo «{tipo}»")
    _campos(d, "tablero", (*comunes, *(("canto_total", "alma") if tipo == "vigas-t" else ("viga", "cartela_losa"))), ("nombre",))
    if d["vigas_en_planta"] != "paralelas-al-eje":
        raise NoSoportado(f"tablero: no se dibujan vigas «{d['vigas_en_planta']}» en planta; solo «paralelas-al-eje»")
    ancho, losa = _positivos(d, "tablero", "ancho_total", "espesor_losa")
    izq, der = (numero(d, c, "tablero", 0) for c in ("voladizo_izquierdo", "voladizo_derecho"))
    seps = d["separaciones"]
    if not isinstance(seps, list) or not seps:
        raise NoSoportado("tablero: se dibujan dos vigas o mas; «separaciones» debe ser una lista")
    seps = [numero({"separaciones": s}, "separaciones", "tablero", 0, abierto=True) for s in seps]
    n = len(seps) + 1
    if tipo == "vigas-t":
        alma = _campos(d["alma"], "alma", ("exterior",), ("interior",))
        ext = numero(alma, "exterior", "alma", 0, abierto=True)
        inte = numero(alma, "interior", "alma", 0, abierto=True) if n > 2 else ext
        anchos, canto, contorno, cartela = (ext, *([inte] * (n - 2)), ext), numero(d, "canto_total", "tablero", losa, abierto=True), (), 0.0
        izq, der = izq + ext / 2, der + ext / 2                     # el voladizo de un tablero T se da a la cara del alma
    else:
        contorno, cartela = _viga_i(d["viga"]), numero(d, "cartela_losa", "tablero", 0)
        canto = losa + cartela + max(z for _, z in contorno)
        anchos = (numero(d["viga"], "ancho_ala", "viga"),) * n
    if abs(izq + sum(seps) + der - ancho) > 0.001:
        raise ValueError(f"tablero: voladizos y separaciones suman {izq + sum(seps) + der:.3f} m y el ancho es {ancho:.3f} m")
    if any(s < (a + b) / 2 + 0.01 for s, a, b in zip(seps, anchos, anchos[1:])) or min(izq, der) < anchos[0] / 2 - TOL:
        raise ValueError("tablero: las vigas se enciman o se salen de la losa")
    ejes = tuple(-ancho / 2 + izq + sum(seps[:i]) for i in range(n))
    return Tablero(tipo, ancho, losa, canto, ejes, anchos, contorno, cartela)


def _columna(c: dict, donde: str, izquierda: float, largo: float, arriba: float, abajo: float, ancho: float) -> Columna:
    redonda = isinstance(c, dict) and "diametro" in c
    _campos(c, donde, ("distancia", "altura", *(("diametro",) if redonda else ("ancho", "fondo"))))
    distancia, altura = _positivos(c, donde, "distancia", "altura")
    a, b = _positivos(c, donde, "diametro", "diametro") if redonda else _positivos(c, donde, "ancho", "fondo")
    if distancia - a / 2 < -TOL or distancia + a / 2 > largo + TOL or b > ancho + TOL:
        raise ValueError(f"{donde}: la columna se sale del cabezal")
    if arriba - altura > abajo - 0.05:
        raise ValueError(f"{donde}: la altura se mide de la cara superior del cabezal a la base y no llega a salir del cabezal")
    return Columna(izquierda + distancia, a, b, redonda, arriba - altura)


def _soporte(d: dict, apoyo: dict) -> Soporte:
    nombre, tipo = apoyo["nombre"], apoyo["tipo"]
    _campos(d, nombre, ("nombre", "esviaje_deg", tipo), ("desfase",))
    esviaje, desfase = numero(d, "esviaje_deg", nombre), numero({"desfase": 0.0, **d}, "desfase", nombre)
    if abs(esviaje) > ESVIAJE_MAX:
        raise NoSoportado(f"{nombre}: el esviaje de {esviaje:g} grados pasa de {ESVIAJE_MAX:g}")
    fijo = (nombre, tipo, apoyo["estacion"], math.radians(esviaje))
    if tipo == "estribo":
        e = _campos(d["estribo"], f"{nombre}, estribo", ("largo", "espesor", "cota_superior", "cota_base"))
        largo, espesor = _positivos(e, nombre, "largo", "espesor")
        arriba, abajo = numero(e, "cota_superior", nombre), numero(e, "cota_base", nombre)
        if abajo > arriba - 0.05:
            raise ValueError(f"{nombre}: la base del estribo no queda por debajo de su cara superior")
        return Soporte(*fijo, largo, espesor, desfase, arriba, abajo)
    p = _campos(d["pila"], f"{nombre}, pila", ("cabezal", "columnas"))
    cab = _campos(p["cabezal"], f"{nombre}, cabezal", ("largo", "ancho", "canto", "cota_superior"))
    largo, ancho, canto = _positivos(cab, nombre, "largo", "ancho", "canto")
    arriba = numero(cab, "cota_superior", nombre)
    columnas = tuple(_columna(c, f"{nombre}, columna {i}", desfase - largo / 2, largo, arriba, arriba - canto, ancho)
                     for i, c in enumerate(lista(p, "columnas", nombre), 1))
    orden = sorted(columnas, key=lambda c: c.x)
    if any(b.x - a.x < (a.ancho + b.ancho) / 2 for a, b in zip(orden, orden[1:])):
        raise ValueError(f"{nombre}: hay columnas encimadas")
    return Soporte(*fijo, largo, ancho, desfase, arriba, arriba - canto, tuple(orden))


def _apoyos_del_eje(doc: dict) -> list[dict]:
    for a in lista(doc, "apoyos", "eje", 2):
        conocidos(a, "eje, apoyos", "nombre estacion tipo")
    apoyos = [{"nombre": a.get("nombre"), "tipo": a.get("tipo"), "estacion": numero(a, "estacion", "apoyos")}
              for a in lista(doc, "apoyos", "eje", 2)]
    nombres = [a["nombre"] for a in apoyos]
    if not all(isinstance(n, str) and n for n in nombres) or len(set(nombres)) != len(nombres):
        raise ValueError("eje: cada apoyo lleva un nombre distinto")
    if any(b["estacion"] <= a["estacion"] for a, b in zip(apoyos, apoyos[1:])):
        raise ValueError("eje: las estaciones de los apoyos deben crecer")
    if [a["tipo"] for a in apoyos] != ["estribo", *["pila"] * (len(apoyos) - 2), "estribo"]:
        raise NoSoportado("se dibuja un puente con estribo en cada extremo y pilas entre ellos")
    luces = doc.get("luces")
    if luces is not None and not isinstance(luces, list):
        raise ValueError("eje: «luces» debe ser una lista")
    if luces is not None and (len(luces) != len(apoyos) - 1 or any(
            abs(b["estacion"] - a["estacion"] - numero({"luces": luz}, "luces", "eje")) > 0.001 for a, b, luz in zip(apoyos, apoyos[1:], luces))):
        raise ValueError("eje: las luces no son la distancia entre estaciones de apoyo")
    return apoyos


def _seccion_del_eje(doc: dict, ancho: float) -> tuple[float, tuple]:
    sec = doc.get("seccion")
    if not isinstance(sec, dict):
        raise ValueError("eje: falta «seccion», con el ancho de calzada")
    conocidos(sec, "seccion", "ancho_calzada ancho_tablero carriles")
    calzada = numero(sec, "ancho_calzada", "seccion", 0, abierto=True)
    if sec.get("ancho_tablero") is not None and abs(numero(sec, "ancho_tablero", "seccion") - ancho) > 0.001:
        raise ValueError(f"el tablero mide {ancho:.3f} m en la obra y {sec['ancho_tablero']:.3f} m en el eje")
    if calzada > ancho + TOL:
        raise ValueError("la calzada es mas ancha que el tablero")
    dados = lista(sec, "carriles", "seccion") if sec.get("carriles") else []
    for c in dados:
        conocidos(c, "carriles", "nombre desfase ancho")
    carriles = tuple(sorted((numero(c, "desfase", "carriles"), numero(c, "ancho", "carriles", 0, abierto=True)) for c in dados))
    if any(abs(d) + a / 2 > calzada / 2 + TOL for d, a in carriles):
        raise ValueError("hay un carril que se sale de la calzada")
    if any(q - p < (a + b) / 2 - TOL for (p, a), (q, b) in zip(carriles, carriles[1:])):
        raise ValueError("hay carriles encimados")
    return calzada, carriles


def _comprobar(o: Obra) -> None:
    """Lo que solo se ve al juntar el eje con la obra."""
    t, borde = o.tablero, o.tablero.ancho / 2
    a, b = o.soportes[0].estacion, o.soportes[-1].estacion
    if max(abs(o.eje.curvatura(a + (b - a) * i / 50)) for i in range(51)) * borde > 0.5:
        raise NoSoportado("el radio del eje es demasiado pequeño para el ancho del tablero")
    for d in (-borde, *t.ejes, borde):
        cortes = [o.eje.cruce(s.estacion, s.giro, d)[0] for s in o.soportes]
        if any(q - p < 1.0 for p, q in zip(cortes, cortes[1:])):
            raise NoSoportado("dos lineas de apoyo se cortan dentro del tablero")
    for s in o.soportes:
        for i, d in enumerate(t.ejes, 1):
            est, u = o.eje.cruce(s.estacion, s.giro, d)
            if abs(u - s.centro) > s.largo / 2:
                raise ValueError(f"{s.nombre}: la viga V-{i} cae fuera del {'cabezal' if s.tipo == 'pila' else 'estribo'}")
            if o.fondo(est, d) < s.arriba + 0.01:
                raise ValueError(f"{s.nombre}: el fondo de la viga V-{i} esta en {o.fondo(est, d):.3f} y el asiento en {s.arriba:.3f}; "
                                 "no queda alto para el apoyo")
            if _fondo_sobre_asiento(o, s, d) < s.arriba:
                raise ValueError(f"{s.nombre}: por la pendiente, la viga V-{i} entra en el asiento antes de salir de el")
    for a, b in zip(o.soportes, o.soportes[1:]):
        if _se_pisan(*([o.en_apoyo(s, s.centro + p * s.largo / 2, q * s.ancho / 2) for p, q in ((-1, -1), (1, -1), (1, 1), (-1, 1))] for s in (a, b))):
            raise ValueError(f"{a.nombre} y {b.nombre} se enciman en planta")
    if t.tipo != "vigas-t":
        _comprobar_prefabricadas(o)


def _fondo_sobre_asiento(o: Obra, s: Soporte, d: float) -> float:
    """El punto mas bajo de una viga en el tramo que pasa por encima del cabezal o del estribo."""
    t = o.tablero
    medio = t.contorno[0][0] if t.contorno else t.anchos[t.ejes.index(d)] / 2
    largo = s.ancho / 2 / math.cos(s.giro) + medio * abs(math.tan(s.giro))
    est, inicio, fin = (o.eje.cruce(q.estacion, q.giro, d)[0] for q in (s, o.soportes[0], o.soportes[-1]))
    return min(o.fondo(q, d) for q in o.eje.recorrido(max(est - largo, inicio), min(est + largo, fin)))


def _se_pisan(p: list, q: list) -> bool:
    """Si dos rectangulos tienen parte en comun: ninguna direccion de sus lados los separa."""
    for a, b in ((r[i], r[i + 1]) for r in (p, q) for i in (0, 1)):
        n = (b[1] - a[1], a[0] - b[0])
        sombra_p, sombra_q = ([x * n[0] + y * n[1] for x, y in r] for r in (p, q))
        if max(sombra_p) <= min(sombra_q) or max(sombra_q) <= min(sombra_p):
            return False
    return True


def _comprobar_prefabricadas(o: Obra) -> None:
    """Una viga prefabricada es recta entre apoyos y la losa tiene que pasarle por encima."""
    for a, b in zip(o.soportes, o.soportes[1:]):
        for i, d in enumerate(o.tablero.ejes, 1):
            sa, sb = (o.eje.cruce(s.estacion, s.giro, d)[0] for s in (a, b))
            za, zb = o.eje.superficie(sa, d), o.eje.superficie(sb, d)
            pa, pb = o.eje.punto(sa, d), o.eje.punto(sb, d)
            for s in o.eje.recorrido(sa, sb) + [sa + (sb - sa) * k / 20 for k in range(21)]:
                f, p = (s - sa) / (sb - sa), o.eje.punto(s, d)
                recta = math.dist(p, [m + f * (n - m) for m, n in zip(pa, pb)])
                if recta > 0.001 or abs(o.eje.superficie(s, d) - za - f * (zb - za)) > 0.001:
                    raise NoSoportado(f"la viga prefabricada V-{i} entre {a.nombre} y {b.nombre} no seria recta: "
                                      "el eje tiene curva, o la rasante o el peralte cambian de pendiente en ese vano")
                medio = o.tablero.anchos[0] / 2
                baja = min(o.eje.superficie(s, d + y) for y in (-medio, medio)) - o.eje.superficie(s, d)
                if o.tablero.cartela + baja < -TOL:
                    raise ValueError(f"la cartela de {o.tablero.cartela:.3f} m no basta: el ala de V-{i} entra "
                                     f"{-baja - o.tablero.cartela:.3f} m en la losa por el peralte")


def desde_archivos(eje: dict, obra: dict) -> Obra:
    """El puente que se dibuja, a partir del contenido de los dos archivos."""
    _campos(obra, "obra", ("formato", "version", "tablero", "apoyos"), ("id", "descripcion"))
    if obra["formato"] != "puente-obra" or not str(obra["version"]).startswith("1."):
        raise ValueError("se esperaba un archivo de formato puente-obra, version 1")
    geometria, tablero = Eje(eje), _tablero(obra["tablero"])
    apoyos, dados = _apoyos_del_eje(eje), lista(obra, "apoyos", "obra", 2)
    if [a["nombre"] for a in apoyos] != [d.get("nombre") for d in dados]:
        raise ValueError(f"los apoyos de la obra {[d.get('nombre') for d in dados]} no son los del eje {[a['nombre'] for a in apoyos]}")
    calzada, carriles = _seccion_del_eje(eje, tablero.ancho)
    o = Obra(geometria, tablero, tuple(_soporte(d, a) for d, a in zip(dados, apoyos)), calzada, carriles)
    _comprobar(o)
    return o
