"""Compara el plano terminado de un puente sobre eje con el puente calculado aparte en `referencia`.

Todo lo que el plano dibuja con clave (cotas, rotulos, contornos y celdas) debe tener con que
compararse: una clave que sobra o que falta es un error.
"""
from __future__ import annotations

import math
import re
from collections import Counter, defaultdict

import numpy as np

from .contraste import TOL, AJENA, Medida, _clave, _medida_de_cota, _numero, _peor, se_ven, texto_de_cota, ventanas
from .referencia import Linea, Referencia

EJE, OBRA, AMBOS = "archivo del eje", "archivo de la obra", "eje integrado aparte y obra"
FINO = 0.000501             # m: medio milimetro, para un numero escrito con tres decimales
MITAD_APARATO = 0.20        # m: medio ancho del simbolo de apoyo


class Claves(dict):
    """Entidades por clave, que recuerda cuales se han mirado."""

    def __init__(self, entidades):
        super().__init__()
        self.usadas = set()
        for e in entidades:
            clave = _clave(e)
            if clave in self:
                raise ValueError(f"el plano repite la clave {clave}")
            if clave:
                self[clave] = e

    def __getitem__(self, clave):
        if clave not in self:
            raise ValueError(f"al plano le falta «{clave}»")
        self.usadas.add(clave)
        return super().__getitem__(clave)

    def texto(self, clave: str) -> str:
        return self[clave].plain_text()

    def puntos(self, clave: str) -> list[tuple[float, float]]:
        return [(x, y) for x, y, *_ in self[clave].get_points()]

    def serie(self, patron: str) -> list[str]:
        """Claves que terminan en numero, en orden y sin saltos."""
        numeros = sorted(int(h.group(1)) for c in self if (h := re.fullmatch(patron.replace("#", r"(\d+)"), c)))
        if numeros != list(range(1, len(numeros) + 1)):
            raise ValueError(f"al plano le faltan elementos de «{patron}»: hay {numeros}")
        return [patron.replace("#", str(n)) for n in numeros]


def _estacion(texto: str) -> float:
    signo, km, metros = re.search(r"(-?)(\d+)\+(\d+\.\d+)", texto).groups()
    return (int(km) * 1000 + float(metros)) * (-1 if signo else 1)


def _iguales(nombre: str, dice, debe, origen: str) -> Medida:
    """Cuenta los textos que no son los esperados."""
    dice, debe = list(dice), list(debe)
    malos = sum(a != b for a, b in zip(dice, debe)) + abs(len(dice) - len(debe))
    return Medida(f"{nombre}: textos distintos de {len(debe)}", malos, 0, 0, origen)


def _separacion(a, b) -> float:
    """Lo que se aparta un contorno cerrado de otro, vertice a vertice, sin importar donde empieza ni hacia donde gira."""
    if len(a) != len(b):
        return math.inf
    vueltas = (giro[k:] + giro[:k] for giro in (list(b), list(b)[::-1]) for k in range(len(b)))
    return min(max(math.dist(p, q) for p, q in zip(a, v)) for v in vueltas)


def _rectangulo(x0, y0, x1, y1) -> list[tuple[float, float]]:
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


def _retrocede(xs) -> float:
    """Infinito si una serie que debe crecer no crece."""
    return math.inf if any(b <= a for a, b in zip(xs, xs[1:])) else 0.0


VUELTA = ((-1, -1), (1, -1), (1, 1), (-1, 1))


class Acimut(float):
    """Angulo en grados: 0 y 360 son el mismo."""


def _medios(p):
    return [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(p, p[1:])]


# ---- planta -------------------------------------------------------------------------
def _paralela(r: Referencia, puntos, d: float) -> float:
    """Lo que mas se aparta una polilinea de la paralela al eje, contando el centro de cada cuerda y sus puntas."""
    sd = [r.proyectar(p) for p in puntos]
    lado = max(_retrocede([s for s, _ in sd]), *(abs(q - d) for _, q in sd), *(abs(r.proyectar(p)[1] - d) for p in _medios(puntos)))
    puntas = [math.dist(p, li.en(li.u(d))) for p, li in ((puntos[0], r.lineas[0]), (puntos[-1], r.lineas[-1]))]
    return max(lado, *puntas)


def _planta(c: Claves, r: Referencia, medias: float) -> list[Medida]:
    borde = r.ancho / 2
    losa = c.puntos("planta:losa")
    mitad = len(losa) - next(i for i, p in enumerate(losa[::-1]) if r.proyectar(p)[1] < 0)
    curvas = [("Losa, borde izquierdo", losa[:mitad], -borde), ("Losa, borde derecho", losa[mitad:][::-1], borde), ("Eje", c.puntos("planta:eje"), 0.0)]
    for i, (y, a) in enumerate(zip(r.ys, r.anchos), 1):
        curvas += [(f"Viga V-{i}, lado {lado}", c.puntos(f"planta:viga:{i}:{lado}"), y + s * a / 2) for lado, s in (("izq", -1), ("der", 1))]
    curvas += [(f"Calzada, borde {lado}", c.puntos(f"planta:calzada:{lado}"), s * medias) for lado, s in (("izq", -1), ("der", 1))]
    carriles = r.eje["seccion"].get("carriles") or []
    internos = sorted({round(q["desfase"] + s * q["ancho"] / 2, 4) for q in carriles for s in (-1, 1)})
    internos = [d for d in internos if abs(abs(d) - medias) > 1e-3 and abs(d) > 1e-3]
    lineas = c.serie("planta:carril:#")
    if len(lineas) != len(internos):
        raise ValueError(f"el plano tiene {len(lineas)} lineas de carril y deben ser {len(internos)}")
    curvas += [(f"Línea de carril {k}", c.puntos(q), d) for k, (q, d) in enumerate(zip(lineas, internos), 1)]
    salida = [Medida(f"Planta: {n}, separación de su sitio (m)", _paralela(r, p, d), 0, TOL, AMBOS) for n, p, d in curvas]
    return salida + _apoyos_en_planta(c, r) + _rotulos_de_planta(c, r)


def _apoyos_en_planta(c: Claves, r: Referencia) -> list[Medida]:
    salida = []
    for i, li in enumerate(r.lineas, 1):
        q, nombre = r.cuerpo(i - 1), r.apoyos[i - 1]["nombre"]
        esquinas = [li.en(u, v) for u, v in _rectangulo(q["u"][0], -q["ancho"] / 2, q["u"][1], q["ancho"] / 2)]
        salida.append(Medida(f"Planta: {nombre}, esquinas (m)", _separacion(c.puntos(f"planta:apoyo:{i}"), esquinas), 0, TOL, AMBOS))
        for j, k in enumerate(q["columnas"], 1):
            e = c[f"planta:columna:{i}:{j}"]
            if k["redonda"]:
                error = max(math.dist(tuple(e.dxf.center)[:2], li.en(k["u"])), abs(e.dxf.radius - k["ancho"] / 2))
            else:
                error = _separacion([p[:2] for p in e.get_points()],
                                    [li.en(k["u"] + a * k["ancho"] / 2, b * k["fondo"] / 2) for a, b in VUELTA])
            salida.append(Medida(f"Planta: {nombre}, columna {j} (m)", error, 0, TOL, AMBOS))
        linea, borde = c.puntos(f"planta:linea:{i}"), r.ancho / 2
        us = [float((np.array(p) - li.origen) @ li.derecha) for p in linea]
        falta = max(0.0, min(us) - min(q["u"][0], li.u(-borde)), max(q["u"][1], li.u(borde)) - max(us))
        recta = max(falta, *(abs(li.fuera(p)) for p in linea))
        salida.append(Medida(f"Planta: línea de apoyo {nombre} (m)", recta, 0, TOL, AMBOS))
    return salida


def _rotulos_de_planta(c: Claves, r: Referencia) -> list[Medida]:
    n = len(r.lineas)
    cerca = lambda clave: min(range(n), key=lambda k: abs(r.lineas[k].fuera(c[clave].dxf.insert)))
    pares = [(cerca(f"planta:{que}:{i + 1}"), i) for que in ("rotulo", "apoyo-estacion") for i in range(n)]
    a, b = (li.origen for li in (r.lineas[0], r.lineas[-1]))
    (x0, y0), (x1, y1) = c.puntos("planta:norte")
    salida = [
        _peor("Planta: rótulos junto a su línea de apoyo", pares, 0, EJE),
        _iguales("Planta, apoyos", (c.texto(f"planta:rotulo:{i}") for i in range(1, n + 1)), (q["nombre"] for q in r.apoyos), EJE),
        _peor("Planta: estación de los apoyos (m)", ((_estacion(c.texto(f"planta:apoyo-estacion:{i}")), q["estacion"])
                                                    for i, q in enumerate(r.apoyos, 1)), 0.0051, EJE),
        Medida("Planta: la flecha apunta al norte (°)", math.degrees(math.atan2(x1 - x0, y1 - y0)), 0, 1e-6, AJENA),
        Medida("Planta: largo entre estribos medido en el dibujo (m)", math.dist(*(c.puntos("planta:eje")[k] for k in (0, -1))), math.dist(a, b), TOL, AMBOS)]
    esviados = [i for i, q in enumerate(r.apoyos, 1) if round(abs(q["esviaje_deg"]), 4) >= 0.005]
    if esviados:
        salida.append(_peor("Planta: esviaje escrito (°)", ((float(re.search(r"-?[\d.]+", c.texto(f"planta:esviaje:{i}")).group()),
                                                            r.apoyos[i - 1]["esviaje_deg"]) for i in esviados), 0.0051, OBRA))
    marcas = c.serie("planta:estacion:#")
    if marcas:
        salida.append(_peor("Planta: estaciones (m)", ((_estacion(c.texto(q)), r.proyectar(c[q].dxf.insert)[0]) for q in marcas), 0.0051, AMBOS))
    for i, luz in enumerate(_luces(r), 1):
        salida.append(Medida(f"Planta: luz {i} escrita (m)", _numero(c.texto(f"planta:luz:{i}")), luz, TOL, EJE))
        en, linea = r.proyectar(c[f"planta:luz:{i}"].dxf.insert)[0], c.puntos(f"planta:luz-linea:{i}")
        puntas = max(abs(r.lineas[i - 1].fuera(linea[0])), abs(r.lineas[i].fuera(linea[-1])))
        desfases = [r.proyectar(p)[1] for p in linea]
        puntas = max(puntas, max(desfases) - min(desfases))
        dentro = r.apoyos[i - 1]["estacion"] < en < r.apoyos[i]["estacion"]
        salida.append(Medida(f"Planta: luz {i}, de línea a línea de apoyo (m)", puntas + (not dentro), 0, TOL, AMBOS))
    return salida


def _luces(r: Referencia) -> list[float]:
    return [b["estacion"] - a["estacion"] for a, b in zip(r.apoyos, r.apoyos[1:])]


def _del_archivo(r: Referencia) -> list[Medida]:
    """Lo que el archivo del eje trae por duplicado, contra el eje integrado aparte."""
    salida = []
    if r.cierres:
        salida = [Medida("Archivo del eje: inicio de los elementos, distancia a lo integrado (m)", max(d for d, _ in r.cierres), 0, 0.00101, EJE),
                  Medida("Archivo del eje: acimut de los elementos contra lo integrado (°)", max(abs(g) for _, g in r.cierres), 0, 0.0006, EJE)]
    if r.eje.get("luces"):
        salida.append(_peor("Archivo del eje: luces contra estaciones (m)", zip(r.eje["luces"], _luces(r), strict=True), 0.00101, EJE))
    return salida


# ---- elevacion ------------------------------------------------------------------------
def _franja(puntos, arriba, abajo, s0: float, s1: float) -> float:
    """Lo que un poligono se aparta de la franja entre dos curvas y dos estaciones, con el centro de cada cuerda."""
    n = len(puntos) // 2
    lados = ((puntos[:n], arriba), (puntos[n:][::-1], abajo))
    if len(puntos) % 2:
        return math.inf
    peor = max(abs(z - f(s)) for lado, f in lados for s, z in [*lado, *_medios(lado)])
    peor = max(peor, *(_retrocede([s for s, _ in lado]) for lado, _ in lados))
    return max(peor, *(abs(lado[0][0] - s0) for lado, _ in lados), *(abs(lado[-1][0] - s1) for lado, _ in lados))


def _error_de_caja(puntos, x0, z0, x1, z1) -> float:
    return _separacion(puntos, _rectangulo(x0, z0, x1, z1))


def _no_llega(puntos, abajo: float, arriba: float) -> float:
    """Lo que le falta a una linea vertical para ir al menos de una cota a la otra."""
    zs = [z for _, z in puntos]
    return max(0.0, min(zs) - abajo, arriba - max(zs))


def _elevacion(c: Claves, r: Referencia) -> list[Medida]:
    x1 = c.puntos("elevacion:eje:1")[0][0] - r.apoyos[0]["estacion"]
    pts = lambda clave: [(x - x1, z) for x, z in c.puntos(clave)]
    extremos = lambda d: [li.sd(li.u(d))[0] for li in (r.lineas[0], r.lineas[-1])]
    borde, y = r.ancho / 2, r.ys[-1]
    losa = lambda s: r.losa_arriba(s, borde)
    alto = lambda s: min(losa(s), r.losa_arriba(s, y)) - r.losa
    rasante = pts("elevacion:rasante")
    salida = [
        Medida("Elevación: losa (m)", _franja(pts("elevacion:losa"), losa, lambda s: losa(s) - r.losa, *extremos(borde)), 0, TOL, AMBOS),
        Medida("Elevación: última viga (m)", _franja(pts("elevacion:viga"), alto, lambda s: r.fondo(s, -1), *extremos(y)), 0, TOL, AMBOS),
        _peor("Elevación: rasante (m)", ((z, r.cota(s)) for s, z in [*rasante, *_medios(rasante)]), TOL, EJE),
        _peor("Elevación: extremos de la rasante (m)", ((rasante[k][0], r.apoyos[k]["estacion"]) for k in (0, -1)), TOL, EJE)]
    niveles = sorted({round(z, 6) for _, z in r.medio_perfil})[1:-1]
    for k, z in enumerate(niveles, 1):
        arista = pts(f"elevacion:quiebre:{k}")
        salida.append(_peor(f"Elevación: arista {k} de la viga (m)", [
            *((v, r.fondo(s, -1) + z) for s, v in [*arista, *_medios(arista)]), *((arista[j][0], s) for j, s in zip((0, -1), extremos(y)))], TOL, AMBOS))
    for i in range(1, len(r.apoyos) + 1):
        salida += _apoyo_en_elevacion(c, r, i, pts, x1)
    return salida + _banda(c, r, x1)


def _apoyo_en_elevacion(c: Claves, r: Referencia, i: int, pts, x1: float) -> list[Medida]:
    li, q, a = r.lineas[i - 1], r.cuerpo(i - 1), r.apoyos[i - 1]
    nombre = a["nombre"]
    huella = lambda u, mu, mv: [r.proyectar(li.en(u + p * mu, k * mv))[0] for p in (-1, 1) for k in (-1, 1)]
    u0, u1 = q["u"]
    est = huella((u0 + u1) / 2, (u1 - u0) / 2, q["ancho"] / 2)
    error = _error_de_caja(pts(f"elevacion:apoyo:{i}"), min(est), q["z"][0], max(est), q["z"][1])
    for j, k in enumerate(q["columnas"], 1):
        s = r.proyectar(li.en(k["u"]))[0]
        est = [s - k["ancho"] / 2, s + k["ancho"] / 2] if k["redonda"] else huella(k["u"], k["ancho"] / 2, k["fondo"] / 2)
        error = max(error, _error_de_caja(pts(f"elevacion:columna:{i}:{j}"), min(est), k["base"], max(est), q["z"][0]))
    s = li.sd(li.u(r.ys[-1]))[0]
    error = max(error, _error_de_caja(pts(f"elevacion:aparato:{i}"), s - MITAD_APARATO, q["z"][1], s + MITAD_APARATO, r.fondo(s, -1)))
    error = max(error, _no_llega(pts(f"elevacion:eje:{i}"), q["base"], r.cota(a["estacion"])))
    eje, rotulo, nivel = pts(f"elevacion:eje:{i}"), c[f"elevacion:rotulo:{i}"], c[f"elevacion:nivel:base:{i}"]
    return [Medida(f"Elevación: {nombre}, contornos (m)", error, 0, TOL, AMBOS),
            _peor(f"Elevación: {nombre}, estación de su eje (m)", ((x, a["estacion"]) for x in (eje[0][0], eje[1][0], rotulo.dxf.insert.x - x1)), TOL, EJE),
            _iguales(f"Elevación, {nombre}", [rotulo.plain_text()], [nombre], EJE),
            _peor(f"Elevación: {nombre}, nivel de la base (m)", ((_numero(nivel.plain_text()), q["base"]), (nivel.dxf.insert.y, q["base"])), TOL, OBRA)]


TITULOS = ["ESTACIÓN", "RASANTE EN EL EJE (m)", "PERALTE IZQUIERDO (%)", "PERALTE DERECHO (%)", "BORDE IZQUIERDO DE LOSA (m)",
           "BORDE DERECHO DE LOSA (m)"]


def _banda(c: Claves, r: Referencia, x1: float) -> list[Medida]:
    borde = r.ancho / 2
    debe = [lambda s: s, r.cota, lambda s: 100 * r.peralte(s)[0], lambda s: 100 * r.peralte(s)[1],
            lambda s: r.losa_arriba(s, -borde), lambda s: r.losa_arriba(s, borde)]
    salida = [_iguales("Banda, títulos", (c.texto(f"banda:titulo:{i}") for i in range(6)), TITULOS, AJENA)]
    alturas = [c[f"banda:titulo:{i}"].dxf.insert.y for i in range(6)]
    for i, (titulo, f) in enumerate(zip(TITULOS, debe)):
        pares, fila = [], 0.0
        for clave in c.serie(f"banda:{i}:#"):
            e = c[clave]
            fila = max(fila, abs(e.dxf.insert.y - alturas[i]))
            pares.append(((_estacion if i == 0 else _numero)(e.plain_text()), f(e.dxf.insert.x - x1)))
        faltan = [a["nombre"] for a in r.apoyos if min(abs(c[q].dxf.insert.x - x1 - a["estacion"]) for q in c.serie(f"banda:{i}:#")) > TOL]
        if faltan or fila > TOL:
            raise ValueError(f"la banda no trae los apoyos {faltan} o tiene valores fuera de la fila «{titulo}»")
        salida.append(_peor(f"Banda: {titulo.lower()}", pares, FINO if i in (1, 4, 5) else 0.0051, AMBOS if i > 1 else EJE))
    return salida


# ---- secciones ---------------------------------------------------------------------------
def _cortes(r: Referencia) -> dict[str, tuple[Linea, int | None, str]]:
    """prefijo: (recta del corte, indice del apoyo o None, titulo de la vista)."""
    salida = {}
    for i, (a, b) in enumerate(zip(r.apoyos, r.apoyos[1:]), 1):
        salida[f"vano:{i}"] = (Linea(r, (a["estacion"] + b["estacion"]) / 2), None, f"CENTRO DEL VANO {i}")
    for i, a in enumerate(r.apoyos, 1):
        salida[f"soporte:{i}"] = (r.lineas[i - 1], i - 1, f"{a['tipo'].upper()} {a['nombre']}, POR LA LÍNEA DE APOYO")
    return salida


def _seccion(c: Claves, r: Referencia, pre: str, li: Linea, apoyo: int | None) -> list[Medida]:
    x0 = c.puntos(f"{pre}:eje")[0][0]
    pts = lambda clave: [(x - x0, z) for x, z in c.puntos(f"{pre}:{clave}")]
    if abs(c.puntos(f"{pre}:eje")[1][0] - x0) > TOL:
        raise ValueError(f"{pre}: la linea del eje no esta a plomo")
    borde = r.ancho / 2
    arriba = lambda u: r.losa_arriba(*li.sd(u))
    en = lambda d, f: (li.u(d), f(li.sd(li.u(d))[0]))                       # punto de la seccion a un desfase dado
    salida = [Medida(f"{pre}: losa (m)", _franja(pts("losa"), arriba, lambda u: arriba(u) - r.losa, li.u(-borde), li.u(borde)), 0, TOL, AMBOS)]
    error = 0.0
    for i, (y, a) in enumerate(zip(r.ys, r.anchos)):
        bajo = [en(d, lambda s, d=d: r.losa_arriba(s, d) - r.losa) for d in (y - a / 2, *([0.0] if abs(y) < a / 2 else []), y + a / 2)]
        en_viga = lambda dy, dz, y=y, i=i: en(y + dy, lambda s: r.fondo(s, i) + dz)
        if r.en_t:
            error = max(error, _separacion(pts(f"viga:{i + 1}"), [*bajo, en_viga(a / 2, 0), en_viga(-a / 2, 0)]))
        else:
            error = max(error, _separacion(pts(f"viga:{i + 1}"), [en_viga(k * dy, dz) for k, lado in ((1, r.medio_perfil), (-1, r.medio_perfil[::-1])) for dy, dz in lado]))
            alto = r.medio_perfil[-1][1]
            error = max(error, _separacion(pts(f"cartela:{i + 1}"), [*bajo, en_viga(a / 2, alto), en_viga(-a / 2, alto)]))
    base = min(r.fondo(li.sd(li.u(y))[0], i) for i, y in enumerate(r.ys)) if apoyo is None else r.cuerpo(apoyo)["base"]
    error = max(error, _no_llega(pts("eje"), base, r.cota(li.estacion)))
    salida.append(Medida(f"{pre}: vigas (m)", error, 0, TOL, AMBOS))
    if apoyo is not None:
        salida += _soporte(c, r, pre, li, r.cuerpo(apoyo), pts)
    return salida + _textos_de_seccion(c, r, pre, li, apoyo, x0)


def _soporte(c: Claves, r: Referencia, pre: str, li: Linea, q: dict, pts) -> list[Medida]:
    error = _error_de_caja(pts("apoyo"), q["u"][0], q["z"][0], q["u"][1], q["z"][1])
    for i, y in enumerate(r.ys):
        u = li.u(y)
        error = max(error, _error_de_caja(pts(f"aparato:{i + 1}"), u - MITAD_APARATO, q["z"][1], u + MITAD_APARATO, r.fondo(li.sd(u)[0], i)))
    medidas = []
    for j, k in enumerate(q["columnas"], 1):
        error = max(error, _error_de_caja(pts(f"columna:{j}"), k["u"] - k["ancho"] / 2, k["base"], k["u"] + k["ancho"] / 2, q["z"][0]))
        escritos = [float(x) for x in re.findall(r"\d+\.\d+", c.texto(f"{pre}:medida:{j}"))]
        if abs(c[f"{pre}:medida:{j}"].dxf.insert.x - c.puntos(f"{pre}:eje")[0][0] - k["u"]) > k["ancho"] / 2:
            raise ValueError(f"{pre}: la medida de la columna {j} no esta en su columna")
        medidas += zip(escritos, [k["ancho"]] if k["redonda"] else [k["ancho"], k["fondo"]], strict=True)
        if c.texto(f"{pre}:medida:{j}").startswith("DIÁM.") != k["redonda"]:
            raise ValueError(f"{pre}: la columna {j} esta rotulada con otra forma")
    salida = [Medida(f"{pre}: apoyo, pedestales y columnas (m)", error, 0, TOL, AMBOS)]
    if medidas:
        salida.append(_peor(f"{pre}: medidas de columna escritas (m)", medidas, TOL, OBRA))
    bases = sorted({k["base"] for k in q["columnas"]} or {q["z"][0]})
    niveles = [("arriba", q["z"][1]), *((f"base:{k}", z) for k, z in enumerate(bases, 1))]
    return salida + [_peor(f"{pre}: niveles del apoyo (m)", (par for n, z in niveles for par in _nivel(c, f"{pre}:nivel:{n}", z)), TOL, OBRA)]


def _nivel(c: Claves, clave: str, z: float):
    """El numero escrito y la altura a la que esta puesto."""
    return (_numero(c.texto(clave)), z), (c[clave].dxf.insert.y, z)


def _textos_de_seccion(c: Claves, r: Referencia, pre: str, li: Linea, apoyo: int | None, x0: float) -> list[Medida]:
    borde, us = r.ancho / 2, [li.u(y) for y in r.ys]
    izquierda = lambda clave: sum(u <= c[clave].dxf.insert.x - x0 + 1e-6 for u in us)
    niveles = [par for lado, d in (("izq", -borde), ("der", borde)) for par in _nivel(c, f"{pre}:nivel:{lado}", r.losa_arriba(*li.sd(li.u(d))))]
    if apoyo is None:
        niveles += [(_numero(c.texto(f"{pre}:fondo:{i}")), r.fondo(li.sd(us[i - 1])[0], i - 1)) for i in range(1, len(us) + 1)]
        niveles += [(c[f"{pre}:fondo:{i}"].dxf.insert.x - x0, us[i - 1]) for i in range(1, len(us) + 1)]
    niveles.append((float(re.search(r"[-\d.]+$", c.texto(f"{pre}:nivel:eje")).group()), r.cota(li.estacion)))
    for que in ("peralte", "nivel"):
        if not c[f"{pre}:{que}:izq"].dxf.insert.x < x0 < c[f"{pre}:{que}:der"].dxf.insert.x:
            raise ValueError(f"{pre}: {que} izquierdo y derecho estan cambiados de lado")
    escritos, giros = [], []
    for lado, d in (("izq", -borde), ("der", borde)):
        texto, u = c[f"{pre}:peralte:{lado}"], li.u(d)
        sube = (r.losa_arriba(*li.sd(u)) - r.cota(li.estacion)) / abs(u)
        escritos.append((_numero(texto.plain_text()), 100 * sube))
        giros.append((math.remainder(texto.get_rotation(), 360), math.degrees(math.atan(math.copysign(sube, sube * d)))))
        esviado = apoyo is not None and round(abs(r.apoyos[apoyo]["esviaje_deg"]), 4) >= 0.005
        if texto.plain_text().endswith("EN EL CORTE") != esviado:
            raise ValueError(f"{pre}: la pendiente {lado} no dice bien si es la del corte esviado")
    return [_peor(f"{pre}: niveles escritos (m)", niveles, FINO, AMBOS),
            _peor(f"{pre}: pendiente transversal escrita (%)", escritos, 0.0051, AMBOS),
            _peor(f"{pre}: inclinación de ese rótulo (°)", giros, 0.01, AMBOS),
            Medida(f"{pre}: espesor de losa escrito (m)", float(c.texto(f"{pre}:losa-e").removeprefix("LOSA ")), r.losa, TOL, OBRA),
            _peor(f"{pre}: rótulo de viga", ((int(c.texto(f"{pre}:rotulo:{i}").removeprefix("V-")), izquierda(f"{pre}:rotulo:{i}"))
                                            for i in range(1, len(us) + 1)), 0, AMBOS)]


# ---- cotas -----------------------------------------------------------------------------------
def _cotas_esperadas(r: Referencia) -> dict[str, tuple[float, str, str, float, float]]:
    """clave: (valor, origen, direccion, desde, hasta). La direccion x se mide desde el origen de la vista; z es la cota."""
    def tramos(claves, puntos, origen, eje="x"):
        return {k: (b - a, origen, eje, a, b) for k, a, b in zip(claves, puntos[:-1], puntos[1:], strict=True)}
    est = [a["estacion"] for a in r.apoyos]
    d = {"planta:ancho:izq": (r.ancho / 2, OBRA, "planta", -r.ancho / 2, 0.0), "planta:ancho:der": (r.ancho / 2, OBRA, "planta", 0.0, r.ancho / 2)}
    d |= tramos(["elevacion:total"], [est[0], est[-1]], EJE) | tramos([f"elevacion:luz:{i}" for i in range(1, len(est))], est, EJE)
    for i in range(len(r.apoyos)):
        q = r.cuerpo(i)
        pre, cortes = f"soporte:{i + 1}", sorted({q["base"], *q["z"]})
        d |= tramos([f"elevacion:alto:{i + 1}"], [q["base"], q["z"][1]], OBRA, "z") | tramos([f"{pre}:largo"], q["u"], OBRA)
        d |= tramos([f"{pre}:alto:{k}" for k in range(1, len(cortes))], cortes, OBRA, "z")
        if q["columnas"]:
            xs = [q["u"][0], *(k["u"] for k in q["columnas"]), q["u"][1]]
            d |= tramos([f"{pre}:reparto:{k}" for k in range(1, len(xs))], xs, OBRA)
    media = r.eje["seccion"]["ancho_calzada"] / 2
    for pre, (li, _, _) in _cortes(r).items():
        us, fondo = [li.u(y) for y in (-r.ancho / 2, *r.ys, r.ancho / 2)], r.fondo(li.sd(li.u(r.ys[-1]))[0], -1)
        nombres = ["voladizo-izq", *(f"separacion:{i}" for i in range(1, len(r.ys))), "voladizo-der"]
        d |= tramos([f"{pre}:{n}" for n in nombres], us, AMBOS) | tramos([f"{pre}:ancho"], [us[0], us[-1]], AMBOS)
        d |= tramos([f"{pre}:calzada"], [li.u(-media), li.u(media)], AMBOS) | tramos([f"{pre}:canto"], [fondo, fondo + r.canto], OBRA, "z")
    return d


def _fuera_de_lugar(c: Claves, r: Referencia, clave: str, eje: str, a: float, b: float) -> float:
    """Lo que los puntos que mide una cota se apartan de los que debe medir."""
    p, q = c[clave].dxf.defpoint2, c[clave].dxf.defpoint3
    if eje == "planta":
        (s0, d0), (s1, d1) = r.proyectar(p), r.proyectar(q)
        return max(abs(s0 - s1), abs(min(d0, d1) - a), abs(max(d0, d1) - b))
    if eje == "z":
        return max(abs(min(p.y, q.y) - a), abs(max(p.y, q.y) - b))
    if clave.startswith("elevacion"):
        x0 = c.puntos("elevacion:eje:1")[0][0] - r.apoyos[0]["estacion"]
    else:
        x0 = c.puntos(":".join([*clave.split(":")[:2], "eje"]))[0][0]
    return max(abs(min(p.x, q.x) - x0 - a), abs(max(p.x, q.x) - x0 - b))


def _cotas(doc, c: Claves, r: Referencia) -> list[Medida]:
    esperadas, salida, coherencia, corridas = _cotas_esperadas(r), [], [], []
    sueltas = [x for x in doc.modelspace().query("DIMENSION") if _clave(x) not in esperadas]
    if sueltas:
        raise ValueError(f"no hay con que comparar la cota «{_clave(sueltas[0]) or 'sin clave'}»")
    for clave, (valor, origen, *sitio) in esperadas.items():
        corridas.append((_fuera_de_lugar(c, r, clave, *sitio), 0.0))
        escrito, medido = texto_de_cota(c[clave]), _medida_de_cota(doc, c[clave])
        coherencia.append((escrito, medido))
        salida.append(Medida(f"Cota {clave}", escrito, valor, TOL, origen))
    return [*salida, _peor("Número escrito contra puntos de la cota", coherencia, TOL, AJENA),
            _peor("Puntos que mide cada cota, contra los que debe medir (m)", corridas, TOL, AMBOS)]


# ---- cuadros --------------------------------------------------------------------------------------
def _cuadros_esperados(r: Referencia) -> dict[str, list[list]]:
    """Valores de cada cuadro, sin encabezado. Un numero se compara con la precision con que esta escrito."""
    grados = lambda a: math.degrees(a) % 360
    replanteo, fondos, piezas = [], [], []
    for i, (a, li) in enumerate(zip(r.apoyos, r.lineas)):
        g, q = r.acimut(a["estacion"]), r.cuerpo(i)
        replanteo.append([a["nombre"], a["estacion"], *li.origen, r.cota(a["estacion"]), Acimut(grados(g)), a["esviaje_deg"], Acimut(grados(g) + 90 + a["esviaje_deg"])])
        z = [r.fondo(li.sd(li.u(y))[0], k) for k, y in enumerate(r.ys)]
        fondos += [[a["nombre"], q["z"][1], *z], ["  ALTO LIBRE", "-", *(v - q["z"][1] for v in z)]]
        piezas.append([a["nombre"], a["tipo"].upper(), q["u"][1] - q["u"][0], q["ancho"], q["z"][1] - q["z"][0], str(len(q["columnas"]) or "-"), sum(q["u"]) / 2])
    largos = [[str(v + 1), *(r.largo_de_viga(k, v) for k in range(len(r.ys)))] for v in range(len(r.lineas) - 1)]
    t, luces = r.obra["tablero"], _luces(r)
    menor, mayor = min(t["separaciones"]), max(t["separaciones"])
    general = [["Vanos", luces], ["Largo sobre el eje, entre estribos", sum(luces)], ["Ancho del tablero", r.ancho],
               ["Ancho de calzada", r.eje["seccion"]["ancho_calzada"]],
               ["Vigas", f"{len(r.ys)} {'T hormigonadas en sitio' if r.en_t else 'I prefabricadas'}"],
               ["Separación entre ejes de viga", menor if mayor - menor < 0.0005 else [menor, mayor]],
               ["Canto total en el eje de la viga", r.canto], ["Espesor de la losa", r.losa]]
    return {"replanteo": replanteo, "elementos": _elementos(r), "general": general + ([] if r.en_t else [["Cartela sobre la viga, en su eje", r.cartela]]),
            "fondos": fondos, "largos": largos, "subestructura": piezas}


def _elementos(r: Referencia) -> list[list]:
    s, filas = r.eje["planta"]["estacion_inicial"], []
    for el in r.eje["planta"]["elementos"]:
        fin = s + el["longitud"]
        if fin > r.apoyos[0]["estacion"] + 1e-6 and s < r.apoyos[-1]["estacion"] - 1e-6:
            radio = {"tangente": "-", "arco": el.get("radio")}.get(el["tipo"], tuple(el.get(k) or "INFINITO" for k in ("radio_inicial", "radio_final")))
            filas.append([el["tipo"].upper(), s, el["longitud"], radio, el.get("sentido", "-").upper()])
        s = fin
    return filas


def _precision(texto: str) -> float:
    """Media unidad de la ultima cifra escrita, con un margen."""
    hallado = re.search(r"\.(\d+)", texto)
    return 0.51 * 10 ** -(len(hallado.group(1)) if hallado else 0)


ENCABEZADOS = {
    "replanteo": ("APOYO", "ESTACIÓN", "ESTE (m)", "NORTE (m)", "RASANTE (m)", "ACIMUT DEL EJE", "ESVIAJE", "ACIMUT DE LA LÍNEA"),
    "elementos": ("ELEMENTO", "ESTACIÓN INICIAL", "LONGITUD (m)", "RADIO (m)", "GIRO"),
    "subestructura": ("APOYO", "TIPO", "LARGO (m)", "ANCHO (m)", "ALTO (m)", "COLUMNAS", "CORRIDO A LA DERECHA (m)"),
    "general": ("CONCEPTO", "VALOR"), "fondos": ("APOYO", "ASIENTO"), "largos": ("VANO",)}


def _encabezado(nombre: str, vigas: int) -> list[str]:
    return [*ENCABEZADOS[nombre], *(f"V-{i}" for i in range(1, vigas + 1) if nombre in ("fondos", "largos"))]


def _fuera_de_sitio(c: Claves, nombre: str, filas: int, columnas: int) -> int:
    """Celdas que no estan alineadas con su fila y con su columna, o en otro orden."""
    en = lambda i, j: c[f"tabla:{nombre}:{i}:{j}"].dxf.insert
    ys, xs = [en(i, 0).y for i in range(filas + 1)], [en(1, j).x for j in range(columnas)]
    malas = sum(abs(en(i, j).y - y) > 0.01 for i, y in enumerate(ys) for j in range(columnas))
    malas += sum(abs(en(i, j).x - x) > 0.01 for i in range(1, filas + 1) for j, x in enumerate(xs))
    malas += sum(min(range(columnas), key=lambda k: abs(xs[k] - en(0, j).x)) != j for j in range(columnas))
    return malas + (ys != sorted(ys, reverse=True)) + (xs != sorted(xs))


def _cuadros(c: Claves, r: Referencia) -> list[Medida]:
    salida = []
    for nombre, filas in _cuadros_esperados(r).items():
        escritas = {int(k.split(":")[2]) for k in c if k.startswith(f"tabla:{nombre}:")}
        if escritas != set(range(len(filas) + 1)):
            raise ValueError(f"el cuadro «{nombre}» debe tener {len(filas)} filas y tiene {len(escritas) - 1}")
        textos, razones = [(c.texto(f"tabla:{nombre}:0:{j}"), t) for j, t in enumerate(_encabezado(nombre, len(r.ys)))], []
        salida.append(Medida(f"Cuadro {nombre}: celdas fuera de su fila o su columna", _fuera_de_sitio(c, nombre, len(filas), len(filas[0])), 0, 0, AJENA))
        for i, fila in enumerate(filas, 1):
            for j, debe in enumerate(fila):
                dice = c.texto(f"tabla:{nombre}:{i}:{j}")
                if isinstance(debe, tuple):                                     # los dos radios de una espiral
                    partes = dice.split(" A ")
                    textos += [(p, q) for p, q in zip(partes, debe, strict=True) if isinstance(q, str)]
                    razones += [(float(p), q, _precision(p)) for p, q in zip(partes, debe) if not isinstance(q, str)]
                    continue
                if isinstance(debe, str):
                    textos.append((dice.strip(), debe.strip()))
                    continue
                if "+" in dice and nombre in ("replanteo", "elementos"):
                    razones.append((_estacion(dice), debe, 0.0051))
                    continue
                numeros, debidos = [float(x) for x in re.findall(r"-?\d+(?:\.\d+)?", dice)], debe if isinstance(debe, list) else [debe]
                if isinstance(debe, Acimut):
                    debidos = [numeros[0] + math.remainder(debe - numeros[0], 360)]
                razones += [(a, b, _precision(dice)) for a, b in zip(numeros, debidos, strict=True)]
        salida.append(_iguales(f"Cuadro {nombre}", *zip(*textos), AMBOS))
        a, b, tol = max(razones, key=lambda q: abs(q[0] - q[1]) / q[2])
        salida.append(Medida(f"Cuadro {nombre}: números (el peor de {len(razones)})", a, b, tol, AMBOS))
    return salida


# ---- encuadre ---------------------------------------------------------------------------------------
def _encuadre(doc, c: Claves, r: Referencia) -> list[Medida]:
    """Escala de las ventanas, que todo se vea entero en una sola, y que cada titulo sea el de su vista."""
    salida, cajas = ventanas(doc)
    modelo = Claves(doc.modelspace())
    fuera = 0
    for e in modelo.values():
        puntos = {"LWPOLYLINE": lambda e: [p[:2] for p in e.get_points()], "MTEXT": lambda e: [e.dxf.insert],
                  "DIMENSION": lambda e: [e.dxf.text_midpoint, e.dxf.defpoint2, e.dxf.defpoint3], "CIRCLE": lambda e: [e.dxf.center]}[e.dxftype()](e)
        fuera += sum(se_ven(puntos, caja) for caja in cajas) != 1
    salida.append(Medida(f"De {len(modelo)} elementos, los que no se ven enteros en una sola ventana", fuera, 0, 0, "encuadre de las ventanas"))
    vistas = {"planta:losa": "PLANTA", "elevacion:losa": "ELEVACIÓN DESARROLLADA SOBRE EL EJE, VISTA DESDE LA DERECHA"}
    estacion = {}
    for pre, (li, apoyo, titulo) in _cortes(r).items():
        vistas[f"{pre}:losa"] = titulo
        if apoyo is None:
            estacion[f"{pre}:losa"] = li.estacion
    titulos = [f"titulo:{h.name}:{i}" for h in doc.layouts if not h.is_modelspace
               for i in range(1, sum(v.dxf.id != 1 for v in h.query("VIEWPORT")) + 1)]
    malos, estaciones = abs(len(titulos) - len(vistas)), []
    for clave, caja in zip(titulos, cajas, strict=True):
        texto = c.texto(clave)
        (dentro,) = [v for v in vistas if se_ven(modelo.puntos(v), caja)] or [None]
        malos += dentro is None or texto.split(", EST.")[0] != vistas[dentro]
        if dentro in estacion:
            estaciones.append((_estacion(texto), estacion[dentro]))
    salida.append(Medida("Títulos que no son los de su vista", malos, 0, 0, AMBOS))
    salida.append(Medida("Sombreados que no llenan un contorno del plano", _sombreados_sueltos(doc, modelo), 0, 0, AJENA))
    salida.append(Medida("Elementos de más o de menos, abiertos, curvados u ocultos", _descuadres(doc, modelo, r), 0, 0, AJENA))
    salida.append(Medida("Láminas con otro número o escala en el cajetín, o un título fuera de su vista", _mal_rotuladas(doc), 0, 0, AJENA))
    return [*salida, _peor("Estación escrita en los títulos (m)", estaciones, 0.0051, EJE)]


def _sombreados_sueltos(doc, modelo: Claves) -> int:
    contornos = defaultdict(list)
    for clave, e in modelo.items():
        if e.dxftype() == "LWPOLYLINE":
            contornos[len(e)].append(modelo.puntos(clave))
    sueltos = 0
    for h in doc.modelspace().query("HATCH"):
        (borde,) = h.paths.paths
        puntos = [(x, y) for x, y, *_ in borde.vertices]
        if len(puntos) > 1 and math.dist(puntos[0], puntos[-1]) < 1e-9:
            puntos.pop()
        sueltos += not any(_separacion(puntos, p) < TOL for p in contornos[len(puntos)] if math.dist(p[0], puntos[0]) < 1)
    return sueltos


CERRADAS = re.compile(r"planta:(losa|apoyo:\d+|columna:\d+:\d+)|elevacion:(losa|viga|apoyo:\d+|columna:\d+:\d+|aparato:\d+)"
                      r"|(vano|soporte):\d+:(losa|viga:\d+|cartela:\d+|apoyo|aparato:\d+|columna:\d+)")


def _descuadres(doc, modelo: Claves, r: Referencia) -> int:
    """Lo que no se ve en las medidas: trazos sueltos, contornos sin cerrar, lados curvos y capas apagadas."""
    niveles = sum(":nivel:" in k and not k.endswith(":nivel:eje") for k in modelo)
    n, vigas = len(r.apoyos), len(r.ys)
    # los trazos sin clave son los de marcas de nivel, banda, estaciones, circulos de apoyo y flecha del norte
    debe = Counter({"LINE": niveles + 10 + len(modelo.serie("banda:0:#")) + len(modelo.serie("planta:estacion:#")), "LWPOLYLINE": niveles + 1,
                    "CIRCLE": 2 * n, "MTEXT": 1, "HATCH": 1 + (2 * n - 1) * (1 + vigas * (1 if r.en_t else 2))})
    hay = Counter(e.dxftype() for e in doc.modelspace() if not _clave(e))
    malos = sum(((hay - debe) + (debe - hay)).values())
    for clave, e in modelo.items():
        if e.dxftype() == "LWPOLYLINE":
            malos += bool(e.closed) != bool(CERRADAS.fullmatch(clave)) or any(abs(v) > 1e-9 for p in e.get_points() for v in p[2:])
    # en P-VENTANA, que no se imprime, solo van las ventanas y el borde del papel
    usadas = {e.dxf.layer for hoja in doc.layouts for e in hoja if e.dxftype() != "VIEWPORT" and (hoja.is_modelspace or e.dxf.layer != "P-VENTANA")}
    malos += sum(capa.is_off() or capa.is_frozen() or not capa.dxf.get("plot", 1) for capa in doc.layers if capa.dxf.name in usadas)
    malos += sum(len(v.frozen_layers) for hoja in doc.layouts for v in hoja.query("VIEWPORT"))
    return malos + sum(bool(e.dxf.get("invisible", 0)) for hoja in doc.layouts for e in hoja)


def _mal_rotuladas(doc) -> int:
    malas = 0
    for hoja in [h for h in doc.layouts if not h.is_modelspace]:
        textos = {e.plain_text() for e in hoja.query("MTEXT") if not _clave(e)}
        ventanas_ = [v for v in hoja.query("VIEWPORT") if v.dxf.id != 1]
        titulos = [e for e in hoja.query("MTEXT") if _clave(e).startswith("titulo:")]
        escalas = {f"1:{round(v.dxf.view_height * 1000 / v.dxf.height)}" for v in ventanas_}
        malas += hoja.name not in textos or (bool(escalas) and not any(set(t.split(", ")) == escalas for t in textos))
        malas += sum(abs(t.dxf.insert.x - v.dxf.center.x) > 0.01 or t.dxf.insert.y > v.dxf.center.y - v.dxf.height / 2 for t, v in zip(titulos, ventanas_, strict=True))
    return malas


def comparar(doc, eje: dict, obra: dict) -> list[Medida]:
    r = Referencia(eje, obra)
    c = Claves(e for hoja in doc.layouts for e in hoja)
    medidas = _del_archivo(r) + _cotas(doc, c, r) + _planta(c, r, eje["seccion"]["ancho_calzada"] / 2) + _elevacion(c, r)
    for pre, (li, apoyo, _) in _cortes(r).items():
        medidas += _seccion(c, r, pre, li, apoyo)
    medidas += _cuadros(c, r) + _encuadre(doc, c, r)
    sobran = sorted(set(c) - c.usadas)
    if sobran:
        raise ValueError(f"no hay con que comparar {len(sobran)} elementos del plano, como «{sobran[0]}»")
    return medidas
