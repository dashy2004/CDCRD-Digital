# -*- coding: utf-8 -*-
"""Puente de vigas I (luces rectas) -> proyecto Revit nuevo con vistas acotadas y laminas.

Se ejecuta dentro de Revit (pyRevit Routes / IronPython 3), POR ETAPAS, para que cada
llamada dure poco. Variables globales que espera:
  DATOS  ruta del JSON (metros)
  ETAPAS lista con: nuevo, base, vigas, tablero, apoyos, estribos, pilas, cables,
         vistas, cotas, tablas, laminas, exportar
  CODIGO carpeta de este script (para importar puente_datos)
  LIB    (opcional) carpeta de la libreria de familias de Revit
Cada etapa anota su avance en la carpeta 'salida', junto al .rvt (archivo *-progreso.log).
"""
import math
import os
import time
import clr
clr.AddReference("RevitAPI")
import Autodesk.Revit.DB as DB
from System.Collections.Generic import List

import sys
sys.path.insert(0, CODIGO)
import puente_datos

M = 1.0 / 0.3048
T0 = time.time()
LOG, AVISOS = [], []
D = puente_datos.cargar(DATOS)
PU = puente_datos.Puente(D)
SALIDA = D["salida"].replace("/", "\\")
CARPETA = os.path.join(os.path.dirname(SALIDA), "salida")
BASE_NOM = os.path.splitext(os.path.basename(SALIDA))[0]
if not os.path.isdir(CARPETA):
    os.makedirs(CARPETA)
APP = __revit__.Application
BASE = r"C:\ProgramData\Autodesk\RVT %s" % APP.VersionNumber
LIB = globals().get("LIB") or BASE + r"\Libraries\English\US"

def log(msg):
    linea = "[%5.1fs] %s" % (time.time() - T0, msg)
    LOG.append(linea)
    with open(os.path.join(CARPETA, BASE_NOM + "-progreso.log"), "a", encoding="utf-8") as f:
        f.write(time.strftime("%H:%M:%S ") + linea + "\n")


def P(x, y, z):
    return DB.XYZ(x * M, y * M, z * M)


def seq(tipo, items):
    lst = List[tipo]()
    for i in items:
        lst.Add(i)
    return lst


class Silencio(DB.IFailuresPreprocessor):
    def PreprocessFailures(self, fa):
        for f in list(fa.GetFailureMessages()):
            if f.GetSeverity() == DB.FailureSeverity.Warning:
                AVISOS.append(f.GetDescriptionText())
                fa.DeleteWarning(f)
            else:
                AVISOS.append("ERROR: " + f.GetDescriptionText())
                return DB.FailureProcessingResult.ProceedWithRollBack
        return DB.FailureProcessingResult.Continue


def transaccion(doc, nombre, fn):
    t = DB.Transaction(doc, nombre)
    t.Start()
    opc = t.GetFailureHandlingOptions()
    opc.SetFailuresPreprocessor(Silencio())
    opc.SetForcedModalHandling(False)
    opc.SetClearAfterRollback(True)
    t.SetFailureHandlingOptions(opc)
    try:
        r = fn()
        log("%s: cuerpo listo, confirmando" % nombre)
        estado = t.Commit()
        log("%s: %s" % (nombre, estado))
        if estado != DB.TransactionStatus.Committed:
            raise Exception("%s no se confirmo (%s): %s" % (nombre, estado, AVISOS[-3:]))
        return r
    except Exception as e:
        if t.HasStarted() and not t.HasEnded():
            t.RollBack()
        log("%s: FALLO %s" % (nombre, str(e)[:300]))
        raise


def tipos(doc, clase):
    return list(DB.FilteredElementCollector(doc).OfClass(clase).ToElements())


def nombre_de(e):
    p = e.get_Parameter(DB.BuiltInParameter.SYMBOL_NAME_PARAM)
    return p.AsString() if p else DB.Element.Name.__get__(e)


def cargar_familia(doc, ruta):
    nom = os.path.splitext(os.path.basename(ruta))[0]
    ya = [f for f in tipos(doc, DB.Family) if f.Name == nom]
    if ya:
        return ya[0]
    ref = clr.Reference[DB.Family]()
    doc.LoadFamily(ruta, ref)
    if ref.Value is None:
        raise Exception("no se cargo la familia " + ruta)
    return ref.Value


def simbolo(doc, fam, nombre, params):
    """Duplica el primer tipo de la familia como `nombre` y fija parametros en metros."""
    ids = list(fam.GetFamilySymbolIds())
    ya = [doc.GetElement(i) for i in ids if nombre_de(doc.GetElement(i)) == nombre]
    s = ya[0] if ya else doc.GetElement(ids[0]).Duplicate(nombre)
    for k, v in params.items():
        p = s.LookupParameter(k)
        if p is None or p.IsReadOnly:
            log("parametro %s no editable en %s" % (k, fam.Name))
            continue
        p.Set(v * M)
    if not s.IsActive:
        s.Activate()
    return s


def tipo_compuesto(doc, clase, filtro, nombre, espesor):
    """Duplica un tipo de muro/losa como tipo de una sola capa del espesor pedido."""
    existentes = tipos(doc, clase)
    for t in existentes:
        if nombre_de(t) == nombre:
            return t
    base = [t for t in existentes if filtro(t)][0]
    nuevo = base.Duplicate(nombre)
    cs = nuevo.GetCompoundStructure()
    k = cs.StructuralMaterialIndex
    mat = cs.GetLayers()[k if k >= 0 else 0].MaterialId
    capas = seq(DB.CompoundStructureLayer, [DB.CompoundStructureLayer(espesor * M, DB.MaterialFunctionAssignment.Structure, mat)])
    simple = DB.CompoundStructure.CreateSimpleCompoundStructure(capas)
    simple.EndCap = DB.EndCapCondition.NoEndCap  # la estructura nueva trae una que las losas rechazan
    if clase is DB.WallType:
        simple.SetNumberOfShellLayers(DB.ShellLayerType.Interior, 0)
        simple.SetNumberOfShellLayers(DB.ShellLayerType.Exterior, 0)
    nuevo.SetCompoundStructure(simple)
    return nuevo


def muro_basico(t):
    return t.Kind == DB.WallKind.Basic


def losa_fundacion(t):
    return t.IsFoundationSlab and t.GetCompoundStructure() is not None


def comentar(e, texto):
    p = e.get_Parameter(DB.BuiltInParameter.ALL_MODEL_INSTANCE_COMMENTS)
    if p and not p.IsReadOnly:
        p.Set(texto)


def marcar(e, texto):
    p = e.get_Parameter(DB.BuiltInParameter.ALL_MODEL_MARK)
    if p and not p.IsReadOnly:
        p.Set(texto)


def marca(e):
    p = e.get_Parameter(DB.BuiltInParameter.ALL_MODEL_MARK)
    return (p.AsString() or "") if p else ""


def rect_loop(x0, y0, x1, y1, z):
    pts = [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]
    lazo = DB.CurveLoop()
    for i in range(4):
        a, b = pts[i], pts[(i + 1) % 4]
        lazo.Append(DB.Line.CreateBound(P(a[0], a[1], z), P(b[0], b[1], z)))
    return lazo


# ---------------------------------------------------------------- geometria de datos (puente_datos)
luces, Xs, L = PU.luces, PU.xs, PU.largo
V, SEC, LOSA = D["vigas"], PU.seccion, D["losa"]
N, SEP, GAP, YS, W = PU.n, PU.sep, PU.holgura, PU.ys, PU.ancho
E_LOSA, CANTO = PU.e_losa, PU.canto
Z_VIGA_TOP, Z_FONDO, Z_ASIENTO, Z_CIM = PU.z_viga_top, PU.z_fondo, PU.z_asiento, PU.z_cim
EST = D["estribo"]

def buscar_doc():
    for d in APP.Documents:
        if not d.IsFamilyDocument and d.PathName and d.PathName.lower() == SALIDA.lower():
            return d
    raise Exception("el proyecto de prueba no esta abierto: corre la etapa 'nuevo'")


def niveles(doc):
    return dict((x.Name, x) for x in tipos(doc, DB.Level))


def ejes(doc):
    g = dict((x.Name, x) for x in tipos(doc, DB.Grid))
    ev = [g["V%d" % (i + 1)] for i in range(N)]
    et = [g[("E1" if i == 0 else "E2") if i in (0, len(Xs) - 1) else "P%d" % i] for i in range(len(Xs))]
    return ev, et


def vigas_de(doc):
    cat = DB.FilteredElementCollector(doc).OfCategory(DB.BuiltInCategory.OST_StructuralFraming).WhereElementIsNotElementType()
    return sorted([b for b in cat if marca(b).startswith("V")], key=marca)


def tablero_de(doc):
    for f in tipos(doc, DB.Floor):
        p = f.get_Parameter(DB.BuiltInParameter.ALL_MODEL_INSTANCE_COMMENTS)
        if p and p.AsString() == "Losa de tablero":
            return f
    raise Exception("no hay losa de tablero")


def vista(doc, nombre):
    for v in tipos(doc, DB.View):
        if not v.IsTemplate and v.Name == nombre:
            return v
    return None


# ---------------------------------------------------------------- etapas
def e_nuevo():
    if os.path.exists(SALIDA):
        for d in APP.Documents:
            if d.PathName and d.PathName.lower() == SALIDA.lower():
                raise Exception("ya hay un proyecto abierto en %s: cambia 'salida' o cierralo" % SALIDA)
    log("creando proyecto desde la plantilla")
    doc = APP.NewProjectDocument(BASE + r"\Templates\English\Structural Analysis-DefaultMetric.rte")
    log("proyecto creado, guardando")
    so = DB.SaveAsOptions()
    so.OverwriteExistingFile = True
    so.MaximumBackups = 1
    doc.SaveAs(SALIDA, so)
    log("guardado %s" % SALIDA)


def e_base(doc):
    def f():
        viejos = [x.Id for x in tipos(doc, DB.Level)]
        niv = {}
        for nom, z in [("TABLERO", 0.0), ("FONDO DE VIGA", Z_FONDO), ("ASIENTO", Z_ASIENTO), ("CIMENTACION", Z_CIM)]:
            lv = DB.Level.Create(doc, z * M)
            lv.Name = nom
            niv[nom] = lv
        doc.Delete(seq(DB.ElementId, viejos))
        todos = []
        for i, y in enumerate(YS):
            g = DB.Grid.Create(doc, DB.Line.CreateBound(P(-3.0, y, 0), P(L + 3.0, y, 0)))
            g.Name = "V%d" % (i + 1)
            todos.append(g)
        for i, x in enumerate(Xs):
            g = DB.Grid.Create(doc, DB.Line.CreateBound(P(x, -W / 2 - 3.0, 0), P(x, W / 2 + 3.0, 0)))
            g.Name = ("E%d" % (1 if i == 0 else 2)) if i in (0, len(Xs) - 1) else "P%d" % i
            todos.append(g)
        for g in todos:
            g.SetVerticalExtents((Z_CIM - 1.0) * M, 2.0 * M)

    transaccion(doc, "niveles y ejes", f)


def e_vigas(doc):
    def f():
        niv = niveles(doc)
        fam = cargar_familia(doc, LIB + r"\Structural Framing\Precast Concrete\M_Precast-I Shaped Beam.rfa")
        log("familia de viga cargada")
        tipo = simbolo(doc, fam, "VIGA-I-%d" % round(CANTO * 100), puente_datos.parametros_familia_i(SEC))
        for j in range(len(luces)):
            x0, x1 = PU.tramo(j)
            for i, y in enumerate(YS):
                c = DB.Line.CreateBound(P(x0, y, Z_VIGA_TOP), P(x1, y, Z_VIGA_TOP))
                b = doc.Create.NewFamilyInstance(c, tipo, niv["TABLERO"], DB.Structure.StructuralType.Beam)
                DB.Structure.StructuralFramingUtils.DisallowJoinAtEnd(b, 0)
                DB.Structure.StructuralFramingUtils.DisallowJoinAtEnd(b, 1)
                marcar(b, "V%02d-T%d" % (i + 1, j + 1))

    transaccion(doc, "vigas I", f)


def e_tablero(doc):
    def f():
        niv = niveles(doc)
        ft = tipo_compuesto(doc, DB.FloorType, lambda t: not t.IsFoundationSlab and t.GetCompoundStructure() is not None,
                            "LOSA-TABLERO-%dcm" % round(E_LOSA * 100), E_LOSA)
        piso = DB.Floor.Create(doc, seq(DB.CurveLoop, [rect_loop(0.0, -W / 2, L, W / 2, 0.0)]), ft.Id, niv["TABLERO"].Id, True, None, 0.0)
        comentar(piso, "Losa de tablero")
        br = D["baranda"]
        wt = tipo_compuesto(doc, DB.WallType, muro_basico, "BARANDA-%dcm" % round(br["ancho_m"] * 100), br["ancho_m"])
        for y in (-W / 2 + br["ancho_m"] / 2, W / 2 - br["ancho_m"] / 2):
            w = DB.Wall.Create(doc, DB.Line.CreateBound(P(0, y, 0), P(L, y, 0)), wt.Id, niv["TABLERO"].Id, br["alto_m"] * M, 0.0, False, False)
            comentar(w, "Baranda (dimension supuesta)")

    transaccion(doc, "losa y barandas", f)


def familia_apoyo():
    """Familia propia del apoyo: prisma centrado. Devuelve la ruta .rfa."""
    a = D["apoyo"]
    carpeta = os.path.join(os.path.dirname(SALIDA), "familias")
    if not os.path.isdir(carpeta):
        os.makedirs(carpeta)
    destino = os.path.join(carpeta, "APOYO-%dx%d.rfa" % (round(a["largo_m"] * 100), round(a["ancho_m"] * 100)))
    log("familia de apoyo: documento nuevo")
    fdoc = APP.NewFamilyDocument(BASE + r"\Family Templates\English\Metric Generic Model.rft")

    def f():
        try:
            cat = fdoc.Settings.Categories.get_Item(DB.BuiltInCategory.OST_BridgeBearings)
            fdoc.OwnerFamily.FamilyCategory = cat
            log("categoria de la familia: %s" % cat.Name)
        except Exception as e:
            log("categoria de puente no admitida: %s" % str(e)[:150])
        plano = DB.SketchPlane.Create(fdoc, DB.Plane.CreateByNormalAndOrigin(DB.XYZ.BasisZ, DB.XYZ.Zero))
        lx, ly = a["largo_m"] / 2, a["ancho_m"] / 2
        esq = [(-lx, -ly), (lx, -ly), (lx, ly), (-lx, ly)]
        lazo = DB.CurveArray()
        for i in range(4):
            p, q = esq[i], esq[(i + 1) % 4]
            lazo.Append(DB.Line.CreateBound(P(p[0], p[1], 0), P(q[0], q[1], 0)))
        perfil = DB.CurveArrArray()
        perfil.Append(lazo)
        fdoc.FamilyCreate.NewExtrusion(True, perfil, plano, a["alto_m"] * M)

    # solo se cierra el documento de familia que esta funcion acaba de crear
    try:
        transaccion(fdoc, "familia de apoyo", f)
        so = DB.SaveAsOptions()
        so.OverwriteExistingFile = True
        fdoc.SaveAs(destino, so)
    finally:
        fdoc.Close(False)
    log("familia de apoyo guardada %s" % destino)
    return destino


def e_apoyos(doc):
    rfa = familia_apoyo()

    def f():
        niv = niveles(doc)
        a = D["apoyo"]
        fam = cargar_familia(doc, rfa)
        tipo = doc.GetElement(list(fam.GetFamilySymbolIds())[0])
        if not tipo.IsActive:
            tipo.Activate()
            doc.Regenerate()
        puestos = []
        for x, y, viga, tramo, extremo in PU.apoyos():
            inst = doc.Create.NewFamilyInstance(P(x, y, Z_ASIENTO), tipo, niv["ASIENTO"], DB.Structure.StructuralType.NonStructural)
            marcar(inst, "AP-V%02d-T%d-%s" % (viga, tramo, extremo))
            puestos.append(inst)
        doc.Regenerate()
        movidos = 0
        for inst in puestos:
            dz = Z_ASIENTO - inst.Location.Point.Z / M
            if abs(dz) > 1e-4:
                DB.ElementTransformUtils.MoveElement(doc, inst.Id, P(0, 0, dz))
                movidos += 1
        log("apoyos colocados %d (corregidos en cota: %d)" % (len(puestos), movidos))

    transaccion(doc, "apoyos", f)


def e_estribos(doc):
    def f():
        niv = niveles(doc)
        cuerpo = tipo_compuesto(doc, DB.WallType, muro_basico, "ESTRIBO-CUERPO-%dcm" % round(EST["cuerpo_m"] * 100), EST["cuerpo_m"])
        esp = tipo_compuesto(doc, DB.WallType, muro_basico, "ESTRIBO-ESPALDAR-%dcm" % round(EST["espaldar_m"] * 100), EST["espaldar_m"])
        zap = tipo_compuesto(doc, DB.FloorType, losa_fundacion, "ZAPATA-%dcm" % round(EST["zapata_alto_m"] * 100), EST["zapata_alto_m"])
        ancho = W + 2 * EST["sobreancho_m"]
        for x, hacia in ((0.0, -1.0), (L, 1.0)):
            xc = x + hacia * (EST["cuerpo_m"] / 2 - 0.50)
            w = DB.Wall.Create(doc, DB.Line.CreateBound(P(xc, -ancho / 2, Z_CIM), P(xc, ancho / 2, Z_CIM)), cuerpo.Id,
                               niv["CIMENTACION"].Id, EST["altura_m"] * M, 0.0, False, True)
            xe = x + hacia * (EST["espaldar_m"] / 2)
            b = DB.Wall.Create(doc, DB.Line.CreateBound(P(xe, -ancho / 2, Z_ASIENTO), P(xe, ancho / 2, Z_ASIENTO)), esp.Id,
                               niv["ASIENTO"].Id, -Z_ASIENTO * M, 0.0, False, True)
            for e in (w, b):
                for k in (0, 1):
                    DB.WallUtils.DisallowWallJoinAtEnd(e, k)
            z = DB.Floor.Create(doc, seq(DB.CurveLoop, [rect_loop(xc - EST["zapata_largo_m"] / 2, -ancho / 2 - 0.3,
                                                                    xc + EST["zapata_largo_m"] / 2, ancho / 2 + 0.3, Z_CIM)]),
                                zap.Id, niv["CIMENTACION"].Id)
            for e, t in ((w, "Estribo: cuerpo"), (b, "Estribo: espaldar"), (z, "Estribo: zapata")):
                comentar(e, t + " (dimension supuesta)")

    transaccion(doc, "estribos", f)


def e_pilas(doc):
    if len(luces) < 2:
        log("una sola luz: sin pilas")
        return

    def f():
        niv = niveles(doc)
        pi = D["pila"]
        col = cargar_familia(doc, LIB + r"\Structural Columns\Concrete\M_Concrete-Round-Column.rfa")
        tc = simbolo(doc, col, "PILA-D%d" % round(pi["diametro_m"] * 100), {"b": pi["diametro_m"]})
        vig = cargar_familia(doc, LIB + r"\Structural Framing\Concrete\M_Concrete-Rectangular Beam.rfa")
        tb = simbolo(doc, vig, "CABEZAL-%dx%d" % (round(pi["cabezal_ancho_m"] * 100), round(pi["cabezal_alto_m"] * 100)),
                     {"b": pi["cabezal_ancho_m"], "h": pi["cabezal_alto_m"]})
        zap = tipo_compuesto(doc, DB.FloorType, losa_fundacion, "ZAPATA-%dcm" % round(pi["zapata_alto_m"] * 100), pi["zapata_alto_m"])
        z_base = Z_ASIENTO - pi["cabezal_alto_m"] - pi["altura_m"]
        lv = DB.Level.Create(doc, z_base * M)
        lv.Name = "BASE DE PILA"
        for x in Xs[1:-1]:
            cab = doc.Create.NewFamilyInstance(DB.Line.CreateBound(P(x, -W / 2 + 0.2, Z_ASIENTO), P(x, W / 2 - 0.2, Z_ASIENTO)),
                                               tb, niv["ASIENTO"], DB.Structure.StructuralType.Beam)
            comentar(cab, "Pila: cabezal (dimension supuesta)")
            for k in range(pi["columnas"]):
                y = -(pi["columnas"] - 1) * pi["separacion_m"] / 2.0 + k * pi["separacion_m"]
                c = doc.Create.NewFamilyInstance(P(x, y, z_base), tc, lv, DB.Structure.StructuralType.Column)
                c.get_Parameter(DB.BuiltInParameter.FAMILY_TOP_LEVEL_PARAM).Set(niv["ASIENTO"].Id)
                c.get_Parameter(DB.BuiltInParameter.FAMILY_TOP_LEVEL_OFFSET_PARAM).Set(-pi["cabezal_alto_m"] * M)
                c.get_Parameter(DB.BuiltInParameter.FAMILY_BASE_LEVEL_OFFSET_PARAM).Set(0.0)
                comentar(c, "Pila: columna (dimension supuesta)")
                a = pi["zapata_lado_m"] / 2
                z = DB.Floor.Create(doc, seq(DB.CurveLoop, [rect_loop(x - a, y - a, x + a, y + a, z_base)]), zap.Id, lv.Id)
                comentar(z, "Pila: zapata (dimension supuesta)")

    transaccion(doc, "pilas", f)


def cable_solido(j, y_eje, cab):
    """Tubo que sigue la parabola del cable entre los anclajes de una viga."""
    pts = List[DB.XYZ]()
    for x, y, z in PU.puntos_cable(cab, j, y_eje):
        pts.Add(P(x, y, z))
    camino = DB.HermiteSpline.Create(pts, False)
    r = PU.radio_cable(cab) * M
    tang = camino.ComputeDerivatives(0.0, True).BasisX.Normalize()
    lat = DB.XYZ.BasisY
    arr = tang.CrossProduct(lat).Normalize()
    c = camino.GetEndPoint(0)
    perfil = DB.CurveLoop()
    perfil.Append(DB.Arc.Create(c, r, 0.0, math.pi, lat, arr))
    perfil.Append(DB.Arc.Create(c, r, math.pi, 2 * math.pi, lat, arr))
    ruta = DB.CurveLoop()
    ruta.Append(camino)
    return DB.GeometryCreationUtilities.CreateSweptGeometry(ruta, 0, camino.GetEndParameter(0), seq(DB.CurveLoop, [perfil]))


def e_cables(doc):
    def f():
        cat = DB.ElementId(DB.BuiltInCategory.OST_StructuralTendons)
        if not DB.DirectShape.IsValidCategoryId(cat, doc):
            log("OST_StructuralTendons no admite DirectShape; uso Generic Model")
            cat = DB.ElementId(DB.BuiltInCategory.OST_GenericModel)
        # se barre una vez por cable y se copia: todas las vigas de una luz son iguales
        for j in range(len(luces)):
            for cab in D["cables"]:
                solido = cable_solido(j, YS[0], cab)
                log("barrido %s tramo %d" % (cab["nombre"], j + 1))
                for i, y in enumerate(YS):
                    geo = solido if i == 0 else DB.SolidUtils.CreateTransformed(solido, DB.Transform.CreateTranslation(P(0, y - YS[0], 0)))
                    ds = DB.DirectShape.CreateElement(doc, cat)
                    ds.SetShape(seq(DB.GeometryObject, [geo]))
                    ds.Name = "%s V%d T%d" % (cab["nombre"], i + 1, j + 1)
                    comentar(ds, "%s: %d torones; centro %.3f m, anclaje %.3f m sobre el fondo" % (
                        cab["nombre"], cab["cordones"], cab["centro_m"], cab["anclaje_m"]))

    transaccion(doc, "cables (DirectShape)", f)


def tipo_vista(doc, familia):
    return [v for v in tipos(doc, DB.ViewFamilyType) if v.ViewFamily == familia][0]


def seccion(doc, nombre, origen, derecha, ancho, abajo, arriba, fondo, escala):
    """Corte vertical: `derecha` es el eje horizontal de la hoja; origen y medidas en metros.

    Revit invierte BasisX y BasisZ de la caja: la vista resultante mira con `derecha` a la
    derecha y avanza desde el origen hasta `fondo` (comprobado en Revit 2027).
    """
    tr = DB.Transform.Identity
    tr.Origin = P(*origen)
    tr.BasisX = derecha.Negate()
    tr.BasisY = DB.XYZ.BasisZ
    tr.BasisZ = tr.BasisX.CrossProduct(DB.XYZ.BasisZ)
    caja = DB.BoundingBoxXYZ()
    caja.Transform = tr
    caja.Min = DB.XYZ(-ancho / 2 * M, abajo * M, 0)
    caja.Max = DB.XYZ(ancho / 2 * M, arriba * M, fondo * M)
    v = DB.ViewSection.CreateSection(doc, tipo_vista(doc, DB.ViewFamily.Section).Id, caja)
    v.Name = nombre
    v.Scale = escala
    v.DetailLevel = DB.ViewDetailLevel.Fine
    v.CropBoxVisible = False
    return v


VISTAS = ("SECCION EN PILA", "PLANTA DE VIGAS", "ELEVACION LONGITUDINAL", "SECCION EN CENTRO DE LUZ", "SECCION EN APOYO",
          "VIGA Y CABLES (MEDIA LUZ)", "DETALLE VIGA EN CENTRO", "ISOMETRICA")


def limpiar_vistas(doc):
    """Muestra lo no estructural (barandas) y quita lo que encima las laminas."""
    C = DB.BuiltInCategory
    ocultas = {
        "PLANTA DE VIGAS": [C.OST_Elev],
        "ELEVACION LONGITUDINAL": [C.OST_Sections, C.OST_Elev],
        "SECCION EN CENTRO DE LUZ": [C.OST_Sections],
        "SECCION EN APOYO": [C.OST_Sections],
        "VIGA Y CABLES (MEDIA LUZ)": [C.OST_Sections, C.OST_Levels, C.OST_Grids],
        "DETALLE VIGA EN CENTRO": [C.OST_Sections],
        "ISOMETRICA": [C.OST_Sections, C.OST_Levels, C.OST_Grids],
    }
    for lv in niveles(doc).values():
        lv.Maximize3DExtents()
    if vista(doc, "SECCION EN PILA") is not None:
        ocultas["SECCION EN PILA"] = [C.OST_Sections]
    for nom, cats in ocultas.items():
        v = vista(doc, nom)
        try:
            v.Discipline = DB.ViewDiscipline.Coordination
        except Exception as e:
            log("%s: disciplina no cambiable: %s" % (nom, str(e)[:80]))
        for c in cats:
            try:
                v.SetCategoryHidden(DB.ElementId(c), True)
            except Exception as e:
                log("%s: no se oculta %s: %s" % (nom, c, str(e)[:80]))
    # los niveles de fondo de viga y asiento distan 10 cm: se separa la etiqueta de uno
    elev = vista(doc, "ELEVACION LONGITUDINAL")
    for extremo in (DB.DatumEnds.End0, DB.DatumEnds.End1):
        try:
            niveles(doc)["FONDO DE VIGA"].AddLeader(extremo, elev)
        except Exception as e:
            log("etiqueta de nivel sin codo: %s" % str(e)[:80])


def e_vistas(doc):
    def f():
        niv = niveles(doc)
        for nom in VISTAS:  # se pueden rehacer sin rehacer el modelo
            vieja = vista(doc, nom)
            if vieja is not None:
                doc.Delete(vieja.Id)
        stp = tipo_vista(doc, DB.ViewFamily.StructuralPlan)
        pl = DB.ViewPlan.Create(doc, stp.Id, niv["TABLERO"].Id)
        pl.Name = "PLANTA DE VIGAS"
        esc = puente_datos.escala_general(L)
        pl.Scale = esc
        pl.DetailLevel = DB.ViewDetailLevel.Fine
        vr = pl.GetViewRange()
        for plano, off in ((DB.PlanViewPlane.TopClipPlane, 0.5), (DB.PlanViewPlane.CutPlane, -0.6),
                           (DB.PlanViewPlane.BottomClipPlane, Z_ASIENTO - 0.5), (DB.PlanViewPlane.ViewDepthPlane, Z_ASIENTO - 0.5)):
            vr.SetLevelId(plano, niv["TABLERO"].Id)
            vr.SetOffset(plano, off * M)
        pl.SetViewRange(vr)
        cb = pl.CropBox
        cb.Min = DB.XYZ(-5 * M, (-W / 2 - 5) * M, cb.Min.Z)
        cb.Max = DB.XYZ((L + 5) * M, (W / 2 + 5) * M, cb.Max.Z)
        pl.CropBox = cb
        pl.CropBoxActive = True
        pl.CropBoxVisible = False
        for c in (DB.BuiltInCategory.OST_Floors, DB.BuiltInCategory.OST_StructuralTendons):
            try:
                pl.SetCategoryHidden(DB.ElementId(c), True)
            except Exception as e:
                log("ocultar %s: %s" % (c, str(e)[:80]))
        seccion(doc, "ELEVACION LONGITUDINAL", (L / 2, -W / 2 - 1.5, 0), DB.XYZ.BasisX, L + 8,
                PU.z_minimo() - 0.7, 3.0, W + 3.0, esc)
        if len(luces) > 1:
            seccion(doc, "SECCION EN PILA", (Xs[1] - 0.3, 0, 0), DB.XYZ.BasisY.Negate(), W + 4,
                    PU.z_minimo() - 0.5, 2.0, 0.6, 75)
        a = seccion(doc, "SECCION EN CENTRO DE LUZ", (Xs[0] + luces[0] / 2, 0, 0), DB.XYZ.BasisY.Negate(),
                    W + 4, Z_FONDO - 1.2, 2.0, 0.6, 50)
        b = seccion(doc, "SECCION EN APOYO", (Xs[0] + GAP + 0.15, 0, 0), DB.XYZ.BasisY, W + 4, Z_CIM - 1.2, 2.0, 0.6, 75)
        seccion(doc, "VIGA Y CABLES (MEDIA LUZ)", (Xs[0] + luces[0] / 4, YS[0], 0), DB.XYZ.BasisX,
                luces[0] / 2 + 1.5, Z_ASIENTO - 0.9, 0.6, 0.06, 50)
        c = seccion(doc, "DETALLE VIGA EN CENTRO", (Xs[0] + luces[0] / 2, YS[-1], 0), DB.XYZ.BasisY.Negate(),
                    2.8, Z_FONDO - 0.5, 0.4, 0.05, 15)
        for v in (a, b, c):
            p = v.get_Parameter(DB.BuiltInParameter.VIEWER_BOUND_FAR_CLIPPING)
            if p and not p.IsReadOnly:
                p.Set(1)
        v3 = DB.View3D.CreateIsometric(doc, tipo_vista(doc, DB.ViewFamily.ThreeDimensional).Id)
        v3.Name = "ISOMETRICA"
        v3.Scale = 200
        v3.DetailLevel = DB.ViewDetailLevel.Fine
        doc.Regenerate()
        limpiar_vistas(doc)

    transaccion(doc, "vistas", f)
    for v in tipos(doc, DB.View):
        if v.ViewType in (DB.ViewType.Section, DB.ViewType.EngineeringPlan) and not v.IsTemplate:
            n = DB.FilteredElementCollector(doc, v.Id).WhereElementIsNotElementType().GetElementCount()
            d = v.ViewDirection
            log("vista %s: direccion (%.0f,%.0f,%.0f) elementos visibles %d" % (v.Name, d.X, d.Y, d.Z, n))


def cara_refs(elem, v, normal):
    """[(cota a lo largo de `normal`, referencia)] de las caras planas perpendiculares a normal."""
    opc = DB.Options()
    opc.ComputeReferences = True
    opc.View = v
    res = []

    def recorrer(geo, tr):
        for g in geo:
            if isinstance(g, DB.GeometryInstance):
                recorrer(g.GetSymbolGeometry(), g.Transform if tr is None else tr.Multiply(g.Transform))
            elif isinstance(g, DB.Solid) and g.Volume > 0:
                for f in g.Faces:
                    if not isinstance(f, DB.PlanarFace) or f.Reference is None:
                        continue
                    nn = f.FaceNormal if tr is None else tr.OfVector(f.FaceNormal)
                    if abs(abs(nn.DotProduct(normal)) - 1) < 1e-4:
                        o = f.Origin if tr is None else tr.OfPoint(f.Origin)
                        res.append((round(o.DotProduct(normal) / M, 4), f.Reference))

    recorrer(elem.get_Geometry(opc), None)
    return sorted(res, key=lambda t: t[0])


def cota(doc, v, p0, p1, refs, etiqueta):
    arr = DB.ReferenceArray()
    for r in refs:
        arr.Append(r)
    st = DB.SubTransaction(doc)
    st.Start()
    try:
        d = doc.Create.NewDimension(v, DB.Line.CreateBound(p0, p1), arr)
        doc.Regenerate()
        if d.NumberOfSegments > 1:
            vals = [round(s.Value / M, 3) for s in d.Segments]
        else:
            vals = [round(d.Value / M, 3)]
        st.Commit()
        log("cota %s = %s" % (etiqueta, vals))
    except Exception as e:
        st.RollBack()
        log("cota %s: FALLO %s" % (etiqueta, str(e)[:160]))


def nota(doc, v, punto, texto):
    tt = tipos(doc, DB.TextNoteType)
    chico = sorted(tt, key=lambda t: abs(t.get_Parameter(DB.BuiltInParameter.TEXT_SIZE).AsDouble() - 0.0025 * M))[0]
    DB.TextNote.Create(doc, v.Id, punto, texto, chico.Id)


def e_cotas(doc):
    def f():
        niv = niveles(doc)
        ev, et = ejes(doc)
        piso = tablero_de(doc)
        R = lambda e: DB.Reference(e)
        v = vista(doc, "PLANTA DE VIGAS")
        x = -2.0
        cota(doc, v, P(x, YS[0] - 1, 0), P(x, YS[-1] + 1, 0), [R(g) for g in ev], "planta: separacion de vigas")
        cota(doc, v, P(x - 1.2, YS[0] - 1, 0), P(x - 1.2, YS[-1] + 1, 0), [R(ev[0]), R(ev[-1])], "planta: entre vigas extremas")
        cota(doc, v, P(-1, W / 2 + 2.0, 0), P(L + 1, W / 2 + 2.0, 0), [R(g) for g in et], "planta: luces")

        v = vista(doc, "ELEVACION LONGITUDINAL")
        yv = -W / 2 - 1.5
        cota(doc, v, P(-1, yv, 1.8), P(L + 1, yv, 1.8), [R(g) for g in et], "elevacion: luces")
        refs = [niv[k].GetPlaneReference() for k in ("CIMENTACION", "ASIENTO", "FONDO DE VIGA", "TABLERO")]
        cota(doc, v, P(-3.0, yv, Z_CIM - 1), P(-3.0, yv, 1), refs, "elevacion: alturas")

        v = vista(doc, "SECCION EN CENTRO DE LUZ")
        xc = Xs[0] + luces[0] / 2
        cota(doc, v, P(xc, YS[0] - 1, Z_FONDO - 0.45), P(xc, YS[-1] + 1, Z_FONDO - 0.45), [R(g) for g in ev], "centro: separacion de vigas")
        lados = cara_refs(piso, v, DB.XYZ.BasisY)
        cota(doc, v, P(xc, -W / 2 - 1, 1.5), P(xc, W / 2 + 1, 1.5), [lados[0][1], lados[-1][1]], "centro: ancho de tablero")
        caras = cara_refs(piso, v, DB.XYZ.BasisZ)
        cota(doc, v, P(xc, W / 2 + 0.8, -1), P(xc, W / 2 + 0.8, 0.5), [caras[0][1], caras[-1][1]], "centro: espesor de losa")
        cota(doc, v, P(xc, -W / 2 - 1.0, Z_FONDO - 0.5), P(xc, -W / 2 - 1.0, 0.5),
             [niv["FONDO DE VIGA"].GetPlaneReference(), niv["TABLERO"].GetPlaneReference()], "centro: losa+viga")

        v = vista(doc, "DETALLE VIGA EN CENTRO")
        viga = [b for b in vigas_de(doc) if marca(b).endswith("-T1")][-1]  # ultima viga del primer tramo
        y0 = YS[-1]
        nz = {}
        for z, ref in cara_refs(viga, v, DB.XYZ.BasisZ):
            nz.setdefault(round(z, 3), ref)
        zs = sorted(nz)
        log("caras horizontales de la viga (m): %s" % zs)
        if len(zs) >= 2:
            cota(doc, v, P(xc, y0 + 1.15, zs[0] - 0.2), P(xc, y0 + 1.15, zs[-1] + 0.2), [nz[zs[0]], nz[zs[-1]]], "detalle: canto")
        if len(zs) >= 4:
            cota(doc, v, P(xc, y0 + 0.95, zs[0] - 0.2), P(xc, y0 + 0.95, zs[-1] + 0.2), [nz[z] for z in zs], "detalle: alturas parciales")
        py = {}
        for q, ref in cara_refs(viga, v, DB.XYZ.BasisY):
            py.setdefault(round(q - y0, 3), ref)
        log("caras verticales de la viga (m desde el eje): %s" % sorted(py))
        for etq, a, z in (("ala superior", SEC["ala_sup"] / 2, 0.15), ("bulbo", SEC["bulbo"] / 2, Z_FONDO - 0.2),
                          ("alma", SEC["alma"] / 2, Z_VIGA_TOP - CANTO / 2)):
            a = round(a, 3)
            if a in py and -a in py:
                cota(doc, v, P(xc, y0 - 1, z), P(xc, y0 + 1, z), [py[-a], py[a]], "detalle: " + etq)
        for i, cab in enumerate(D["cables"]):
            nota(doc, v, P(xc, y0 - 1.35, Z_FONDO + 0.20 + 0.13 * i), "%s  h=%.3f m  %d torones" % (cab["nombre"], cab["centro_m"], cab["cordones"]))

        v = vista(doc, "VIGA Y CABLES (MEDIA LUZ)")
        txt = "Cables: altura sobre el fondo de viga (m)\n" + "\n".join(
            "%s: %d torones  anclaje %.3f  centro %.3f" % (c["nombre"], c["cordones"], c["anclaje_m"], c["centro_m"]) for c in D["cables"])
        nota(doc, v, P(Xs[0] + 1.0, YS[0], Z_ASIENTO - 0.15), txt)

    transaccion(doc, "cotas y notas", f)


def e_tablas(doc):
    def f():
        B = DB.BuiltInParameter

        def tabla(nombre, cat, campos):
            vieja = vista(doc, nombre)
            if vieja is not None:
                doc.Delete(vieja.Id)
            vs = DB.ViewSchedule.CreateSchedule(doc, DB.ElementId(cat))
            vs.Name = nombre
            d = vs.Definition
            disp = list(d.GetSchedulableFields())
            puestos = []
            for bip, titulo, suma in campos:
                for s in disp:
                    if s.ParameterId.Value == int(bip):
                        campo = d.AddField(s)
                        campo.ColumnHeading = titulo
                        if suma and campo.CanTotal():
                            campo.DisplayType = DB.ScheduleFieldDisplayType.Totals
                        puestos.append(campo)
                        break
            if puestos:
                d.IsItemized = False
                d.AddSortGroupField(DB.ScheduleSortGroupField(puestos[0].FieldId))
            d.AddField(DB.ScheduleFieldType.Count).ColumnHeading = "Cantidad"
            # solo las vigas del tablero (marca V..): los cabezales de pila tambien son Structural Framing
            for s in disp:
                if s.ParameterId.Value == int(B.ALL_MODEL_MARK):
                    marca_campo = d.AddField(s)
                    marca_campo.IsHidden = True
                    d.AddFilter(DB.ScheduleFilter(marca_campo.FieldId, DB.ScheduleFilterType.BeginsWith, "V"))
                    break
            log("tabla %s: %d campos" % (nombre, d.GetFieldCount()))

        tabla("TABLA DE VIGAS", DB.BuiltInCategory.OST_StructuralFraming,
              [(B.ELEM_FAMILY_AND_TYPE_PARAM, "Familia y tipo", False),
               (B.INSTANCE_LENGTH_PARAM, "Longitud de cada una (mm)", False),
               (B.HOST_VOLUME_COMPUTED, "Volumen total", True)])

    transaccion(doc, "tablas", f)


def e_laminas(doc):
    def f():
        cargar_familia(doc, LIB + r"\Titleblocks\A1 metric.rfa")
        tbid = [t for t in DB.FilteredElementCollector(doc).OfCategory(DB.BuiltInCategory.OST_TitleBlocks).WhereElementIsElementType()
                if "A1" in t.FamilyName][0]
        if not tbid.IsActive:
            tbid.Activate()

        doc.ProjectInformation.Name = D.get("nombre", "PUENTE")
        for vieja in tipos(doc, DB.ViewSheet):  # se pueden rehacer
            if vieja.SheetNumber in ("P-01", "P-02", "P-03"):
                doc.Delete(vieja.Id)

        def hoja(num, nom, puestos):
            h = DB.ViewSheet.Create(doc, tbid.Id)
            h.SheetNumber = num
            h.Name = nom
            doc.Regenerate()
            o = h.Outline
            for nv, xmm, ymm in puestos:
                v = vista(doc, nv)
                if v is None:
                    log("falta la vista %s" % nv)
                    continue
                pt = DB.XYZ(o.Min.U + xmm / 304.8, o.Min.V + ymm / 304.8, 0)
                if isinstance(v, DB.ViewSchedule):
                    DB.ScheduleSheetInstance.Create(doc, h.Id, v.Id, pt)
                elif DB.Viewport.CanAddViewToSheet(doc, h.Id, v.Id):
                    DB.Viewport.Create(doc, h.Id, v.Id, pt)
                else:
                    log("no se puede poner %s en %s" % (nv, num))
            log("lamina %s: %.0f x %.0f mm" % (num, (o.Max.U - o.Min.U) * 304.8, (o.Max.V - o.Min.V) * 304.8))

        hoja("P-01", "PLANTA Y ELEVACION", [("PLANTA DE VIGAS", 330, 420), ("ELEVACION LONGITUDINAL", 330, 160)])
        hoja("P-02", "SECCIONES TRANSVERSALES", [("SECCION EN CENTRO DE LUZ", 260, 440), ("SECCION EN APOYO", 260, 190), ("TABLA DE VIGAS", 520, 430)] +
             ([("SECCION EN PILA", 560, 190)] if len(luces) > 1 else []))
        hoja("P-03", "VIGA Y CABLES", [("VIGA Y CABLES (MEDIA LUZ)", 300, 430), ("DETALLE VIGA EN CENTRO", 190, 170), ("ISOMETRICA", 520, 170)])

    transaccion(doc, "laminas", f)


def resumen(doc):
    vg = vigas_de(doc)
    if vg:
        vol = sum(b.get_Parameter(DB.BuiltInParameter.HOST_VOLUME_COMPUTED).AsDouble() for b in vg) * 0.3048 ** 3
        largo = sum(b.Location.Curve.Length for b in vg) / M
        log("vigas %d; largo %.3f m c/u; volumen %.3f m3; area media %.4f m2" % (len(vg), largo / len(vg), vol, vol / largo))
    for nom in ("OST_Floors", "OST_Walls", "OST_Columns", "OST_StructuralColumns", "OST_StructuralTendons", "OST_BridgeBearings",
                "OST_GenericModel", "OST_Sheets", "OST_Dimensions"):
        c = DB.FilteredElementCollector(doc).OfCategory(getattr(DB.BuiltInCategory, nom)).WhereElementIsNotElementType().GetElementCount()
        if c:
            log("%s: %d" % (nom, c))


def e_exportar(doc):
    so = DB.SaveOptions()
    doc.Save(so)
    log("guardado")
    hojas = sorted(tipos(doc, DB.ViewSheet), key=lambda h: h.SheetNumber)
    try:
        o = DB.PDFExportOptions()
        o.Combine = True
        o.FileName = BASE_NOM
        o.PaperFormat = DB.ExportPaperFormat.ISO_A1
        o.ZoomType = DB.ZoomType.Zoom
        o.ZoomPercentage = 100
        o.PaperPlacement = DB.PaperPlacementType.Center
        log("PDF: %s" % doc.Export(CARPETA, seq(DB.ElementId, [h.Id for h in hojas]), o))
    except Exception as e:
        log("PDF: FALLO %s" % str(e)[:200])
    resumen(doc)


ORDEN = [("base", e_base), ("vigas", e_vigas), ("tablero", e_tablero), ("apoyos", e_apoyos), ("estribos", e_estribos),
         ("pilas", e_pilas), ("cables", e_cables), ("vistas", e_vistas), ("cotas", e_cotas), ("tablas", e_tablas),
         ("laminas", e_laminas), ("exportar", e_exportar)]
try:
    log("--- etapas %s" % ETAPAS)
    if "nuevo" in ETAPAS:
        e_nuevo()
    for nombre, fn in ORDEN:
        if nombre in ETAPAS:
            log("etapa %s" % nombre)
            fn(buscar_doc())
            log("etapa %s terminada" % nombre)
finally:
    print("\n".join(LOG))
    vistos = {}
    for a in AVISOS:
        vistos[a] = vistos.get(a, 0) + 1
    if vistos:
        print("AVISOS de Revit: %s" % vistos)
