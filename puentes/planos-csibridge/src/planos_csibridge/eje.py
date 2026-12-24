"""Eje del puente en planta, rasante y peralte, a partir de un archivo `eje-puente` 1.x.

Convenciones del archivo: longitudes en metros, acimut en grados desde el norte y en sentido horario,
pendientes en m/m. El peralte se mide hacia afuera desde el eje y es positivo si sube.
Aqui, el desfase d es la distancia al eje, positiva a la derecha del avance.
"""
from __future__ import annotations

import copy
import math
from bisect import bisect_right
from dataclasses import dataclass

from .modelo import NoSoportado

FLECHA = 0.0002             # m: lo que una cuerda dibujada puede separarse de la curva
CERCA = 1e-8                # m: con coordenadas de millones no hay mas precision
CIERRE = 0.001              # m: diferencia admitida con las coordenadas que trae el archivo
_GAUSS = ((-0.8611363115940526, 0.3478548451374538), (-0.3399810435848563, 0.6521451548625461),
          (0.3399810435848563, 0.6521451548625461), (0.8611363115940526, 0.3478548451374538))


def numero(d: dict, campo: str, donde: str, minimo: float = -math.inf, abierto: bool = False) -> float:
    """Dato numerico obligatorio. `abierto` excluye el propio minimo."""
    v = d.get(campo)
    if isinstance(v, bool) or not isinstance(v, (int, float)) or not math.isfinite(v):
        raise ValueError(f"{donde}: «{campo}» debe ser un numero")
    if v < minimo or (abierto and v == minimo):
        raise ValueError(f"{donde}: «{campo}» vale {v} y debe ser mayor{'' if abierto else ' o igual'} que {minimo:g}")
    return float(v)


def lista(d: dict, campo: str, donde: str, minimo: int = 1) -> list[dict]:
    v = d.get(campo)
    if not isinstance(v, list) or len(v) < minimo or not all(isinstance(f, dict) for f in v):
        raise ValueError(f"{donde}: «{campo}» debe ser una lista de {minimo} o mas elementos")
    return v


def conocidos(d, donde: str, campos: str) -> dict:
    """El objeto, si no trae nada que el plano fuera a callar. `campos` son los nombres admitidos."""
    if not isinstance(d, dict):
        raise ValueError(f"{donde}: se esperaba un objeto")
    ajenos = [c for c in d if c not in campos.split()]
    if ajenos:
        raise ValueError(f"{donde}: no se reconoce «{ajenos[0]}» y el plano no lo tendria en cuenta")
    return d


@dataclass(frozen=True)
class Tramo:
    """Elemento de la planta, con curvatura lineal entre k0 y k1 (1/m, positiva a la derecha)."""
    tipo: str
    s0: float
    s1: float
    k0: float
    k1: float
    este: float
    norte: float
    acimut: float               # rad

    def acimut_en(self, d: float) -> float:
        return self.acimut + self.k0 * d + (self.k1 - self.k0) * d * d / (2 * (self.s1 - self.s0))

    def punto(self, d: float) -> tuple[float, float]:
        """Coordenadas a la distancia d del inicio del tramo."""
        partes = max(1, math.ceil(abs(d) / 5)) if self.k0 or self.k1 else 1
        h, de, dn = d / partes, 0.0, 0.0
        for i in range(partes):
            for x, w in _GAUSS:
                a = self.acimut_en((i + (1 + x) / 2) * h)
                de += w * h / 2 * math.sin(a)
                dn += w * h / 2 * math.cos(a)
        return self.este + de, self.norte + dn


def _curvaturas(el: dict, donde: str) -> tuple[float, float]:
    tipo = el.get("tipo")
    if tipo == "tangente":
        conocidos(el, donde, "tipo longitud inicio")
        return 0.0, 0.0
    if tipo not in ("arco", "espiral"):
        raise NoSoportado(f"{donde}: no se sabe dibujar un elemento «{tipo}»")
    if el.get("sentido") not in ("derecha", "izquierda"):
        raise ValueError(f"{donde}: «sentido» debe ser derecha o izquierda")
    conocidos(el, donde, "tipo longitud inicio sentido " + ("radio" if tipo == "arco" else "radio_inicial radio_final"))
    signo = 1 if el["sentido"] == "derecha" else -1
    if tipo == "arco":
        k = signo / numero(el, "radio", donde, 0, abierto=True)
        return k, k
    extremos = []
    for campo in ("radio_inicial", "radio_final"):
        if campo not in el:
            raise ValueError(f"{donde}: falta «{campo}» (null si es infinito)")
        extremos.append(0.0 if el[campo] is None else signo / numero(el, campo, donde, 0, abierto=True))
    return extremos[0], extremos[1]


def _planta(p: dict) -> tuple[Tramo, ...]:
    conocidos(p, "planta", "estacion_inicial punto_inicial acimut_inicial_deg elementos")
    inicio = conocidos(p.get("punto_inicial"), "planta, punto_inicial", "este norte")
    s = numero(p, "estacion_inicial", "planta")
    este, norte = numero(inicio, "este", "punto_inicial"), numero(inicio, "norte", "punto_inicial")
    acimut = math.radians(numero(p, "acimut_inicial_deg", "planta"))
    tramos = []
    for i, el in enumerate(lista(p, "elementos", "planta"), 1):
        donde = f"elemento {i} de la planta"
        largo = numero(el, "longitud", donde, 0, abierto=True)
        t = Tramo(el.get("tipo"), s, s + largo, *_curvaturas(el, donde), este, norte, acimut)
        _cierra(el.get("inicio"), t, donde)
        tramos.append(t)
        s, (este, norte), acimut = t.s1, t.punto(largo), t.acimut_en(largo)
    return tuple(tramos)


def _cierra(dado: dict | None, t: Tramo, donde: str) -> None:
    """Las coordenadas que el programa de carreteras escribio deben ser las que salen de los elementos."""
    if dado is None:
        return
    conocidos(dado, f"{donde}, inicio", "estacion este norte acimut_deg")
    lejos = math.dist((numero(dado, "este", donde), numero(dado, "norte", donde)), (t.este, t.norte))
    giro = math.remainder(math.radians(numero(dado, "acimut_deg", donde)) - t.acimut, math.tau)
    if lejos > CIERRE or abs(numero(dado, "estacion", donde) - t.s0) > CIERRE or abs(giro) > 1e-5:
        raise ValueError(f"{donde}: sus coordenadas de inicio no coinciden con los elementos anteriores ({lejos:.4f} m)")


def _rasante(r: dict) -> tuple[tuple[float, float, float], ...]:
    """Quiebres de la pendiente: (estacion, cota, pendiente), con pendiente lineal entre ellos."""
    conocidos(r, "rasante", "pvis")
    for f in lista(r, "pvis", "rasante", 2):
        conocidos(f, "rasante", "estacion cota longitud_curva")
    pvis = [(numero(f, "estacion", "rasante"), numero(f, "cota", "rasante"),
             numero({"longitud_curva": 0.0, **f}, "longitud_curva", "rasante", 0)) for f in lista(r, "pvis", "rasante", 2)]
    if any(b[0] <= a[0] for a, b in zip(pvis, pvis[1:])):
        raise ValueError("rasante: las estaciones deben crecer")
    if pvis[0][2] or pvis[-1][2]:
        raise ValueError("rasante: el primer y el ultimo vertice no llevan curva")
    pendientes = [(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(pvis, pvis[1:])]
    puntos = [(pvis[0][0], pvis[0][1], pendientes[0])]
    for (s, z, largo), antes, despues in zip(pvis[1:-1], pendientes, pendientes[1:]):
        puntos += [(s - largo / 2, z - antes * largo / 2, antes), (s + largo / 2, z + despues * largo / 2, despues)]
    puntos.append((pvis[-1][0], pvis[-1][1], pendientes[-1]))
    if any(b[0] < a[0] - 1e-6 for a, b in zip(puntos, puntos[1:])):
        raise ValueError("rasante: hay curvas verticales que se enciman")
    return tuple(puntos)


class Eje:
    """Geometria del eje: punto, cota y superficie del tablero en cualquier estacion."""

    def __init__(self, doc: dict):
        if not isinstance(doc, dict) or doc.get("formato") != "eje-puente" or not str(doc.get("version", "")).startswith("1."):
            raise ValueError("se esperaba un archivo de formato eje-puente, version 1")
        if doc.get("unidades") != {"longitud": "m", "angulo": "grados", "pendiente": "m/m"}:
            raise ValueError("el eje debe venir en metros, grados y m/m")
        conocidos(doc, "eje", "formato version id descripcion unidades convenciones origen planta rasante peraltes seccion apoyos luces")
        for campo in ("planta", "rasante"):
            if not isinstance(doc.get(campo), dict):
                raise ValueError(f"al eje le falta «{campo}»")
        self.tramos = _planta(doc["planta"])
        self.quiebres = _rasante(doc["rasante"])
        if not doc.get("peraltes"):
            raise NoSoportado("el eje no trae la tabla de peraltes; si el tablero es plano, declarelo con ceros")
        for f in lista(doc, "peraltes", "eje", 2):
            conocidos(f, "peraltes", "estacion izquierda derecha")
        self.peraltes = tuple((numero(f, "estacion", "peraltes"), numero(f, "izquierda", "peraltes"), numero(f, "derecha", "peraltes"))
                              for f in lista(doc, "peraltes", "eje", 2))
        if any(b[0] <= a[0] for a, b in zip(self.peraltes, self.peraltes[1:])):
            raise ValueError("peraltes: las estaciones deben crecer")
        if any(abs(v) > 0.12 for f in self.peraltes for v in f[1:]):
            raise ValueError("peraltes: hay un valor mayor que 0.12 m/m; ¿esta escrito en %?")
        self.inicio = max(self.tramos[0].s0, self.quiebres[0][0], self.peraltes[0][0])
        self.fin = min(self.tramos[-1].s1, self.quiebres[-1][0], self.peraltes[-1][0])

        self.libre = False

    def prolongado(self) -> "Eje":
        """El mismo eje, que sigue mas alla de sus extremos con la curvatura que lleva. Solo para rotulos en planta."""
        otro = copy.copy(self)
        otro.libre = True
        return otro

    def _dentro(self, s: float) -> None:
        if not self.libre and not self.inicio - 1e-6 <= s <= self.fin + 1e-6:
            raise ValueError(f"la estacion {s:.3f} se sale del eje, que va de {self.inicio:.3f} a {self.fin:.3f}")

    def _tramo(self, s: float) -> Tramo:
        self._dentro(s)
        return next((t for t in self.tramos if s <= t.s1), self.tramos[-1])

    def acimut(self, s: float) -> float:
        t = self._tramo(s)
        return t.acimut_en(s - t.s0)

    def curvatura(self, s: float) -> float:
        t = self._tramo(s)
        return t.k0 + (t.k1 - t.k0) * (s - t.s0) / (t.s1 - t.s0)

    def punto(self, s: float, d: float = 0.0) -> tuple[float, float]:
        """(este, norte) a la distancia d del eje."""
        t = self._tramo(s)
        a, (este, norte) = t.acimut_en(s - t.s0), t.punto(s - t.s0)
        return este + d * math.cos(a), norte - d * math.sin(a)

    def cota(self, s: float) -> float:
        """Cota de la rasante."""
        self._dentro(s)
        i = min(max(bisect_right([q[0] for q in self.quiebres], s) - 1, 0), len(self.quiebres) - 2)
        (s0, z0, g0), (s1, _, g1) = self.quiebres[i], self.quiebres[i + 1]
        x = s - s0
        return z0 + g0 * x + ((g1 - g0) * x * x / (2 * (s1 - s0)) if s1 - s0 > 1e-9 else 0.0)

    def peralte(self, s: float) -> tuple[float, float]:
        """(izquierda, derecha) en m/m, hacia afuera desde el eje."""
        self._dentro(s)
        i = min(max(bisect_right([q[0] for q in self.peraltes], s) - 1, 0), len(self.peraltes) - 2)
        a, b = self.peraltes[i], self.peraltes[i + 1]
        f = (s - a[0]) / (b[0] - a[0])
        return a[1] + f * (b[1] - a[1]), a[2] + f * (b[2] - a[2])

    def superficie(self, s: float, d: float) -> float:
        """Cota de la cara superior de la losa."""
        izquierda, derecha = self.peralte(s)
        return self.cota(s) + (derecha * d if d >= 0 else -izquierda * d)

    def cruce(self, s0: float, giro: float, d: float) -> tuple[float, float]:
        """Donde la paralela al eje a la distancia d corta la recta que pasa por el eje en s0.

        `giro` (rad) es lo que esa recta se aparta de la normal al eje, positivo en sentido horario.
        Devuelve (estacion, distancia a lo largo de la recta, positiva a la derecha).
        """
        a0, p0 = self.acimut(s0) + giro, self.punto(s0)
        s = s0 - d * math.tan(giro)
        for _ in range(30):
            este, norte = self.punto(s, d)
            de, dn = este - p0[0], norte - p0[1]
            falta = de * math.sin(a0) + dn * math.cos(a0)
            if abs(falta) < CERCA:
                return s, de * math.cos(a0) - dn * math.sin(a0)
            s -= falta / ((1 - self.curvatura(s) * d) * math.cos(self.acimut(s) - a0))
        raise ValueError(f"la linea de apoyo de la estacion {s0:.3f} no corta al tablero")

    def _peraltes_nulos(self) -> list[float]:
        """Estaciones en que un peralte cambia de signo: ahi cambia cual es el borde mas bajo."""
        return [a[0] + (b[0] - a[0]) * a[c] / (a[c] - b[c]) for a, b in zip(self.peraltes, self.peraltes[1:]) for c in (1, 2) if a[c] * b[c] < 0]

    def recorrido(self, s0: float, s1: float) -> list[float]:
        """Estaciones con las que una polilinea sigue la curva, en planta y en alzado."""
        fijas = [s for t in self.tramos for s in (t.s0, t.s1)] + [q[0] for q in (*self.quiebres, *self.peraltes)] + self._peraltes_nulos()
        cortes = [s0]
        for s in sorted(fijas):
            if cortes[-1] + 1e-6 < s < s1 - 1e-6:           # un quiebre y un peralte en la misma estacion son un solo corte
                cortes.append(s)
        cortes.append(s1)
        curva = max([abs(k) for t in self.tramos if t.s1 > s0 and t.s0 < s1 for k in (t.k0, t.k1)]
                    + [abs(b[2] - a[2]) / (b[0] - a[0]) for a, b in zip(self.quiebres, self.quiebres[1:]) if b[0] - a[0] > 1e-6])
        paso = math.sqrt(8 * FLECHA / curva) if curva else math.inf
        salida = [s0]
        for a, b in zip(cortes, cortes[1:]):
            n = max(1, math.ceil((b - a) / paso))
            salida += [a + (b - a) * i / n for i in range(1, n + 1)]
        return salida
