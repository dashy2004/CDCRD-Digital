"""Lector minimo del texto de ETABS (.e2k / .$et): niveles, puntos, barras, secciones y apoyos.

Solo lee. Las unidades son las del archivo (se convierten a metros con `a_metros`).
Convenio de ETABS: el tercer numero de POINT es cuanto baja el punto respecto al nivel del piso
donde se usa; en LINE el ultimo entero es cuantos pisos por debajo queda el primer extremo.
"""
from __future__ import annotations

import re
from dataclasses import dataclass, field

_TOK = re.compile(r'"([^"]*)"|(\S+)')
_A_M = {"MM": 0.001, "CM": 0.01, "M": 1.0, "IN": 0.0254, "FT": 0.3048}


def _tokens(linea: str) -> list[str]:
    return [a if b == "" else b for a, b in _TOK.findall(linea)]


def _pares(toks: list[str], desde: int) -> dict[str, str]:
    return {toks[i].upper(): toks[i + 1] for i in range(desde, len(toks) - 1, 2)}


@dataclass
class Barra:
    nombre: str
    tipo: str          # COLUMN | BEAM | BRACE
    piso: str
    seccion: str
    xyz_i: tuple[float, float, float]
    xyz_j: tuple[float, float, float]


@dataclass
class Modelo:
    unidades: tuple[str, str] = ("N", "MM")
    a_metros: float = 0.001
    pisos: dict[str, float] = field(default_factory=dict)          # nombre -> cota (unid. archivo)
    orden_pisos: list[str] = field(default_factory=list)           # de abajo arriba
    puntos: dict[str, tuple[float, float, float]] = field(default_factory=dict)  # x, y, baja
    lineas: dict[str, tuple[str, str, str, int]] = field(default_factory=dict)
    secciones: dict[str, dict[str, str]] = field(default_factory=dict)
    materiales: dict[str, dict[str, str]] = field(default_factory=dict)
    asignadas: list[tuple[str, str, str]] = field(default_factory=list)  # linea, piso, seccion
    apoyos: dict[tuple[str, str], str] = field(default_factory=dict)     # (punto, piso) -> gdl o "RESORTE"
    funciones: dict[str, list[float]] = field(default_factory=dict)
    areas: dict[str, str] = field(default_factory=dict)                  # nombre -> PANEL | FLOOR ...
    patrones: list[str] = field(default_factory=list)
    giros: dict[tuple[str, str], float] = field(default_factory=dict)    # (linea, piso) -> angulo local
    sueltas: dict[tuple[str, str], str] = field(default_factory=dict)    # (linea, piso) -> RELEASE del archivo

    def cota(self, punto: str, piso: str) -> tuple[float, float, float]:
        x, y, baja = self.puntos[punto]
        return (x, y, self.pisos[piso] - baja)

    def barras(self) -> list[Barra]:
        res = []
        for nombre, piso, seccion in self.asignadas:
            if nombre not in self.lineas:
                continue
            tipo, pi, pj, n = self.lineas[nombre]
            k = self.orden_pisos.index(piso)
            piso_i = self.orden_pisos[k - n] if n else piso
            res.append(Barra(nombre, tipo, piso, seccion, self.cota(pi, piso_i), self.cota(pj, piso)))
        return res


def leer(ruta: str) -> Modelo:
    m = Modelo()
    seccion = ""
    de_arriba: list[tuple[str, dict[str, str]]] = []
    with open(ruta, encoding="utf-8", errors="replace") as f:
        for cruda in f:
            linea = cruda.strip()
            if not linea:
                continue
            if linea.startswith("$"):
                seccion = linea[1:].strip().upper()
                continue
            t = _tokens(linea)
            clave = t[0].upper()
            if clave == "UNITS":
                m.unidades = (t[1].upper(), t[2].upper())
                m.a_metros = _A_M[m.unidades[1]]
            elif clave == "STORY":
                de_arriba.append((t[1], _pares(t, 2)))
            elif clave == "MATERIAL":
                m.materiales.setdefault(t[1], {}).update(_pares(t, 2))
            elif clave == "FRAMESECTION":
                m.secciones.setdefault(t[1], {}).update(_pares(t, 2))
            elif clave == "POINT" and seccion.startswith("POINT COORD"):
                baja = float(t[4]) if len(t) > 4 else 0.0
                m.puntos[t[1]] = (float(t[2]), float(t[3]), baja)
            elif clave == "LINE" and seccion.startswith("LINE CONN"):
                m.lineas[t[1]] = (t[2].upper(), t[3], t[4], int(t[5]))
            elif clave == "AREA" and seccion.startswith("AREA CONN"):
                m.areas[t[1]] = t[2].upper()
            elif clave == "LINEASSIGN":
                p = _pares(t, 3)
                if "SECTION" in p:
                    m.asignadas.append((t[1], t[2], p["SECTION"]))
                if p.get("RELEASE"):
                    m.sueltas[(t[1], t[2])] = p["RELEASE"].upper()
                if float(p.get("ANG", 0) or 0):
                    m.giros[(t[1], t[2])] = float(p["ANG"])
            elif clave == "POINTASSIGN":
                p = _pares(t, 3)
                if "RESTRAINT" in p:
                    m.apoyos[(t[1], t[2])] = p["RESTRAINT"]
                elif "SPRINGPROP" in p:
                    m.apoyos.setdefault((t[1], t[2]), "RESORTE")
            elif clave == "FUNCTION" and len(t) > 3 and t[2].upper() == "TIMEVAL":
                m.funciones.setdefault(t[1], []).extend(float(v) for v in t[3].split())
            elif clave == "LOADPATTERN":
                m.patrones.append(t[1])
    # Niveles: el archivo los da de arriba abajo, con altura; la base trae su cota.
    cota = 0.0
    for nombre, p in reversed(de_arriba):
        if "ELEV" in p:
            cota = float(p["ELEV"])
        else:
            cota += float(p["HEIGHT"])
        m.pisos[nombre] = cota
        m.orden_pisos.append(nombre)
    return m


if __name__ == "__main__":
    import collections
    import sys

    mod = leer(sys.argv[1])
    k = mod.a_metros
    print("unidades", mod.unidades, "| pisos", {n: round(c * k, 3) for n, c in mod.pisos.items()})
    bs = mod.barras()
    print("barras", collections.Counter(b.tipo for b in bs))
    xs = [c for b in bs for c in (b.xyz_i[0], b.xyz_j[0])]
    ys = [c for b in bs for c in (b.xyz_i[1], b.xyz_j[1])]
    zs = [c for b in bs for c in (b.xyz_i[2], b.xyz_j[2])]
    print("x", min(xs) * k, max(xs) * k, "| y", min(ys) * k, max(ys) * k, "| z", min(zs) * k, max(zs) * k)
    largos = collections.Counter()
    for b in bs:
        if b.tipo == "COLUMN":
            largos[round(abs(b.xyz_j[2] - b.xyz_i[2]) * k, 2)] += 1
    print("largo de columnas (m):", dict(sorted(largos.items())))
    cortas = [b.nombre for b in bs if sum((a - c) ** 2 for a, c in zip(b.xyz_i, b.xyz_j)) < 1]
    print("barras de largo nulo:", len(cortas), cortas[:5])
    print("apoyos", collections.Counter(mod.apoyos.values()))
    print("areas", collections.Counter(mod.areas.values()))
    print("funciones", {n: len(v) // 2 for n, v in mod.funciones.items()})
