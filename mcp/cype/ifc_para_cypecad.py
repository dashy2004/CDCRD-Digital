"""Deja un IFC de estructura solo con lo que CYPECAD lee en su entrada automatica
(IfcBuildingStorey, IfcColumn, IfcSlab, IfcRoof, IfcFooting, IfcWall, IfcBeam) y sin armaduras.

CYPECAD no convierte IfcBeam en vigas (solo las que pisan un cimiento) ni IfcWall en muros de carga:
las vigas y los muros especiales hay que introducirlos despues. Se dejan en el archivo como referencia.
Solo usa ifcopenshell: copia los elementos pedidos a un archivo nuevo y rehace sus relaciones.
Uso: python ifc_para_cypecad.py entrada.ifc salida.ifc [IfcColumn,IfcSlab,...]
"""
from __future__ import annotations

import collections
import json
import sys
from pathlib import Path

import ifcopenshell
import ifcopenshell.guid

CLASES = ["IfcColumn", "IfcSlab", "IfcRoof", "IfcFooting", "IfcWall", "IfcBeam"]


def filtrar(entrada: str, salida: str, clases: list[str] = CLASES) -> dict:
    f = ifcopenshell.open(entrada)
    g = ifcopenshell.file(schema=f.schema)
    antes = collections.Counter(e.is_a() for e in f.by_type("IfcProduct"))
    g.add(f.by_type("IfcProject")[0])
    quedan = {e.id() for c in clases for e in f.by_type(c)}
    # Estructura espacial: proyecto, solar, edificio y niveles (sin lo que cuelga de ellos).
    for rel in f.by_type("IfcRelAggregates"):
        if rel.RelatingObject.is_a("IfcSpatialStructureElement") or rel.RelatingObject.is_a("IfcProject"):
            hijos = [o for o in rel.RelatedObjects if o.is_a("IfcSpatialStructureElement")]
            if hijos:
                g.createIfcRelAggregates(ifcopenshell.guid.new(), None, None, None,
                                         g.add(rel.RelatingObject), [g.add(h) for h in hijos])
    for rel in f.by_type("IfcRelContainedInSpatialStructure"):
        dentro = [e for e in rel.RelatedElements if e.id() in quedan]
        if dentro:
            g.createIfcRelContainedInSpatialStructure(
                ifcopenshell.guid.new(), None, None, None, [g.add(e) for e in dentro], g.add(rel.RelatingStructure))
    for rel in f.by_type("IfcRelVoidsElement"):
        if rel.RelatingBuildingElement.id() in quedan:
            g.createIfcRelVoidsElement(ifcopenshell.guid.new(), None, None, None,
                                       g.add(rel.RelatingBuildingElement), g.add(rel.RelatedOpeningElement))
    for rel in f.by_type("IfcRelAssociatesMaterial"):
        objs = [o for o in rel.RelatedObjects if o.id() in quedan]
        if objs:
            g.createIfcRelAssociatesMaterial(ifcopenshell.guid.new(), None, None, None,
                                             [g.add(o) for o in objs], g.add(rel.RelatingMaterial))
    g.write(salida)
    despues = collections.Counter(e.is_a() for e in g.by_type("IfcProduct"))
    r = {"entrada": entrada, "salida": salida, "antes": dict(antes.most_common()),
         "despues": dict(despues.most_common()),
         "sin_nivel": sum(1 for c in clases for e in g.by_type(c) if not e.ContainedInStructure),
         "niveles": sorted((s.Name, round(s.Elevation or 0, 3)) for s in g.by_type("IfcBuildingStorey")),
         "mb": round(Path(salida).stat().st_size / 1e6, 1)}
    Path(salida).with_suffix(".resumen.json").write_text(json.dumps(r, ensure_ascii=False, indent=1), encoding="utf-8")
    return r


if __name__ == "__main__":
    cl = sys.argv[3].split(",") if len(sys.argv) > 3 else CLASES
    print(json.dumps(filtrar(sys.argv[1], sys.argv[2], cl), ensure_ascii=False, indent=1))
