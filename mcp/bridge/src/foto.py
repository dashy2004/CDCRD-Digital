"""Foto del modelo: escribe un puente.json (puentes/contrato-puente) para trabajar sin CSiBridge abierto.

Solo lee. Las formas de respuesta son las vistas en vivo el 2026-12-24 en CSiBridge 27.1.0 sobre una viga I
postensada de una luz (docs/pruebas-vivas). Lo que no se puede leer o interpretar va en null y en no_leido.
"""
from __future__ import annotations

import csv
import json
import logging
import math
import os
import re
import sys
import time
from pathlib import Path
from typing import Any, Callable

from comun import KN_M_C, ErrorApi, herramienta, llamar, ok

logger = logging.getLogger('bridge_mcp_server')

EXTRACTOR = "csibridge-mcp 0.7.0"
TIPO_MATERIAL = {1: "acero", 2: "hormigon", 6: "armadura", 7: "toron"}        # eMatType
TIPO_TABLERO = {7: "vigas-t", 11: "vigas-i-prefabricadas"}
GRADO = {1: "libre", 2: "fijo", 3: "resorte"}
TESADO = {1: "inicio", 2: "fin", 3: "ambos"}
MODELADO = {1: "cargas", 2: "elementos"}
OPERACION = {1: "agregar", 3: "cargar_lo_nuevo", 4: "cargar"}
CASO_TERMINADO, TENSION_EN_EL_GATO = 4, 1
LADO_CORTE = {1: "antes", 2: "despues"}
RUMBO = re.compile(r"^([NS])(\d{2,3})(\d{2})(\d{2}(?:\.\d+)?)([EW])$")
SEIS, RESPUESTA_TOTAL = (True,) * 6, 1


def contrato():
    """Paquete puente_json del repositorio (o el de PUENTE_JSON_DIR)."""
    carpeta = os.environ.get("PUENTE_JSON_DIR") or str(Path(__file__).resolve().parents[3] / "puentes" / "contrato-puente")
    if carpeta not in sys.path:
        sys.path.insert(0, carpeta)
    try:
        import puente_json
    except ImportError as e:
        raise ErrorApi("no encuentro el contrato puente_json en %s (%s); fije PUENTE_JSON_DIR" % (carpeta, e))
    return puente_json


def acimut_de(rumbo: str) -> float:
    """'N900000E' (N 90 00 00 E) -> grados desde el norte en sentido horario."""
    r = RUMBO.match(rumbo or "")
    if not r:
        raise ValueError("rumbo '%s' fuera del formato NggmmssE" % rumbo)
    angulo = int(r.group(2)) + int(r.group(3)) / 60 + float(r.group(4)) / 3600
    if r.group(1) == "N":
        return angulo if r.group(5) == "E" else (360 - angulo) % 360
    return 180 - angulo if r.group(5) == "E" else 180 + angulo


def _num(texto: Any) -> float | None:
    """Numero de una celda de tabla; None si esta vacia."""
    return None if texto in (None, "") else float(texto)


def _lista(valores: Any, n: int | None = None) -> list:
    """Las listas vacias llegan como (None,): manda el contador."""
    v = [x for x in (valores or ()) if x is not None]
    return v if n is None else v[:n]


class Lector:
    """Lee un objeto de puente. Cada bloque que falla queda anotado en no_leido y no detiene la foto."""

    def __init__(self, m, puente: str):
        self.m, self.bm, self.bo, self.p = m, m.BridgeModeler_1, m.BridgeModeler_1.BridgeObject, puente
        self.no_leido: list[dict] = []
        self._tablas: dict[str, list[dict]] = {}

    def tabla(self, clave: str) -> list[dict]:
        """Filas de una tabla de la base de datos como diccionarios campo -> texto. Es la segunda via cuando
        la API no tiene lectura directa: lo que el programa escribe en sus tablas."""
        if clave not in self._tablas:
            r = llamar("tabla " + clave, self.m.DatabaseTables.GetTableForDisplayArray, clave, [], "All")
            campos, n, datos = list(r[2] or ()), r[3], list(r[4] or ())
            if len(datos) != n * len(campos):
                raise ErrorApi("la tabla '%s' trae %d datos para %d filas de %d campos" % (clave, len(datos), n, len(campos)))
            self._tablas[clave] = [dict(zip(campos, datos[i * len(campos):(i + 1) * len(campos)])) for i in range(n)]
        return self._tablas[clave]

    def falta(self, campo: str, motivo: str) -> None:
        self.no_leido.append({"campo": campo, "motivo": motivo})

    def intenta(self, campo: str, leer: Callable[[], Any], defecto: Any = None) -> Any:
        try:
            return leer()
        except Exception as e:                                  # la API falla de muchas formas: todas quedan escritas
            logger.warning("puente.json: no se pudo leer %s: %s", campo, e)
            self.falta(campo, "%s: %s" % (type(e).__name__, e))
            return defecto

    # ---- eje y luces --------------------------------------------------------
    def eje(self) -> dict:
        ll = self.bm.LayoutLine
        nombre = llamar("GetLayoutLine", self.bo.GetLayoutLine, self.p)[0]
        g = llamar("GetGeneralData", ll.GetGeneralData, nombre)
        return {"nombre": nombre, "estacion_inicial": g[7], "estacion_final": g[10],
                "punto_inicial": {"x": g[4], "y": g[5], "z": g[6]}, "rumbo_inicial": g[8],
                "acimut_inicial_deg": self.intenta("eje.acimut_inicial_deg", lambda: acimut_de(g[8])),
                "pendiente_inicial": g[9],
                "planta": self.intenta("eje.planta", lambda: self._planta(ll, nombre)),
                "rasante": self.intenta("eje.rasante", lambda: self._rasante(ll, nombre)),
                "peraltes": self.intenta("eje.peraltes", self._peraltes), "eje_puente": None}

    @staticmethod
    def _planta(ll, nombre: str) -> dict:
        n, tipos, _textos, est, radios, rumbos = llamar("GetHorizontalLayoutData", ll.GetHorizontalLayoutData, nombre)[:6]
        tramos = [{"estacion": est[i], "tipo_csibridge": tipos[i], "radio": radios[i], "rumbo": rumbos[i]} for i in range(n)]
        return {"recta": all(t["radio"] == 0 for t in tramos) and len({t["rumbo"] for t in tramos}) <= 1, "tramos": tramos}

    @staticmethod
    def _rasante(ll, nombre: str) -> dict:
        r = llamar("GetVerticalLayoutData", ll.GetVerticalLayoutData, nombre)
        n, tipos, est, pend, z = r[0], r[1], r[3], r[4], r[7]                  # r[7]: Z global
        tramos = [{"estacion": est[i], "tipo_csibridge": tipos[i], "pendiente": pend[i], "z": z[i]} for i in range(n)]
        return {"horizontal": all(t["pendiente"] == 0 for t in tramos) and len({t["z"] for t in tramos}) <= 1,
                "tramos": tramos}

    def _peraltes(self) -> list:
        sa = self.bo.SuperelevationAssign
        opcion = llamar("GetOption", sa.GetOption, self.p)[0]
        constante = llamar("GetConstant", sa.GetConstant, self.p)[0]
        if opcion == 0 and constante == 0:
            return []                                           # sin peralte
        raise ErrorApi("peralte con opcion %s y valor %s: su codificacion no esta comprobada" % (opcion, constante))

    def luces(self) -> list:
        inicio, nombres, finales, largos = llamar("GetSpanLayout", self.bo.GetSpanLayout, self.p)[:4]
        _n, tableros, varia = llamar("GetDeckSectionAssigns", self.bo.GetDeckSectionAssigns, self.p)[:3]
        if any(varia or ()):
            self.falta("luces[].tablero", "el tablero varia a lo largo de alguna luz; se da solo el de partida")
        luces, desde = [], inicio
        for nombre, fin, largo, tablero, variable in zip(nombres, finales, largos, tableros, varia):
            luces.append({"nombre": nombre, "estacion_inicial": desde, "estacion_final": fin, "longitud": largo,
                          "tablero": tablero, "seccion_variable": bool(variable)})
            desde = fin
        return luces

    # ---- materiales y secciones ---------------------------------------------
    def materiales(self) -> list:
        pm = self.m.PropMaterial
        n, nombres = llamar("GetNameList", pm.GetNameList)[:2]
        return [self._material(pm, nombre) for nombre in _lista(nombres, n)]

    def _material(self, pm, nombre: str) -> dict:
        codigo = self.intenta("materiales[%s].tipo" % nombre, lambda: llamar("GetMaterial", pm.GetMaterial, nombre)[0])
        e = self.intenta("materiales[%s].E" % nombre,
                         lambda: llamar("GetMPIsotropic", pm.GetMPIsotropic, nombre, 0.0, 0.0, 0.0, 0.0, 0.0),
                         [None, None, None])
        peso = self.intenta("materiales[%s].peso_especifico" % nombre,
                            lambda: llamar("GetWeightAndMass", pm.GetWeightAndMass, nombre, 0.0, 0.0, 0.0)[0])
        mat = {"nombre": nombre, "tipo": TIPO_MATERIAL.get(codigo, "otro"), "tipo_csibridge": codigo, "E": e[0],
               "poisson": e[1], "alfa": e[2], "peso_especifico": peso, "fc": None, "fy": None, "fu": None}
        leer = {2: ("fc", pm.GetOConcrete_1, ("fc",)), 7: ("fy", pm.GetOTendon_1, ("fy", "fu")),
                1: ("fy", pm.GetOSteel_1, ("fy", "fu")), 6: ("fy", pm.GetORebar_1, ("fy", "fu"))}.get(codigo)
        if leer:
            campo, metodo, claves = leer
            valores = self.intenta("materiales[%s].%s" % (nombre, campo), lambda: llamar(campo, metodo, nombre), [])
            mat.update(dict(zip(claves, valores)))
        return mat

    def tableros(self, usados: list) -> tuple[list, list]:
        """(tableros, vigas) de los tableros que usa el puente."""
        n, nombres, tipos = llamar("GetNameList", self.bm.DeckSection.GetNameList)[:3]
        tipo_de = dict(zip(_lista(nombres, n), tipos))
        tableros, secciones = [], []
        for nombre in dict.fromkeys(usados):
            codigo = tipo_de.get(nombre)
            base = {"nombre": nombre, "tipo": TIPO_TABLERO.get(codigo, "otro"), "tipo_csibridge": codigo,
                    "material_losa": None, "material_vigas": None, "ancho_total": None, "canto_total": None,
                    "espesor_losa": None, "n_vigas": None, "separaciones": None, "vigas": None,
                    "voladizo_izquierdo": None, "voladizo_derecho": None, "alma": None, "cartela_losa": None,
                    "desfase_eje": None, "contornos": None}
            lector = {11: self._tablero_vigas_i, 7: self._tablero_vigas_t}.get(codigo)
            if lector is None:
                self.falta("secciones.tableros[%s]" % nombre, "tipo de tablero %s sin lector" % codigo)
            else:
                base.update(self.intenta("secciones.tableros[%s]" % nombre, lambda: lector(nombre), {}))
            tableros.append(base)
            secciones += [s for s in dict.fromkeys(base["vigas"] or ()) if s not in secciones]
        vigas = [self._viga_i(s) for s in secciones]
        if len(tableros) == 1:
            tableros[0]["contornos"] = self.intenta("secciones.tableros[%s].contornos" % tableros[0]["nombre"], self._contornos)
        else:
            self.falta("secciones.tableros[].contornos", "con varios tableros no se sabe que poligonos son de cada uno")
        for t in tableros:
            cantos = {v["medidas"]["canto"] for v in vigas if v["nombre"] in (t["vigas"] or ()) and v["medidas"]}
            if t["tipo"] == "vigas-i-prefabricadas" and len(cantos) == 1 and None not in (t["espesor_losa"], t["cartela_losa"]):
                t["canto_total"] = t["espesor_losa"] + t["cartela_losa"] + cantos.pop()
        return tableros, vigas

    def _contornos(self) -> list:
        """Poligonos de la seccion de puente, de la tabla de secciones. Solo si hay una unica seccion de puente."""
        secciones = [f["SectionName"] for f in self.tabla("Frame Section Properties 01 - General")
                     if f.get("Shape") == "Bridge Section"]
        if len(secciones) != 1:
            raise ErrorApi("hay %d secciones de puente en el modelo; no se sabe cual es la de este tablero" % len(secciones))
        poligonos: dict = {}
        for f in self.tabla("Frame Section Properties 06 - Polygon Data"):
            if f["SectionName"] == secciones[0]:
                q = poligonos.setdefault(int(f["Polygon"]), {"poligono": int(f["Polygon"]), "material": None, "puntos": []})
                q["material"] = q["material"] or f.get("Material") or None
                q["puntos"].append([float(f["X"]), float(f["Y"])])
        if not poligonos:
            raise ErrorApi("la tabla de poligonos no trae la seccion '%s'" % secciones[0])
        return [poligonos[k] for k in sorted(poligonos)]

    def _tablero_vigas_i(self, nombre: str) -> dict:
        t = self.bm.DeckSection.PrecastConcreteIGirder
        losa, interiores, ancho = llamar("GetGeneralData", t.GetGeneralData, nombre)[:3]
        n = interiores + 2
        espesor, _constante, cartelas = llamar("GetSlabThicknessData", t.GetSlabThicknessData, nombre)[:3]
        cartelas = set(_lista(cartelas, n))
        if len(cartelas) > 1:
            self.falta("secciones.tableros[%s].cartela_losa" % nombre, "la cartela entre viga y losa no es igual en todas las vigas")
        fila = self.intenta("secciones.tableros[%s].desfase_eje" % nombre, lambda: next(
            f for f in self.tabla("Bridge Section Definitions 09 - PCC I Girders 1 - General") if f["Section"] == nombre), {})
        return {"material_losa": losa, "ancho_total": ancho, "espesor_losa": espesor, "n_vigas": n,
                "cartela_losa": cartelas.pop() if len(cartelas) == 1 else None, "desfase_eje": _num(fila.get("RefPtOffX")),
                "vigas": _lista(llamar("GetGirderSectionProperties", t.GetGirderSectionProperties, nombre)[1], n),
                "separaciones": _lista(llamar("GetGirderSpacingData", t.GetGirderSpacingData, nombre)[1], n - 1),
                "voladizo_izquierdo": llamar("GetLeftOverhangDimensions", t.GetLeftOverhangDimensions, nombre)[0],
                "voladizo_derecho": llamar("GetRightOverhangDimensions", t.GetRightOverhangDimensions, nombre)[0]}

    def _tablero_vigas_t(self, nombre: str) -> dict:
        t = self.bm.DeckSection.ConcreteTeeBeam
        losa, viga, interiores, ancho, canto = llamar("GetGeneralData", t.GetGeneralData, nombre)[:5]
        self.falta("secciones.tableros[%s].separaciones" % nombre, "la API no da la separacion de las vigas T")
        return {"material_losa": losa, "material_vigas": viga, "ancho_total": ancho, "canto_total": canto,
                "espesor_losa": llamar("GetSlabThicknessData", t.GetSlabThicknessData, nombre)[0],
                "n_vigas": interiores + 2,
                "alma": {"exterior": llamar("GetExteriorGirderData", t.GetExteriorGirderData, nombre)[2],
                         "interior": llamar("GetInteriorGirderData", t.GetInteriorGirderData, nombre)[2]},
                "voladizo_izquierdo": llamar("GetLeftOverhangDimensions", t.GetLeftOverhangDimensions, nombre)[0],
                "voladizo_derecho": llamar("GetRightOverhangDimensions", t.GetRightOverhangDimensions, nombre)[0]}

    def _viga_i(self, nombre: str) -> dict:
        pf = self.m.PropFrame
        g = self.intenta("secciones.vigas[%s]" % nombre, lambda: llamar("GetPrecastI_1", pf.GetPrecastI_1, nombre))
        p = self.intenta("secciones.vigas[%s].propiedades" % nombre, lambda: llamar("GetSectProps", pf.GetSectProps, nombre))
        medidas = self.intenta("secciones.vigas[%s].medidas" % nombre, lambda: self._medidas_viga_i(nombre, g)) if g else None
        fila = self.intenta("secciones.vigas[%s].modulos" % nombre, lambda: next(
            f for f in self.tabla("Frame Section Properties 01 - General") if f["SectionName"] == nombre), {})
        return {"nombre": nombre, "forma": "viga-i-prefabricada" if g else "otra", "material": g[1] if g else None,
                "medidas": medidas,
                "propiedades": {"area": p[0], "inercia_33": p[5], "inercia_22": p[4], "torsion": p[3],
                                "modulo_superior": _num(fila.get("S33Top")),
                                "modulo_inferior": _num(fila.get("S33Bot"))} if p else None}

    def _medidas_viga_i(self, nombre: str, g: list) -> dict | None:
        b, d, t = list(g[2]), list(g[3]), list(g[4])
        # Codificacion comprobada: B = [ala, bulbo, vuelo del ala, 0]; D = [canto, ala, 0, cartela sup, cartela inf,
        # bulbo, 0]; T = [alma, alma]. Con otro reparto las medidas significan otra cosa: no se interpretan.
        if b[3] == 0 and d[2] == 0 and d[6] == 0 and t[0] == t[1] and abs(b[2] - (b[0] - t[0]) / 2) < 1e-9:
            return {"canto": d[0], "ancho_ala": b[0], "espesor_ala": d[1], "cartela_superior": d[3],
                    "espesor_alma": t[0], "cartela_inferior": d[4], "ancho_bulbo": b[1], "espesor_bulbo": d[5]}
        raise ErrorApi("viga I con un reparto de medidas no comprobado: B=%s D=%s T=%s" % (b, d, t))

    def marcos(self, pilas: list) -> list:
        """Secciones de cabezales y columnas de las pilas. [sin prueba viva: el modelo de prueba no tiene pilas]"""
        nombres = dict.fromkeys(n for p in pilas for n in (
            [(p["cabezal"] or {}).get("seccion")] + [c["seccion"] for c in (p["columnas"] or ())]) if n)
        return [self._marco(n) for n in nombres]

    def _marco(self, nombre: str) -> dict:
        pf = self.m.PropFrame
        for forma, metodo in (("rectangular", pf.GetRectangle), ("circular", pf.GetCircle)):
            try:
                g = llamar(forma, metodo, nombre)
            except Exception:                       # no es de esa forma: se prueba la siguiente
                continue
            if forma == "rectangular":
                return {"nombre": nombre, "forma": forma, "material": g[1], "h": g[2], "b": g[3], "diametro": None}
            return {"nombre": nombre, "forma": forma, "material": g[1], "h": None, "b": None, "diametro": g[2]}
        self.falta("secciones.marcos[%s]" % nombre, "la seccion no es rectangular ni circular")
        return {"nombre": nombre, "forma": "otra", "material": None, "h": None, "b": None, "diametro": None}

    # ---- subestructura --------------------------------------------------------
    def apoyos(self) -> list:
        br = self.bm.Bearing
        n, nombres = llamar("GetNameList", br.GetNameList)[:2]
        apoyos = []
        for nombre in _lista(nombres, n):
            apoyo = self.intenta("apoyos[%s]" % nombre, lambda: self._apoyo(br, nombre))
            if apoyo:
                apoyos.append(apoyo)
        return apoyos

    @staticmethod
    def _apoyo(br, nombre: str) -> dict:
        g = llamar("GetBearingUser", br.GetBearingUser, nombre)
        return {"nombre": nombre, "rigideces": list(g[1]),
                "grados": {k: GRADO[c] for k, c in zip(("U1", "U2", "U3", "R1", "R2", "R3"), g[0])}}

    def estribos(self, luces: list) -> list:
        aa = self.bo.AbutmentAssign
        estribos = []
        for codigo, lado, estacion in ((1, "inicio", luces[0]["estacion_inicial"]), (2, "fin", luces[-1]["estacion_final"])):
            s = self.intenta("estribos[%s]" % lado,
                             lambda: llamar("GetSubstructureAssignment", aa.GetSubstructureAssignment, self.p, codigo))
            a = self.intenta("estribos[%s].apoyo" % lado,
                             lambda: llamar("GetBearingAssignment", aa.GetBearingAssignment, self.p, codigo))
            fila = self.intenta("estribos[%s].direccion" % lado, lambda: next(
                f for f in self.tabla("Bridge Object Definitions 06 - Abutments")
                if f["BridgeObj"] == self.p and f["Location"] == ("Start" if codigo == 1 else "End")), {})
            direccion = fila.get("BearingDir")
            if direccion not in (None, "Default"):
                self.falta("estribos[%s].esviaje_deg" % lado, "direccion '%s': no se interpreta" % direccion)
            estribos.append({"lado": lado, "estacion": estacion, "definicion": s[1] if s else None,
                             "cota_cabezal": s[2] if s else None, "desfase": s[3] if s else None,
                             "apoyo": a[1] if a else None, "cota_apoyo": a[3] if a else None,
                             "giro_apoyo_deg": a[4] if a else None, "n_apoyos": a[5] if a else None,
                             "direccion": direccion, "esviaje_deg": 0.0 if direccion == "Default" else None})
        return estribos

    def pilas(self, luces: list) -> list:
        return [self.intenta("pilas[%s]" % luz["nombre"], lambda: self._pila(luz), None) or {
            "luz_anterior": luz["nombre"], "estacion": luz["estacion_final"], "definicion": None, "apoyo": None,
            "cota_apoyo": None, "cota_cabezal": None, "cabezal": None, "columnas": None, "desfase": None,
            "direccion": None, "esviaje_deg": None, "giro_apoyo_deg": None} for luz in luces[:-1]]

    def _pila(self, luz: dict) -> dict:
        ba, bt = self.bo.BentAssign, self.bm.Bent
        pila, direccion = llamar("GetBentAssignment", ba.GetBentAssignment, self.p, luz["nombre"])[:2]
        a = llamar("GetBearingAssignment", ba.GetBearingAssignment, self.p, luz["nombre"], 1)
        g, c = llamar("GetGeneralData", bt.GetGeneralData, pila), llamar("GetColumnData", bt.GetColumnData, pila)
        cota, desfase = llamar("GetBentLocation", ba.GetBentLocation, self.p, luz["nombre"])[:2]
        if direccion != "Default":
            self.falta("pilas[%s].esviaje_deg" % luz["nombre"], "direccion '%s': no se interpreta" % direccion)
        return {"luz_anterior": luz["nombre"], "estacion": luz["estacion_final"], "definicion": pila, "apoyo": a[1],
                "cota_apoyo": a[3], "cota_cabezal": cota, "desfase": desfase, "direccion": direccion,
                "esviaje_deg": 0.0 if direccion == "Default" else None, "giro_apoyo_deg": a[4],
                "cabezal": {"seccion": g[0], "longitud": g[1]},
                "columnas": [{"seccion": s, "distancia": d, "altura": h}
                             for s, d, h in zip(_lista(c[0], g[3]), c[1], c[2])]}

    def diafragmas(self, luces: list) -> list:
        g = llamar("GetAllDiaphragms", self.bo.DiaphragmAssign.GetAllDiaphragms, self.p)
        inicio = {luz["nombre"]: luz["estacion_inicial"] for luz in luces}
        diafragmas = []
        for i in range(g[0]):
            definicion = g[3][i]
            espesor = self.intenta("diafragmas[%d].espesor" % i,
                                   lambda: llamar("GetSolid", self.bm.Diaphragm.GetSolid, definicion)[0])
            diafragmas.append({"luz": g[1][i], "distancia": g[2][i], "estacion": inicio[g[1][i]] + g[2][i],
                               "definicion": definicion, "espesor": espesor})
        return diafragmas

    # ---- tendones ---------------------------------------------------------------
    def tendones(self, eje: dict) -> list:
        ta = self.bo.PrestressTendonAssign
        n, nombres = llamar("Count", ta.Count, self.p)[:2]
        estacion = self._estacion_de(eje)
        if estacion is None:
            self.falta("tendones[].perfil[].estacion", "el eje no es recto o no se pudo leer su acimut")
        return [t for t in (self.intenta("tendones[%s]" % nombre, lambda: self._tendon(ta, nombre, estacion))
                            for nombre in _lista(nombres, n)) if t]

    @staticmethod
    def _estacion_de(eje: dict) -> Callable[[float, float], float] | None:
        """Proyeccion de un punto sobre un eje recto: estacion. None si el eje no es recto."""
        if not (eje["planta"] or {}).get("recta") or eje["acimut_inicial_deg"] is None:
            return None
        a, o, e0 = math.radians(eje["acimut_inicial_deg"]), eje["punto_inicial"], eje["estacion_inicial"]
        return lambda x, y: e0 + (x - o["x"]) * math.sin(a) + (y - o["y"]) * math.cos(a)

    def _trazado(self, ta, nombre: str, perfil: list) -> dict:
        n, tipos, largos, dist, alturas, pendientes = llamar("GetVerticalLayout", ta.GetVerticalLayout, self.p, nombre)[:6]
        return {"trazado": [{"tipo_csibridge": tipos[i], "tipo_distancia_csibridge": largos[i], "distancia": dist[i],
                             "altura": alturas[i], "pendiente": pendientes[i]} for i in range(n)],
                "trazado_referencia_z": perfil[0]["z"] - alturas[0] if n else None}

    def _tendon(self, ta, nombre: str, estacion: Callable | None) -> dict:
        viga, modelado = llamar("GetGeneralParameters", ta.GetGeneralParameters, self.p, nombre)[:2]
        tesado, material, area = llamar("GetTendonParameters", ta.GetTendonParameters, self.p, nombre)[:3]
        q = llamar("GetTabulatedTendonProfile", ta.GetTabulatedTendonProfile, self.p, nombre)
        perfil = [{"x": q[1][i], "y": q[2][i], "z": q[3][i], "distancia_cable": q[4][i],
                   "estacion": estacion(q[1][i], q[2][i]) if estacion else None} for i in range(q[0])]
        trazado = self.intenta("tendones[%s].trazado" % nombre, lambda: self._trazado(ta, nombre, perfil),
                               {"trazado": None, "trazado_referencia_z": None})
        perdidas = self.intenta("tendones[%s].perdidas" % nombre, lambda: dict(zip(
            ("mu", "k", "cuna", "acortamiento_elastico", "fluencia", "retraccion", "relajacion"),
            llamar("GetTendonLossParameters", ta.GetTendonLossParameters, self.p, nombre))))
        return {"nombre": nombre, "viga": viga, "material": material, "area": area, "tesado_desde": TESADO.get(tesado),
                "modelado": MODELADO.get(modelado), "perfil": perfil,
                "longitud": sum(math.dist((a["x"], a["y"], a["z"]), (b["x"], b["y"], b["z"]))
                                for a, b in zip(perfil, perfil[1:])),
                "cargas": self.intenta("tendones[%s].cargas" % nombre, lambda: self._carga_tendon(ta, nombre), []),
                "perdidas": perdidas, **trazado}

    def _carga_tendon(self, ta, nombre: str) -> list:
        patron, tipo, valor = llamar("GetTendonLoad", ta.GetTendonLoad, self.p, nombre)[:3]
        if tipo != TENSION_EN_EL_GATO:
            raise ErrorApi("carga de tendon de tipo %s: solo esta comprobado el tipo 1 (tension en el gato)" % tipo)
        return [{"patron": patron, "tipo": "tension", "valor": valor}]

    # ---- cargas, casos y combinaciones ----------------------------------------
    def patrones(self) -> list:
        lp = self.m.LoadPatterns
        n, nombres = llamar("GetNameList", lp.GetNameList)[:2]
        return [{"nombre": x,
                 "tipo_csibridge": self.intenta("patrones[%s].tipo" % x, lambda: llamar("GetLoadType", lp.GetLoadType, x)[0]),
                 "peso_propio": self.intenta("patrones[%s].peso_propio" % x,
                                             lambda: llamar("GetSelfWTMultiplier", lp.GetSelfWTMultiplier, x)[0])}
                for x in _lista(nombres, n)]

    def cargas(self, ancho: float | None) -> list:
        dist = self.bm.LoadDistribution
        cargas = []
        g = llamar("LoadAssignArea.GetAssigns", self.bo.LoadAssignArea.GetAssigns, self.p)
        for i in range(g[0]):
            d = self.intenta("cargas[%s]" % g[2][i], lambda: llamar("GetLoadDistribution", dist.Area.GetLoadDistribution, g[2][i]))
            detalle = dict(zip(("tipo", "sistema", "direccion", "valor_izquierda", "valor_derecha", "referencia_izquierda",
                                "distancia_izquierda", "referencia_derecha", "distancia_derecha"), d)) if d else None
            bordes = bool(d) and (d[5], d[7]) == (1, 2) and ancho is not None       # del borde izquierdo y del derecho
            cargas.append({"clase": "superficie", "patron": g[1][i], "distribucion": g[2][i], "estacion_inicial": g[3][i],
                           "estacion_final": g[4][i], "valor": d[3] if d and d[3] == d[4] else None,
                           "ancho": ancho - d[6] - d[8] if bordes else None, "generada": bool(g[7][i]), "detalle": detalle})
        g = llamar("LoadAssignLine.GetAssigns", self.bo.LoadAssignLine.GetAssigns, self.p)
        for i in range(g[0]):
            d = self.intenta("cargas[%s]" % g[2][i], lambda: llamar("GetLoadDistribution", dist.Line.GetLoadDistribution, g[2][i]))
            detalle = dict(zip(("tipo", "sistema", "direccion", "valor", "referencia", "distancia"), d)) if d else None
            cargas.append({"clase": "linea", "patron": g[1][i], "distribucion": g[2][i], "estacion_inicial": g[3][i],
                           "estacion_final": g[4][i], "valor": d[3] if d else None, "ancho": None,
                           "generada": bool(g[6][i]), "detalle": detalle})
        return cargas

    def carga_viva(self) -> dict:
        def nombres(coleccion) -> list:
            n, lista = llamar("GetNameList", coleccion.GetNameList)[:2]
            return _lista(lista, n)
        self.falta("carga_viva.clases", "la lista de clases de vehiculo no tiene lectura comprobada")
        return {"carriles": nombres(self.bm.Lane), "clases": [],
                "vehiculos": [self._vehiculo(v) for v in nombres(self.bm.Vehicle)]}

    def _vehiculo(self, nombre: str) -> dict:
        g = self.intenta("carga_viva.vehiculos[%s]" % nombre,
                         lambda: llamar("GetVerticalLoads", self.bm.Vehicle.GetVerticalLoads, nombre))
        if not g:
            return {"nombre": nombre, "factor_carril": None, "factor_ejes": None, "tramos": None}
        return {"nombre": nombre, "factor_carril": g[0], "factor_ejes": g[1], "tramos": [
            {"tipo_csibridge": g[3][i], "distancia_minima": g[4][i], "distancia_maxima": g[5][i], "carga_carril": g[6][i],
             "ancho_carril": g[8][i], "carga_eje": g[9][i], "ancho_eje": g[11][i]} for i in range(g[2])]}

    def casos(self) -> list:
        lc = self.m.LoadCases
        n, nombres = llamar("GetNameList", lc.GetNameList)[:2]
        _k, con_estado, estados = llamar("GetCaseStatus", self.m.Analyze.GetCaseStatus)[:3]
        estado = dict(zip(con_estado or (), estados or ()))
        casos = []
        for nombre in _lista(nombres, n):
            tipo, subtipo = llamar("GetTypeOAPI_1", lc.GetTypeOAPI_1, nombre)[:2]
            clase = "etapas" if (tipo, subtipo) == (2, 2) else {1: "estatico", 3: "modal", 9: "movil"}.get(tipo, "otro")
            caso = {"nombre": nombre, "tipo": clase, "tipo_csibridge": [tipo, subtipo],
                    "analizado": estado.get(nombre) == CASO_TERMINADO, "etapas": None}
            if clase == "etapas":
                caso["etapas"] = self.intenta("casos[%s].etapas" % nombre, lambda: self._etapas(nombre))
            casos.append(caso)
        return casos

    def _etapas(self, caso: str) -> list:
        sc = self.m.LoadCases.StaticNonlinearStaged
        d = llamar("GetStageDefinitions_2", sc.GetStageDefinitions_2, caso)
        etapas = []
        for i in range(1, d[0] + 1):
            g = llamar("GetStageData_2", sc.GetStageData_2, caso, i)
            etapas.append({"nombre": d[3][i - 1], "operaciones": [
                {"operacion": OPERACION.get(g[2][j], "otra"), "operacion_csibridge": g[2][j], "objeto": g[4][j],
                 "patron": g[7][j], "factor": g[8][j] if g[2][j] != 1 else None}     # al agregar el factor no cuenta
                for j in range(g[1])]})
        return etapas

    def combinaciones(self) -> list:
        rc = self.m.RespCombo
        n, nombres = llamar("GetNameList", rc.GetNameList)[:2]
        combos = []
        for nombre in _lista(nombres, n):
            tipo = llamar("GetTypeOAPI", rc.GetTypeOAPI, nombre)[0]
            k, clases, miembros, factores = llamar("GetCaseList", rc.GetCaseList, nombre)[:4]
            combos.append({"nombre": nombre, "tipo": "suma" if tipo == 0 else "otro", "tipo_csibridge": tipo,
                           "terminos": [{"nombre": miembros[i], "es_combinacion": clases[i] != 0, "factor": factores[i]}
                                        for i in range(k)]})
        return combos


class Foto:
    """Mixin de Bridge: usa _modelo(), _seleccionar(), _ruta_nueva() y leer_tensiones_viga()."""

    @herramienta
    def exportar_puente_json(self, puente: str, ruta: str, con_resultados: bool = True, descripcion: str = "",
                             tablas_crudas: list[str] | None = None) -> dict:
        """Escribe la foto del puente (puente.json 1.0) en una ruta NUEVA .json de la carpeta segura, para que
        planos, Revit, memoria y computos trabajen sin CSiBridge abierto. Solo lee el modelo. Trae eje, luces,
        materiales, secciones, apoyos, estribos, pilas, diafragmas, tendones, cargas, casos y combinaciones; con
        con_resultados y el modelo analizado, tambien reacciones de base, fuerzas del tablero por corte y tensiones
        y fuerzas por viga en el centro de cada luz. tablas_crudas: claves de tablas (list_tables) que se copian
        tal cual en extra.tablas_csibridge, para contrastar lo interpretado. Lo que no se pudo leer va en null y
        se lista en no_leido. El modelo debe estar en kN, m. Valida la foto contra el contrato antes de escribirla.
        No cambia el modelo ni el archivo; con con_resultados si cambia que caso queda seleccionado para la salida
        de resultados (queda el ultimo leido) y la opcion de salida por pasos."""
        pj = contrato()
        ruta = self._ruta_nueva(ruta, ".json")
        m = self._modelo()
        if m.GetPresentUnits() != KN_M_C:
            raise ErrorApi("ponga las unidades en 'kN, m, C' con set_units: la foto se escribe en kN, m")
        if puente not in self._nombres(m.BridgeModeler_1.BridgeObject):
            raise ValueError("no existe el puente '%s'" % puente)
        archivo = m.GetModelFilename(True) or ""
        foto = self._leer_foto(m, puente, archivo, descripcion, pj)
        lector = foto.pop("_lector")
        if con_resultados:
            foto["resultados"] = lector.intenta("resultados", lambda: self._resultados(m, puente, foto, lector))
        diagnostico = self.diagnosticar_modelo()
        foto["extra"] = {"diagnostico": diagnostico.get("avisos") if diagnostico["ok"] else None}
        if not diagnostico["ok"]:
            lector.falta("extra.diagnostico", diagnostico["error"])
        if tablas_crudas:
            foto["extra"]["tablas_csibridge"] = {
                t: lector.intenta("extra.tablas_csibridge[%s]" % t, lambda: lector.tabla(t)) for t in tablas_crudas}
        foto["no_leido"] = lector.no_leido
        r = pj.validar(foto)
        if not r.valido:
            raise ErrorApi("la foto leida no cumple el contrato y no se escribe: " + "; ".join(r.errores[:8]))
        with open(ruta, "x", encoding="utf-8") as f:
            json.dump(foto, f, ensure_ascii=False, indent=1)
        res = foto["resultados"] or {}
        return ok(archivo=ruta, puente=puente, modelo=archivo, huella=(foto["origen"]["huella"] or {}).get("valor"),
                  resumen={"luces": [x["longitud"] for x in foto["luces"]], "tendones": len(foto["tendones"]),
                           "casos": len(foto["casos"]), "combinaciones": len(foto["combinaciones"]),
                           "cortes": len(res.get("cortes", ())), "filas_de_fuerzas": len(res.get("fuerzas_tablero", ())),
                           "puntos_de_tension": len(res.get("tensiones", ())),
                           "fuerzas_por_viga": len(res.get("fuerzas_viga", ())),
                           "tablas_crudas": len(foto["extra"].get("tablas_csibridge", ()))},
                  no_leido=lector.no_leido, avisos=list(r.avisos))

    def _leer_foto(self, m, puente: str, archivo: str, descripcion: str, pj) -> dict:
        lec = Lector(m, puente)
        programa = lec.intenta("origen.nivel", lambda: llamar("GetProgramInfo", m.GetProgramInfo), [None, None, None])
        luces = lec.luces()
        tableros, vigas = lec.tableros([x["tablero"] for x in luces])
        en_disco = os.path.isabs(archivo) and os.path.exists(archivo)
        eje, pilas = lec.eje(), lec.pilas(luces)
        return {
            "formato": "puente", "version": pj.VERSION, "id": os.path.splitext(os.path.basename(archivo))[0] or puente,
            "descripcion": descripcion,
            "unidades": {"longitud": "m", "fuerza": "kN", "angulo": "grados", "pendiente": "m/m", "tension": "kPa",
                         "peso_especifico": "kN/m3", "temperatura": "C"},
            "proyecto": None,
            "origen": {"programa": "CSiBridge", "version": str(m.GetVersion()[0]), "nivel": programa[2],
                       "archivo": os.path.basename(archivo), "ruta": archivo or None,
                       "huella": lec.intenta("origen.huella", lambda: pj.huella_de(archivo)) if en_disco else None,
                       "extraido": time.strftime("%Y-%m-%dT%H:%M:%S"), "extractor": EXTRACTOR, "puente": puente,
                       "bloqueado": bool(m.GetModelIsLocked())},
            "eje": eje, "luces": luces, "materiales": lec.intenta("materiales", lec.materiales, []),
            "secciones": {"vigas": vigas, "tableros": tableros, "marcos": lec.intenta("secciones.marcos", lambda: lec.marcos(pilas), [])},
            "apoyos": lec.intenta("apoyos", lec.apoyos, []),
            "estribos": lec.intenta("estribos", lambda: lec.estribos(luces), []), "pilas": pilas,
            "diafragmas": lec.intenta("diafragmas", lambda: lec.diafragmas(luces), []),
            "tendones": lec.intenta("tendones", lambda: lec.tendones(eje), []),
            "patrones": lec.intenta("patrones", lec.patrones, []),
            "cargas": lec.intenta("cargas", lambda: lec.cargas(tableros[0]["ancho_total"]), []),
            "carga_viva": lec.intenta("carga_viva", lec.carga_viva),
            "casos": lec.casos(), "combinaciones": lec.intenta("combinaciones", lec.combinaciones, []),
            "resultados": None, "no_leido": [], "_lector": lec}

    def _resultados(self, m, puente: str, foto: dict, lector: Lector) -> dict:
        if not foto["origen"]["bloqueado"]:
            raise ErrorApi("el modelo no esta analizado")
        sup = m.BridgeAdvancedSuper
        cortes = []
        for i in range(llamar("CountSuperCut", sup.CountSuperCut, puente)[0]):
            lado, estacion = llamar("GetSuperCutLocation", sup.GetSuperCutLocation, puente, i)[:2]
            cortes.append({"indice": i, "estacion": round(estacion, 6), "lado": LADO_CORTE.get(lado)})
        res = {"reacciones_base": [], "cortes": cortes, "fuerzas_tablero": [], "tensiones": [], "fuerzas_viga": []}
        estaciones = sorted({c["estacion"] for c in cortes})
        centros = sorted({min(estaciones, key=lambda e: abs(e - (x["estacion_inicial"] + x["estacion_final"]) / 2))
                          for x in foto["luces"]}) if estaciones else []
        vigas = max((t["n_vigas"] or 0) for t in foto["secciones"]["tableros"])
        con_resultados = [c for c in foto["casos"] if c["analizado"] and c["tipo"] in ("estatico", "etapas", "movil")]
        for caso in con_resultados:
            nombre = caso["nombre"]
            lector.intenta("resultados[%s]" % nombre, lambda: self._resultados_del_caso(m, puente, caso, cortes, res))
        for nombre in [c["nombre"] for c in con_resultados] + [c["nombre"] for c in foto["combinaciones"]]:
            for estacion in centros:
                lector.intenta("resultados.fuerzas_viga[%s, %g]" % (nombre, estacion),
                               lambda: self._fuerzas_viga(puente, nombre, estacion, res))
                for viga in range(1, vigas + 1):
                    lector.intenta("resultados.tensiones[%s, %g, viga %d]" % (nombre, estacion, viga),
                                   lambda: self._tensiones(puente, nombre, estacion, viga, res))
        return res

    def _fuerzas_viga(self, puente: str, caso: str, estacion: float, res: dict) -> None:
        r = self.leer_fuerzas_por_viga(puente, caso, estacion)
        if not r["ok"]:
            raise ErrorApi(r["error"])
        for fila in r["vigas"]:
            res["fuerzas_viga"].append({"caso": caso, "estacion": estacion, "viga": fila["viga"],
                                        "valores": {k: v for k, v in fila.items() if k != "viga"}})

    def _resultados_del_caso(self, m, puente: str, caso: dict, cortes: list, res: dict) -> None:
        nombre = caso["nombre"]
        self._seleccionar(nombre)
        if caso["tipo"] != "movil":                         # en carga movil BaseReact da 0 sin avisar
            r = llamar("BaseReact", m.Results.BaseReact)
            for i in range(r[0]):
                res["reacciones_base"].append({"caso": nombre, "paso": r[3][i], "FX": r[4][i], "FY": r[5][i],
                                               "FZ": r[6][i], "MX": r[7][i], "MY": r[8][i], "MZ": r[9][i]})
        for corte in cortes:
            r = llamar("BridgeSuperCutForces", m.Results.BridgeSuperCutForces, puente, corte["indice"], *SEIS,
                       RESPUESTA_TOTAL)
            for i in range(r[0]):
                res["fuerzas_tablero"].append({
                    "caso": nombre, "corte": corte["indice"], "estacion": corte["estacion"], "tipo_paso": r[2][i],
                    "paso": r[3][i], "P": r[4][i], "V2": r[5][i], "V3": r[6][i], "T": r[7][i], "M2": r[8][i],
                    "M3": r[9][i]})

    def _tensiones(self, puente: str, caso: str, estacion: float, viga: int, res: dict) -> None:
        r = self.leer_tensiones_viga(puente, caso, estacion, viga)
        if not r["ok"]:
            raise ErrorApi(r["error"])
        for q in r["puntos"]:
            res["tensiones"].append({"caso": caso, "estacion": estacion, "viga": viga, "parte": q["parte"],
                                     "borde": q["borde"], "x": q["x"], "y": q["y"],
                                     "valores": {k: v for k, v in q.items() if k.startswith("tension")}})

    @herramienta
    def exportar_tablas(self, carpeta: str, tablas: list[str] | None = None) -> dict:
        """Vuelca tablas de la base de datos del modelo a una carpeta NUEVA de la carpeta segura: un CSV por tabla
        (UTF-8, con cabecera) y un indice.json con la huella del modelo. Solo lee. Sin tablas, saca todas las de
        DEFINICION del modelo que tengan datos (las importables: geometria, secciones, cargas, casos); para tablas
        de resultados, nombrelas en tablas (claves de list_tables): pueden ser muy grandes. Sirve para trabajar y
        para comparar dos versiones de un modelo sin CSiBridge abierto."""
        pj = contrato()
        carpeta = os.path.abspath(carpeta)
        self._ruta_nueva(os.path.join(carpeta, "indice.json"), ".json")
        if os.path.exists(carpeta):
            raise ValueError("la carpeta ya existe; no se sobrescribe")
        m = self._modelo()
        dt = m.DatabaseTables
        n, claves, nombres, importable, vacia = llamar("GetAllTables", dt.GetAllTables)[:5]
        todas = {claves[i]: (nombres[i], importable[i], vacia[i]) for i in range(n)}
        if tablas is None:
            pedidas = [k for k, (_nombre, imp, sin_datos) in todas.items() if imp != 0 and not sin_datos]
        else:
            pedidas = list(tablas)
            faltan = sorted(set(pedidas) - set(todas))
            if faltan:
                raise ValueError("tablas que no existen en este modelo: " + ", ".join(faltan))
        os.makedirs(carpeta)
        archivo = m.GetModelFilename(True) or ""
        hechas, fallidas = [], []
        for clave in pedidas:
            try:
                r = llamar("tabla " + clave, dt.GetTableForDisplayArray, clave, [], "All")
                campos, filas, datos = list(r[2] or ()), r[3], list(r[4] or ())
                if len(datos) != filas * len(campos):
                    raise ErrorApi("%d datos no son %d filas x %d campos" % (len(datos), filas, len(campos)))
                nombre = re.sub(r"[^A-Za-z0-9_-]+", "_", clave).strip("_") + ".csv"
                with open(os.path.join(carpeta, nombre), "x", encoding="utf-8-sig", newline="") as f:
                    w = csv.writer(f)
                    w.writerow(campos)
                    w.writerows(["" if v is None else v for v in datos[i * len(campos):(i + 1) * len(campos)]]
                                for i in range(filas))
                hechas.append({"clave": clave, "nombre": todas[clave][0], "archivo": nombre, "filas": filas,
                               "campos": campos})
            except Exception as e:
                logger.warning("exportar_tablas: fallo %s: %s", clave, e)
                fallidas.append({"clave": clave, "motivo": "%s: %s" % (type(e).__name__, e)})
        en_disco = os.path.isabs(archivo) and os.path.exists(archivo)
        indice = {"formato": "tablas-csibridge", "version": "1.0", "modelo": archivo,
                  "huella": pj.huella_de(archivo) if en_disco else None, "extraido": time.strftime("%Y-%m-%dT%H:%M:%S"),
                  "extractor": EXTRACTOR, "unidades_csibridge": m.GetPresentUnits(), "tablas": hechas, "fallidas": fallidas}
        with open(os.path.join(carpeta, "indice.json"), "x", encoding="utf-8") as f:
            json.dump(indice, f, ensure_ascii=False, indent=1)
        return ok(carpeta=carpeta, tablas=len(hechas), filas=sum(t["filas"] for t in hechas), fallidas=fallidas,
                  indice=os.path.join(carpeta, "indice.json"))
