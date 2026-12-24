# -*- coding: utf-8 -*-
"""Geometria de un puente de vigas I de luces rectas, sin dependencias de Revit.

Todo en metros. Origen: cara superior de la losa (z = 0), inicio del puente (x = 0),
eje del tablero (y = 0). Compatible con IronPython 3.4 (sin f-strings).
"""
import json
import math

CAMPOS_SECCION = ("canto", "ala_sup", "t_ala_sup", "cartela_sup", "alma", "cartela_inf", "bulbo", "t_bulbo")


def cargar(ruta):
    with open(ruta, encoding="utf-8") as f:
        datos = json.load(f)
    errores = validar(datos)
    if errores:
        raise ValueError("datos invalidos: " + "; ".join(errores))
    return datos


def validar(datos):
    """Lista de errores de los datos; vacia si se pueden modelar."""
    errores = []
    for clave in ("luces_m", "vigas", "losa", "apoyo", "estribo", "baranda", "cables", "area_cordon_m2", "salida"):
        if clave not in datos:
            errores.append("falta '%s'" % clave)
    if errores:
        return errores
    if not datos["luces_m"] or min(datos["luces_m"]) <= 0:
        errores.append("las luces deben ser positivas")
    if len(datos["luces_m"]) > 1 and "pila" not in datos:
        errores.append("falta 'pila' para mas de una luz")
    sec = datos["vigas"].get("seccion", {})
    faltan = [c for c in CAMPOS_SECCION if c not in sec]
    if faltan:
        return errores + ["faltan medidas de la seccion: %s" % ", ".join(faltan)]
    alto = sec["t_ala_sup"] + sec["cartela_sup"] + sec["cartela_inf"] + sec["t_bulbo"]
    if alto >= sec["canto"]:
        errores.append("alas y cartelas no caben en el canto")
    if sec["alma"] > min(sec["ala_sup"], sec["bulbo"]):
        errores.append("el alma es mas ancha que el ala o el bulbo")
    n, sep = datos["vigas"].get("n", 0), datos["vigas"].get("separacion_m", 0)
    if n < 1 or sep <= 0:
        errores.append("numero o separacion de vigas invalidos")
    elif (n - 1) * sep + sec["ala_sup"] > datos["losa"]["ancho_m"] + 1e-9:
        errores.append("las vigas sobresalen de la losa")
    for cab in datos["cables"]:
        for k in ("centro_m", "anclaje_m"):
            if not 0 < cab[k] < sec["canto"]:
                errores.append("%s: '%s' fuera de la viga" % (cab.get("nombre", "cable"), k))
    return errores


def escala_general(largo_m):
    """Escala de planta y elevacion para que el puente (mas cotas y ejes) quepa en una lamina A1."""
    for escala in (100, 125, 150, 200, 250):
        if (largo_m + 14.0) * 1000.0 / escala <= 650.0:
            return escala
    return 500


def perfil_viga_i(sec):
    """Vertices (y, z) de la seccion, z desde el fondo, recorridos en sentido antihorario."""
    b, t, a, h = sec["bulbo"] / 2.0, sec["ala_sup"] / 2.0, sec["alma"] / 2.0, sec["canto"]
    z1 = sec["t_bulbo"]
    z2 = z1 + sec["cartela_inf"]
    z4 = h - sec["t_ala_sup"]
    z3 = z4 - sec["cartela_sup"]
    der = [(b, 0.0), (b, z1), (a, z2), (a, z3), (t, z4), (t, h)]
    return der + [(-y, z) for y, z in reversed(der)]


def area_poligono(puntos):
    total = 0.0
    for i in range(len(puntos)):
        y0, z0 = puntos[i]
        y1, z1 = puntos[(i + 1) % len(puntos)]
        total += y0 * z1 - y1 * z0
    return abs(total) / 2.0


def parametros_familia_i(sec):
    """Parametros de la familia de Revit 'M_Precast-I Shaped Beam' para esta seccion."""
    return {
        "D1": sec["canto"], "D2": sec["t_ala_sup"], "D3": 0.0, "D4": sec["cartela_sup"],
        "D5": sec["cartela_inf"], "D6": sec["t_bulbo"], "B3": sec["alma"],
        "B4": (sec["ala_sup"] - sec["alma"]) / 2.0, "B5": 0.0, "B6": (sec["bulbo"] - sec["alma"]) / 2.0,
    }


class Puente(object):
    """Cotas y posiciones derivadas de los datos."""

    def __init__(self, datos):
        self.datos = datos
        self.luces = datos["luces_m"]
        self.xs = [sum(self.luces[:i]) for i in range(len(self.luces) + 1)]
        self.largo = self.xs[-1]
        vigas = datos["vigas"]
        self.n = vigas["n"]
        self.sep = vigas["separacion_m"]
        self.holgura = vigas.get("holgura_extremo_m", 0.0)
        self.seccion = vigas["seccion"]
        # viga 1 en +Y: a la izquierda mirando hacia estaciones crecientes, como en el modelo de calculo
        self.ys = [(self.n - 1) * self.sep / 2.0 - i * self.sep for i in range(self.n)]
        self.ancho = datos["losa"]["ancho_m"]
        self.e_losa = datos["losa"]["espesor_m"]
        self.canto = self.seccion["canto"]
        self.z_viga_top = -self.e_losa
        self.z_fondo = -self.e_losa - self.canto
        self.z_asiento = self.z_fondo - datos["apoyo"]["alto_m"]
        self.z_cim = self.z_asiento - datos["estribo"]["altura_m"]

    def z_minimo(self):
        """Cota mas baja del puente: fondo de zapatas de estribos o de pilas."""
        z = self.z_cim - self.datos["estribo"]["zapata_alto_m"]
        if len(self.luces) > 1:
            pila = self.datos["pila"]
            z = min(z, self.z_asiento - pila["cabezal_alto_m"] - pila["altura_m"] - pila["zapata_alto_m"])
        return z

    def tramo(self, j):
        """(x inicial, x final) de las vigas de la luz j."""
        return self.xs[j] + self.holgura, self.xs[j + 1] - self.holgura

    def apoyos(self):
        """(x, y, viga, tramo, extremo) del centro de cada apoyo."""
        medio = self.datos["apoyo"]["largo_m"] / 2.0
        res = []
        for j in range(len(self.luces)):
            x0, x1 = self.tramo(j)
            for extremo, x in (("A", x0 + medio), ("B", x1 - medio)):
                for i, y in enumerate(self.ys):
                    res.append((x, y, i + 1, j + 1, extremo))
        return res

    def puntos_cable(self, cable, j, y, n=12):
        """Puntos (x, y, z) del cable parabolico de la viga en y, en la luz j."""
        x0, x1 = self.tramo(j)
        res = []
        for k in range(n + 1):
            u = float(k) / n
            h = cable["centro_m"] + (cable["anclaje_m"] - cable["centro_m"]) * (2 * u - 1) ** 2
            res.append((x0 + u * (x1 - x0), y, self.z_fondo + h))
        return res

    def radio_cable(self, cable):
        return math.sqrt(cable["cordones"] * self.datos["area_cordon_m2"] / math.pi)
