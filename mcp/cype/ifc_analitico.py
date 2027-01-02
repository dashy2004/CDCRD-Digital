"""Del texto de ETABS a un IFC 2x3 de analisis estructural (nudos y barras), que es lo que
CYPE 3D lee en su entrada automatica: IfcStructuralAnalysisModel, IfcStructuralPointConnection,
IfcStructuralCurveMember, IfcBoundaryNodeCondition e IfcRelConnectsStructuralMember.

No lleva muros ni losas: esa via de CYPE 3D solo trae barras. Lo que se deja fuera se cuenta.
Uso: python ifc_analitico.py modelo.$et salida.ifc [--tipos COLUMN,BEAM,BRACE] [--zmin m] [--material acero|hormigon]
"""
from __future__ import annotations

import argparse
import json
import re
import xml.etree.ElementTree as ET
from pathlib import Path

import ifcopenshell
import ifcopenshell.guid

import e2k

PULG = 0.0254
BIBLIOTECAS = [Path(r"C:\Program Files\Computers and Structures\ETABS 23\Property Libraries\AISC14.xml")]


def _fraccion(txt: str) -> str:
    """'3/8' -> '.375' para casar HSS8X8X3/8 con HSS8X8X.375."""
    def cambia(m: re.Match) -> str:
        return f"{int(m.group(1)) / int(m.group(2)):.3f}".lstrip("0")
    return re.sub(r"(?<![\d-])(\d+)/(\d+)", cambia, txt)


def cargar_perfiles() -> dict[str, dict]:
    """Perfiles de la biblioteca AISC que instala ETABS, en metros."""
    perfiles: dict[str, dict] = {}
    for ruta in BIBLIOTECAS:
        if not ruta.exists():
            continue
        for nodo in ET.parse(ruta).getroot():
            tipo = nodo.tag.split("}")[-1]
            d = {h.tag.split("}")[-1]: h.text for h in nodo}
            if "LABEL" not in d:
                continue
            num = {k: float(v) * PULG for k, v in d.items() if k in ("D", "BF", "TF", "TW", "B", "T", "OD", "HT")}
            perfiles[_fraccion(d["LABEL"]).upper()] = {"tipo": tipo, **num}
    return perfiles


class Escritor:
    def __init__(self, nombre: str):
        self.f = ifcopenshell.file(schema="IFC2X3")
        f = self.f
        persona = f.createIfcPerson(None, "CDCRD", None)
        org = f.createIfcOrganization(None, "CDCRD-Digital")
        pyo = f.createIfcPersonAndOrganization(persona, org)
        app = f.createIfcApplication(org, "0.1", "cype-herramientas", "cdcrd-cype")
        self.dueno = f.createIfcOwnerHistory(pyo, app, None, "ADDED", None, None, None, 0)
        unidades = f.createIfcUnitAssignment([
            f.createIfcSIUnit(None, "LENGTHUNIT", None, "METRE"),
            f.createIfcSIUnit(None, "PLANEANGLEUNIT", None, "RADIAN"),
            f.createIfcSIUnit(None, "FORCEUNIT", None, "NEWTON"),
        ])
        origen = f.createIfcAxis2Placement3D(f.createIfcCartesianPoint((0.0, 0.0, 0.0)), None, None)
        self.ctx = f.createIfcGeometricRepresentationContext(None, "Model", 3, 1e-5, origen, None)
        self.proyecto = f.createIfcProject(self._id(), self.dueno, nombre, None, None, None, None, [self.ctx], unidades)
        self.sitio = f.createIfcLocalPlacement(None, origen)
        self.modelo = f.createIfcStructuralAnalysisModel(
            self._id(), self.dueno, nombre, None, None, "LOADING_3D", None, None, None)
        self.nudos: dict[tuple[int, int, int], tuple] = {}
        self.miembros: list = []
        self.perfiles: dict[str, object] = {}
        self.materiales: dict[str, object] = {}
        self.por_perfil: dict[str, list] = {}
        self.por_material: dict[str, list] = {}

    def _id(self) -> str:
        return ifcopenshell.guid.new()

    def nudo(self, xyz: tuple[float, float, float], apoyo: str | None = None):
        clave = tuple(round(c * 1000) for c in xyz)
        if clave in self.nudos:
            return self.nudos[clave]
        f = self.f
        vert = f.createIfcVertexPoint(f.createIfcCartesianPoint(tuple(float(c) for c in xyz)))
        rep = f.createIfcTopologyRepresentation(self.ctx, "Analysis", "Vertex", [vert])
        cond = None
        if apoyo:
            gdl = apoyo.split()
            # IFC 2x3: rigidez real; -1 es infinita (coaccionado) y 0 es libre.
            fijo = lambda g: -1.0 if g in gdl else 0.0  # noqa: E731
            cond = f.createIfcBoundaryNodeCondition(
                "Apoyo " + apoyo, *[fijo(g) for g in ("UX", "UY", "UZ", "RX", "RY", "RZ")])
        n = f.createIfcStructuralPointConnection(
            self._id(), self.dueno, f"N{len(self.nudos) + 1}", None, None, self.sitio,
            f.createIfcProductDefinitionShape(None, None, [rep]), cond)
        self.nudos[clave] = (n, vert)
        return self.nudos[clave]

    def barra(self, nombre: str, tipo: str, xi, xj, perfil: str, material: str, api=None, apj=None):
        f = self.f
        (ni, vi), (nj, vj) = self.nudo(xi, api), self.nudo(xj, apj)
        rep = f.createIfcTopologyRepresentation(self.ctx, "Analysis", "Edge", [f.createIfcEdge(vi, vj)])
        m = f.createIfcStructuralCurveMember(
            self._id(), self.dueno, nombre, tipo, None, self.sitio,
            f.createIfcProductDefinitionShape(None, None, [rep]), "RIGID_JOINED_MEMBER")
        for n in (ni, nj):
            f.createIfcRelConnectsStructuralMember(self._id(), self.dueno, None, None, m, n, None, None, None, None)
        self.miembros.append(m)
        self.por_perfil.setdefault(perfil, []).append(m)
        self.por_material.setdefault(material, []).append(m)
        return m

    def perfil(self, nombre: str, d: dict):
        f, eje = self.f, None
        t = d["tipo"]
        if t == "rect":
            p = f.createIfcRectangleProfileDef("AREA", nombre, eje, d["b"], d["h"])
        elif t == "tubo":
            p = f.createIfcCircleHollowProfileDef("AREA", nombre, eje, d["d"] / 2, d["t"])
        elif t == "cajon":
            p = f.createIfcRectangleHollowProfileDef("AREA", nombre, eje, d["b"], d["h"], d["t"], None, None)
        else:
            p = f.createIfcIShapeProfileDef("AREA", nombre, eje, d["b"], d["h"], d["tw"], d["tf"], None)
        self.perfiles[nombre] = p

    def cerrar(self, ruta: str, mats: dict[str, dict]):
        f = self.f
        for nombre, miembros in self.por_perfil.items():
            props = f.createIfcStructuralProfileProperties(nombre, self.perfiles[nombre])
            f.createIfcRelAssociatesProfileProperties(
                self._id(), self.dueno, None, None, miembros, props, None, None)
        for nombre, miembros in self.por_material.items():
            f.createIfcRelAssociatesMaterial(
                self._id(), self.dueno, None, None, miembros, f.createIfcMaterial(nombre))
        todo = [n for n, _ in self.nudos.values()] + self.miembros
        f.createIfcRelAssignsToGroup(self._id(), self.dueno, None, None, todo, None, self.modelo)
        f.write(ruta)


def dimensiones(nombre: str, sec: dict, biblioteca: dict, k: float) -> dict | None:
    forma = sec.get("SHAPE", "")
    if forma == "Concrete Rectangular":
        return {"tipo": "rect", "b": float(sec["B"]) * k, "h": float(sec["D"]) * k}
    if forma == "Steel Pipe":
        return {"tipo": "tubo", "d": float(sec["D"]) * k, "t": float(sec["T"]) * k}
    p = biblioteca.get(_fraccion(forma).upper())
    if not p:
        return None
    if p["tipo"] == "STEEL_I_SECTION":
        return {"tipo": "I", "b": p["BF"], "h": p["D"], "tw": p["TW"], "tf": p["TF"]}
    if p["tipo"] == "STEEL_BOX" or "HT" in p:
        return {"tipo": "cajon", "b": p.get("B", p.get("BF")), "h": p.get("HT", p.get("D")), "t": p.get("TW", p.get("TF", p.get("T")))}
    return None


def convertir(entrada: str, salida: str, tipos: set[str], zmin: float | None, clase: str | None) -> dict:
    m = e2k.leer(entrada)
    k = m.a_metros
    biblioteca = cargar_perfiles()
    w = Escritor(Path(salida).stem)
    apoyo_en = {}
    for (punto, piso), gdl in m.apoyos.items():
        c = tuple(round(v * k * 1000) for v in m.cota(punto, piso))
        apoyo_en[c] = "UX UY UZ RX RY RZ" if gdl == "RESORTE" else gdl
    resumen = {"entrada": entrada, "barras": 0, "por_tipo": {}, "por_seccion": {}, "omitidas": {},
               "resortes_tratados_como_empotramiento": sum(1 for g in m.apoyos.values() if g == "RESORTE"),
               "areas_no_exportadas": len(m.areas)}

    def omite(motivo: str):
        resumen["omitidas"][motivo] = resumen["omitidas"].get(motivo, 0) + 1

    for b in m.barras():
        if b.tipo not in tipos:
            omite("tipo " + b.tipo)
            continue
        xi, xj = tuple(c * k for c in b.xyz_i), tuple(c * k for c in b.xyz_j)
        if zmin is not None and max(xi[2], xj[2]) < zmin:
            omite("bajo zmin")
            continue
        sec = m.secciones.get(b.seccion, {})
        mat = m.materiales.get(sec.get("MATERIAL", ""), {})
        es_acero = mat.get("TYPE", "").lower() == "steel"
        if clase and ((clase == "acero") != es_acero):
            omite("otro material")
            continue
        if b.seccion not in w.perfiles:
            d = dimensiones(b.seccion, sec, biblioteca, k)
            if d is None:
                omite("seccion sin medidas: " + b.seccion)
                continue
            w.perfil(b.seccion, d)
        ap = lambda x: apoyo_en.get(tuple(round(c * 1000) for c in x))  # noqa: E731
        w.barra(b.nombre + "@" + b.piso, b.tipo, xi, xj, b.seccion, sec.get("MATERIAL", "?"), ap(xi), ap(xj))
        resumen["barras"] += 1
        resumen["por_tipo"][b.tipo] = resumen["por_tipo"].get(b.tipo, 0) + 1
        resumen["por_seccion"][b.seccion] = resumen["por_seccion"].get(b.seccion, 0) + 1
    resumen["nudos"] = len(w.nudos)
    resumen["nudos_con_apoyo"] = sum(1 for n, _ in w.nudos.values() if n.AppliedCondition)
    w.cerrar(salida, m.materiales)
    resumen["salida"] = salida
    return resumen


if __name__ == "__main__":
    a = argparse.ArgumentParser()
    a.add_argument("entrada")
    a.add_argument("salida")
    a.add_argument("--tipos", default="COLUMN,BEAM,BRACE")
    a.add_argument("--zmin", type=float)
    a.add_argument("--material", choices=["acero", "hormigon"])
    o = a.parse_args()
    r = convertir(o.entrada, o.salida, set(o.tipos.upper().split(",")), o.zmin, o.material)
    Path(o.salida).with_suffix(".resumen.json").write_text(json.dumps(r, ensure_ascii=False, indent=1), encoding="utf-8")
    print(json.dumps({k: v for k, v in r.items() if k != "por_seccion"}, ensure_ascii=False, indent=1))
