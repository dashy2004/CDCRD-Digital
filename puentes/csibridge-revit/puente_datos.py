# -*- coding: utf-8 -*-
"""Geometria de un puente de vigas I de luces rectas, sin dependencias de Revit.

Todo en metros. Origen: cara superior de la losa (z = 0), inicio del puente (x = 0),
eje del tablero (y = 0). Compatible con IronPython 2.7 y 3.4 (sin f-strings).
"""
from __future__ import division  # IronPython 2.7: entero/entero no trunca
from io import open  # IronPython 2.7: el open propio no acepta encoding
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
    return errores + _validar_estribo(datos["estribo"], datos["losa"]["ancho_m"])


def _validar_estribo(est, ancho_losa):
    """Errores de las piezas opcionales del estribo: aletas, punta y talon, pilotes."""
    errores = []
    if "zapata_talon_m" in est:
        faltan = [k for k in ("zapata_punta_m", "atras_m") if k not in est]
        if faltan:
            return ["estribo: falta %s" % ", ".join(faltan)]
    elif "zapata_largo_m" not in est:
        return ["estribo: falta 'zapata_largo_m' o 'zapata_talon_m'"]
    if "atras_m" in est and est["atras_m"] >= est["cuerpo_m"]:
        errores.append("estribo: 'atras_m' debe ser menor que 'cuerpo_m'")
    pil = est.get("pilotes")
    if pil:
        ancho = est.get("zapata_ancho_m", ancho_losa + 2 * est.get("sobreancho_m", 0.0) + 0.6)
        if (pil["por_fila"] - 1) * pil["separacion_m"] + pil["diametro_m"] > ancho + 1e-9:
            errores.append("estribo: los pilotes no caben en el ancho de la zapata")
        largo = (est["atras_m"] + est["zapata_talon_m"] + est["cuerpo_m"] - est["atras_m"] + est["zapata_punta_m"]
                 if "zapata_talon_m" in est else est["zapata_largo_m"])
        if min(pil["borde_m"], largo - 2 * pil["borde_m"]) < pil["diametro_m"] / 2.0 - 1e-9:
            errores.append("estribo: las dos filas de pilotes no caben en el largo de la zapata")
        if min(pil["separacion_m"], largo - 2 * pil["borde_m"]) < pil["diametro_m"] - 1e-9:
            errores.append("estribo: los pilotes se pisan entre si")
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
        """Cota mas baja del puente: fondo de pilotes o de zapatas."""
        est = self.datos["estribo"]
        z = self.z_cim - est["zapata_alto_m"] - est.get("pilotes", {}).get("largo_m", 0.0)
        if len(self.luces) > 1:
            pila = self.datos["pila"]
            z = min(z, self.z_asiento - pila["cabezal_alto_m"] - pila["altura_m"] - pila["zapata_alto_m"])
        return z

    def tramo(self, j):
        """(x inicial, x final) de las vigas de la luz j."""
        return self.xs[j] + self.holgura, self.xs[j + 1] - self.holgura

    def apoyos(self):
        """(x, y, viga, tramo, extremo) del centro de cada apoyo."""
        apoyo = self.datos["apoyo"]
        medio = apoyo.get("retiro_m", apoyo["largo_m"] / 2.0)  # del extremo de la viga al centro del apoyo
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

    def estribos(self):
        """Los dos estribos: piezas como cajas (x0, x1, y0, y1, z0, z1) y pilotes como (id, x, y, z0, z1).

        u es la distancia al eje de apoyos del extremo, positiva hacia el vano. Sin "atras_m" la cara
        delantera queda a 0.50 m del eje y el espaldar termina en el eje.
        """
        est = self.datos["estribo"]
        ancho = self.ancho + 2 * est.get("sobreancho_m", 0.0)
        atras = est.get("atras_m")
        u_atras = -atras if atras is not None else 0.50 - est["cuerpo_m"]
        u_frente = u_atras + est["cuerpo_m"]
        u_esp = u_atras if atras is not None else -est["espaldar_m"]
        if "zapata_talon_m" in est:
            u0, u1 = u_atras - est["zapata_talon_m"], u_frente + est["zapata_punta_m"]
        else:
            centro = (u_atras + u_frente) / 2.0
            u0, u1 = centro - est["zapata_largo_m"] / 2.0, centro + est["zapata_largo_m"] / 2.0
        z_zap = self.z_cim - est["zapata_alto_m"]
        res = []
        for x_eje, sentido in ((0.0, 1.0), (self.largo, -1.0)):
            def caja(ua, ub, y0, y1, z0, z1):
                xa, xb = sorted((x_eje + sentido * ua, x_eje + sentido * ub))
                return (xa, xb, y0, y1, z0, z1)

            zancho = est.get("zapata_ancho_m", ancho + 0.6)
            piezas = {"cuerpo": caja(u_atras, u_frente, -ancho / 2.0, ancho / 2.0, self.z_cim, self.z_asiento),
                      "espaldar": caja(u_esp, u_esp + est["espaldar_m"], -ancho / 2.0, ancho / 2.0, self.z_asiento, 0.0),
                      "zapata": caja(u0, u1, -zancho / 2.0, zancho / 2.0, z_zap, self.z_cim)}
            aleta = est.get("aleta")
            if aleta:
                e, hasta = aleta["espesor_m"], u_atras - aleta["largo_m"]
                piezas["aleta-izq"] = caja(hasta, u_atras, ancho / 2.0 - e, ancho / 2.0, self.z_cim, 0.0)
                piezas["aleta-der"] = caja(hasta, u_atras, -ancho / 2.0, -ancho / 2.0 + e, self.z_cim, 0.0)
            pilotes = []
            pil = est.get("pilotes")
            if pil:
                n, sep = pil["por_fila"], pil["separacion_m"]
                for fila, u in enumerate((u0 + pil["borde_m"], u1 - pil["borde_m"])):
                    for j in range(n):
                        pilotes.append(("%d%d" % (fila + 1, j + 1), x_eje + sentido * u, (n - 1) * sep / 2.0 - j * sep,
                                        z_zap - pil["largo_m"], z_zap))
            res.append({"piezas": piezas, "pilotes": pilotes})
        return res

    def cajas(self):
        """{marca: (x0, x1, y0, y1, z0, z1)}: el sitio que debe ocupar cada pieza. Sin las pilas."""
        d, vuelo = self.datos, self.datos.get("vuelo_tablero_m", 0.0)
        sec, a, br, medio = self.seccion, d["apoyo"], d["baranda"], self.ancho / 2.0
        res = {"losa": (-vuelo, self.largo + vuelo, -medio, medio, -self.e_losa, 0.0),
               "barrera-der": (-vuelo, self.largo + vuelo, -medio, -medio + br["ancho_m"], 0.0, br["alto_m"]),
               "barrera-izq": (-vuelo, self.largo + vuelo, medio - br["ancho_m"], medio, 0.0, br["alto_m"])}
        ala = max(sec["ala_sup"], sec["bulbo"]) / 2.0
        for j in range(len(self.luces)):
            x0, x1 = self.tramo(j)
            for i, y in enumerate(self.ys):
                res["V%02d-T%d" % (i + 1, j + 1)] = (x0, x1, y - ala, y + ala, self.z_fondo, self.z_viga_top)
        lx, ly = a["largo_m"] / 2.0, a["ancho_m"] / 2.0
        for x, y, viga, tramo, extremo in self.apoyos():
            res["AP-V%02d-T%d-%s" % (viga, tramo, extremo)] = (x - lx, x + lx, y - ly, y + ly,
                                                              self.z_asiento, self.z_asiento + a["alto_m"])
        for i, e in enumerate(self.estribos()):
            for pieza, caja in e["piezas"].items():
                res["E%d-%s" % (i + 1, pieza)] = caja
            for ident, x, y, z0, z1 in e["pilotes"]:
                r = d["estribo"]["pilotes"]["diametro_m"] / 2.0
                res["PIL-E%d-%s" % (i + 1, ident)] = (x - r, x + r, y - r, y + r, z0, z1)
        return res

    def cantidades(self):
        """{grupo: (piezas, volumen m3)} segun los datos, para comprobar el modelo. Sin las pilas."""
        d, vuelo = self.datos, self.datos.get("vuelo_tablero_m", 0.0)
        largo_tablero = self.largo + 2 * vuelo
        area = area_poligono(perfil_viga_i(self.seccion))
        a, br = d["apoyo"], d["baranda"]
        n_apoyos = len(self.apoyos())
        muros, zapatas, pilotes = [], [], []
        for e in self.estribos():
            muros += [caja for nombre, caja in e["piezas"].items() if nombre != "zapata"]
            zapatas.append(e["piezas"]["zapata"])
            pilotes += e["pilotes"]
        vol = lambda cajas: sum((c[1] - c[0]) * (c[3] - c[2]) * (c[5] - c[4]) for c in cajas)
        res = {
            "vigas": (self.n * len(self.luces), self.n * area * sum(x1 - x0 for x0, x1 in
                                                                   [self.tramo(j) for j in range(len(self.luces))])),
            "losa": (1, largo_tablero * self.ancho * self.e_losa),
            "barreras": (2, 2 * largo_tablero * br["ancho_m"] * br["alto_m"]),
            "apoyos": (n_apoyos, n_apoyos * a["largo_m"] * a["ancho_m"] * a["alto_m"]),
            "estribos": (len(muros), vol(muros)),
            "zapatas": (len(zapatas), vol(zapatas)),
        }
        if pilotes:
            r = d["estribo"]["pilotes"]["diametro_m"] / 2.0
            res["pilotes"] = (len(pilotes), sum(math.pi * r * r * (p[4] - p[3]) for p in pilotes))
        return res
