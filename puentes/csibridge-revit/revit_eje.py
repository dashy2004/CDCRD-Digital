# -*- coding: utf-8 -*-
"""Levanta en Revit un puente sobre un eje (curva, peralte, esviaje) como solidos DirectShape.

Lee la geometria que escribe puente_eje.py. Corre dentro de Revit (IronPython 2.7 o 3.4):

    exec(cod, dict(globals(), DATOS=r"geometria.json", CODIGO=r"carpeta", ETAPAS=[...]))

Los solidos tienen las cotas del eje, pero no son parametricos: para cambiar algo se vuelven a generar.
"""
from __future__ import division  # IronPython 2.7: entero/entero no trunca
from io import open  # IronPython 2.7: el open propio no acepta encoding
import json
import math
import os
import sys
import clr
clr.AddReference("RevitAPI")

sys.path.insert(0, CODIGO)
for modulo in ("revit_comun", "malla"):
    sys.modules.pop(modulo, None)
import malla
import revit_comun
from revit_comun import DB, M, AVISOS, P, seq, log, transaccion, tipos, comentar, marcar, tipo_vista, seccion, vista, nota

with open(DATOS, encoding="utf-8") as f:
    D = json.load(f)
SALIDA = D["salida"].replace("/", "\\")
CARPETA = os.path.join(os.path.dirname(SALIDA), "salida")
BASE_NOM = os.path.splitext(os.path.basename(SALIDA))[0]
if not os.path.isdir(CARPETA):
    os.makedirs(CARPETA)
revit_comun.iniciar(CARPETA, BASE_NOM)
APP = __revit__.Application
BASE = r"C:\ProgramData\Autodesk\RVT %s" % APP.VersionNumber
LIB = globals().get("LIB") or BASE + r"\Libraries\English\US"

CATEGORIAS = {"losa": "OST_Floors", "viga": "OST_StructuralFraming", "cartela": "OST_StructuralFraming",
              "cabezal": "OST_StructuralFraming", "estribo": "OST_Walls", "columna": "OST_StructuralColumns"}
ZS = [p[2] for s in D["solidos"] for fila in s["secciones"] for p in fila]
XS = [p[0] for s in D["solidos"] for fila in s["secciones"] for p in fila]
YS = [p[1] for s in D["solidos"] for fila in s["secciones"] for p in fila]
ZMIN, ZMAX = min(ZS), max(ZS)
AVISO = ("DATOS DE EJEMPLO INVENTADOS. MEDIDA SUPUESTA: estribos, pilas, columnas y sus cotas. "
         "Sin zapatas, apoyos ni barandas. Solidos no parametricos.")


def buscar_doc():
    for d in APP.Documents:
        if d.PathName.lower() == SALIDA.lower():
            return d
    raise Exception("el proyecto no esta abierto: corra la etapa 'nuevo'")


def e_nuevo():
    for d in APP.Documents:
        if d.PathName.lower() == SALIDA.lower():
            raise Exception("ya esta abierto %s: use otro nombre de salida" % SALIDA)
    doc = APP.NewProjectDocument(BASE + r"\Templates\English\Structural Analysis-DefaultMetric.rte")
    so = DB.SaveAsOptions()
    so.OverwriteExistingFile = True
    doc.SaveAs(SALIDA, so)
    log("proyecto creado %s" % SALIDA)


def solido(caras):
    """Solido de Revit a partir de triangulos; devuelve (objetos, es_solido)."""
    b = DB.TessellatedShapeBuilder()
    b.OpenConnectedFaceSet(True)
    mat = DB.ElementId.InvalidElementId
    for c in caras:
        b.AddFace(DB.TessellatedFace(seq(DB.XYZ, [P(*p) for p in c]), mat))
    b.CloseConnectedFaceSet()
    b.Target = DB.TessellatedShapeBuilderTarget.AnyGeometry
    b.Fallback = DB.TessellatedShapeBuilderFallback.Mesh
    b.Build()
    r = b.GetBuildResult()
    objs = r.GetGeometricalObjects()
    return objs, str(r.Outcome) == "Solid"


def lazo(pts):
    cl = DB.CurveLoop()
    for a, b in zip(pts, pts[1:] + pts[:1]):
        if a.DistanceTo(b) > 0.005:  # pies; menos que eso Revit no admite la linea
            cl.Append(DB.Line.CreateBound(a, b))
    return cl


def liso(secciones):
    """Solido sin las aristas de los triangulos: extrusion si es un prisma vertical, si no loft."""
    opciones = DB.SolidOptions(DB.ElementId.InvalidElementId, DB.ElementId.InvalidElementId)
    horizontal = all(abs(p[2] - fila[0][2]) < 1e-9 for fila in secciones for p in fila)
    if horizontal:
        z0, z1 = secciones[0][0][2], secciones[-1][0][2]
        base = lazo([P(*p) for p in secciones[0 if z0 < z1 else -1]])
        return DB.GeometryCreationUtilities.CreateExtrusionGeometry(seq(DB.CurveLoop, [base]), DB.XYZ.BasisZ, abs(z1 - z0) * M, opciones)
    lazos = [lazo([P(*p) for p in malla.aplanar(fila)]) for fila in secciones]
    return DB.GeometryCreationUtilities.CreateLoftGeometry(seq(DB.CurveLoop, lazos), opciones)


def e_solidos(doc):
    def f():
        viejas = [d.Id for d in DB.FilteredElementCollector(doc).OfClass(DB.DirectShape)]
        if viejas:
            doc.Delete(seq(DB.ElementId, viejas))
        mallas, triangulados = [], []
        medidas = {}
        for s in D["solidos"]:
            caras = malla.triangulos(s["secciones"])
            try:
                forma = liso(s["secciones"])
                v = forma.Volume / M ** 3
                if abs(v - malla.volumen(caras)) > 0.02 * malla.volumen(caras):
                    raise Exception("el solido liso se aparta %.3f m3" % (v - malla.volumen(caras)))
                objs, es_solido = seq(DB.GeometryObject, [forma]), True
            except Exception as e:
                triangulados.append("%s (%s)" % (s["marca"], str(e)[:60]))
                objs, es_solido = solido(caras)
            cat = DB.ElementId(getattr(DB.BuiltInCategory, CATEGORIAS[s["clase"]]))
            if not DB.DirectShape.IsValidCategoryId(cat, doc):
                log("categoria no admitida para %s, va como modelo generico" % s["clase"])
                cat = DB.ElementId(DB.BuiltInCategory.OST_GenericModel)
            ds = DB.DirectShape.CreateElement(doc, cat)
            ds.SetShape(objs)
            ds.Name = s["marca"]
            marcar(ds, s["marca"])
            comentar(ds, s["clase"] + ("" if es_solido else " (malla, no solido)"))
            if not es_solido:
                mallas.append(s["marca"])
            medidas[s["marca"]] = malla.volumen(caras)
        doc.Regenerate()
        peor, suma, suma_revit = 0.0, 0.0, 0.0
        for ds in DB.FilteredElementCollector(doc).OfClass(DB.DirectShape):
            v = sum(g.Volume for g in ds.get_Geometry(DB.Options()) if isinstance(g, DB.Solid)) / M ** 3
            if v > 0:
                m = medidas[ds.Name]
                suma += m
                suma_revit += v
                peor = max(peor, abs(v - m) / m)
        log("%d solidos; como malla: %s" % (len(medidas), mallas or "ninguno"))
        log("con triangulos a la vista: %s" % (triangulados or "ninguno"))
        log("volumen en Revit %.3f m3, calculado %.3f m3, peor diferencia por pieza %.4f %%" % (suma_revit, suma, 100 * peor))

    transaccion(doc, "solidos del puente", f)


def texto_corte(c, con_estacion=True):
    t = "%s  est. %.2f  rasante %.3f\nperalte izq. %+.2f %%  der. %+.2f %%" % (
        c["nombre"], c["estacion"], c["rasante"], 100 * c["peralte_izq"], 100 * c["peralte_der"])
    if c["radio"]:
        t += "  R %.0f m" % c["radio"]
    if abs(c["esviaje_deg"]) > 0.05:
        t += "  esviaje %.1f grados" % c["esviaje_deg"]
    return t


def cortes():
    return [(c["nombre"], c) for c in D["centros"] + D["apoyos"]]


def e_vistas(doc):
    def f():
        for v in tipos(doc, DB.ViewSection) + tipos(doc, DB.ViewPlan) + tipos(doc, DB.View3D):
            if v.IsValidObject and (v.Name.startswith("EJE ") or v.Name.startswith("CORTE ")):
                doc.Delete(v.Id)
        base = "BASE %d" % math.floor(ZMIN)
        niv = ([n for n in tipos(doc, DB.Level) if n.Name == base] or [None])[0]
        if niv is None:
            niv = DB.Level.Create(doc, math.floor(ZMIN) * M)
            niv.Name = base
        planta = DB.ViewPlan.Create(doc, tipo_vista(doc, DB.ViewFamily.StructuralPlan).Id, niv.Id)
        planta.Name = "EJE PLANTA"
        planta.Scale = 250 if D["longitud"] > 50 else 200
        r = planta.GetViewRange()
        alto = (ZMAX + 3 - math.floor(ZMIN)) * M
        for plano, altura in ((DB.PlanViewPlane.TopClipPlane, alto), (DB.PlanViewPlane.CutPlane, alto - M),
                              (DB.PlanViewPlane.BottomClipPlane, -M), (DB.PlanViewPlane.ViewDepthPlane, -M)):
            r.SetLevelId(plano, niv.Id)
            r.SetOffset(plano, altura)
        planta.SetViewRange(r)
        planta.Discipline = DB.ViewDiscipline.Coordination
        largo = D["apoyos"][-1]["centro"][0]
        abajo, arriba = ZMIN - 2.0, ZMAX + 4.0  # sobre el plano de corte de la planta: salen las marcas
        ancho = max(XS) - min(XS) + 6
        seccion(doc, "EJE ELEVACION SOBRE LA CUERDA", ((min(XS) + max(XS)) / 2, min(YS) - 8, 0), DB.XYZ.BasisX, ancho,
                abajo, arriba, max(YS) - min(YS) + 10, 250 if D["longitud"] > 50 else 200)
        for nombre, c in cortes():
            es_centro = nombre.startswith("TRAMO")
            z = c["bordes"][0][2]
            # mirando hacia adelante: la derecha del avance queda a la derecha del papel
            # en los estribos el tablero empieza o acaba en la linea de apoyo: se corta 0.3 m adentro
            avance = {D["apoyos"][0]["nombre"]: 0.3, D["apoyos"][-1]["nombre"]: -0.3}.get(nombre, 0.0)
            origen = [c["centro"][0] + avance * c["adelante"][0], c["centro"][1] + avance * c["adelante"][1], 0]
            seccion(doc, "CORTE " + nombre, origen, DB.XYZ(c["derecha"][0], c["derecha"][1], 0), D["ancho"] + 4,
                    (z - 4.0) if es_centro else abajo, arriba, 0.6 if es_centro else 1.6, 100)
        iso = DB.View3D.CreateIsometric(doc, tipo_vista(doc, DB.ViewFamily.ThreeDimensional).Id)
        iso.Name = "EJE ISOMETRICA"
        iso.Scale = 250
        iso.DisplayStyle = DB.DisplayStyle.HLR
        for v in [vista(doc, "EJE ELEVACION SOBRE LA CUERDA")] + [vista(doc, "CORTE " + n) for n, _ in cortes()]:
            v.Discipline = DB.ViewDiscipline.Coordination
        for v in [planta, iso, vista(doc, "EJE ELEVACION SOBRE LA CUERDA")] + [vista(doc, "CORTE " + n) for n, _ in cortes()]:
            for bic in (DB.BuiltInCategory.OST_Levels, DB.BuiltInCategory.OST_Elev):
                cid = DB.ElementId(bic)
                if v.CanCategoryBeHidden(cid):
                    v.SetCategoryHidden(cid, True)
        # textos
        eje = [P(x, y, ZMAX + 2) for x, y, _ in D["eje"]]
        for a, b in zip(eje, eje[1:]):
            if a.DistanceTo(b) > 0.01:
                doc.Create.NewDetailCurve(planta, DB.Line.CreateBound(a, b))
        for c in D["apoyos"]:
            p = c["centro"]
            nota(doc, planta, P(p[0], p[1] - D["ancho"] / 2 - 4.5, ZMAX + 2), "%s  est. %.2f\nesviaje %.1f" % (c["nombre"], c["estacion"], c["esviaje_deg"]))
        for nombre, c in cortes():
            v = vista(doc, "CORTE " + nombre)
            z = c["bordes"][0][2]
            x, y = c["centro"][0], c["centro"][1]
            nota(doc, v, P(x, y, z + 2.2), texto_corte(c))
            for b in c["bordes"]:
                nota(doc, v, P(b[0], b[1], b[2] + 0.6), "%.3f" % b[2])
        e = vista(doc, "EJE ELEVACION SOBRE LA CUERDA")
        for c in D["apoyos"]:
            p = c["centro"]
            nota(doc, e, P(p[0], min(YS) - 2, c["rasante"] + 3.2), "%s\n%.3f" % (c["nombre"], c["rasante"]))
        if any(c["radio"] for _, c in cortes()):
            nota(doc, e, P(largo / 2 - 8, min(YS) - 2, abajo + 0.8),
                 "Proyeccion sobre la cuerda: las longitudes en curva se ven acortadas")

    transaccion(doc, "vistas del eje", f)


def tabla_apoyos():
    lineas = ["APOYO   ESTACION     ESVIAJE   RASANTE   PERALTE IZQ/DER      HUECO BAJO VIGAS"]
    for c in D["apoyos"]:
        lineas.append("%-6s  %9.2f    %6.1f    %7.3f   %+.2f %% / %+.2f %%   %.2f a %.2f m" % (
            c["nombre"], c["estacion"], c["esviaje_deg"], c["rasante"], 100 * c["peralte_izq"], 100 * c["peralte_der"], c["hueco"][0], c["hueco"][1]))
    lineas.append("Hueco: lo que ocuparian pedestales y apoyos, que los datos no traen.")
    lineas.append("Luces sobre el eje (m): " + " / ".join("%.2f" % l for l in D["luces"]))
    return "\n".join(lineas)


def e_laminas(doc):
    ruta = revit_comun.cajetin(doc, APP, LIB, os.path.join(os.path.dirname(SALIDA), "familias"))

    def f():
        tbid = revit_comun.tipo_cajetin(doc, ruta)
        for vieja in tipos(doc, DB.ViewSheet):
            if vieja.SheetNumber in ("E-01", "E-02", "E-03"):
                doc.Delete(vieja.Id)
        campos = revit_comun.campos_cajetin(D, D["nombre"])

        def hoja(num, nom, puestos):
            h = DB.ViewSheet.Create(doc, tbid.Id)
            h.SheetNumber = num
            h.Name = nom
            revit_comun.rellenar_cajetin(doc, h, campos)
            doc.Regenerate()
            revit_comun.poner_en_lamina(doc, h, puestos)
            revit_comun.nota_en_lamina(doc, h, 40, 17, AVISO)
            return h

        h = hoja("E-01", "PLANTA Y ELEVACION", [("EJE PLANTA", 340, 430), ("EJE ELEVACION SOBRE LA CUERDA", 340, 160)])
        revit_comun.nota_en_lamina(doc, h, 420, 320, tabla_apoyos())
        nombres = ["CORTE " + n for n, _ in cortes()]
        sitios = [(150 + 215 * (i % 3), 480 - 160 * (i // 3)) for i in range(len(nombres))]
        if len(nombres) > 9:
            raise Exception("demasiados cortes para una lamina")
        hoja("E-02", "SECCIONES TRANSVERSALES", [(n, x, y) for n, (x, y) in zip(nombres, sitios)])
        hoja("E-03", "ISOMETRICA", [("EJE ISOMETRICA", 340, 320)])

    transaccion(doc, "laminas del eje", f)


def e_controles(doc):
    """Mide en el modelo la cara superior e inferior de la losa y las compara con el eje."""
    v3 = vista(doc, "EJE ISOMETRICA")
    losa = [d for d in DB.FilteredElementCollector(doc).OfClass(DB.DirectShape) if d.Name == "LOSA"][0]
    ri = DB.ReferenceIntersector(losa.Id, DB.FindReferenceTarget.Face, v3)
    peor_z, peor_e, n = 0.0, 0.0, 0
    for c in D["controles"]:
        hits = sorted(set(round(h.GetReference().GlobalPoint.Z / M, 6)
                          for h in ri.Find(P(c["x"], c["y"], c["z"] + 5), DB.XYZ(0, 0, -1))))
        if len(hits) < 2:
            log("control sin dos caras en est. %.2f desfase %.2f: %s" % (c["estacion"], c["desfase"], hits))
            continue
        n += 1
        arriba, abajo = max(hits), min(hits)
        peor_z = max(peor_z, abs(arriba - c["z"]))
        peor_e = max(peor_e, abs((arriba - abajo) - c["espesor"]))
        log("est. %8.2f  d %+5.2f  losa en Revit %.4f  eje %.4f  espesor %.4f" % (c["estacion"], c["desfase"], arriba, c["z"], arriba - abajo))
    log("controles medidos %d de %d; peor diferencia de cota %.1f mm, de espesor %.1f mm" % (
        n, len(D["controles"]), 1000 * peor_z, 1000 * peor_e))


def e_exportar(doc):
    doc.Save()
    hojas = sorted([h for h in tipos(doc, DB.ViewSheet) if h.SheetNumber.startswith("E-")], key=lambda h: h.SheetNumber)
    op = DB.PDFExportOptions()
    op.FileName = BASE_NOM
    op.Combine = True
    op.PaperFormat = DB.ExportPaperFormat.ISO_A1
    op.ZoomType = DB.ZoomType.Zoom
    op.ZoomPercentage = 100
    ok = doc.Export(CARPETA, seq(DB.ElementId, [h.Id for h in hojas]), op)
    log("PDF: %s (%d laminas)" % (ok, len(hojas)))


ORDEN = [("nuevo", e_nuevo), ("solidos", e_solidos), ("vistas", e_vistas), ("controles", e_controles),
         ("laminas", e_laminas), ("exportar", e_exportar)]
log("--- etapas %s" % (ETAPAS,))
for nombre, fn in ORDEN:
    if nombre in ETAPAS:
        log("etapa " + nombre)
        if nombre == "nuevo":
            fn()
        else:
            fn(buscar_doc())
        log("etapa %s terminada" % nombre)
for l in revit_comun.LOG:
    print(l)
if AVISOS:
    print("AVISOS: %s" % sorted(set(AVISOS))[:12])
