"""El puente calculado por un camino distinto del que sigue el dibujo, para contrastarlo.

No usa `eje` ni `obra`. El eje se integra a pasos cortos; si el archivo trae las coordenadas que midio
el programa de carreteras en cada elemento, `cierres` guarda lo que se aparta de ellas. La rasante se obtiene sumando a la
primera tangente el efecto de cada vertice. Un punto se comprueba al reves que como se dibuja: de sus
coordenadas a su estacion y su distancia al eje.
"""
from __future__ import annotations

import math

import numpy as np

PASO = 0.25                 # m, para integrar el eje


class Linea:
    """Recta que cruza el eje en una estacion: normal al eje o con esviaje."""

    def __init__(self, r: "Referencia", estacion: float, esviaje: float = 0.0):
        self.r, self.estacion = r, estacion
        a = r.acimut(estacion) + math.radians(esviaje)
        self.origen = np.array(r.punto(estacion))
        self.derecha, self.avance = np.array([math.cos(a), -math.sin(a)]), np.array([math.sin(a), math.cos(a)])

    def en(self, u: float, v: float = 0.0) -> np.ndarray:
        return self.origen + u * self.derecha + v * self.avance

    def fuera(self, p) -> float:
        """Distancia de un punto a la recta."""
        return float((np.array([p[0], p[1]]) - self.origen) @ self.avance)

    def sd(self, u: float) -> tuple[float, float]:
        """(estacion, desfase) del punto de la recta que esta a u metros del eje."""
        return self.r.proyectar(self.en(u))

    def u(self, d: float) -> float:
        """Distancia sobre la recta a la que se alcanza el desfase d, por secantes."""
        if not d:
            return 0.0
        a, b = 0.0, d
        fa, fb = -d, self.sd(b)[1] - d
        for _ in range(40):
            if abs(fb) < 1e-9:
                return b
            a, b, fa = b, b - fb * (b - a) / (fb - fa), fb
            fb = self.sd(b)[1] - d
        raise ValueError(f"la recta de la estacion {self.estacion:.3f} no llega al desfase {d:.3f}")


class Referencia:
    def __init__(self, eje: dict, obra: dict):
        self.eje, self.obra = eje, obra
        self._integrar(eje["planta"])
        self.pvis = [(p["estacion"], p["cota"], p.get("longitud_curva", 0.0)) for p in eje["rasante"]["pvis"]]
        self.tabla = np.array([(p["estacion"], p["izquierda"], p["derecha"]) for p in eje["peraltes"]])
        self.apoyos = [{**o, "tipo": a["tipo"], "estacion": a["estacion"]} for a, o in zip(eje["apoyos"], obra["apoyos"], strict=True)]
        self.lineas = [Linea(self, a["estacion"], a["esviaje_deg"]) for a in self.apoyos]
        self._tablero(obra["tablero"])

    # ---- eje
    def _integrar(self, planta: dict) -> None:
        s, p = planta["estacion_inicial"], planta["punto_inicial"]
        e, n, a = p["este"], p["norte"], math.radians(planta["acimut_inicial_deg"])
        trozos, self.cierres = [], []                                       # (metros, grados) en el inicio de cada elemento
        for el in planta["elementos"]:
            if el.get("inicio"):
                i = el["inicio"]
                self.cierres.append((math.hypot(i["este"] - e, i["norte"] - n), math.remainder(i["acimut_deg"] - math.degrees(a), 360)))
            signo = {"derecha": 1, "izquierda": -1}.get(el.get("sentido"), 0)
            radios = {"tangente": (None, None), "arco": (el.get("radio"),) * 2}.get(el["tipo"], (el.get("radio_inicial"), el.get("radio_final")))
            k0, k1 = (signo / r if r else 0.0 for r in radios)
            pasos = max(2, math.ceil(el["longitud"] / PASO))
            x = np.linspace(0, el["longitud"], 2 * pasos + 1)               # con el punto medio de cada paso
            k = k0 + (k1 - k0) * x / el["longitud"]
            acimut = a + np.concatenate([[0], np.cumsum((k[1:] + k[:-1]) / 2 * np.diff(x))])
            h = el["longitud"] / pasos
            simpson = lambda f, h=h: np.concatenate([[0], np.cumsum(h / 6 * (f[:-2:2] + 4 * f[1:-1:2] + f[2::2]))])
            este, norte = e + simpson(np.sin(acimut)), n + simpson(np.cos(acimut))
            trozos.append(np.column_stack([s + x[::2], este, norte, acimut[::2], k[::2], np.full(pasos + 1, (k1 - k0) / el["longitud"])]))
            s, e, n, a = s + el["longitud"], este[-1], norte[-1], acimut[-1]
        self.nodos = np.vstack(trozos)

    def _local(self, s: float) -> tuple[np.ndarray, float]:
        i = min(max(int(np.searchsorted(self.nodos[:, 0], s, side="right")) - 1, 0), len(self.nodos) - 1)
        return self.nodos[i], s - self.nodos[i, 0]

    def acimut(self, s: float) -> float:
        (_, _, _, a, k, dk), x = self._local(s)
        return a + k * x + dk * x * x / 2

    def punto(self, s: float) -> tuple[float, float]:
        (s0, e, n, a, *_), x = self._local(s)
        medio, fin = self.acimut(s0 + x / 2) if x else a, self.acimut(s)
        return (e + x / 6 * (math.sin(a) + 4 * math.sin(medio) + math.sin(fin)), n + x / 6 * (math.cos(a) + 4 * math.cos(medio) + math.cos(fin)))

    def proyectar(self, p) -> tuple[float, float]:
        """(estacion, desfase) de un punto del terreno."""
        p = np.array([p[0], p[1]], dtype=float)
        s = self.nodos[int(np.argmin(np.hypot(*(self.nodos[:, 1:3] - p).T))), 0]
        for _ in range(40):
            a, delta = self.acimut(s), p - np.array(self.punto(s))
            avance = float(delta @ [math.sin(a), math.cos(a)])
            s += avance
            if abs(avance) < 1e-8:
                break
        a, delta = self.acimut(s), p - np.array(self.punto(s))
        return float(s), float(delta @ [math.cos(a), -math.sin(a)])

    def cota(self, s: float) -> float:
        """Primera tangente prolongada mas lo que la desvia cada vertice."""
        pend = [(b[1] - a[1]) / (b[0] - a[0]) for a, b in zip(self.pvis, self.pvis[1:])]
        z = self.pvis[0][1] + pend[0] * (s - self.pvis[0][0])
        for (sv, _, largo), g0, g1 in zip(self.pvis[1:-1], pend, pend[1:]):
            x = s - (sv - largo / 2)
            if x > 0:
                z += (g1 - g0) * (x * x / (2 * largo) if x < largo else s - sv)
        return z

    def peralte(self, s: float) -> tuple[float, float]:
        return tuple(float(np.interp(s, self.tabla[:, 0], self.tabla[:, c])) for c in (1, 2))

    def losa_arriba(self, s: float, d: float) -> float:
        izquierda, derecha = self.peralte(s)
        return self.cota(s) + abs(d) * (derecha if d > 0 else izquierda)

    # ---- tablero
    def _tablero(self, t: dict) -> None:
        self.en_t = t["tipo"] == "vigas-t"
        self.ancho, self.losa, seps = t["ancho_total"], t["espesor_losa"], t["separaciones"]
        n = len(seps) + 1
        if self.en_t:
            alma = t["alma"]
            self.anchos = [alma["exterior"] if i in (0, n - 1) else alma["interior"] for i in range(n)]
            self.canto, primero = t["canto_total"], t["voladizo_izquierdo"] + self.anchos[0] / 2
            self.medio_perfil, self.cartela = [], 0.0
        else:
            v = t["viga"]
            self.anchos, self.cartela = [v["ancho_ala"]] * n, t["cartela_losa"]
            self.canto, primero = self.losa + self.cartela + v["canto"], t["voladizo_izquierdo"]
            hombro = v["canto"] - v["espesor_ala"]
            perfil = [(v["ancho_bulbo"] / 2, 0.0), (v["ancho_bulbo"] / 2, v["espesor_bulbo"]),
                      (v["espesor_alma"] / 2, v["espesor_bulbo"] + v["cartela_inferior"]),
                      (v["espesor_alma"] / 2, hombro - v["cartela_superior"]), (v["ancho_ala"] / 2, hombro), (v["ancho_ala"] / 2, v["canto"])]
            self.medio_perfil = [p for i, p in enumerate(perfil) if i == 0 or math.dist(p, perfil[i - 1]) > 1e-4]
        self.ys = [primero - self.ancho / 2 + s for s in np.cumsum([0.0, *seps]).tolist()]

    def fondo(self, s: float, viga: int) -> float:
        return self.losa_arriba(s, self.ys[viga]) - self.canto

    def largo_de_viga(self, viga: int, vano: int) -> float:
        """Suma de cuerdas cortas sobre la paralela al eje."""
        a, b = (li.sd(li.u(self.ys[viga]))[0] for li in self.lineas[vano:vano + 2])
        d, puntos = self.ys[viga], []
        for s in np.linspace(a, b, 400):
            (e, n), g = self.punto(s), self.acimut(s)
            puntos.append((e + d * math.cos(g), n - d * math.sin(g)))
        return float(np.hypot(*np.diff(np.array(puntos), axis=0).T).sum())

    # ---- apoyos: todo en coordenadas (u, v) de su linea y cota
    def cuerpo(self, i: int) -> dict:
        """Medidas del cabezal o del estribo i."""
        a = self.apoyos[i]
        centro = a.get("desfase", 0.0)
        if a["tipo"] == "estribo":
            e = a["estribo"]
            return {"u": (centro - e["largo"] / 2, centro + e["largo"] / 2), "ancho": e["espesor"], "z": (e["cota_base"], e["cota_superior"]),
                    "columnas": [], "base": e["cota_base"]}
        c = a["pila"]["cabezal"]
        izq, arriba = centro - c["largo"] / 2, c["cota_superior"]
        columnas = [{"u": izq + q["distancia"], "ancho": q.get("diametro") or q["ancho"], "fondo": q.get("diametro") or q["fondo"],
                     "redonda": "diametro" in q, "base": arriba - q["altura"]} for q in a["pila"]["columnas"]]
        columnas.sort(key=lambda q: q["u"])
        return {"u": (izq, izq + c["largo"]), "ancho": c["ancho"], "z": (arriba - c["canto"], arriba), "columnas": columnas,
                "base": min(q["base"] for q in columnas)}
