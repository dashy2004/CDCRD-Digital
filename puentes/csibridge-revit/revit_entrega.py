# -*- coding: utf-8 -*-
"""Comprobacion del modelo contra los datos y entrega (IFC e imagenes). Dentro de Revit (IronPython 2.7 y 3).

Los volumenes salen de los solidos de cada elemento, no de los parametros: asi se ve cualquier
union o corte que Revit haya hecho por su cuenta.
"""
from __future__ import division  # IronPython 2.7: entero/entero no trunca
import io
import json
import os

from revit_comun import DB, M, log, seq, transaccion, tipos, marca, tipo_vista, vista

TOL = 0.001  # 0.1 % de volumen
TOL_SITIO = 0.01  # m
CATEGORIAS = {"vigas": "OST_StructuralFraming", "losa": "OST_Floors", "barreras": "OST_Walls",
              "apoyos": "OST_BridgeBearings", "estribos": "OST_Walls", "zapatas": "OST_StructuralFoundation",
              "pilotes": "OST_StructuralFoundation"}
M3 = 0.3048 ** 3


def _comentario(e):
    p = e.get_Parameter(DB.BuiltInParameter.ALL_MODEL_INSTANCE_COMMENTS)
    return (p.AsString() or "") if p else ""


def _grupos(doc):
    def de(clase):
        return list(DB.FilteredElementCollector(doc).OfClass(clase).WhereElementIsNotElementType())

    familias, muros, losas = de(DB.FamilyInstance), de(DB.Wall), de(DB.Floor)
    viga = int(DB.BuiltInCategory.OST_StructuralFraming)
    return {
        "vigas": [e for e in familias if e.Category.Id.Value == viga and marca(e).startswith("V")],
        "losa": [e for e in losas if _comentario(e) == "Losa de tablero"],
        "barreras": [e for e in muros if _comentario(e).startswith("Baranda")],
        "apoyos": [e for e in familias if marca(e).startswith("AP-")],
        "estribos": [e for e in muros if _comentario(e).startswith("Estribo:")],
        "zapatas": [e for e in losas if _comentario(e).startswith("Estribo: zapata")],
        "pilotes": [e for e in familias if marca(e).startswith("PIL-")],
    }


def _solidos(elemento):
    opc = DB.Options()
    opc.DetailLevel = DB.ViewDetailLevel.Fine

    def de(geometria):
        for g in geometria:
            if isinstance(g, DB.GeometryInstance):
                for s in de(g.GetInstanceGeometry()):
                    yield s
            elif isinstance(g, DB.Solid) and g.Volume > 0:
                yield g

    return list(de(elemento.get_Geometry(opc)))


def _caja(solidos):
    """(x0, x1, y0, y1, z0, z1) en metros, de los bordes de los solidos."""
    puntos = [p for s in solidos for borde in s.Edges for p in borde.Tessellate()]
    res = []
    for k in ("X", "Y", "Z"):
        res += [min(getattr(p, k) for p in puntos) / M, max(getattr(p, k) for p in puntos) / M]
    return res


def _salidas(carpeta, nombre):
    """Archivos propios que una corrida deja en la carpeta de salida."""
    return [os.path.join(carpeta, f) for f in os.listdir(carpeta)
            if f in (nombre + "-resumen.json", nombre + "-avisos.txt", nombre + ".ifc")
            or (f.startswith((nombre + "-isometrica", nombre + "-elevacion")) and f.endswith(".png"))]


def limpiar_salidas(carpeta, nombre, conservar_avisos=False):
    """Quita los resultados de una corrida anterior para que no se tomen por los de esta."""
    for ruta in _salidas(carpeta, nombre):
        if not (conservar_avisos and ruta.endswith("-avisos.txt")):
            os.remove(ruta)


def comprobar(doc, puente, carpeta, nombre, version):
    """Escribe <nombre>-resumen.json: piezas, volumen, sitio y categoria de cada pieza, contra los datos."""
    ruta = os.path.join(carpeta, nombre + "-resumen.json")
    if os.path.exists(ruta):
        os.remove(ruta)
    esperado, grupos, fallos, res = puente.cantidades(), _grupos(doc), [], {}
    sitios, cajas, vistas_marcas = puente.cajas(), [], set()
    for clave in sorted(esperado):
        n_esp, v_esp = esperado[clave]
        elementos = grupos[clave]
        volumen = 0.0
        categoria = int(getattr(DB.BuiltInCategory, CATEGORIAS[clave]))
        for e in elementos:
            solidos = _solidos(e)
            volumen += sum(s.Volume for s in solidos) * M3
            caja, ident = _caja(solidos), marca(e)
            cajas.append(caja)
            vistas_marcas.add(ident)
            if ident not in sitios:
                fallos.append("%s: marca %r no esta en los datos" % (clave, ident))
            elif max(abs(a - b) for a, b in zip(caja, sitios[ident])) > TOL_SITIO:
                fallos.append("%s fuera de sitio: %s, debe ser %s" % (ident, [round(c, 3) for c in caja],
                                                                      [round(c, 3) for c in sitios[ident]]))
            if e.Category.Id.Value != categoria:
                fallos.append("%s: categoria %s" % (ident, e.Category.Name))
        dif = abs(volumen - v_esp) / v_esp
        res[clave] = {"piezas": len(elementos), "piezas_esperadas": n_esp, "volumen_m3": round(volumen, 4),
                      "volumen_esperado_m3": round(v_esp, 4), "diferencia_pct": round(100 * dif, 5),
                      "categorias": sorted(set(e.Category.Name for e in elementos))}
        if len(elementos) != n_esp:
            fallos.append("%s: %d piezas, se esperaban %d" % (clave, len(elementos), n_esp))
        if dif > TOL:
            fallos.append("%s: volumen %.4f m3, se esperaban %.4f" % (clave, volumen, v_esp))
        log("%s: %d piezas, %.4f m3 (datos %.4f)" % (clave, len(elementos), volumen, v_esp))
    for ident in sorted(set(sitios) - vistas_marcas):
        fallos.append("falta la pieza %s" % ident)
    contados = set(e.Id.Value for elementos in grupos.values() for e in elementos)
    for cat in sorted(set(CATEGORIAS.values())):
        for e in DB.FilteredElementCollector(doc).OfCategory(getattr(DB.BuiltInCategory, cat)).WhereElementIsNotElementType():
            if e.Id.Value not in contados:
                fallos.append("elemento de mas: %s, id %d" % (e.Category.Name, e.Id.Value))
    extension = {}
    for i, k in enumerate(("x", "y", "z")):
        extension[k] = [round(min(c[2 * i] for c in cajas), 3), round(max(c[2 * i + 1] for c in cajas), 3)]
    avisos = [a.GetDescriptionText() for a in doc.GetWarnings()]
    anotados = os.path.join(carpeta, nombre + "-avisos.txt")
    if os.path.exists(anotados):
        with io.open(anotados, encoding="utf-8") as f:
            avisos += f.read().splitlines()
    avisos = sorted(set(avisos))
    fallos += ["aviso de Revit: %s" % a for a in avisos]
    datos = {"puente": puente.datos.get("nombre"), "revit": version, "comprobacion": res, "extension_m": extension,
             "avisos_del_modelo": avisos, "fallos": fallos}
    with io.open(ruta, "w", encoding="utf-8") as f:
        f.write(json.dumps(datos, ensure_ascii=False, indent=1))
    log("extension x %s y %s z %s; avisos del modelo %d; fallos %s" % (extension["x"], extension["y"], extension["z"], len(avisos), fallos))
    log("resumen %s" % ruta)


VISTAS = (("ENTREGA ISOMETRICA", None), ("ENTREGA ELEVACION", (0.0, 1.0, 0.0)))


def _vista_3d(doc, nombre, mirada):
    vieja = vista(doc, nombre)
    if vieja is not None:
        doc.Delete(vieja.Id)
    v = DB.View3D.CreateIsometric(doc, tipo_vista(doc, DB.ViewFamily.ThreeDimensional).Id)
    v.Name = nombre
    if mirada is not None:
        v.SetOrientation(DB.ViewOrientation3D(DB.XYZ(0, -1000, 0), DB.XYZ.BasisZ, DB.XYZ(*mirada)))
    v.Discipline = DB.ViewDiscipline.Coordination  # con la estructural no se ven las barreras
    v.DetailLevel = DB.ViewDetailLevel.Fine
    v.DisplayStyle = DB.DisplayStyle.ShadingWithEdges
    for cat in (DB.BuiltInCategory.OST_Levels, DB.BuiltInCategory.OST_Grids, DB.BuiltInCategory.OST_Sections):
        try:
            v.SetCategoryHidden(DB.ElementId(cat), True)
        except Exception as e:
            log("%s: no se oculta %s: %s" % (nombre, cat, str(e)[:80]))
    return v


def entregar(doc, carpeta, nombre):
    """IFC4 con cantidades base y una imagen PNG por vista 3D. Se detiene si algo no sale."""
    for ruta in _salidas(carpeta, nombre):
        if ruta.endswith((".ifc", ".png")):
            os.remove(ruta)
    hechas = []
    transaccion(doc, "vistas de entrega", lambda: hechas.extend(_vista_3d(doc, n, m) for n, m in VISTAS))
    for v in hechas:
        o = DB.ImageExportOptions()
        o.ExportRange = DB.ExportRange.SetOfViews
        o.SetViewsAndSheets(seq(DB.ElementId, [v.Id]))
        o.FilePath = os.path.join(carpeta, nombre + "-" + v.Name.split()[-1].lower())
        o.HLRandWFViewsFileType = DB.ImageFileType.PNG
        o.ShadowViewsFileType = DB.ImageFileType.PNG
        o.ZoomType = DB.ZoomFitType.FitToPage
        o.FitDirection = DB.FitDirectionType.Horizontal
        o.PixelSize = 2400
        doc.ExportImage(o)
        log("imagen %s" % o.FilePath)

    def ifc():
        o = DB.IFCExportOptions()
        o.FileVersion = DB.IFCVersion.IFC4
        o.ExportBaseQuantities = True
        if not doc.Export(carpeta, nombre + ".ifc", o):
            raise Exception("Revit no exporto el IFC")

    transaccion(doc, "exportar IFC", ifc)
    hay = [os.path.basename(r) for r in _salidas(carpeta, nombre)]
    if nombre + ".ifc" not in hay or len([f for f in hay if f.endswith(".png")]) < len(VISTAS):
        raise Exception("faltan archivos de entrega en %s: %s" % (carpeta, hay))
    doc.Save(DB.SaveOptions())
    log("guardado")
