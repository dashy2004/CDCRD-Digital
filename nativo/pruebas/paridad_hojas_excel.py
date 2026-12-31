# -*- coding: utf-8 -*-
"""Los libros base de `paridad_hojas.py` guardados por el propio Excel (opción --excel).

Abre una instancia aparte e invisible de Excel y la cierra al terminar; no toca los libros
que ya estén abiertos. Solo Windows con Excel y pywin32.
"""

import datetime

import paridad_hojas_libros as lib

# (sufijo, FileFormat de Excel): libro normal, con macros, 97-2003 y 5.0/95.
FORMATOS = (("excel.xlsx", 51), ("excel.xlsm", 52), ("excel.xls", 56), ("excel95.xls", 39))


def _valor(v):
    if isinstance(v, lib.Fecha):
        return datetime.datetime(1899, 12, 30) + datetime.timedelta(days=v.serie)
    if isinstance(v, lib.Error):
        return "=NA()" if v.codigo == "#N/A" else "=1/0"
    if isinstance(v, lib.Formula):
        c = v.calculado
        if isinstance(c, str):
            return '="%s"&""' % c
        return "=1+1" if c is None else "=%r+0" % (int(c) if isinstance(c, bool) else c)
    if isinstance(v, str):
        return "'" + v          # que Excel no convierta «4.5» en número
    return v


def _extra():
    """Lo que solo Excel produce de verdad: fórmulas, errores, formatos y celdas combinadas."""
    return [["Texto largo " * 40, "=1/0", "=NA()", '="#REF!"&""', "=2>1", "=10/4", "=2+3", '=""'],
            [1e15, 123456789012, -0.5, 1 / 3, True, False, "ñ Ω €", " espacios "]]


def generar(carpeta, bases):
    """Devuelve [(ruta, tipo)] de cada libro base guardado en cada formato."""
    import win32com.client

    excel = win32com.client.DispatchEx("Excel.Application")
    hechos = []
    try:
        excel.Visible = False
        excel.DisplayAlerts = False
        for tipo, base in bases.items():
            wb = excel.Workbooks.Add()
            libro = dict(base(), Extra=_extra()) if tipo == "cargas" else base()
            while wb.Worksheets.Count < len(libro):
                wb.Worksheets.Add(After=wb.Worksheets(wb.Worksheets.Count))
            for i, (nombre, filas) in enumerate(libro.items(), 1):
                ws = wb.Worksheets(i)
                ws.Name = nombre
                for r, fila in enumerate(filas, 1):
                    for c, v in enumerate(fila, 1):
                        if isinstance(v, lib.Vacia):
                            ws.Cells(r, c).Interior.ColorIndex = 6
                        elif v is not None:
                            directo = nombre == "Extra" and isinstance(v, str) and v.startswith("=")
                            ws.Cells(r, c).Value = v if directo else _valor(v)
                if nombre == "Extra":
                    ws.Range("A4:C5").Merge()
                    ws.Range("H6").NumberFormat = "h:mm"
                    # Fórmulas rellenadas y un nombre definido: Excel las guarda compartidas.
                    wb.Names.Add("factor", "=Extra!$A$1")
                    ws.Range("A10:D40").Formula = "=ROW()*2+COLUMN()"
                    ws.Range("E10:E40").Formula = '="fila "&ROW()'
                    ws.Range("F10:F40").Formula = '=factor&ROW()'
            for sufijo, formato in FORMATOS:
                ruta = carpeta / ("%s-%s" % (tipo, sufijo))
                wb.SaveAs(str(ruta), FileFormat=formato)
                hechos.append((ruta, tipo))
            wb.Close(SaveChanges=False)
    finally:
        excel.Quit()
    return hechos
