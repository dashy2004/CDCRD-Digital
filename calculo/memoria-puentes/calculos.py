"""Comprobaciones de la memoria: calculo a mano desde los datos de entrada, contrastado con el modelo.

Sin CSiBridge ni red. Unidades kN, m; tensiones en kPa (negativo = compresion).
Cada comprobacion lleva formula, sustitucion, esperado, leido y veredicto. Lo que no se puede calcular
queda en `pendientes` con su motivo: nunca se rellena con un valor supuesto.
"""
from __future__ import annotations

import math

CUMPLE, NO_CUMPLE, COINCIDE, REVISAR = "CUMPLE", "NO CUMPLE", "COINCIDE", "REVISAR"


def num(x: float, nd: int = 1) -> str:
    return f"{round(x, nd) + 0.0:,.{nd}f}".replace(",", " ")


def propiedades_viga_i(v: dict) -> dict:
    """Area, centro de gravedad desde el fondo e inercia por partes (mismo calculo que mcp/bridge)."""
    canto, ala, t_ala = v["canto"], v["ancho_ala"], v["espesor_ala"]
    cs, alma, bulbo = v["cartela_superior"], v["alma"], v["ancho_bulbo"]
    tb, ci = v["espesor_bulbo"], v["cartela_inferior"]
    v_sup, v_inf, h_alma = (ala - alma) / 2, (bulbo - alma) / 2, canto - t_ala - tb
    partes = [
        ("Ala superior", ala * t_ala, canto - t_ala / 2, ala * t_ala**3 / 12),
        ("Cartelas superiores", v_sup * cs, canto - t_ala - cs / 3, 2 * v_sup * cs**3 / 36),
        ("Alma", alma * h_alma, tb + h_alma / 2, alma * h_alma**3 / 12),
        ("Cartelas inferiores", v_inf * ci, tb + ci / 3, 2 * v_inf * ci**3 / 36),
        ("Bulbo", bulbo * tb, tb / 2, bulbo * tb**3 / 12),
    ]
    area = sum(p[1] for p in partes)
    yb = sum(p[1] * p[2] for p in partes) / area
    inercia = sum(p[3] + p[1] * (p[2] - yb) ** 2 for p in partes)
    return {"area": area, "yb": yb, "inercia": inercia, "partes": partes}


class Memoria:
    def __init__(self, datos: dict, cfg: dict):
        self.d, self.cfg = datos, cfg
        self.comprobaciones: list[dict] = []   # modelo contra calculo a mano
        self.limites: list[dict] = []          # cumple / no cumple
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
    def peso(self, material: str):
        return (self.d.get("materiales", {}).get(material) or {}).get("peso")

    def fc(self, material: str):
        dado = (self.cfg.get("fc_kPa") or {}).get(material)
        return dado or (self.d.get("materiales", {}).get(material) or {}).get("fc")

    def compara(self, grupo, que, formula, sustitucion, esperado, leido, unidad, tol=None):
        tol = tol if tol is not None else self.cfg.get("tolerancia_pct", 1.0)
        dif = None if not esperado else 100 * (leido / esperado - 1)
        self.comprobaciones.append(dict(
            grupo=grupo, que=que, formula=formula, sustitucion=sustitucion, esperado=esperado, leido=leido,
            unidad=unidad, tol=tol, dif=dif,
            veredicto=COINCIDE if dif is not None and abs(dif) <= tol else REVISAR))

    def tributario(self, viga: int) -> float:
        t = self.tablero
        return t["voladizo"] + t["separacion"] / 2 if viga in (1, t["vigas"]) else t["separacion"]

    def tension(self, caso: str, viga: int, punto: str) -> dict | None:
        return (((self.d.get("resultados", {}).get("tensiones") or {}).get(caso) or {}).get(str(viga)) or {}).get(punto)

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

    # ---- comprobaciones ---------------------------------------------------
    def calcular(self) -> "Memoria":
        for paso in (self._seccion, self._peso_propio, self._cargas, self._etapa_viga_sola,
                     self._pretensado, self._limites_tension):
            try:
                paso()
            except (KeyError, TypeError, IndexError, ZeroDivisionError) as e:
                self.pendientes.append("%s: faltan datos (%s: %s)." % (paso.__name__.strip("_"),
                                                                       type(e).__name__, e))
        for n, m in self.d.get("materiales", {}).items():
            dado = (self.cfg.get("fc_kPa") or {}).get(n)
            if dado and m.get("fc") and abs(dado / m["fc"] - 1) > 0.01:
                self.pendientes.append("Material «%s»: el modelo tiene f'c = %s kPa y los límites usan %s kPa (memoria.json). "
                                       "Hay que aclarar cuál es el correcto." % (n, num(m["fc"], 0), num(dado, 0)))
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
        for c in self.d.get("cargas", []):
            if c["valor"]:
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
        viga = (self.tablero["vigas"] + 1) // 2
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
        viga = (self.tablero["vigas"] + 1) // 2
        cables = [t for t in tendones if t["viga"] == viga]
        p, L = self.props, self.L
        total, suma_y = 0.0, 0.0
        for t in cables:
            if t.get("tesado") != "inicio" and t.get("tesado") != "fin":
                self.pendientes.append("Tendón %s con tesado por ambos extremos: fricción no calculada." % t["nombre"])
                return
            f = t["y_anclaje"] - t["y_centro"]
            alfa = 4 * f / L
            x = L / 2
            fuerza = t["tension_gato"] * t["area"] * math.exp(-(t["mu"] * alfa + t["k"] * x))
            total += fuerza
            suma_y += fuerza * t["y_centro"]
        if not total:
            return
        yc = suma_y / total
        self.pretensado = {"viga": viga, "P_friccion": total, "y": yc, "e": p["yb"] - yc, "cables": len(cables)}
        paso = self.paso_transferencia(caso, viga) if caso else None
        if paso is None:
            self.pendientes.append("Pretensado: no se identificó la etapa de tesado en el modelo.")
            return
        n = abs(self.d["resultados"]["fuerzas_viga"][caso][str(viga)]["N_por_paso"][paso])
        self.pretensado.update(P_modelo=n, paso=paso + 1, perdida_pct=100 * (1 - n / total))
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

    def _limite(self, que, valor, limite, formula, sentido, fuente, viga):
        cumple = valor >= limite - 1e-6 if sentido == "compresion" else valor <= limite + 1.0
        self.limites.append(dict(que=que, viga=viga, valor=valor, limite=limite, formula=formula, fuente=fuente,
                                 veredicto=CUMPLE if cumple else NO_CUMPLE))

    def _limites_tension(self):
        lim = self.cfg.get("limites") or []
        if not lim:
            self.pendientes.append("No se declararon límites de tensión: ninguna comprobación de cumple / no cumple.")
            return
        caso = self.caso_por_etapas()
        vigas = sorted({int(v) for c in (self.d.get("resultados", {}).get("tensiones") or {}).values() for v in c})
        for l in lim:
            origen = l.get("caso") or caso
            fc = self.fc(l["material"]) if l["material"] != "@viga" else self.fc(self.viga["material"])
            if l["material"] == "@losa":
                fc = self.fc(self.tablero["material_losa"])
            if not fc:
                self.pendientes.append("Límite «%s»: sin f'c del material." % l["nombre"])
                continue
            if not l.get("fuente"):
                self.pendientes.append("Límite «%s»: no dice de dónde sale; no se evalúa." % l["nombre"])
                continue
            hechas = 0
            for v in vigas:
                s = self.tension(origen, v, l["punto"]) if origen else None
                if not s:
                    continue
                if l["estado"] == "transferencia":
                    paso = self.paso_transferencia(origen, v)
                    if paso is None or not s.get("por_paso"):
                        continue
                    valor = s["por_paso"][paso]
                else:
                    clave = "max_por_paso" if l["sentido"] == "traccion" else "min_por_paso"
                    serie = s.get(clave) or s.get("por_paso")
                    if not serie:
                        continue
                    valor = serie[-1]
                limite = -l["factor_fc"] * fc if l["sentido"] == "compresion" else l.get("limite_kPa", 0.0)
                formula = ("σ ≥ −%s·f'c = %s kPa" % (l["factor_fc"], num(limite, 0))
                           if l["sentido"] == "compresion" else "σ ≤ %s kPa" % num(limite, 0))
                self._limite(l["nombre"], valor, limite, formula, l["sentido"], l["fuente"], v)
                hechas += 1
            if not hechas:
                self.pendientes.append("Límite «%s»: el modelo leído no tiene la tensión «%s» del caso %s."
                                       % (l["nombre"], l["punto"], origen or "por etapas"))
