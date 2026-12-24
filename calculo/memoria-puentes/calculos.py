"""Comprobaciones de la memoria: calculo a mano desde los datos de entrada, contrastado con el modelo.

Sin CSiBridge ni red. Unidades kN, m; tensiones en kPa (negativo = compresion).
Cada comprobacion lleva formula, sustitucion, esperado, leido y veredicto. Lo que no se puede calcular
queda en `pendientes` con su motivo: nunca se rellena con un valor supuesto.
"""
from __future__ import annotations

import cables
import entradas as entradas_diseno
from limites import Limites, cambios, validar_archivo
from nucleo import (COINCIDE, CUMPLE, NO_CUMPLE, NO_EVALUADO, REVISAR, num, propiedades_viga_i, valor,
                    viga_interior)
from resistencia import Resistencia
from servicio import Servicio

__all__ = ["COINCIDE", "CUMPLE", "NO_CUMPLE", "REVISAR", "Memoria", "num", "propiedades_viga_i"]

CASOS_DEFECTO = {"servicio_I": "SERVICIO-I", "servicio_III": "SERVICIO-III", "fatiga": None, "viva": None}


class Memoria:
    def __init__(self, datos: dict, cfg: dict, archivo_limites: dict | None = None):
        self.d, self.cfg = datos, cfg
        self.entradas = entradas_diseno.validar(cfg.get("datos_diseno"))
        entradas_diseno.validar_config(cfg)
        rotos = entradas_diseno.no_finitos(datos)
        if rotos:
            raise entradas_diseno.EntradaIncompleta("los datos leídos traen NaN o infinito en: " + ", ".join(rotos[:5]))
        if archivo_limites is not None:
            validar_archivo(archivo_limites)
        self.archivo = archivo_limites or {}
        self.comprobaciones: list[dict] = []   # modelo contra calculo a mano
        self.limites: list[dict] = []          # limites de tension evaluados
        self.minimos: list[dict] = []          # f'c declarado contra el minimo del archivo
        self.alternativas: list[dict] = []     # que cambia con otros datos de diseno
        self.resistencia: dict = {}
        self.servicio: dict = {k: {"motivo": "no se llegó a calcular"}            # perdidas diferidas, armadura
                               for k in ("diferidas", "armadura", "flecha", "fatiga")}    # minima, flecha y fatiga
        self.pretensado: dict = {}
        self.pendientes: list[str] = list(datos.get("no_leido", []))
        p = datos.get("puente") or {}
        self.tablero, self.viga = p.get("tablero") or {}, p.get("viga") or {}
        luces = p.get("luces") or []
        self.L = luces[0] if len(luces) == 1 else None
        if len(luces) > 1:
            self.pendientes.append("Puente de %d luces: las formulas de luz simple no se aplican." % len(luces))
        self.props = None
        try:
            self.props = propiedades_viga_i(self.viga)
        except KeyError:
            self.pendientes.append("Seccion de viga sin geometria de viga I: no se calcula a mano.")

    # ---- utilidades -------------------------------------------------------
    def casos(self) -> dict:
        return {**CASOS_DEFECTO, **(self.cfg.get("casos") or {})}

    def peso(self, material: str):
        return (self.d.get("materiales", {}).get(material) or {}).get("peso")

    def compara(self, grupo, que, formula, sustitucion, esperado, leido, unidad, tol=None):
        tol = tol if tol is not None else self.cfg.get("tolerancia_pct", 1.0)
        dif = None if not esperado else 100 * (leido / esperado - 1)
        self.comprobaciones.append(dict(
            grupo=grupo, que=que, formula=formula, sustitucion=sustitucion, esperado=esperado, leido=leido,
            unidad=unidad, tol=tol, dif=dif,
            veredicto=COINCIDE if dif is not None and abs(dif) <= tol else REVISAR))

    def tension(self, caso: str, viga: int, punto: str) -> dict | None:
        return (((self.d.get("resultados", {}).get("tensiones") or {}).get(caso) or {}).get(str(viga)) or {}).get(punto)

    def materiales_sin_peso(self) -> list:
        """Materiales de viga o losa sin peso mayor que cero: no consta que las tensiones lleven su peso propio."""
        nombres = (self.viga.get("material"), self.tablero.get("material_losa"))
        return sorted({n for n in nombres if n and not (self.peso(n) or 0) > 0})

    def etapas_esperadas(self) -> int:
        """Cuantas etapas debe traer cada serie del caso por etapas."""
        caso = self.caso_por_etapas()
        nombres = next((c.get("etapas") for c in self.d.get("casos", []) if c["nombre"] == caso), None) or []
        por_viga = ((self.d.get("resultados", {}).get("tensiones") or {}).get(caso) or {}).values()
        largos = [len(s.get("por_paso") or []) for puntos in por_viga for s in puntos.values()]
        return max([len(nombres)] + largos)

    def serie(self, caso: str, viga: int, punto: str, sentido: str, indice=None):
        """Tension en la etapa `indice` (None = la final). None si no esta o si la serie viene incompleta."""
        s = self.tension(caso, viga, punto) if caso else None
        if not s:
            return None
        serie = s.get(("max" if sentido == "traccion" else "min") + "_por_paso") or s.get("por_paso")
        if not serie:
            return s.get("max" if sentido == "traccion" else "min") if indice is None else None
        if indice is None:
            if self.serie_incompleta(caso, serie):
                return None
            indice = len(serie) - 1
        return serie[indice] if indice < len(serie) else None

    def serie_incompleta(self, caso: str, serie: list) -> bool:
        """Un caso sin etapas puede traer un solo valor; el caso por etapas, no."""
        n = self.etapas_esperadas()
        return len(serie) < n and (caso == self.caso_por_etapas() or len(serie) > 1)

    def caso_por_etapas(self):
        for c in self.d.get("casos", []):
            if c.get("por_etapas") and c["nombre"] in (self.d.get("resultados", {}).get("tensiones") or {}):
                return c["nombre"]
        return None

    def paso_transferencia(self, caso: str, viga: int):
        """Primer paso en que el corte tiene axil de pretensado. Se puede fijar en la configuracion."""
        dado = self.cfg.get("paso_transferencia")
        f = (((self.d.get("resultados", {}).get("fuerzas_viga") or {}).get(caso) or {}).get(str(viga)) or {})
        ns = f.get("N_por_paso") or []
        if dado:
            return dado - 1 if ns and dado <= len(ns) else None
        for i, n in enumerate(ns):
            if abs(n) > 100.0:
                return i
        return None

    def patrones_en_etapas(self) -> tuple:
        """(patrones del caso por etapas, de donde se saben) o (None, '')."""
        caso = self.caso_por_etapas()
        for c in self.d.get("casos", []):
            if c["nombre"] == caso and c.get("patrones"):
                return set(c["patrones"]), "leído del modelo"
        dado = self.cfg.get("patrones_en_etapas")
        if dado and dado.get("valor") and dado.get("fuente"):
            return set(dado["valor"]), dado["fuente"]
        return None, ""

    def y_tablero(self):
        """Centro de gravedad de la seccion compuesta de todo el tablero, desde el fondo de la viga."""
        t, mats = self.tablero, self.d.get("materiales", {})
        ev = (mats.get(self.viga.get("material")) or {}).get("E")
        el = (mats.get(t.get("material_losa")) or {}).get("E")
        if not (self.props and ev and el):
            return None
        vigas, losa = t["vigas"] * self.props["area"], el / ev * t["ancho"] * t["losa"]
        return (vigas * self.props["yb"] + losa * (self.viga["canto"] + t["losa"] / 2)) / (vigas + losa)

    # ---- comprobaciones ---------------------------------------------------
    def calcular(self) -> "Memoria":
        for paso in (self._seccion, self._peso_propio, self._cargas, self._etapa_viga_sola,
                     self._pretensado, self._limites_tension, self._minimo_fc, self._resistencia,
                     self._servicio, self._supuestos):
            try:
                paso()
            except (KeyError, TypeError, IndexError, ZeroDivisionError) as e:
                self.pendientes.append("%s: faltan datos (%s: %s)." % (paso.__name__.strip("_"),
                                                                       type(e).__name__, e))
        self._alternativas()
        return self

    def _seccion(self):
        if not self.props:
            return
        p, v = self.props, self.viga
        self.compara("Sección", "Área de la viga", "A = Σ Aᵢ",
                     " + ".join(num(a, 4) for _, a, _, _ in p["partes"]) + " = %s m²" % num(p["area"], 4),
                     p["area"], v["A_modelo"], "m²", 0.1)
        self.compara("Sección", "Inercia de la viga", "I = Σ (Iᵢ + Aᵢ (yᵢ − yb)²)",
                     "yb = Σ Aᵢ yᵢ / A = %s m; I = %s m⁴" % (num(p["yb"], 4), num(p["inercia"], 6)),
                     p["inercia"], v["I_modelo"], "m⁴", 0.1)

    def _peso_propio(self):
        if not (self.L and self.props):
            return
        t, v = self.tablero, self.viga
        caso = self.cfg.get("caso_peso_propio", "DEAD")
        leido = self.d["resultados"]["reacciones_base"].get(caso)
        gv, gl = self.peso(v["material"]), self.peso(t["material_losa"])
        if leido is None or not gv or not gl:
            self.pendientes.append("Peso propio: falta la reacción del caso %s o el peso de los materiales." % caso)
            return
        area_v, area_l = t["vigas"] * self.props["area"], t["ancho"] * t["losa"]
        self.compara("Cargas", "Reacción total por peso propio (%s)" % caso, "R = (n·Av·γv + B·t·γl)·L",
                     "(%d × %s × %s + %s × %s × %s) × %s" % (t["vigas"], num(self.props["area"], 4), num(gv, 2),
                                                            num(t["ancho"], 2), num(t["losa"], 3), num(gl, 2),
                                                            num(self.L, 2)),
                     (area_v * gv + area_l * gl) * self.L, leido, "kN")

    def _cargas(self):
        por_patron: dict = {}
        sin_ancho = {c["patron"] for c in self.d.get("cargas", [])
                     if c["valor"] and c["tipo"] == "superficie" and not (c.get("ancho") or 0) > 0}
        for patron in sorted(sin_ancho):
            self.pendientes.append("Carga «%s»: hay una superficie sin ancho; su reacción no se contrasta." % patron)
        for c in self.d.get("cargas", []):
            if c["valor"] and c["patron"] not in sin_ancho:
                por_patron.setdefault(c["patron"], []).append(c)
        for patron, cargas in por_patron.items():
            leido = self.d["resultados"]["reacciones_base"].get(patron)
            if leido is None:
                self.pendientes.append("Carga «%s»: no hay un caso analizado con su nombre; su reacción no se contrasta." % patron)
                continue
            total, partes = 0.0, []
            for c in cargas:
                largo = c["hasta"] - c["desde"]
                ancho = c.get("ancho", 1.0)
                total += c["valor"] * ancho * largo
                partes.append("%s × %s × %s" % (num(c["valor"], 3), num(ancho, 2), num(largo, 2))
                              if c["tipo"] == "superficie" else "%s × %s" % (num(c["valor"], 3), num(largo, 2)))
            self.compara("Cargas", "Reacción total del patrón «%s»" % patron, "R = Σ qᵢ·bᵢ·lᵢ",
                         " + ".join(partes), total, leido, "kN")

    def _etapa_viga_sola(self):
        caso = self.caso_por_etapas()
        if not (caso and self.L and self.props):
            return
        p = self.props
        g = self.peso(self.viga["material"])
        viga = viga_interior(self.tablero["vigas"])
        s = self.tension(caso, viga, "viga_inf")
        if not (g and s and s.get("por_paso")):
            self.pendientes.append("Etapa de viga sola: sin tensión leída por paso.")
            return
        w = p["area"] * g
        m = w * self.L**2 / 8
        self.compara("Etapas", "Fondo de la viga %d, viga sola (etapa 1)" % viga, "σ = (w·L²/8)·yb / I",
                     "w = %s kN/m; M = %s kN·m; σ = %s × %s / %s" % (num(w, 2), num(m), num(m), num(p["yb"], 4),
                                                                    num(p["inercia"], 6)),
                     m * p["yb"] / p["inercia"], s["por_paso"][0], "kPa")

    def _pretensado(self):
        caso, tendones = self.caso_por_etapas(), self.d.get("tendones") or []
        if not tendones:
            return
        if not (self.L and self.props):
            self.pendientes.append("Pretensado: fórmulas solo para una luz con viga I.")
            return
        viga = viga_interior(self.tablero["vigas"])
        suyos = cables.utiles(tendones, viga)
        if not suyos:
            self.pendientes.append("Pretensado: la viga %d no tiene tendones con trazado y un solo extremo de "
                                   "tesado; la fricción no se calcula." % viga)
            return
        p, L = self.props, self.L
        total = sum(cables.friccion(t, L / 2, L) for t in suyos)
        yc = cables.centro(suyos, L / 2, L)
        self.pretensado = {"viga": viga, "P_friccion": total, "y": yc, "e": p["yb"] - yc, "cables": len(suyos)}
        paso = self.paso_transferencia(caso, viga) if caso else None
        if paso is None:
            self.pendientes.append("Pretensado: no se identificó la etapa de tesado en el modelo.")
            return
        n = abs(self.d["resultados"]["fuerzas_viga"][caso][str(viga)]["N_por_paso"][paso])
        self.pretensado.update(P_modelo=n, paso=paso + 1, menos_pct=100 * (1 - n / total),
                               mas_pct=100 * (total / n - 1))
        ep = valor(self.entradas, "Ep_MPa")
        ec = (self.d.get("materiales", {}).get(self.viga["material"]) or {}).get("E")
        if ep and ec:
            k = cables.acortamiento(suyos, L / 2, L, p, ep * 1000 / ec)
            self.pretensado.update(k=k, P_propia=total / (1 + k))
        s = self.tension(caso, viga, "viga_inf")
        g = self.peso(self.viga["material"])
        if s and s.get("por_paso") and g:
            e = self.pretensado["e"]
            m = p["area"] * g * L**2 / 8
            calc = -n / p["area"] - n * e * p["yb"] / p["inercia"] + m * p["yb"] / p["inercia"]
            self.compara("Etapas", "Fondo de la viga %d tras el tesado (etapa %d)" % (viga, paso + 1),
                         "σ = −P/A − P·e·yb/I + M·yb/I",
                         "P = %s kN (del modelo); e = %s m; M = %s kN·m" % (num(n), num(e, 4), num(m)),
                         calc, s["por_paso"][paso], "kPa", self.cfg.get("tolerancia_tension_pct", 3.0))

    def _limites_tension(self):
        if not self.archivo.get("limites"):
            self.pendientes.append("No se dio un archivo de límites de tensión (limites_archivo): ninguna "
                                   "comprobación de cumple / no cumple.")
            return
        self.limites = Limites(self, self.archivo).evaluar()
        dados = {lim.get("id") for lim in self.archivo["limites"]}
        ausentes = [f["id"] for f in self.limites if f["id"] not in dados and f["veredicto"] == NO_EVALUADO]
        if ausentes:
            self.pendientes.append("El archivo de límites no trae %s: esas comprobaciones no se hicieron."
                                   % ", ".join(ausentes))

    def _minimo_fc(self):
        if not self.archivo:
            return                              # ya queda anotado que no hay archivo de limites
        regla = self.archivo.get("minimo_fc") or {}
        minimo = regla.get("valor_MPa")
        if not minimo:
            self.pendientes.append("Mínimo de f'c sin evaluar: el archivo de límites no trae el bloque minimo_fc "
                                   "con su número.")
        for que, clave in (("f'c de la viga", "fc_viga_MPa"), ("f'c de la losa", "fc_losa_MPa")):
            x = valor(self.entradas, clave)
            if x is None:
                continue
            veredicto = NO_EVALUADO if not minimo else CUMPLE if x >= minimo else NO_CUMPLE
            self.minimos.append(dict(que=que, valor=x, minimo=minimo, fuente=regla.get("fuente", ""),
                                     veredicto=veredicto))

    def _resistencia(self):
        r = self.resistencia = Resistencia(self, self.archivo).calcular()
        if r.get("motivo"):
            self.pendientes.append("Resistencia última a flexión y cortante y carga viva por viga: %s." % r["motivo"])
            return
        if r["cargas_fuera"]:
            self.pendientes.append("Resistencia última: estas cargas del modelo no están en resistencia.cargas_DC ni "
                                   "cargas_DW y no se suman: " + ", ".join(r["cargas_fuera"]) + ".")
        if r["viva"]["fuera_de_rango"]:
            self.pendientes.append("Fórmulas de reparto usadas FUERA DE SU RANGO (%s): revisar la flexión y el "
                                   "cortante por otra vía." % ", ".join(r["viva"]["fuera_de_rango"]))
        if r["viva"]["aviso_modelo"]:
            self.pendientes.append("Reparto del modelo sin calcular: %s." % r["viva"]["aviso_modelo"])

    def _servicio(self):
        self.servicio = Servicio(self, self.archivo).calcular()
        nombres = {"diferidas": "Pérdidas diferidas", "armadura": "Armadura mínima",
                   "flecha": "Flecha de sobrecarga", "fatiga": "Fatiga"}
        for clave, bloque in self.servicio.items():
            if bloque.get("motivo"):
                self.pendientes.append("%s: %s." % (nombres[clave], bloque["motivo"]))

    def _series_incompletas(self):
        tensiones = self.d.get("resultados", {}).get("tensiones") or {}
        cortas = sorted({"%s (viga %s)" % (caso, v) for caso, por_viga in tensiones.items()
                         for v, puntos in por_viga.items() for s in puntos.values()
                         for clave, x in s.items() if clave.endswith("por_paso") and x
                         and self.serie_incompleta(caso, x)})
        if cortas:
            self.pendientes.append("Serie de etapas incompleta, sin estado final: %s." % ", ".join(cortas))

    def _supuestos(self):
        """Lo que el modelo o el calculo dan por hecho y hay que leer junto a los veredictos."""
        self._series_incompletas()
        for material in self.materiales_sin_peso():
            self.pendientes.append("Material «%s» sin peso, o con peso cero, en el modelo: ninguna tensión del "
                                   "hormigón puede darse por cumplida." % material)
        for clave, papel in (("fc_viga_MPa", self.viga.get("material")),
                             ("fc_losa_MPa", self.tablero.get("material_losa"))):
            dado = valor(self.entradas, clave)
            modelo = (self.d.get("materiales", {}).get(papel) or {}).get("fc")
            if dado and modelo and abs(dado * 1000 / modelo - 1) > 0.01:
                self.pendientes.append("Material «%s»: el modelo tiene f'c = %s MPa y esta memoria usa %s MPa. Hay "
                                       "que aclarar cuál es el correcto." % (papel, num(modelo / 1000, 1), num(dado, 1)))
        tendones = self.d.get("tendones") or []
        if tendones:
            self.pendientes.append("Las propiedades de sección del cálculo a mano son brutas: no descuentan los "
                                   "ductos ni suman el acero de pretensado.")
            self.pendientes.append("Tesado: el modelo tensa todos los tendones a la vez. Tensando por orden la "
                                   "pérdida elástica es menor, y con ella quedan más fuerza, más compresión al "
                                   "transferir y más tensión en el cordón.")
            if all(not t.get("cuna") for t in tendones):
                self.pendientes.append("Penetración de cuña nula en el modelo.")
            if all(not any(t.get("perdidas_diferidas") or []) for t in tendones):
                a_mano = self.servicio.get("diferidas", {}).get("motivo", "sin datos") is None
                self.pendientes.append(
                    "Pérdidas diferidas (fluencia, retracción, relajación) en cero en el modelo: los veredictos de "
                    "la tabla de límites son optimistas" + (" y valen los del capítulo de pérdidas, calculado a mano "
                                                            "en el centro de la luz." if a_mano else "."))
        self._traccion_intermedia()
        tensiones = self.d.get("resultados", {}).get("tensiones") or {}
        if tensiones:
            leidas = sorted({int(v) for c in tensiones.values() for v in c})
            total = self.tablero.get("vigas")
            self.pendientes.append("Tensiones: solo el centro de la luz y un punto por borde, el medio del ancho "
                                   "del ala (y de su franja de losa). No se mira la variación a lo ancho, ni otras "
                                   "secciones.")
            if total and leidas[-1] < total:
                self.pendientes.append("Tensiones y límites: solo vigas %d a %d de %d; se supone simetría "
                                       "transversal, que no se comprueba." % (leidas[0], leidas[-1], total))

    def _traccion_intermedia(self):
        """Las etapas intermedias solo se comparan a compresion: si hay traccion, se avisa."""
        caso = self.caso_por_etapas()
        for v, puntos in ((self.d.get("resultados", {}).get("tensiones") or {}).get(caso) or {}).items():
            t = self.paso_transferencia(caso, int(v))
            for punto in ("viga_inf", "viga_sup"):
                serie = (puntos.get(punto) or {}).get("por_paso") or []
                if t is not None and any(x > 1.0 for x in serie[t + 1:-1]):
                    self.pendientes.append("Hay tracción en una etapa intermedia (viga %s, %s) y no se compara con "
                                           "ningún límite." % (v, punto))

    def _alternativas(self):
        for alt in self.cfg.get("alternativas") or []:
            otra = {**self.cfg, "datos_diseno": {**self.entradas, **alt["datos_diseno"]}, "alternativas": []}
            m = Memoria(self.d, otra, self.archivo or None).calcular()
            self.alternativas.append({"nombre": alt["nombre"], "cambios": cambios(self.limites, m.limites),
                                      "memoria": m})
