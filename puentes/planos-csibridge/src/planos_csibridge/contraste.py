"""Compara el plano terminado con el modelo.

Del plano se toma lo que ve quien lo lee: el numero escrito en cada cota y tabla, y la geometria
dibujada. Del modelo se toman datos que el dibujo no usa: nudos, parametros de la viga, definicion
del tablero y del trazado, propiedades de seccion y pesos que calculo CSiBridge. Asi un error de
lectura, de signo o de escala aparece en vez de compararse consigo mismo.

Toda cota debe tener con que compararse; una cota sin clave o desconocida es un error.
"""
from __future__ import annotations

import math
import re
from collections import defaultdict
from dataclasses import dataclass

from .lienzo import ID
from .modelo import Puente, desde_tablas, eje_local, rasante, trazado
from .propiedades import seccion_poligono

TOL = 0.0006                # m: medio milimetro del redondeo a tres decimales y un margen
AJENA = "geometría dibujada"


@dataclass(frozen=True)
class Medida:
    nombre: str
    plano: float
    modelo: float
    tolerancia: float
    origen: str

    @property
    def pasa(self) -> bool:
        return abs(self.plano - self.modelo) <= self.tolerancia


def _peor(nombre: str, pares, tolerancia: float, origen: str) -> Medida:
    """De una serie de (plano, modelo), la pareja que mas difiere."""
    pares = list(pares)
    if not pares:
        raise ValueError(f"no hay nada que medir en «{nombre}»")
    a, b = max(pares, key=lambda q: abs(q[0] - q[1]))
    return Medida(f"{nombre} (la peor de {len(pares)})", a, b, tolerancia, origen)


def _clave(entidad) -> str:
    return entidad.get_xdata(ID)[0].value if entidad.has_xdata(ID) else ""


def _por_clave(entidades) -> dict:
    salida = {}
    for e in entidades:
        clave = _clave(e)
        if clave in salida:
            raise ValueError(f"el plano repite la clave {clave}")
        if clave:
            salida[clave] = e
    return salida


def _numero(texto: str) -> float:
    hallado = re.match(r"\s*([-+]?\d+(?:\.\d+)?)", texto)
    if not hallado:
        raise ValueError(f"«{texto}» no empieza por un numero")
    return float(hallado.group(1))


def texto_de_cota(cota) -> float:
    """Numero escrito en la cota (no el que se podria recalcular)."""
    if cota.dxf.text not in ("", "<>"):
        return _numero(cota.dxf.text)                       # un texto forzado: es lo que mostrara al regenerar
    for e in cota.get_geometry_block() or []:
        if e.dxftype() in ("MTEXT", "TEXT"):
            return _numero(e.plain_text())
    raise ValueError(f"la cota {_clave(cota)} no tiene texto")


def _medida_de_cota(doc, cota) -> float:
    """Lo que miden los puntos de la cota, con el factor de su estilo."""
    valor = cota.get_measurement()
    factor = doc.dimstyles.get(cota.dxf.dimstyle).dxf.get("dimlfac", 1.0)
    return abs(valor if isinstance(valor, (int, float)) else valor.y) * factor


# ---- valores del modelo -----------------------------------------------------------
class Modelo:
    """Lo que el modelo dice de cada cota, por caminos distintos de los que sigue el dibujo."""

    def __init__(self, t: dict, p: Puente):
        self.t, self.p, self.z0 = t, p, rasante(t)
        local = eje_local(t)
        self.nudos = {f["Joint"]: (*local(float(f["GlobalX"]), float(f["GlobalY"])), float(f["GlobalZ"]) - self.z0)
                      for f in t["Joint Coordinates"]}
        generales = {f["SectionName"]: f for f in t["Frame Section Properties 01 - General"]}
        self.viga = {f["SectionName"]: f for f in t["Frame Section Properties 08 - PCC I Girder"]}
        asignadas = {f["Frame"]: f["AnalSect"] for f in t["Frame Section Assignments"]}
        nombres = {s for s in asignadas.values() if s in self.viga}
        if len(nombres) != 1:
            raise ValueError(f"se esperaba una seccion de viga I y hay {len(nombres)}")
        self.nombre_viga = nombres.pop()
        self.viga, self.prop_viga = self.viga[self.nombre_viga], generales[self.nombre_viga]
        self.prop_tablero = generales[t["Bridge Section Cuts 01 - General"][0]["Section"]]
        (self.tablero,) = t["Bridge Section Definitions 09 - PCC I Girders 1 - General"]
        extremos = [self.nudos[f[j]] for f in t["Connectivity - Frame"] if asignadas[f["Frame"]] == self.nombre_viga
                    for j in ("JointI", "JointJ")]
        self.luz = max(q[0] for q in extremos) - min(q[0] for q in extremos)
        self.ys = sorted({round(q[1], 5) for q in extremos}, reverse=True)
        vistos = {f["Tendon"]: [] for f in t["Tendon Layout Data 02 - Segments"]}
        for f in t["Tendon Layout Data 02 - Segments"]:
            vistos[f["Tendon"]].append(local(float(f["XGlobal"]), float(f["YGlobal"]))[0])
        self.puntos_cable = next(iter(vistos.values()), [])
        self.materiales = {f["Material"]: f for f in t["Material Properties 02 - Basic Mechanical Properties"]}

    def peso(self, material: str) -> float:
        return float(self.materiales[material]["UnitWeight"])

    def _borde(self) -> tuple[float, float]:
        ys = [q[1] for q in self.nudos.values()]
        return min(ys), max(ys)

    def niveles_viga(self) -> list[float] | None:
        """Alturas de los quiebres sobre el fondo; None si la viga usa chaflanes que no se interpretan."""
        v = {k: float(self.viga.get(k) or 0) for k in ("D1", "D2", "D3", "D4", "D5", "D6", "D7", "C1")}
        if v["D3"] or v["D7"] or v["C1"]:
            return None
        zs = [0, v["D6"], v["D6"] + v["D5"], v["D1"] - v["D2"] - v["D4"], v["D1"] - v["D2"], v["D1"]]
        return [z for i, z in enumerate(zs) if i == 0 or z - zs[i - 1] > 1e-6]

    def cables(self) -> list[tuple[dict, float, object]]:
        """(datos de tesado, altura del nudo de anclaje, desnivel) de la viga 1, del mas bajo al mas alto."""
        generales = [f for f in self.t["Bridge Object Definitions 11 - Prestress 1 - General"] if f["RefLine"] == "Girder 1"]
        if not generales:
            return []
        filas = defaultdict(list)
        for f in self.t["Bridge Object Definitions 12 - Prestress 2 - Vertical Layout"]:
            filas[f["Tendon"]].append(f)
        orden = sorted(generales, key=lambda f: float(filas[f["Tendon"]][0]["VertOff"]))
        fondo, techo = -float(self.tablero["TopSlabThk"]) - float(self.viga["D1"]), -float(self.tablero["TopSlabThk"])
        alturas = sorted(z - fondo for x, y, z in self.nudos.values()
                         if abs(x) < 1e-3 and abs(y - self.ys[0]) < 1e-3 and fondo + 1e-3 < z < techo - 1e-3)
        if len(alturas) != len(orden):
            raise ValueError(f"la viga 1 tiene {len(orden)} cables y {len(alturas)} nudos de anclaje")
        return [(f, h, trazado(filas[f["Tendon"]], f["Tendon"])) for f, h in zip(orden, alturas)]

    def cotas(self) -> dict[str, tuple[float, str]]:
        """Valor esperado de cada cota, por clave."""
        a, b = self._borde()
        nudos, tab, vig = "nudos", "definición del tablero", "parámetros de la viga"
        ancho, losa, canto = float(self.tablero["TotalWidth"]), float(self.tablero["TopSlabThk"]), float(self.viga["D1"])
        d = {"planta:luz": (self.luz, nudos), "elevacion:luz": (self.luz, nudos), "perfil:luz": (self.luz, nudos),
             "perfil:mitad:1": (self.luz / 2, nudos), "perfil:mitad:2": (self.luz / 2, nudos),
             "planta:ancho": (b - a, nudos), "seccion:ancho": (ancho, tab), "seccion-general:ancho": (ancho, tab),
             "seccion:losa-e": (losa, tab), "seccion:viga": (canto, vig), "viga:canto": (canto, vig),
             "perfil:canto": (canto, vig), "viga:ala-sup": (float(self.viga["B1"]), vig),
             "viga:ala-inf": (float(self.viga["B2"]), vig),
             "viga:alma": (min(float(self.viga["T1"]), float(self.viga["T2"])), vig)}
        enlaces = [sorted(self.nudos[f[j]][2] for j in ("JointI", "JointJ")) for f in self.t["Connectivity - Link"]]
        apoyo = min((abajo, arriba) for abajo, arriba in enlaces if arriba - abajo > 1e-6)[1]     # el mas bajo con alto
        for vista in ("elevacion", "seccion", "seccion-general"):
            d[f"{vista}:canto"] = (-apoyo, "nudo sobre el apoyo")
        for vista in ("planta", "seccion", "seccion-general"):
            d[f"{vista}:voladizo-izq"] = (b - self.ys[0], nudos)
            d[f"{vista}:voladizo-der"] = (self.ys[-1] - a, nudos)
            for i, (y1, y2) in enumerate(zip(self.ys, self.ys[1:]), 1):
                d[f"{vista}:separacion:{i}"] = (y1 - y2, nudos)
        niveles = self.niveles_viga() or []
        for i, (z1, z2) in enumerate(zip(niveles, niveles[1:]), 1):
            d[f"viga:nivel:{i}"] = (z2 - z1, vig)
        for i, (_, anclaje, desnivel) in enumerate(self.cables(), 1):
            d[f"perfil:ini:cable:{i}"] = d[f"corte:0:cable:{i}"] = (anclaje, "nudo del cable")
            d[f"perfil:fin:cable:{i}"] = (anclaje + desnivel(self.luz), "nudo y trazado definido")
        return d

    def cota_de_corte(self, clave: str) -> tuple[float, str] | None:
        """Cotas de los cortes, que llevan su distancia en la clave: corte:20:cable:3, corte:20:canto."""
        partes = clave.split(":")
        if partes[0] != "corte":
            return None
        if partes[2] == "canto":
            return float(self.viga["D1"]), "parámetros de la viga"
        _, anclaje, desnivel = self.cables()[int(partes[3]) - 1]
        return anclaje + desnivel(float(partes[1])), "nudo y trazado definido"


# ---- medidas ------------------------------------------------------------------------
def _cotas(doc, m: Modelo) -> list[Medida]:
    esperadas, coherencia, salida, vistas = m.cotas(), [], [], set()
    for cota in doc.modelspace().query("DIMENSION"):
        clave = _clave(cota)
        escrito, medido = texto_de_cota(cota), _medida_de_cota(doc, cota)
        coherencia.append((escrito, medido))
        valor, origen = esperadas.get(clave) or m.cota_de_corte(clave) or (None, "")
        if valor is None and not (clave.startswith("viga:nivel:") and m.niveles_viga() is None):
            raise ValueError(f"no hay con que comparar la cota «{clave or 'sin clave'}»")
        vistas.add(clave)
        salida.append(Medida(f"Cota {clave}", escrito, medido if valor is None else valor, TOL, origen or AJENA))
    faltan = {c for c in esperadas if not (c.startswith("perfil:") and not m.p.cables)} - vistas
    if faltan:
        raise ValueError(f"al plano le faltan cotas: {sorted(faltan)}")
    return [*salida, _peor("Número escrito contra puntos de la cota", coherencia, TOL, AJENA)]


def _caja(poli) -> tuple[float, float]:
    xs, ys = zip(*[(x, y) for x, y, *_ in poli.get_points()])
    return max(xs) - min(xs), max(ys) - min(ys)


def _medio(poli) -> float:
    xs = [x for x, *_ in poli.get_points()]
    return (min(xs) + max(xs)) / 2


def _homogeneizada(e: dict, m: Modelo, vista: str) -> tuple[float, float]:
    """(area, inercia) de la seccion dibujada, en hormigon de la losa."""
    modulo = lambda c: float(m.materiales[c.material]["E1"])
    partes = [(f"{vista}:losa", 1.0)]
    partes += [(f"{vista}:viga:{i}", modulo(v) / modulo(m.p.losa)) for i, v in enumerate(m.p.vigas, 1)]
    props = [(n, *seccion_poligono([(x, y) for x, y, *_ in e[clave].get_points()])) for clave, n in partes]
    area = sum(n * a for n, a, _, _ in props)
    cg = sum(n * a * z for n, a, z, _ in props) / area
    return area, sum(n * (i + a * (z - cg) ** 2) for n, a, z, i in props)


def _geometria(e: dict, m: Modelo) -> list[Medida]:
    a_viga, _, i_viga = seccion_poligono([(x, y) for x, y, *_ in e["viga:contorno"].get_points()])
    largo, ancho = _caja(e["planta:losa"])
    salida = [
        Medida("Largo de la losa dibujada en planta (m)", largo, m.luz, TOL, "nudos"),
        Medida("Ancho de la losa dibujada en planta (m)", ancho, float(m.tablero["TotalWidth"]), TOL, "definición del tablero"),
        Medida("Área de la viga dibujada (m²)", a_viga, float(m.prop_viga["Area"]), 1e-4, "propiedades de la sección"),
        Medida("Inercia de la viga dibujada (m⁴)", i_viga, float(m.prop_viga["I33"]), 1e-5, "propiedades de la sección")]
    for vista in ("seccion", "seccion-general"):
        area, inercia = _homogeneizada(e, m, vista)
        salida += [
            Medida(f"Área homogeneizada, {vista} (m²)", area, float(m.prop_tablero["Area"]), 1e-3, "corte del tablero"),
            Medida(f"Inercia homogeneizada, {vista} (m⁴)", inercia, float(m.prop_tablero["I33"]), 1e-3, "corte del tablero")]
        eje = _medio(e[f"{vista}:losa"])
        centros = [eje - _medio(e[f"{vista}:viga:{i}"]) for i in range(1, len(m.ys) + 1)]     # izquierda, positiva
        salida.append(_peor(f"Posición de las vigas, {vista} (m)", zip(centros, m.ys), TOL, "nudos"))
    return salida


def _curvas(e: dict, m: Modelo) -> list[Medida]:
    """Cada vertice de los cables dibujados contra la definicion del trazado."""
    if not m.p.cables:
        return []
    base = [(x, y) for x, y, *_ in e["perfil:viga"].get_points()]
    x0, y0 = min(x for x, _ in base), min(y for _, y in base)
    escala = _caja(e["perfil:viga"])[1] / float(m.viga["D1"])
    salida = []
    for i, (_, anclaje, desnivel) in enumerate(m.cables(), 1):
        puntos = [(x - x0, (y - y0) / escala) for x, y, *_ in e[f"perfil:cable:{i}"].get_points()]
        salida.append(_peor(f"Cable C{i}, vértice en cada punto del modelo (m)",
                            ((min((x for x, _ in puntos), key=lambda x, q=q: abs(x - q)), q) for q in m.puntos_cable), TOL,
                            "puntos del cable"))
        salida.append(Medida(f"Cable C{i}, largo dibujado (m)", max(x for x, _ in puntos) - min(x for x, _ in puntos), m.luz, TOL, "nudos"))
        salida.append(_peor(f"Cable C{i}, altura dibujada (m)", ((h, anclaje + desnivel(x)) for x, h in puntos), TOL,
                            "nudo y trazado definido"))
    return salida


def _tablas(doc, m: Modelo) -> list[Medida]:
    celdas = _por_clave(e for hoja in doc.layouts if not hoja.is_modelspace for e in hoja.query("MTEXT"))
    leer = lambda tabla, i, j: _numero(celdas[f"tabla:{tabla}:{i}:{j}"].plain_text())
    canto = float(m.tablero["TopSlabThk"]) + float(m.viga["D1"])
    vol_vigas = float(m.prop_viga["TotalWt"]) / m.peso(m.prop_viga["Material"])
    vol_losa = sum(float(f["TotalWt"]) / m.peso(f["Material"]) for f in m.t["Area Section Properties"] if float(f.get("TotalWt") or 0))
    fc = {f["Material"]: float(f["Fc"]) / 1000 for f in m.t["Material Properties 03b - Concrete Data"]}
    filas = sum(1 for c in celdas if re.fullmatch(r"tabla:alturas:\d+:0", c))      # con el encabezado
    salida = [
        Medida("Tabla: luz (m)", leer("general", 1, 1), m.luz, TOL, "nudos"),
        Medida("Tabla: ancho (m)", leer("general", 2, 1), float(m.tablero["TotalWidth"]), TOL, "definición del tablero"),
        Medida("Tabla: número de vigas", leer("general", 3, 1), int(m.tablero["NumIntGird"]) + 2, 0, "definición del tablero"),
        Medida("Tabla: canto (m)", leer("general", 4, 1), canto, TOL, "tablero y viga"),
        Medida("Tabla: f'c de las vigas (MPa)", leer("materiales", 1, 1), fc[m.prop_viga["Material"]], 0.051, "material de la viga"),
        Medida("Tabla: f'c de la losa (MPa)", leer("materiales", 2, 1), fc[m.tablero["Material"]], 0.051, "material del tablero"),
        Medida("Tabla: volumen de la losa (m³)", leer("volumenes", 1, 1), vol_losa, 0.02, "peso de los elementos de losa"),
        Medida("Tabla: volumen de las vigas (m³)", leer("volumenes", 2, 1), vol_vigas, 0.02, "peso de las barras"),
        Medida("Tabla: volumen total (m³)", leer("volumenes", 3, 1), vol_losa + vol_vigas, 0.04, "pesos"),
        Medida("Tabla: área de la viga (m²)", leer("propiedades", 1, 1), float(m.prop_viga["Area"]), 1e-4, "propiedades de la sección"),
        Medida("Tabla: inercia de la viga (m⁴)", leer("propiedades", 2, 1), float(m.prop_viga["I33"]), 1e-5, "propiedades de la sección"),
        Medida("Tabla: módulo inferior (m³)", leer("propiedades", 4, 1), float(m.prop_viga["S33Bot"]), 2e-5, "propiedades de la sección"),
        Medida("Tabla: módulo superior (m³)", leer("propiedades", 5, 1), float(m.prop_viga["S33Top"]), 2e-5, "propiedades de la sección")]
    salida += _tablas_de_resumen(leer, celdas, m)
    if m.p.cables:
        salida.append(Medida("Tabla: puntos del trazado", filas - 1, len(m.puntos_cable), 0, "puntos del cable"))
        salida.append(_peor("Tabla: distancia al apoyo (m)", ((leer("alturas", k, 0), q) for k, q in
                                                             zip(range(1, filas), m.puntos_cable)), 0.006, "puntos del cable"))
    for i, (f, anclaje, desnivel) in enumerate(m.cables(), 1):
        area, tension = float(f["TendonArea"]), float(f["Stress"])
        for j, que, valor, tol in ((1, "área (mm²)", area * 1e6, 0.51), (2, "tensión (MPa)", tension / 1000, 0.051),
                                   (3, "fuerza (kN)", area * tension, 0.051), (4, "fricción", float(f["Curvature"]), 1e-9),
                                   (5, "desviación (1/m)", float(f["Wobble"]), 1e-9)):
            salida.append(Medida(f"Tabla: C{i}, {que}", leer("cables", i, j), valor, tol, "datos de tesado"))
        salida.append(_peor(f"Tabla: C{i}, altura (m)", ((leer("alturas", k, i), anclaje + desnivel(leer("alturas", k, 0)))
                                                         for k in range(1, filas)), 2 * TOL, "nudo y trazado definido"))
    return salida


def _tablas_de_resumen(leer, celdas: dict, m: Modelo) -> list[Medida]:
    """Lo que las tablas dicen en frases: separacion, total de cables, centro de gravedad y acero."""
    numeros = lambda tabla, i: [float(n) for n in re.findall(r"\d+(?:\.\d+)?", celdas[f"tabla:{tabla}:{i}:1"].plain_text())]
    separaciones = [a - b for a, b in zip(m.ys, m.ys[1:])]
    escritas = numeros("general", 3)[1:]
    cables = numeros("general", 5)
    salida = [
        Medida("Tabla: separación menor (m)", escritas[0], min(separaciones), TOL, "nudos"),
        Medida("Tabla: separación mayor (m)", escritas[-1], max(separaciones), TOL, "nudos"),
        Medida("Tabla: cables por viga", cables[0], len(m.cables()), 0, "datos de tesado"),
        Medida("Tabla: cables en total", cables[1], len(m.t["Bridge Object Definitions 11 - Prestress 1 - General"]), 0, "datos de tesado"),
        Medida("Tabla: centro de gravedad de la viga (m)", leer("propiedades", 3, 1),
               float(m.prop_viga["I33"]) / float(m.prop_viga["S33Bot"]), 2e-4, "I33 / S33Bot de la sección")]
    if m.p.cables:
        fu = max(float(f["Fu"]) for f in m.t["Material Properties 03f - Tendon Data"]) / 1000
        salida.append(Medida("Tabla: fpu (MPa)", leer("materiales", 3, 1), fu, 0.051, "material del cable"))
    return salida


def _cercano(valor: float, lista) -> int:
    """Posicion, desde 1, del elemento de la lista mas cercano al valor."""
    return min(range(len(lista)), key=lambda k: abs(lista[k] - valor)) + 1


def _rotulos(doc, e: dict, m: Modelo) -> list[Medida]:
    """Que cada rotulo diga lo que hay donde esta puesto."""
    r = _por_clave(x for x in doc.modelspace() if x.dxftype() in ("MTEXT", "CIRCLE"))
    de = lambda patron: [(x, re.fullmatch(patron, c)) for c, x in r.items() if re.fullmatch(patron, c)]
    indice = lambda x: int(re.search(r"(\d+)$", x.plain_text()).group(1))
    xs, ys = zip(*[(x, y) for x, y, *_ in e["planta:losa"].get_points()])
    x0, y0 = min(xs), (min(ys) + max(ys)) / 2
    salida = [_peor("Rótulo de viga, planta", ((indice(x), _cercano(x.dxf.insert.y - y0, m.ys)) for x, _ in de(r"planta:rotulo:\d+")), 0, "nudos")]
    for vista in ("seccion", "seccion-general"):
        eje = _medio(e[f"{vista}:losa"])
        salida.append(_peor(f"Rótulo de viga, {vista}", ((indice(x), _cercano(eje - x.dxf.insert.x, m.ys))
                                                        for x, _ in de(rf"{vista}:rotulo:\d+")), 0, "nudos"))
    inicio = float(m.t["Bridge Object Definitions 02 - Reference Line"][0]["Station"])
    salida.append(_peor("Estaciones (m)", ((_de_estacion(x.plain_text()), inicio + x.dxf.insert.x - x0)
                                          for x, _ in de(r"planta:estacion:\d+")), 0.006, "línea de referencia"))
    canto = float(m.tablero["TopSlabThk"]) + float(m.viga["D1"])
    for cual, z in (("rasante", 0.0), ("fondo", -canto)):
        texto = r[f"elevacion:nivel:{cual}"].plain_text().removeprefix("N. ")
        salida.append(Medida(f"Nivel, {cual} (m)", _numero(texto), z, TOL, "tablero y viga"))
    return salida + [_apoyos_dibujados(e, r, m)] + _cortes(e, r, m, de, indice)


def _de_estacion(texto: str) -> float:
    signo, km, metros = re.fullmatch(r"(-?)(\d+)\+(\d+\.\d+)", texto).groups()
    return (int(km) * 1000 + float(metros)) * (-1 if signo else 1)


def _apoyos_dibujados(e: dict, r: dict, m: Modelo) -> Medida:
    """Cuenta los apoyos con texto, simbolo o posicion distintos de los de su tabla."""
    tipos = {f["Bearing"]: f for f in m.t["Bridge Bearing Definitions"]}
    x0 = min(x for x, *_ in e["elevacion:losa"].get_points())
    malos = 0
    for i, lado in enumerate(("Start", "End"), 1):
        (f,) = [a for a in m.t["Bridge Object Definitions 06 - Abutments"] if a["Location"] == lado]
        largo, traves = (tipos[f["BearProp"]][u] == "Free" for u in ("U3Type", "U2Type"))
        dice = {(0, 0): "FIJO", (1, 0): "LIBRE A LO LARGO", (0, 1): "LIBRE DE TRAVÉS", (1, 1): "LIBRE EN HORIZONTAL"}[largo, traves]
        x = 0.0 if lado == "Start" else m.luz
        circulo, triangulo = r.get(f"elevacion:movil:{i}"), e.get(f"elevacion:fijo:{i}")
        simbolo = circulo if largo else triangulo
        puesto = simbolo is not None and abs((simbolo.dxf.center.x if largo else _medio(simbolo)) - x0 - x) < TOL
        solo_uno = (circulo is None) != (triangulo is None)
        malos += not (puesto and solo_uno and r[f"elevacion:apoyo:{i}"].plain_text() == f"{f['BearProp']} ({dice})")
    return Medida("Apoyos mal dibujados o rotulados", malos, 0, 0, "definición de los apoyos")


def _cortes(e: dict, r: dict, m: Modelo, de, indice) -> list[Medida]:
    if not m.p.cables:
        return []
    alturas, radios, rotulos = [], [], []
    cables = m.cables()
    for x, h in de(r"corte:([\d.]+):(circulo|rotulo):(\d+)"):
        base = e[f"corte:{h.group(1)}:viga"]
        fondo = min(y for _, y, *_ in base.get_points())
        esperadas = [anclaje + desnivel(float(h.group(1))) for _, anclaje, desnivel in cables]
        i = int(h.group(3)) - 1
        if h.group(2) == "rotulo":
            rotulos.append((indice(x), _cercano(x.dxf.insert.y - fondo, esperadas)))
        else:
            alturas += [(x.dxf.center.y - fondo, esperadas[i]), (x.dxf.center.x, _medio(base))]
            radios.append((x.dxf.radius ** 2 * math.pi * 1e6, float(cables[i][0]["TendonArea"]) * 1e6))
    perfil = [(indice(x), int(h.group(1))) for x, h in de(r"perfil:rotulo:(\d+)")]
    return [_peor("Cables en los cortes, posición (m)", alturas, TOL, "nudo y trazado definido"),
            _peor("Cables en los cortes, área del círculo (mm²)", radios, 0.5, "datos de tesado"),
            _peor("Rótulo de cable, cortes", rotulos, 0, "nudo y trazado definido"),
            _peor("Rótulo de cable, trazado", perfil, 0, AJENA)]


def ventanas(doc) -> tuple[list[Medida], list[tuple]]:
    """Escala exacta de cada ventana contra su rotulo, y lo que encuadra cada una: (giro, x0, y0, x1, y1)."""
    salida, cajas = [], []
    for hoja in doc.layouts:
        if hoja.is_modelspace:
            continue
        rotulos = [t for t in (e.plain_text() for e in hoja.query("MTEXT")) if t.startswith("ESCALA ") and "1:" in t]
        ventanas = [v for v in hoja.query("VIEWPORT") if v.dxf.id != 1]
        if len(rotulos) != len(ventanas):
            raise ValueError(f"la lamina {hoja.name} tiene {len(ventanas)} ventanas y {len(rotulos)} escalas")
        for i, (v, rotulo) in enumerate(zip(ventanas, rotulos), 1):
            dens = [int(n) for n in re.findall(r"1:(\d+)", rotulo)]
            real = v.dxf.view_height * 1000 / v.dxf.height
            salida.append(Medida(f"{hoja.name}, ventana {i}: escala 1:N", real, dens[0], 0.001, "rótulo de la vista"))
            cx, cy = v.dxf.view_center_point.x, v.dxf.view_center_point.y
            alto = v.dxf.view_height / 2
            ancho = alto * v.dxf.width / v.dxf.height
            cajas.append((v.dxf.view_twist_angle, cx - ancho, cy - alto, cx + ancho, cy + alto))
    return salida, cajas


def se_ven(puntos, caja) -> bool:
    """Todos los puntos del espacio modelo caen dentro de lo que encuadra una ventana."""
    giro, x0, y0, x1, y1 = caja
    c, s = math.cos(math.radians(giro)), math.sin(math.radians(giro))
    return all(x0 <= x * c - y * s <= x1 and y0 <= x * s + y * c <= y1 for x, y, *_ in puntos)


def _encuadre(doc, e: dict, m: Modelo) -> list[Medida]:
    """Las ventanas, la vertical ampliada del trazado y que cada cota se vea en una sola ventana."""
    salida, cajas = ventanas(doc)
    for hoja in doc.layouts:
        for rotulo in [t for t in (x.plain_text() for x in hoja.query("MTEXT")) if t.startswith("ESCALA H ")]:
            horizontal, vertical = (int(n) for n in re.findall(r"1:(\d+)", rotulo))
            ampliada = _caja(e["perfil:viga"])[1] / float(m.viga["D1"])
            salida.append(Medida(f"{hoja.name}: escala vertical 1:N", horizontal / ampliada, vertical, 0.01, "rótulo de la vista"))
    centros = [c.dxf.text_midpoint for c in doc.modelspace().query("DIMENSION")]
    fuera = sum(1 for q in centros if sum(se_ven([q], c) for c in cajas) != 1)
    return [*salida, Medida("Cotas que no se ven en una sola ventana", fuera, 0, 0, "encuadre de las ventanas")]


def comparar(doc, datos: dict) -> list[Medida]:
    m = Modelo(datos["tablas"], desde_tablas(datos))
    e = _por_clave(x for x in doc.modelspace() if x.dxftype() == "LWPOLYLINE")
    return _cotas(doc, m) + _geometria(e, m) + _curvas(e, m) + _rotulos(doc, e, m) + _tablas(doc, m) + _encuadre(doc, e, m)


def informe(medidas: list[Medida]) -> str:
    """Tabla Markdown del contraste."""
    filas = ["| Medida | Plano | Modelo | Diferencia | Tolerancia | Contra | |", "|---|---|---|---|---|---|---|"]
    filas += [f"| {m.nombre} | {m.plano:.5g} | {m.modelo:.5g} | {m.plano - m.modelo:+.5f} | {m.tolerancia:g} | {m.origen} | "
              f"{'pasa' if m.pasa else '**NO PASA**'} |" for m in medidas]
    malas = sum(not m.pasa for m in medidas)
    solas = sum(m.origen == AJENA for m in medidas)
    return "\n".join([*filas, "", f"{len(medidas)} medidas, {malas} fuera de tolerancia; {solas} solo comprueban el plano consigo mismo.", ""])
