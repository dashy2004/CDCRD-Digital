# -*- coding: utf-8 -*-
"""Utiles de Revit que comparten los generadores: registro, transacciones, vistas y laminas.

IronPython 2.7 y 3.4 dentro de Revit (sin f-strings). `iniciar` fija el archivo de avance.
"""
from __future__ import division  # IronPython 2.7: entero/entero no trunca
from io import open  # IronPython 2.7: el open propio no acepta encoding
import os
import time
import clr
clr.AddReference("RevitAPI")
import Autodesk.Revit.DB as DB
from System.Collections.Generic import List

M = 1.0 / 0.3048
T0 = time.time()
LOG, AVISOS = [], []
_ARCHIVO = [None]
_ARCHIVO_AVISOS = [None]
# textos de relleno que trae el cajetin de la biblioteca
RELLENO = ("consultant", "address", "phone", "fax", "e-mail", "www.")


def iniciar(carpeta, base):
    _ARCHIVO[0] = os.path.join(carpeta, base + "-progreso.log")
    _ARCHIVO_AVISOS[0] = os.path.join(carpeta, base + "-avisos.txt")


def anotar_aviso(texto):
    """Silencio borra el aviso del modelo: aqui queda para la comprobacion final."""
    AVISOS.append(texto)
    if _ARCHIVO_AVISOS[0]:
        with open(_ARCHIVO_AVISOS[0], "a", encoding="utf-8") as f:
            f.write(texto.replace("\n", " ") + "\n")


def log(msg):
    linea = "[%5.1fs] %s" % (time.time() - T0, msg)
    LOG.append(linea)
    if _ARCHIVO[0]:
        with open(_ARCHIVO[0], "a", encoding="utf-8") as f:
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
                anotar_aviso(f.GetDescriptionText())
                fa.DeleteWarning(f)
            else:
                anotar_aviso("ERROR: " + f.GetDescriptionText())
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


def tipo_vista(doc, familia):
    return [v for v in tipos(doc, DB.ViewFamilyType) if v.ViewFamily == familia][0]


def seccion(doc, nombre, origen, derecha, ancho, abajo, arriba, fondo, escala):
    """Corte vertical: `derecha` es el eje horizontal de la hoja; origen y medidas en metros.

    Revit invierte BasisX y BasisZ de la caja: la vista resultante mira con `derecha` a la
    derecha y avanza desde el origen hasta `fondo` (comprobado en Revit 2027).
    """
    tr = DB.Transform.Identity
    tr.Origin = P(*origen)
    tr.BasisX = derecha.Normalize().Negate()  # la caja exige vectores unitarios exactos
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
    ocultar = v.get_Parameter(DB.BuiltInParameter.SECTION_COARSER_SCALE_PULLDOWN_METRIC)
    if ocultar and not ocultar.IsReadOnly:
        ocultar.Set(1000)  # de fabrica la marca desaparece en vistas mas chicas que 1:100
    return v


def vista(doc, nombre):
    for v in tipos(doc, DB.View):
        if not v.IsTemplate and v.Name == nombre:
            return v
    return None


def nota(doc, v, punto, texto):
    tt = tipos(doc, DB.TextNoteType)
    chico = sorted(tt, key=lambda t: abs(t.get_Parameter(DB.BuiltInParameter.TEXT_SIZE).AsDouble() - 0.0025 * M))[0]
    DB.TextNote.Create(doc, v.Id, punto, texto, chico.Id)


def cajetin(doc, app, lib, carpeta):
    """Tipo de cajetin A1 sin los textos de relleno de la biblioteca (copia propia de la familia)."""
    origen = lib + r"\Titleblocks\A1 metric.rfa"
    destino = os.path.join(carpeta, "CAJETIN-A1.rfa")
    try:
        if not os.path.isdir(carpeta):
            os.makedirs(carpeta)
        fdoc = app.OpenDocumentFile(origen)
        try:
            sobran = [t.Id for t in DB.FilteredElementCollector(fdoc).OfClass(DB.TextNote)
                      if t.Text.strip().lower().startswith(RELLENO)]
            if sobran:
                transaccion(fdoc, "quitar textos de relleno", lambda: fdoc.Delete(seq(DB.ElementId, sobran)))
            log("cajetin: %d textos de relleno quitados" % len(sobran))
            so = DB.SaveAsOptions()
            so.OverwriteExistingFile = True
            fdoc.SaveAs(destino, so)
        finally:
            fdoc.Close(False)  # solo el documento de familia abierto aqui
    except Exception as e:
        log("cajetin propio no disponible, uso el de la biblioteca: %s" % str(e)[:150])
        destino = origen
    return destino


def tipo_cajetin(doc, ruta):
    fam = cargar_familia(doc, ruta)
    tipo = doc.GetElement(list(fam.GetFamilySymbolIds())[0])
    if not tipo.IsActive:
        tipo.Activate()
    return tipo


def rellenar_cajetin(doc, hoja, campos):
    """Campos del proyecto y de la lamina. `campos`: proyecto, numero, propietario, estado, fecha, dibujo, reviso."""
    info = doc.ProjectInformation
    info.Name = campos["proyecto"]
    info.Number = campos["numero"]
    info.ClientName = campos["propietario"]
    info.Status = campos["estado"]
    info.IssueDate = campos["fecha"]
    for bip, clave in ((DB.BuiltInParameter.SHEET_DRAWN_BY, "dibujo"), (DB.BuiltInParameter.SHEET_CHECKED_BY, "reviso"),
                       (DB.BuiltInParameter.SHEET_ISSUE_DATE, "fecha"), (DB.BuiltInParameter.SHEET_APPROVED_BY, "estado")):
        p = hoja.get_Parameter(bip)
        if p and not p.IsReadOnly:
            p.Set(campos[clave])


def campos_cajetin(datos, nombre):
    base = {"proyecto": nombre, "numero": "PRUEBA", "propietario": "Sin propietario", "estado": "PARA REVISION",
            "fecha": time.strftime("%Y-%m-%d"), "dibujo": "Generador", "reviso": "Sin revisar"}
    base.update(datos.get("cajetin", {}))
    return base


# titulo corto en la lamina: el de la vista completa se parte en dos renglones
TITULOS = {"ELEVACION LONGITUDINAL": "ELEVACION", "SECCION EN CENTRO DE LUZ": "CENTRO DE LUZ",
           "VIGA Y CABLES (MEDIA LUZ)": "CABLES", "DETALLE VIGA EN CENTRO": "DETALLE VIGA",
           "EJE PLANTA": "PLANTA", "EJE ELEVACION SOBRE LA CUERDA": "ELEVACION", "EJE ISOMETRICA": "ISOMETRICA"}


def poner_en_lamina(doc, hoja, puestos):
    """`puestos`: (nombre de vista, x mm, y mm) desde la esquina inferior izquierda."""
    o = hoja.Outline
    for nombre, xmm, ymm in puestos:
        v = vista(doc, nombre)
        if v is None:
            log("falta la vista %s" % nombre)
            continue
        pt = DB.XYZ(o.Min.U + xmm / 304.8, o.Min.V + ymm / 304.8, 0)
        if isinstance(v, DB.ViewSchedule):
            DB.ScheduleSheetInstance.Create(doc, hoja.Id, v.Id, pt)
        elif DB.Viewport.CanAddViewToSheet(doc, hoja.Id, v.Id):
            corto = v.get_Parameter(DB.BuiltInParameter.VIEW_DESCRIPTION)
            if nombre in TITULOS and corto and not corto.IsReadOnly:
                corto.Set(TITULOS[nombre])
            vp = DB.Viewport.Create(doc, hoja.Id, v.Id, pt)
            try:
                vp.LabelLineLength = max(60.0, 4.2 * len(nombre)) / 304.8  # que el titulo no se parta
            except Exception as e:
                log("titulo de %s: %s" % (nombre, str(e)[:80]))
        else:
            log("no se puede poner %s en %s" % (nombre, hoja.SheetNumber))


def nota_en_lamina(doc, hoja, xmm, ymm, texto):
    o = hoja.Outline
    nota(doc, hoja, DB.XYZ(o.Min.U + xmm / 304.8, o.Min.V + ymm / 304.8, 0), texto)


def quitar_etiqueta_nivel(doc, nivel, nombres_vistas):
    """Oculta la etiqueta de un nivel que se encima con otro; la linea queda."""
    for nombre in nombres_vistas:
        v = vista(doc, nombre)
        if v is None:
            continue
        for extremo in (DB.DatumEnds.End0, DB.DatumEnds.End1):
            try:
                nivel.HideBubbleInView(extremo, v)
            except Exception as e:
                log("etiqueta de nivel en %s: %s" % (nombre, str(e)[:80]))
