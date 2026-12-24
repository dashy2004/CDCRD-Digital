"""Lee de CSiBridge lo que la memoria necesita y lo deja en datos.json. Reutiliza mcp/bridge.

Dos modos:
- copia propia (--modelo ruta.bdb): arranca una instancia NUEVA con una copia, fija kN-m, crea las
  combinaciones pedidas y la cierra al final. No toca la instancia que ya este abierta.
- instancia abierta (sin --modelo): solo lee; no cambia unidades ni crea nada ni guarda.
Lo que no se pueda leer queda anotado en `no_leido`, nunca se supone.
"""
from __future__ import annotations

import datetime
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.normpath(os.path.join(AQUI, "..", "..", "mcp", "bridge", "src")))

from comun import KN_M_C, llamar            # noqa: E402

CONCRETO = 2                                # eMatType.Concrete
CASO_MOVIL, NO_LINEAL, POR_ETAPAS = 9, 2, 2
CLASES = {1: "Estático lineal", 2: "Estático no lineal", 3: "Modal", 4: "Espectro", 9: "Carga móvil"}
TESADO = {1: "inicio", 2: "fin", 3: "ambos"}


def nombres(coleccion, *args) -> list:
    n, ns = llamar("GetNameList", coleccion.GetNameList, *args)[:2]
    return list(ns or ())[:n]


class Lector:
    def __init__(self, bridge, cfg: dict):
        self.b, self.cfg = bridge, cfg
        self.m = bridge._modelo()
        self.no_leido: list[str] = []

    def intenta(self, que: str, fn, defecto=None):
        try:
            return fn()
        except Exception as e:                      # la API falla de muchas formas; queda anotado
            self.no_leido.append("%s: no se pudo leer (%s: %s)." % (que, type(e).__name__, str(e)[:160]))
            return defecto

    def herramienta(self, que: str, fn, *args):
        r = fn(*args)
        if not r.get("ok"):
            self.no_leido.append("%s: %s." % (que, str(r.get("error"))[:200]))
            return None
        return r

    def materiales(self, usados: list) -> dict:
        pm, salida = self.m.PropMaterial, {}
        for n in usados:
            d: dict = {}
            d["peso"] = self.intenta("Peso de " + n, lambda: llamar("GetWeightAndMass", pm.GetWeightAndMass, n)[0])
            d["E"] = self.intenta("E de " + n, lambda: llamar("GetMPIsotropic", pm.GetMPIsotropic, n)[0])
            tipo = self.intenta("Tipo de " + n, lambda: llamar("GetTypeOAPI", pm.GetTypeOAPI, n)[0])
            if tipo == CONCRETO:
                d["fc"] = self.intenta("f'c de " + n, lambda: llamar("GetOConcrete_1", pm.GetOConcrete_1, n)[0])
            salida[n] = d
        return salida

    def puente(self) -> dict:
        bm = self.m.BridgeModeler_1
        bo = bm.BridgeObject
        todos = nombres(bo)
        nombre = self.cfg.get("puente") or (todos[0] if todos else None)
        if nombre not in todos:
            raise RuntimeError("no hay un puente '%s' en el modelo (hay: %s)" % (nombre, ", ".join(todos) or "ninguno"))
        luces = list(llamar("GetSpanLayout", bo.GetSpanLayout, nombre)[3])
        tableros = llamar("GetDeckSectionAssigns", bo.GetDeckSectionAssigns, nombre)[1]
        d = {"nombre": nombre, "luces": luces, "tablero": {"nombre": tableros[0]}, "viga": {}}
        n, ns, tipos = llamar("GetNameList", bm.DeckSection.GetNameList)[:3]
        if dict(zip(ns[:n], tipos[:n])).get(tableros[0]) != 11:
            self.no_leido.append("Tablero que no es de vigas I prefabricadas: sin geometría de sección.")
            return d
        t = bm.DeckSection.PrecastConcreteIGirder
        g = llamar("GetGeneralData", t.GetGeneralData, tableros[0])
        vigas = g[1] + 2
        sep = llamar("GetGirderSpacingData", t.GetGirderSpacingData, tableros[0])[1]
        d["tablero"].update(
            material_losa=g[0], vigas=vigas, ancho=g[2], separacion=sep[0],
            losa=llamar("GetSlabThicknessData", t.GetSlabThicknessData, tableros[0])[0],
            voladizo=llamar("GetLeftOverhangDimensions", t.GetLeftOverhangDimensions, tableros[0])[0])
        if len({round(s, 6) for s in sep[:vigas - 1]}) > 1:
            self.no_leido.append("Separación de vigas no constante: se usa la primera.")
        secciones = llamar("GetGirderSectionProperties", t.GetGirderSectionProperties, tableros[0])[1][:vigas]
        if len(set(secciones)) > 1:
            self.no_leido.append("Vigas con secciones distintas: se describe la primera.")
        sec = secciones[0]
        pf = self.m.PropFrame
        r = llamar("GetPrecastI_1", pf.GetPrecastI_1, sec)
        b, dd, alma = r[2], r[3], r[4]
        p = llamar("GetSectProps", pf.GetSectProps, sec)
        d["viga"] = {"seccion": sec, "material": r[1], "canto": dd[0], "ancho_ala": b[0], "espesor_ala": dd[1],
                     "cartela_superior": dd[3], "alma": alma[0], "ancho_bulbo": b[1], "espesor_bulbo": dd[5],
                     "cartela_inferior": dd[4], "A_modelo": p[0], "I_modelo": p[5]}
        eje = llamar("GetLayoutLine", bo.GetLayoutLine, nombre)[0]
        z = llamar("GetGeneralData", bm.LayoutLine.GetGeneralData, eje)[6]
        d["cota_fondo_viga"] = z - d["tablero"]["losa"] - dd[0]
        return d

    def tendones(self, p: dict) -> list:
        ta = self.m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
        puente = p["nombre"]
        n, ns = llamar("Count", ta.Count, puente)[:2]
        salida = []
        for t in [x for x in (ns or ())[:n] if x]:
            viga = llamar("GetGeneralParameters", ta.GetGeneralParameters, puente, t)[0]
            par = llamar("GetTendonParameters", ta.GetTendonParameters, puente, t)
            per = llamar("GetTendonLossParameters", ta.GetTendonLossParameters, puente, t)
            carga = llamar("GetTendonLoad", ta.GetTendonLoad, puente, t)
            perfil = llamar("GetTabulatedTendonProfile", ta.GetTabulatedTendonProfile, puente, t)
            d = {"nombre": t, "viga": viga, "tesado": TESADO.get(par[0]), "material": par[1], "area": par[2],
                 "mu": per[0], "k": per[1], "cuna": per[2], "perdidas_diferidas": list(per[3:7]), "patron": carga[0],
                 "tension_gato": carga[2] if carga[1] == 1 else carga[2] / par[2]}
            if "cota_fondo_viga" in p:
                ys = [z - p["cota_fondo_viga"] for z in perfil[3][:perfil[0]]]
                d["y_centro"], d["y_anclaje"] = min(ys), ys[0]
            salida.append(d)
        return salida

    def cargas(self, puente: str) -> list:
        bm = self.m.BridgeModeler_1
        bo, salida = bm.BridgeObject, []
        for tipo, asignacion, dist in (("superficie", "LoadAssignArea", "Area"), ("linea", "LoadAssignLine", "Line")):
            def leer(tipo=tipo, asignacion=asignacion, dist=dist):
                a = getattr(bo, asignacion)
                r = llamar("GetAssigns", a.GetAssigns, puente)
                for i in range(r[0]):
                    patron, definicion, desde, hasta = r[1][i], r[2][i], r[3][i], r[4][i]
                    col = getattr(bm.LoadDistribution, dist)
                    g = llamar("GetLoadDistribution", col.GetLoadDistribution, definicion)
                    c = {"patron": patron, "nombre": definicion, "tipo": tipo, "desde": desde, "hasta": hasta}
                    if tipo == "superficie":
                        izq, der = g[3], g[4]
                        c["valor"] = (izq + der) / 2
                        xi = g[6] if g[5] == 1 else None
                        xd = g[8] if g[7] == 2 else None
                        ancho = self.cfg.get("ancho_tablero")
                        if xi is None or xd is None or not ancho:
                            raise RuntimeError("referencia transversal no reconocida en '%s'" % definicion)
                        c["ancho"] = ancho - xi - xd
                    else:
                        c["valor"] = g[3]
                    salida.append(c)
            self.intenta("Cargas de %s sobre el tablero" % tipo, leer)
        return salida

    def casos(self) -> list:
        salida = []
        for c in nombres(self.m.LoadCases):
            tipo, sub = llamar("GetTypeOAPI_1", self.m.LoadCases.GetTypeOAPI_1, c)[:2]
            etapas = tipo == 16 or (tipo == NO_LINEAL and sub == POR_ETAPAS)
            salida.append({"nombre": c, "tipo": tipo, "por_etapas": etapas,
                           "clase": "Por etapas constructivas" if etapas else CLASES.get(tipo, "Tipo %s" % tipo)})
            if etapas:
                salida[-1].update(self.intenta("Etapas de " + c, lambda: self.etapas(c), {}))
        return salida

    def etapas(self, caso: str) -> dict:
        """Nombres de las etapas y patrones de carga que el caso llega a aplicar."""
        s = self.m.LoadCases.StaticNonlinearStaged
        defs = llamar("GetStageDefinitions_2", s.GetStageDefinitions_2, caso)
        patrones = []
        for i in range(1, defs[0] + 1):
            r = llamar("GetStageData_2", s.GetStageData_2, caso, i)
            patrones += [n for tipo, n in zip(r[6] or (), r[7] or ()) if tipo == "Load"]
        return {"etapas": list(defs[3]), "patrones": list(dict.fromkeys(patrones))}

    def combinaciones(self) -> dict:
        salida = {}
        for c in nombres(self.m.RespCombo):
            n, tipos, miembros, factores = llamar("GetCaseList", self.m.RespCombo.GetCaseList, c)[:4]
            salida[c] = [[miembros[i], factores[i]] for i in range(n)]
        return salida

    def vehiculos(self) -> list:
        v, salida = self.m.BridgeModeler_1.Vehicle, []
        for n in nombres(v):
            def leer(n=n):
                g = llamar("GetVerticalLoads", v.GetVerticalLoads, n)
                # factorCarril, factorEje, num, tipos, dmin, dmax, uniforme, tipoAncho, ancho, eje, ...
                num_datos = g[2]
                return {"nombre": n, "ejes": [x for x in g[9][:num_datos] if x],
                        "separaciones": [x for x in g[4][:num_datos] if x],
                        "carril": sorted({x for x in g[6][:num_datos] if x})}
            r = self.intenta("Vehículo " + n, leer)
            if r:
                salida.append(r)
        return salida

    def resultados(self, p: dict, casos: list, combos: dict) -> dict:
        res = {"reacciones_base": {}, "tensiones": {}, "fuerzas_viga": {}}
        estados = self.b._estados(self.m)
        hechos = [c for c in casos if estados.get(c["nombre"]) == 4]
        for c in casos:
            if c not in hechos:
                self.no_leido.append("Caso «%s» sin analizar en el modelo leído." % c["nombre"])
        for c in hechos:
            if c["tipo"] in (CASO_MOVIL, 3) or c["por_etapas"]:
                continue
            r = self.herramienta("Reacción de base de " + c["nombre"], self.b.leer_reaccion_base, c["nombre"])
            if r:
                res["reacciones_base"][c["nombre"]] = r["filas"][0]["FZ"]
        vigas = p["tablero"].get("vigas")
        if not vigas or len(p["luces"]) != 1:
            return res
        medio = p["luces"][0] / 2
        interes = self.cfg.get("casos_resultados") or (
            [c["nombre"] for c in hechos if c["por_etapas"] or c["tipo"] == CASO_MOVIL] + list(combos))
        fatiga = (self.cfg.get("casos") or {}).get("fatiga")
        if fatiga and fatiga not in interes:
            interes = interes + [fatiga]
        for caso in interes:
            if caso not in combos and estados.get(caso) != 4:
                continue
            f = self.herramienta("Fuerzas por viga de " + caso, self.b.leer_fuerzas_por_viga, p["nombre"], caso, medio)
            if f:
                res["fuerzas_viga"][caso] = {
                    str(x.pop("viga")): x for x in f["vigas"]}
            for v in range(1, (vigas + 1) // 2 + 1):
                r = self.herramienta("Tensiones de %s, viga %d" % (caso, v), self.b.leer_tensiones_viga,
                                     p["nombre"], caso, medio, v)
                if not r:
                    break
                d: dict = {}
                for clave, parte, borde in (("viga_inf", "viga", "bottom"), ("viga_sup", "viga", "top"),
                                            ("losa_sup", "losa", "top")):
                    pts = sorted((q for q in r["puntos"] if q["parte"] == parte and str(q["borde"]).lower() == borde),
                                 key=lambda q: q["x"])
                    if not pts:
                        continue
                    q = pts[len(pts) // 2]
                    if "tension_por_paso" in q:
                        d[clave] = {"por_paso": q["tension_por_paso"]}
                    elif "tension_max_por_paso" in q:
                        d[clave] = {"max_por_paso": q["tension_max_por_paso"],
                                    "min_por_paso": q["tension_min_por_paso"]}
                    else:
                        d[clave] = {"max": q["tension_max"], "min": q["tension_min"]}
                res["tensiones"].setdefault(caso, {})[str(v)] = d
        return res

    def todo(self) -> dict:
        archivo = os.path.basename(self.m.GetModelFilename(True) or "sin guardar")
        d = {"modelo": {"archivo": archivo, "version": str(self.m.GetVersion()[0]),
                        "fecha": datetime.datetime.now().strftime("%Y-%m-%d %H:%M")}}
        p = self.puente()
        d["puente"] = p
        self.cfg.setdefault("ancho_tablero", p["tablero"].get("ancho"))
        d["materiales"] = self.materiales(sorted({x for x in (p["viga"].get("material"),
                                                               p["tablero"].get("material_losa")) if x}))
        d["tendones"] = self.intenta("Tendones", lambda: self.tendones(p), [])
        d["cargas"] = self.cargas(p["nombre"])
        d["casos"] = self.intenta("Casos de carga", self.casos, [])
        d["combinaciones"] = self.intenta("Combinaciones", self.combinaciones, {})
        d["vehiculos"] = self.vehiculos()
        d["resultados"] = self.resultados(p, d["casos"], d["combinaciones"])
        diag = self.herramienta("Diagnóstico", self.b.diagnosticar_modelo)
        d["diagnostico"] = diag["avisos"] if diag else []
        d["no_leido"] = list(dict.fromkeys(self.no_leido))
        return d
