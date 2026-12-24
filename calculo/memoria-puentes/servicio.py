"""Comprobaciones que completan los limites del modelo: perdidas diferidas, armadura minima, flecha y fatiga.

Parten de las tensiones finales del modelo y de una Resistencia ya preparada. Todo dato que no salga del
modelo es declarado, con su fuente; si falta, el apartado sale NO EVALUADO y dice cual.
"""
from __future__ import annotations

import math

import diferidas
import fatiga
from limites import Limites
from nucleo import CUMPLE, NO_CUMPLE, NO_EVALUADO, REVISAR, num, valor, viga_interior
from resistencia import G_DC, G_DW, G_LL, Resistencia, SinDatos, envolvente_carril, reparto

# armadura minima (Art. 271): gamma1 (fisuracion), gamma2 (pretensado), gamma3 (acero de pretensado)
GAMMA_1, GAMMA_2, GAMMA_3 = 1.6, 1.1, 1.0
COEF_FR = 0.62
MARGEN_MU = 1.33                # no esta impreso en el borrador; de AASHTO, de memoria
# flecha de sobrecarga (Art. 69 b)
FLECHA_CAMION, FLECHA_CAMION_CARRIL = 0.63, 0.16
PRESENCIA_UN_CARRIL = 1.20


def declarado(bloque: dict, clave: str, nombre: str):
    """El valor de un dato {"valor", "fuente"}; SinDatos si falta o esta sin decidir."""
    x = valor(bloque, clave)
    if x is None:
        raise SinDatos("%s.%s (sin decidir o sin declarar)" % (nombre, clave))
    return x


class Servicio:
    def __init__(self, memoria, archivo: dict):
        self.mem, self.cfg = memoria, memoria.cfg
        self.res = Resistencia(memoria, archivo)
        self.lim = Limites(memoria, archivo)
        self.por_id = {x.get("id"): x for x in archivo.get("limites") or []}

    def calcular(self) -> dict:
        try:
            self.res.preparar()
            self.vigas = {t: diferidas.Viga(self.res, t) for t in ("int", "ext")}
        except SinDatos as e:
            motivo = {"motivo": "falta %s" % e}
            return {k: motivo for k in ("diferidas", "armadura", "flecha", "fatiga")}
        except (KeyError, TypeError, ZeroDivisionError) as e:
            motivo = {"motivo": "faltan datos del modelo (%s: %s)" % (type(e).__name__, e)}
            return {k: motivo for k in ("diferidas", "armadura", "flecha", "fatiga")}
        perdidas = self._intentar(self.perdidas)
        return {"diferidas": perdidas, "armadura": self._intentar(self.armadura, perdidas),
                "flecha": self._intentar(self.flecha), "fatiga": self._intentar(self.fatiga, perdidas)}

    def _intentar(self, paso, *args) -> dict:
        try:
            return {"motivo": None, **paso(*args)}
        except SinDatos as e:
            return {"motivo": "falta %s" % e}
        except (KeyError, TypeError, IndexError, ZeroDivisionError, ArithmeticError, ValueError) as e:
            return {"motivo": "faltan datos (%s: %s)" % (type(e).__name__, e)}

    def tipo(self, viga: int) -> str:
        return "ext" if viga in (1, self.res.n_vigas) else "int"

    def estado(self, viga: int) -> tuple:
        """(fondo, arriba, losa) finales del caso por etapas, en MPa."""
        etapas = self.mem.caso_por_etapas()
        x = [self.mem.serie(etapas, viga, p, "compresion") for p in ("viga_inf", "viga_sup", "losa_sup")]
        if etapas is None or None in x:
            raise SinDatos("las tensiones finales del caso por etapas en la viga %d" % viga)
        return tuple(v / 1000 for v in x)

    # ---- perdidas diferidas ----------------------------------------------
    def supuestos(self) -> dict:
        b = self.cfg.get("diferidas") or {}
        s = {k: declarado(b, k, "diferidas") for k in ("humedad_pct", "t_tesado_dias", "t_losa_dias",
                                                       "t_final_dias", "k_e")}
        if not s["t_tesado_dias"] < s["t_losa_dias"] < s["t_final_dias"]:
            raise SinDatos("diferidas: edades en orden (tesado < losa < final)")
        if not s["humedad_pct"] <= 100:
            raise SinDatos("diferidas.humedad_pct entre 0 y 100")
        fci = valor(self.mem.entradas, "fci_MPa")
        if fci is not None and fci > self.res.fc_viga:
            raise SinDatos("un f'ci que no pase del f'c de la viga")
        if fci is None:
            relacion = declarado(b, "fci_sobre_fc", "diferidas")
            s["fci"], s["fci_de"] = relacion * self.res.fc_viga, "%s·f'c (%s)" % (num(relacion, 2),
                                                                              b["fci_sobre_fc"]["fuente"])
        else:
            s["fci"], s["fci_de"] = fci, self.mem.entradas["fci_MPa"]["fuente"]
        s["fuentes"] = {k: b[k]["fuente"] for k in ("humedad_pct", "t_tesado_dias", "t_losa_dias", "t_final_dias",
                                                    "k_e")}
        return s

    def perdidas(self) -> dict:
        s = self.supuestos()
        por_tipo = {}
        for t, v in self.vigas.items():
            r = diferidas.refinado(v, s["fci"], self.res.fc_losa, s["k_e"], s["humedad_pct"], s["t_tesado_dias"],
                                   s["t_losa_dias"], s["t_final_dias"])
            aprox = diferidas.aproximado(v.p_friccion / v.aps / 1000, v.aps, v.area, s["fci"], s["humedad_pct"])
            por_tipo[t] = {"r": r, "aprox": aprox, "fpe": v.p / v.aps / 1000}
        return {"supuestos": s, "tipos": por_tipo, "vigas": self.tensiones_con_perdidas(por_tipo),
                "faltan": self.vigas_sin_datos()}

    def vigas_sin_datos(self) -> list:
        presentes = set(self.lim.vigas())
        return sorted(set(range(1, viga_interior(self.res.n_vigas) + 1)) - presentes)

    def cambios_de(self, p: dict) -> dict:
        """{metodo: (perdida en la viga sola, perdida en la compuesta)} en MPa."""
        r = p["r"]
        return {"sin": (0.0, 0.0), "literal": (0.0, r["literal"]), "refinado": (r["id"], r["df"]),
                "aproximado": (r["id"], p["aprox"] - r["id"])}

    def juzgar(self, ident: str, punto: str, mpa: float) -> tuple:
        """(limite en MPa con signo o None, veredicto)."""
        lim = self.por_id.get(ident)
        if lim is None:
            return None, NO_EVALUADO
        admisible, _ = self.lim.admisible(lim, punto)
        if admisible is None:
            return None, NO_EVALUADO
        traccion = lim["sentido"] == "traccion"
        limite = admisible if traccion else -admisible
        return limite, CUMPLE if (mpa <= limite + 1e-3 if traccion else mpa >= limite - 1e-3) else NO_CUMPLE

    def punto_juzgado(self, ident: str, punto: str, mpa, de_losa: float) -> dict:
        """Juzga sin y con la tension directa de la retraccion de la losa; si solo falla con ella, REVISAR."""
        if mpa is None:
            return {"mpa": None, "con_losa": None, "limite": None, "veredicto": NO_EVALUADO}
        limite, veredicto = self.juzgar(ident, punto, mpa)
        if veredicto == CUMPLE and self.juzgar(ident, punto, mpa + de_losa)[1] == NO_CUMPLE:
            veredicto = REVISAR
        return {"mpa": mpa, "con_losa": mpa + de_losa, "limite": limite, "veredicto": veredicto}

    def traccion_que_toca(self) -> str:
        """Id del limite de traccion en servicio que corresponde; '' si no se puede elegir."""
        iny, exp = valor(self.mem.entradas, "ductos_inyectados"), valor(self.mem.entradas, "exposicion")
        if iny is False:
            return "S-T3"
        return "" if iny is None or exp is None else {"moderada": "S-T1", "severa": "S-T2"}[exp]

    def tensiones_con_perdidas(self, por_tipo: dict) -> list:
        casos, st = self.mem.casos(), self.traccion_que_toca()
        salida = []
        for viga in self.lim.vigas():
            t = self.tipo(viga)
            v = self.vigas[t]
            inferior, superior, _ = self.estado(viga)
            s3 = self.mem.serie(casos["servicio_III"], viga, "viga_inf", "traccion")
            s1 = self.mem.serie(casos["servicio_I"], viga, "viga_sup", "compresion")
            fila = {"viga": viga, "tipo": t, "st": st, "metodos": {}}
            for metodo, (id_, df) in self.cambios_de(por_tipo[t]).items():
                abajo, arriba = v.cambio(id_, df, 0.0), v.cambio(id_, df, v.h_viga)
                puntos = {"S-T": (st, "viga_inf", None if s3 is None else s3 / 1000 + abajo),
                          "S-C1 fondo": ("S-C1", "viga_inf", inferior + abajo),
                          "S-C1 arriba": ("S-C1", "viga_sup", superior + arriba),
                          "S-C2 arriba": ("S-C2", "viga_sup", None if s1 is None else s1 / 1000 + arriba)}
                n_losa = por_tipo[t]["r"]["n_losa"] if metodo in ("literal", "refinado") else 0.0
                fila["metodos"][metodo] = {
                    nombre: self.punto_juzgado(ident, punto, x, v.retraccion_losa(
                        n_losa, 0.0 if punto == "viga_inf" else v.h_viga)) for nombre, (ident, punto, x)
                    in puntos.items()}
            salida.append(fila)
        if not salida:
            raise SinDatos("tensiones por viga en el modelo")
        return salida

    # ---- armadura minima ---------------------------------------------------
    def fuera_de_rango(self) -> list:
        return self.res.carga_viva()["fuera_de_rango"]

    def momento_ultimo(self, tipo: str):
        metodo = valor(self.mem.entradas, "reparto_viva")
        if metodo is None:
            return None
        viva = self.res.carga_viva()
        g = self.res.g_momento(viva, tipo, metodo)
        if g is None:
            return None
        v = self.vigas[tipo]
        return (G_DC * v.momento("viga", "losa", "resto") + G_DW * v.momento("dw")
                + G_LL * g * viva["m_carril"])

    def armadura(self, perdidas: dict) -> dict:
        con_perdidas = not perdidas["motivo"]
        fr = COEF_FR * math.sqrt(self.res.fc_viga) * 1000                                   # kPa
        tipos = {}
        for t, v in self.vigas.items():
            perdida = perdidas["tipos"][t]["r"]["total"] if con_perdidas else 0.0
            p = v.p - perdida * 1000 * v.aps
            fcpe = p / v.area + p * v.e * v.yb / v.inercia
            sc, snc = v.ik / v.yk, v.inercia / v.yb
            mdnc = v.momento("viga", "losa")
            mcr = GAMMA_3 * ((GAMMA_1 * fr + GAMMA_2 * fcpe) * sc - mdnc * (sc / snc - 1))
            mu, fimn = self.momento_ultimo(t), self.res.capacidad(t)["fimn"]
            pedido = mcr if mu is None else min(mcr, MARGEN_MU * mu)
            veredicto = CUMPLE if fimn >= pedido else NO_EVALUADO if mu is None else NO_CUMPLE
            if veredicto == CUMPLE and fimn < mcr and self.fuera_de_rango():
                veredicto = REVISAR                     # solo cumple por Mu, y su reparto esta fuera de rango
            tipos[t] = {"fcpe": fcpe / 1000, "mcr": mcr, "mu133": None if mu is None else MARGEN_MU * mu,
                        "fimn": fimn, "veredicto": veredicto}
        return {"con_perdidas": con_perdidas, "fr": fr / 1000, "tipos": tipos}

    # ---- flecha de sobrecarga -------------------------------------------
    def flecha(self) -> dict:
        b = self.cfg.get("flecha") or {}
        carriles, presencia, divisor = (declarado(b, k, "flecha") for k in
                                        ("carriles", "presencia_multiple", "divisor"))
        res = self.res
        ancho = self.mem.tablero.get("ancho")
        if not ancho:
            raise SinDatos("el ancho del tablero")
        inercia = res.inercia_compuesta(ancho / res.n_vigas)[1]
        ei, luz = res.ec_viga * inercia, res.luz                                      # kN·m2
        camion = max(flecha_camion(veh, luz, ei) for veh in res.vehiculos)
        q = max((c for veh in res.vehiculos for c in veh.get("carril") or []), default=0.0)
        carril = 5 * q * luz ** 4 / (384 * ei)
        g = carriles * presencia / res.n_vigas
        solo = g * FLECHA_CAMION * camion
        mixta = g * (FLECHA_CAMION_CARRIL * camion + FLECHA_CAMION * carril)
        limite = luz / divisor
        return {"g": g, "ei": ei, "camion": camion, "carril": carril, "a": solo, "b": mixta, "limite": limite,
                "divisor": divisor, "veredicto": CUMPLE if max(solo, mixta) <= limite else NO_CUMPLE,
                "fuentes": {k: b[k]["fuente"] for k in ("carriles", "presencia_multiple", "divisor")}}

    # ---- fatiga --------------------------------------------------------------
    def carril_de_fatiga(self, tipo: str) -> float:
        res = self.res
        eg = res.h - res.ts / 2 - res.props["yb"]
        kg = res.ec_viga / res.ec_losa * (res.props["inercia"] + res.props["area"] * eg ** 2)
        g = reparto(res.sep, res.luz, res.ts, kg, res.de)[tipo]["m"][0] / PRESENCIA_UN_CARRIL
        if not g > 0:
            raise SinDatos("un reparto de fatiga mayor que cero (revise resistencia.de_m)")
        return g

    def fatiga(self, perdidas: dict) -> dict:
        b = self.cfg.get("fatiga") or {}
        camiones = b.get("camiones")
        if not camiones:
            raise SinDatos("fatiga.camiones (ejes, separaciones y fuente de cada camión de fatiga)")
        impacto, umbral, coef_fisura = (declarado(b, k, "fatiga") for k in
                                        ("impacto_pct", "umbral_acero_MPa", "coef_fisura"))
        coef_fc = (self.por_id.get("F-C") or {}).get("coeficiente")
        if coef_fc is None:
            raise SinDatos("el límite F-C en el archivo de límites")
        if perdidas["motivo"]:
            raise SinDatos("las pérdidas diferidas, sin las que el estado permanente no vale (%s)"
                           % perdidas["motivo"].replace("falta ", ""))
        datos = {"fc_viga": self.res.fc_viga, "fc_losa": self.res.fc_losa, "coef_fc": coef_fc, "impacto": impacto,
                 "umbral": umbral, "coef_fisura": coef_fisura}
        filas, rango = [], self.fuera_de_rango()
        for tipo, v in self.vigas.items():
            vigas = [x for x in self.lim.vigas() if self.tipo(x) == tipo]
            if not vigas:
                raise SinDatos("tensiones de una viga %s" % ("exterior" if tipo == "ext" else "interior"))
            r = perdidas["tipos"][tipo]["r"]
            estados = {}
            for x in vigas:
                inferior, superior, losa = self.estado(x)
                estados[x] = (inferior + v.cambio(r["id"], r["df"], 0.0),
                              superior + v.cambio(r["id"], r["df"], v.h_viga), losa)
            g = self.carril_de_fatiga(tipo)
            for camion in camiones:
                comun = {"tipo": tipo, "camion": camion["nombre"], "g": g}
                todas = []
                for x, estado in estados.items():
                    a = self.res, self.res.tendones[tipo]
                    sin = fatiga.comprobar(v, a[0].viga, a[1], estado, g, camion, datos)
                    con_losa = fatiga.comprobar(v, a[0].viga, a[1], (
                        estado[0] + v.retraccion_losa(r["n_losa"], 0.0),
                        estado[1] + v.retraccion_losa(r["n_losa"], v.h_viga), estado[2]), g, camion, datos)
                    todas.append((x, sin, con_losa))
                filas.append({**comun, **peor_de(todas, rango)})
        return {"filas": filas, "camiones": camiones, "umbral": umbral, "impacto": impacto, "coef_fc": coef_fc,
                "faltan": self.vigas_sin_datos(),
                "fuentes": {k: b[k]["fuente"] for k in ("impacto_pct", "umbral_acero_MPa", "coef_fisura")}}


def peor_de(todas: list, fuera_de_rango: list) -> dict:
    """De [(viga, sin retraccion de losa, con ella)], cada veredicto se toma de la viga que peor queda en el.

    NO CUMPLE si falla sin la retraccion de la losa; REVISAR si solo falla con ella o el reparto esta fuera
    de rango.
    """
    rango = max(todas, key=lambda t: max(t[1]["rango"], t[2]["rango"]))
    arriba = min(todas, key=lambda t: min(t[1]["arriba"], t[2]["arriba"]))
    losa = min(todas, key=lambda t: t[1]["losa"])
    fila = {**rango[1], "viga": rango[0], "rango": max(rango[1]["rango"], rango[2]["rango"]),
            "arriba": min(arriba[1]["arriba"], arriba[2]["arriba"]), "losa": losa[1]["losa"],
            "fondo": max(rango[1]["fondo"], rango[2]["fondo"]),
            "agrietada": rango[1]["agrietada"] or rango[2]["agrietada"]}
    for clave in ("compresion", "acero"):
        if any(t[1][clave] == NO_CUMPLE for t in todas):
            fila[clave] = NO_CUMPLE
        elif fuera_de_rango or any(t[2][clave] == NO_CUMPLE for t in todas):
            fila[clave] = REVISAR
        else:
            fila[clave] = CUMPLE
    return fila


def flecha_camion(vehiculo: dict, luz: float, ei: float, paso: float = 0.05) -> float:
    """Mayor flecha en el centro (m) con el vehiculo sobre una viga de rigidez ei."""
    pesos, separaciones = vehiculo.get("ejes") or [], vehiculo.get("separaciones") or []
    posiciones = [0.0]
    for d in separaciones[:max(len(pesos) - 1, 0)]:
        posiciones.append(posiciones[-1] + d)
    ejes = list(zip(posiciones, pesos))
    largo = posiciones[-1]
    mejor = 0.0
    for i in range(int((luz + largo) / paso) + 1):
        x0 = i * paso - largo
        total = 0.0
        for d, p in ejes:
            z = x0 + d
            if 0 <= z <= luz:
                a = min(z, luz - z)
                total += p * a * (3 * luz ** 2 - 4 * a ** 2) / (48 * ei)
        mejor = max(mejor, total)
    return mejor


def resumen(serv: dict) -> list:
    """[(apartado, texto, todo bien)] para el resumen y las alternativas."""
    salida = []
    p = serv["diferidas"]
    if p["motivo"]:
        salida.append(("Con pérdidas diferidas", "no calculadas: %s" % p["motivo"], False))
    else:
        partes, bien = ["%s MPa interior, %s exterior" % tuple(num(p["tipos"][t]["r"]["total"], 0)
                                                               for t in ("int", "ext"))], True
        for nombre in ("S-T", "S-C1 fondo", "S-C1 arriba", "S-C2 arriba"):
            malas = [f["viga"] for f in p["vigas"] if f["metodos"]["refinado"][nombre]["veredicto"] == NO_CUMPLE]
            sin = [f["viga"] for f in p["vigas"] if f["metodos"]["refinado"][nombre]["veredicto"] == NO_EVALUADO]
            revisar = [f["viga"] for f in p["vigas"] if f["metodos"]["refinado"][nombre]["veredicto"] == REVISAR]
            etiqueta = (p["vigas"][0]["st"] or "S-T") if nombre == "S-T" else nombre
            if malas:
                partes.append("%s NO CUMPLE en viga(s) %s" % (etiqueta, ", ".join(map(str, malas))))
            if revisar:
                partes.append("%s REVISAR en viga(s) %s" % (etiqueta, ", ".join(map(str, revisar))))
            if sin:
                partes.append("%s sin evaluar en viga(s) %s" % (etiqueta, ", ".join(map(str, sin))))
            bien = bien and not malas and not sin and not revisar
        if p["faltan"]:
            partes.append("sin datos de las vigas " + ", ".join(map(str, p["faltan"])))
            bien = False
        salida.append(("Con pérdidas diferidas", "; ".join(partes), bien))
    a = serv["armadura"]
    if a["motivo"]:
        salida.append(("Armadura mínima", "no calculada: %s" % a["motivo"], False))
    else:
        salida.append(("Armadura mínima", "; ".join("%s %s" % ({"int": "interior", "ext": "exterior"}[t],
                                                               x["veredicto"]) for t, x in a["tipos"].items()),
                       all(x["veredicto"] == CUMPLE for x in a["tipos"].values())))
    f = serv["flecha"]
    salida.append(("Flecha de sobrecarga", "no calculada: %s" % f["motivo"], False) if f["motivo"] else
                  ("Flecha de sobrecarga", "%s (%s mm; límite %s)" % (f["veredicto"], num(1000 * max(f["a"], f["b"]), 1),
                                                                      num(1000 * f["limite"], 0)),
                   f["veredicto"] == CUMPLE))
    t = serv["fatiga"]
    if t["motivo"]:
        salida.append(("Fatiga", "no calculada: %s" % t["motivo"], False))
    else:
        partes, bien = [], True
        for camion in t["camiones"]:
            suyas = [x for x in t["filas"] if x["camion"] == camion["nombre"]]
            malas = sorted({"%s %s" % (que, {"int": "interior", "ext": "exterior"}[x["tipo"]]) for x in suyas
                            for que, clave in (("compresión", "compresion"), ("cordón", "acero"))
                            if x[clave] == NO_CUMPLE})
            dudosas = any(REVISAR in (x["compresion"], x["acero"]) for x in suyas)
            partes.append("%s: %s" % (camion["nombre"], "NO CUMPLE " + ", ".join(malas) if malas else
                                      REVISAR if dudosas else CUMPLE))
            bien = bien and not malas and not dudosas
        if t["faltan"]:
            partes.append("sin datos de las vigas " + ", ".join(map(str, t["faltan"])))
            bien = False
        salida.append(("Fatiga", "; ".join(partes), bien))
    return salida
