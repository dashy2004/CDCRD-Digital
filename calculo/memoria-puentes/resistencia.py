"""Carga viva por viga, flexion ultima y cortante ultimo de una viga I postensada simplemente apoyada.

Calculo a mano desde la geometria, los tendones, las cargas y los vehiculos leidos del modelo. Formulas del
borrador 2023 de la Unidad II del MOPC (que sigue a AASHTO LRFD): reparto en sus tablas 32, 36, 39 y 40,
flexion en las ecuaciones 119 a 128 y cortante por el metodo general (164 a 172). Unidades kN, m, MPa.

No cubre: ductos sin inyectar, armadura pasiva, secciones con trazados no parabolicos, varios vanos,
armadura minima, cortante horizontal, torsion ni anclajes.
"""
from __future__ import annotations

import math

import cables
from nucleo import ancho_viga, integrar, num, valor, viga_interior

# factores de Resistencia I (tablas 2 y 3 de la Unidad II) y de resistencia
G_DC, G_DW, G_LL, G_IV = 1.25, 1.50, 1.75, 1.50
FI_CORTE = 0.90
SECCIONES = [i / 16 for i in range(1, 9)]          # fracciones de la luz: L/16 a L/2


class SinDatos(Exception):
    pass


def ejes(vehiculo: dict) -> list:
    """[(posicion desde el primer eje, peso)]."""
    pos, salida = 0.0, []
    for i, p in enumerate(vehiculo["ejes"]):
        salida.append((pos, p))
        if i < len(vehiculo["separaciones"]):
            pos += vehiculo["separaciones"][i]
    return salida


def envolvente_carril(vehiculos: list, x: float, luz: float) -> tuple:
    """(momento, cortante) maximos en x de un carril: el peor vehiculo mas la carga de carril uniforme."""
    mejor_m = mejor_v = 0.0
    for veh in vehiculos:
        lista = ejes(veh)
        if not lista:
            continue
        largo = lista[-1][0]
        for orden in (lista, [(largo - d, p) for d, p in lista]):
            for d0, _ in orden:
                for destino in (0.0, x, luz):
                    m = v = 0.0
                    for d, p in orden:
                        z = destino - d0 + d
                        if -1e-9 <= z <= luz + 1e-9:
                            m += p * min(z, x) * (luz - max(z, x)) / luz
                            v += p * ((luz - z) / luz if z >= x - 1e-9 else -z / luz)
                    mejor_m, mejor_v = max(mejor_m, m), max(mejor_v, v)
    q = max((c for veh in vehiculos for c in veh.get("carril") or []), default=0.0)
    return mejor_m + q * x * (luz - x) / 2, mejor_v + q * (luz - x) ** 2 / (2 * luz)


def palanca(separacion: float, de: float) -> float:
    """Un carril sobre la viga exterior, losa articulada en la primera interior, con presencia multiple 1.20."""
    r = 0.0
    for rueda in (de - 0.6, de - 0.6 - 1.8):        # posicion respecto a la viga exterior, positiva hacia fuera
        if rueda > -separacion:
            r += 0.5 * (separacion + rueda) / separacion
    return 1.2 * r


def reparto(s: float, luz: float, ts: float, kg: float, de: float) -> dict:
    """Carriles por viga segun las formulas: un carril y dos o mas, momento y cortante."""
    rigidez = (kg / (luz * ts**3)) ** 0.1
    m1 = 0.06 + (s / 4.3) ** 0.4 * (s / luz) ** 0.3 * rigidez
    m2 = 0.075 + (s / 2.9) ** 0.6 * (s / luz) ** 0.2 * rigidez
    v1, v2 = 0.36 + s / 7.6, 0.2 + s / 3.6 - (s / 10.7) ** 2
    return {
        "int": {"m": (m1, m2), "v": (v1, v2)},
        "ext": {"m": (palanca(s, de), (0.77 + de / 2.8) * m2), "v": (palanca(s, de), (0.6 + de / 3.0) * v2)},
    }


class Resistencia:
    def __init__(self, memoria, archivo_limites: dict):
        self.mem, self.d, self.cfg = memoria, memoria.d, memoria.cfg
        self.dd = memoria.entradas
        self.par = (archivo_limites or {}).get("parametros") or {}
        self.opc = self.cfg.get("resistencia") or {}

    # ---- datos -----------------------------------------------------------
    def pedir(self, que: str, x):
        if x is None or x == "":
            raise SinDatos(que)
        return x

    def positivo(self, que: str, x):
        """Para magnitudes fisicas: un cero escrito en el modelo tampoco vale."""
        x = self.pedir(que, x)
        if isinstance(x, bool) or not isinstance(x, (int, float)) or not x > 0:
            raise SinDatos("%s mayor que cero (se leyó %s)" % (que, x))
        return x

    def preparar(self) -> None:
        m = self.mem
        self.luz = self.positivo("una luz única", m.L)
        self.props = self.pedir("la geometría de una viga I", m.props)
        for clave in ("area", "inercia", "yb"):
            self.positivo("geometría de la viga (%s)" % clave, self.props[clave])
        t, v = m.tablero, m.viga
        self.n_vigas, self.sep, self.vuelo, self.ts = t["vigas"], t["separacion"], t["voladizo"], t["losa"]
        for nombre, x in (("número de vigas", self.n_vigas), ("separación entre vigas", self.sep),
                          ("espesor de losa", self.ts), ("ancho del tablero", t.get("ancho")),
                          ("canto de la viga", v["canto"]), ("alma de la viga", v["alma"])):
            self.positivo(nombre, x)
        if not self.vuelo >= 0:
            raise SinDatos("un voladizo que no sea negativo")
        self.viga, self.h_viga = v, v["canto"]
        self.h = self.h_viga + self.ts
        self.fc_viga = self.pedir("f'c de la viga", valor(self.dd, "fc_viga_MPa"))
        self.fc_losa = self.pedir("f'c de la losa", valor(self.dd, "fc_losa_MPa"))
        self.ep = self.pedir("Ep_MPa", valor(self.dd, "Ep_MPa"))
        self.fpu = self.pedir("fpu", valor(self.dd, "fpu_MPa") or self.par.get("fpu_MPa"))
        self.fpy = self.pedir("fpy", valor(self.dd, "fpy_MPa") or self.par.get("fpy_MPa"))
        self.fy = self.positivo("resistencia.fy_estribos_MPa", self.opc.get("fy_estribos_MPa"))
        self.ducto = self.positivo("resistencia.ducto_mm", self.opc.get("ducto_mm")) / 1000
        if self.ducto >= v["alma"]:
            raise SinDatos("un ducto más estrecho que el alma (resistencia.ducto_mm)")
        self.de = self.pedir("resistencia.de_m (viga exterior a cara del bordillo)", self.opc.get("de_m"))
        self.pedir("resistencia.fuente", self.opc.get("fuente"))
        for clave in ("cargas_DC", "cargas_DW"):
            self.pedir("resistencia.%s (lista de cargas del modelo; [] si no hay)" % clave, self.opc.get(clave))
        if valor(self.dd, "ductos_inyectados") is not True:
            raise SinDatos("ductos inyectados (las fórmulas para cordones no adheridos no están programadas)")
        mats = self.d.get("materiales", {})
        viga_mat, losa_mat = mats.get(v.get("material")) or {}, mats.get(t.get("material_losa")) or {}
        self.g_viga = self.positivo("peso del hormigón de la viga", viga_mat.get("peso"))
        self.g_losa = self.positivo("peso del hormigón de la losa", losa_mat.get("peso"))
        self.ec_viga = self.positivo("E de la viga", viga_mat.get("E"))
        self.ec_losa = self.positivo("E de la losa", losa_mat.get("E"))
        self.vehiculos = self.pedir("vehículos en el modelo", self.d.get("vehiculos") or None)
        if not any(p > 0 for veh in self.vehiculos for p in veh.get("ejes") or []):
            raise SinDatos("vehículos con ejes de peso mayor que cero (la carga viva leída es nula)")
        for veh in self.vehiculos:
            pesos, separaciones = veh.get("ejes") or [], veh.get("separaciones") or []
            if not (all(p > 0 for p in pesos) and len(separaciones) == max(len(pesos) - 1, 0)
                    and all(d > 0 for d in separaciones) and all(q >= 0 for q in veh.get("carril") or [])):
                raise SinDatos("el vehículo «%s» completo: ejes positivos y una separación menos que ejes"
                               % veh.get("nombre"))
        self.tendones = {"int": cables.utiles(self.d.get("tendones"), viga_interior(self.n_vigas)),
                         "ext": cables.utiles(self.d.get("tendones"), 1)}
        if not all(self.tendones.values()):
            raise SinDatos("tendones con trazado y un solo extremo de tesado en las vigas exterior e interior")
        self.extra = {"DC": self.cargas_por_viga("cargas_DC"), "DW": self.cargas_por_viga("cargas_DW")}

    def cargas_por_viga(self, clave: str) -> float:
        """kN/m por viga de las cargas nombradas, repartidas a partes iguales."""
        total = 0.0
        for nombre in self.opc.get(clave) or []:
            suyas = [c for c in self.d.get("cargas", []) if c.get("nombre") == nombre]
            if not suyas:
                raise SinDatos("la carga «%s» de resistencia.%s en el modelo" % (nombre, clave))
            for c in suyas:
                if c["desde"] > 1e-6 or c["hasta"] < self.luz - 1e-6:
                    raise SinDatos("la carga «%s» en toda la luz (las parciales no están programadas)" % nombre)
                ancho = c.get("ancho") if c.get("tipo") == "superficie" else 1.0
                if not (ancho or 0) > 0:
                    raise SinDatos("el ancho de la carga de superficie «%s»" % nombre)
                total += c["valor"] * ancho
        return total / self.n_vigas

    def ancho_tributario(self, tipo: str) -> float:
        return self.vuelo + self.sep / 2 if tipo == "ext" else self.sep

    def permanentes(self, tipo: str) -> dict:
        """kN/m: viga, losa, resto de DC y DW."""
        return {"viga": self.props["area"] * self.g_viga,
                "losa": self.ancho_tributario(tipo) * self.ts * self.g_losa,
                "resto": self.extra["DC"], "dw": self.extra["DW"]}

    # ---- carga viva ------------------------------------------------------
    def inercia_compuesta(self, ancho: float) -> tuple:
        """(y del centro, inercia) de la viga con su franja de losa, en hormigon de viga."""
        n = self.ec_losa / self.ec_viga
        a, y, i = self.props["area"], self.props["yb"], self.props["inercia"]
        al, yl = n * ancho * self.ts, self.h_viga + self.ts / 2
        yc = (a * y + al * yl) / (a + al)
        return yc, i + a * (y - yc) ** 2 + al * self.ts**2 / 12 + al * (yl - yc) ** 2

    def parte_del_hormigon(self, tipo: str) -> float:
        """Fraccion del momento que queda en el hormigon (la que exporta el modelo); el resto lo toman los cables.

        Con la seccion transformada, el cable recibe F = a·M·(y2 − yc)/I2 y su momento respecto al centro de
        la seccion sin cables (y) es F·(y − yc).
        """
        ancho, ts = self.ancho_tributario(tipo), self.tendones[tipo]
        y, i = self.inercia_compuesta(ancho)
        area = self.props["area"] + self.ec_losa / self.ec_viga * ancho * self.ts
        a = self.ep * 1000 / self.ec_viga * sum(t["area"] for t in ts)
        yc = cables.centro(ts, self.luz / 2, self.luz)
        y2 = (area * y + a * yc) / (area + a)
        i2 = i + area * (y - y2) ** 2 + a * (y2 - yc) ** 2
        return 1 - a * (y2 - yc) * (y - yc) / i2

    def carga_viva(self) -> dict:
        s, ts, luz = self.sep, self.ts, self.luz
        eg = self.h - ts / 2 - self.props["yb"]
        kg = self.ec_viga / self.ec_losa * (self.props["inercia"] + self.props["area"] * eg**2)
        formulas = reparto(s, luz, ts, kg, self.de)
        if not all(g > 0 for t in formulas.values() for par in t.values() for g in par):
            raise SinDatos("un reparto mayor que cero (revise resistencia.de_m)")
        fuera = [t for t, ok in (("separación 1.1–4.9 m", 1.1 <= s <= 4.9), ("losa 0.11–0.30 m", 0.11 <= ts <= 0.30),
                                 ("luz 6–73 m", 6 <= luz <= 73), ("4 vigas o más", self.n_vigas >= 4),
                                 ("de −0.30 a 1.70 m, viga exterior (Tabla 36)", -0.30 <= self.de <= 1.70))
                 if not ok]
        m_carril = envolvente_carril(self.vehiculos, luz / 2, luz)[0]
        caso, fuerzas, aviso = self.fuerzas_viva()
        modelo = [(int(g), f["M_max"] / m_carril) for g, f in sorted(fuerzas.items(), key=lambda kv: int(kv[0]))
                  if f.get("M_max") is not None]
        por_modelo = {}
        for tipo, g in (("int", viga_interior(self.n_vigas)), ("ext", 1)):
            leido = dict(modelo).get(g)
            if leido is not None:
                parte = self.parte_del_hormigon(tipo)
                por_modelo[tipo] = {"crudo": leido, "parte": parte, "g": leido / parte}
        return {"formulas": formulas, "fuera_de_rango": fuera, "kg": kg, "m_carril": m_carril,
                "caso_modelo": caso, "aviso_modelo": aviso, "modelo": modelo, "por_modelo": por_modelo}

    def fuerzas_viva(self) -> tuple:
        """(caso, fuerzas por viga, aviso). Con varios casos moviles hay que decir cual: no se adivina."""
        todas = self.d.get("resultados", {}).get("fuerzas_viga") or {}
        casos = self.mem.casos()
        pedido = casos.get("viva")
        if not pedido:
            moviles = [c["nombre"] for c in self.d.get("casos", [])
                       if c.get("tipo") == 9 and c["nombre"] != casos.get("fatiga")]
            if len(moviles) > 1:
                return None, {}, "hay varios casos de carga viva (%s): declare casos.viva" % ", ".join(moviles)
            pedido = moviles[0] if moviles else None
        return (pedido, todas[pedido], "") if pedido in todas else (None, {}, "")

    def g_momento(self, viva: dict, tipo: str, metodo: str):
        if metodo == "formula":
            return max(viva["formulas"][tipo]["m"])
        return viva["por_modelo"].get(tipo, {}).get("g")

    # ---- flexion ---------------------------------------------------------
    def capacidad(self, tipo: str) -> dict:
        """Momento nominal en el centro. El bloque de compresion usa el menor de los dos f'c."""
        ts_, ancho = self.tendones[tipo], self.ancho_tributario(tipo)
        aps = sum(t["area"] for t in ts_)
        yc = sum(t["area"] * cables.altura(t, self.luz / 2, self.luz) for t in ts_) / aps
        dp, fc = self.h - yc, min(self.fc_viga, self.fc_losa)
        k = self.opc.get("k_fps")
        k = 2 * (1.04 - self.fpy / self.fpu) if k is None else k
        if not (isinstance(k, (int, float)) and 0.25 <= k <= 0.50):
            raise SinDatos("un k de fps entre 0.25 y 0.50 (Tabla 47); revise k_fps, fpy y fpu")
        beta1 = max(0.65, 0.85 - 0.05 * max(0.0, fc - 28) / 7)

        def ancho_en(y):                                     # y desde la cara superior de la losa
            return ancho if y <= self.ts else ancho_viga(self.viga, self.h_viga - (y - self.ts))

        def bloque(a):
            corto = min(a, self.ts)
            area, mom = ancho * corto, ancho * corto**2 / 2
            if a > self.ts:
                extra = integrar(ancho_en, self.ts, a, 400)
                area, mom = area + extra[0], mom + extra[1]
            return area, mom

        def fps(c):
            return self.fpu * (1 - k * c / dp)

        lo, hi = 1e-4, dp
        for _ in range(60):
            c = (lo + hi) / 2
            if 0.85 * fc * bloque(beta1 * c)[0] > aps * fps(c):
                hi = c
            else:
                lo = c
        area, mom = bloque(beta1 * c)
        mn = 1000 * 0.85 * fc * (area * dp - mom)
        dt = self.h - min(cables.altura(t, self.luz / 2, self.luz) for t in ts_)
        et = 0.003 * (dt - c) / c
        fi = min(1.0, max(0.75, 0.75 + 0.25 * (et - 0.002) / 0.003))
        return {"aps": aps, "yc": yc, "dp": dp, "fc": fc, "beta1": beta1, "k": k, "c": c, "a": beta1 * c,
                "fps": fps(c), "mn": mn, "et": et, "fi": fi, "fimn": fi * mn}

    def flexion(self, viva: dict, tipo: str) -> dict:
        w, q = self.permanentes(tipo), self.luz**2 / 8
        m = {k: v * q for k, v in w.items()}
        dc = m["viga"] + m["losa"] + m["resto"]
        cap = self.capacidad(tipo)
        metodos = {}
        for metodo in ("formula", "modelo"):
            g = self.g_momento(viva, tipo, metodo)
            if g is None:
                continue
            ll = g * viva["m_carril"]
            mu = G_DC * dc + G_DW * m["dw"] + G_LL * ll
            metodos[metodo] = {"g": g, "ll": ll, "mu": mu, "uso": mu / cap["fimn"]}
        return {"w": w, "m": m, "dc": dc, "dw": m["dw"], "cap": cap, "metodos": metodos,
                "mu_iv": G_IV * (dc + m["dw"])}

    # ---- cortante --------------------------------------------------------
    def area_traccion(self) -> float:
        """Hormigon del lado traccionado: la viga por debajo de la mitad del canto compuesto."""
        return integrar(lambda y: ancho_viga(self.viga, y), 0.0, min(self.h / 2, self.h_viga))[0]

    def corte_en(self, x: float, tipo: str, gm: float, gv: float, viva: dict) -> dict:
        """Seccion a x del apoyo, tomando las fuerzas de los cables en el extremo mas alejado del gato."""
        luz, ts_, w = self.luz, self.tendones[tipo], self.permanentes(tipo)
        n = self.ep * 1000 / self.ec_viga
        k = cables.acortamiento(ts_, luz - x, luz, self.props, n)
        f = [cables.friccion(t, luz - x if t["tesado"] == "inicio" else x, luz) / (1 + k) for t in ts_]
        vp = sum(fi * math.sin(math.atan(cables.pendiente(t, x, luz))) for fi, t in zip(f, ts_))
        bajos = [t for t in ts_ if cables.altura(t, x, luz) < self.h / 2]
        if not bajos:
            raise SinDatos("algún tendón en la mitad inferior a %s m del apoyo" % num(x, 2))
        aps = sum(t["area"] for t in bajos)
        yb = sum(t["area"] * cables.altura(t, x, luz) for t in bajos) / aps
        dv = max(0.72 * self.h, 0.9 * (self.h - yb))
        dc, dw = w["viga"] + w["losa"] + w["resto"], w["dw"]
        m_carril, v_carril = envolvente_carril(self.vehiculos, x, luz)
        vu = (G_DC * dc + G_DW * dw) * (luz / 2 - x) + G_LL * gv * v_carril
        mu = (G_DC * dc + G_DW * dw) * x * (luz - x) / 2 + G_LL * gm * m_carril
        ap, ep_kpa, fpo = aps, self.ep * 1000, 0.7 * self.fpu * 1000
        fuerza = max(mu, abs(vu - vp) * dv) / dv + abs(vu - vp) - ap * fpo
        es = fuerza / (ep_kpa * ap)
        if es < 0:
            es = max(fuerza / (ep_kpa * ap + self.ec_viga * self.area_traccion()), -0.4e-3)
        es = min(es, 6e-3)
        beta, theta = 4.8 / (1 + 750 * es), 29 + 3500 * es
        bv = self.viga["alma"] - self.ducto / 4
        raiz = math.sqrt(self.fc_viga)
        vc = 0.083 * beta * raiz * 1000 * bv * dv
        vs = max(0.0, vu / FI_CORTE - vc - vp)
        av_req = vs * math.tan(math.radians(theta)) / (self.fy * 1000 * dv) * 1e6          # mm2/m
        av_min = 0.083 * raiz * bv / self.fy * 1e6
        tope = FI_CORTE * (0.25 * self.fc_viga * 1000 * bv * dv + vp)
        unit = abs(vu - FI_CORTE * vp) / (FI_CORTE * bv * dv) / 1000                      # MPa
        s_max = min(0.8 * dv, 0.6) if unit < 0.125 * self.fc_viga else min(0.4 * dv, 0.3)
        return {"x": x, "dv": dv, "vu": vu, "mu": mu, "vp": vp, "es": es, "beta": beta, "theta": theta,
                "vc": vc, "vs": vs, "av_req": av_req, "av_min": av_min, "av": max(av_req, av_min),
                "tope": tope, "s_max": s_max, "unit": unit / self.fc_viga, "alma_basta": vu <= tope, "bv": bv}

    def cortante(self, viva: dict, tipo: str, metodo: str) -> list:
        gm, gv = self.g_momento(viva, tipo, metodo), max(viva["formulas"][tipo]["v"])
        if gm is None:
            raise SinDatos("el reparto de momento del modelo (no hay caso de carga viva por viga)")
        x_crit = 0.72 * self.h
        for _ in range(3):                                   # la seccion critica esta a dv del apoyo
            x_crit = self.corte_en(x_crit, tipo, gm, gv, viva)["dv"]
        xs = [x_crit] + [f * self.luz for f in SECCIONES if f * self.luz > x_crit]
        return [self.corte_en(x, tipo, gm, gv, viva) for x in xs]

    # ---- todo ------------------------------------------------------------
    def calcular(self) -> dict:
        try:
            self.preparar()
            viva = self.carga_viva()
            metodo = valor(self.dd, "reparto_viva")
            flex = {t: self.flexion(viva, t) for t in ("int", "ext")}
            if metodo is None:
                raise SinDatos("reparto de carga viva (fórmula o modelo)")
            if any(metodo not in flex[t]["metodos"] for t in flex):
                raise SinDatos("el reparto del modelo (%s)"
                               % (viva["aviso_modelo"] or "no hay caso de carga viva por viga"))
            corte = {t: self.cortante(viva, t, metodo) for t in ("int", "ext")}
        except SinDatos as e:
            return {"motivo": "falta %s" % e}
        except (KeyError, TypeError, ZeroDivisionError) as e:
            return {"motivo": "faltan datos del modelo (%s: %s)" % (type(e).__name__, e)}
        usados = set(self.opc.get("cargas_DC") or []) | set(self.opc.get("cargas_DW") or [])
        fuera = sorted({c["nombre"] for c in self.d.get("cargas", []) if c["valor"] and c.get("nombre") not in usados})
        return {"motivo": None, "metodo": metodo, "viva": viva, "flexion": flex, "cortante": corte,
                "tributario": {t: self.ancho_tributario(t) for t in flex}, "cargas_fuera": fuera,
                "v_dv": envolvente_carril(self.vehiculos, corte["int"][0]["x"], self.luz)[1],
                "fy": self.fy, "ducto": self.ducto, "de": self.de, "fuente": self.opc["fuente"],
                "fpu": self.fpu, "fpy": self.fpy, "k_fps": flex["int"]["cap"]["k"]}
