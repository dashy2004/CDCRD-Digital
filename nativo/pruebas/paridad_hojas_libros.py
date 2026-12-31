# -*- coding: utf-8 -*-
"""Libros sintéticos para `paridad_hojas.py`: escritores de .xlsx y .xls, y los libros base.

Un libro es {nombre de hoja: filas}; cada celda es None (no se escribe), str, int, float,
bool o una de las clases de abajo. Los escritores son propios para controlar lo que
openpyxl y xlwt no dejan: errores, fórmulas sin calcular, celdas vacías con estilo,
«5» frente a «5.0», textos compartidos o en línea. Todos los datos son inventados.
"""

import struct
import zipfile
from dataclasses import dataclass
from xml.sax.saxutils import escape


@dataclass(frozen=True)
class Error:
    codigo: str = "#REF!"


@dataclass(frozen=True)
class Fecha:
    serie: float
    formato: str = "incorporado"        # incorporado (14) | propio | hora | duracion


@dataclass(frozen=True)
class Formula:
    calculado: object = None            # None: nunca se calculó


@dataclass(frozen=True)
class Vacia:
    """Celda sin valor pero escrita (con estilo): alarga la fila."""


@dataclass(frozen=True)
class Crudo:
    """Atributos y contenido de un <c> de .xlsx, tal cual."""

    atributos: str
    interior: str


# ------------------------------------------------------------------ .xlsx
NS = "http://schemas.openxmlformats.org/spreadsheetml/2006/main"
NS_R = "http://schemas.openxmlformats.org/officeDocument/2006/relationships"
NS_P = "http://schemas.openxmlformats.org/package/2006/relationships"
ESTILOS_FECHA = {"incorporado": 1, "propio": 2, "hora": 3, "duracion": 4}
TIPO = "application/vnd.openxmlformats-officedocument.spreadsheetml."
ERRORES_XLS = {"#NULL!": 0x00, "#DIV/0!": 0x07, "#VALUE!": 0x0F, "#REF!": 0x17,
               "#NAME?": 0x1D, "#NUM!": 0x24, "#N/A": 0x2A}


def letra(c):
    s = ""
    c += 1
    while c:
        c, r = divmod(c - 1, 26)
        s = chr(65 + r) + s
    return s


def _texto_xml(s):
    conserva = ' xml:space="preserve"' if s != s.strip() else ""
    return "<t%s>%s</t>" % (conserva, escape(s, {"\r": "&#13;"}))


def _celda_xlsx(v, ref, compartidas, rng):
    r = ' r="%s"' % ref if ref else ""
    if isinstance(v, Vacia):
        return "<c%s s=\"1\"/>" % r
    if isinstance(v, Crudo):
        return "<c%s %s>%s</c>" % (r, v.atributos, v.interior)
    if isinstance(v, Error):
        return '<c%s t="e"><v>%s</v></c>' % (r, escape(v.codigo))
    if isinstance(v, Fecha):
        return '<c%s s="%d"><v>%r</v></c>' % (r, ESTILOS_FECHA[v.formato], v.serie)
    if isinstance(v, Formula):
        c = v.calculado
        if c is None:
            return "<c%s><f>A1+1</f><v></v></c>" % r
        if isinstance(c, str):
            return '<c%s t="str"><f>A1&amp;"x"</f><v>%s</v></c>' % (r, escape(c))
        return "<c%s><f>A1+1</f><v>%r</v></c>" % (r, c)
    if isinstance(v, bool):
        return '<c%s t="b"><v>%d</v></c>' % (r, v)
    if isinstance(v, (int, float)):
        return "<c%s><v>%r</v></c>" % (r, v)
    modo = rng.choice(("compartida", "compartida", "linea", "tramos"))
    if modo == "linea":
        return '<c%s t="inlineStr"><is>%s</is></c>' % (r, _texto_xml(v))
    if modo == "tramos":
        corte = rng.randrange(len(v) + 1)
        si = "<si><r><rPr><b/></rPr>%s</r><r>%s</r><rPh sb=\"0\" eb=\"1\"><t>no</t></rPh></si>" % (
            _texto_xml(v[:corte]), _texto_xml(v[corte:]))
    else:
        si = "<si>%s</si>" % _texto_xml(v)
    compartidas.append(si)
    return '<c%s t="s"><v>%d</v></c>' % (r, len(compartidas) - 1)


def _hoja_xlsx(filas, compartidas, rng):
    sin_referencias = rng.random() < 0.05
    partes = []
    for n, fila in enumerate(filas):
        celdas = []
        for c, v in enumerate(fila):
            ref = None if sin_referencias else "%s%d" % (letra(c), n + 1)
            if v is None:
                if sin_referencias:             # sin «r» cada celda ocupa su turno
                    celdas.append("<c/>")
                continue
            celdas.append(_celda_xlsx(v, ref, compartidas, rng))
        if celdas or sin_referencias:
            atributo = "" if sin_referencias else ' r="%d"' % (n + 1)
            partes.append("<row%s>%s</row>" % (atributo, "".join(celdas)))
    return ('<worksheet xmlns="%s"><dimension ref="A1"/><sheetData>%s</sheetData></worksheet>'
            % (NS, "".join(partes)))


def escribir_xlsx(ruta, libro, rng):
    compartidas = []
    hojas = [_hoja_xlsx(f, compartidas, rng) for f in libro.values()]
    tipos = ['<Override PartName="/xl/workbook.xml" ContentType="%ssheet.main+xml"/>' % TIPO,
             '<Override PartName="/xl/sharedStrings.xml" ContentType="%ssharedStrings+xml"/>' % TIPO,
             '<Override PartName="/xl/styles.xml" ContentType="%sstyles+xml"/>' % TIPO]
    tipos += ['<Override PartName="/xl/worksheets/sheet%d.xml" ContentType="%sworksheet+xml"/>' % (i + 1, TIPO)
              for i in range(len(hojas))]
    relaciones = "".join('<Relationship Id="rId%d" Type="%s/worksheet" Target="worksheets/sheet%d.xml"/>'
                         % (i + 1, NS_R, i + 1) for i in range(len(hojas)))
    lista = "".join('<sheet name="%s" sheetId="%d" r:id="rId%d"/>' % (escape(n, {'"': "&quot;"}), i + 1, i + 1)
                    for i, n in enumerate(libro))
    estilos = ('<styleSheet xmlns="%s"><numFmts count="3">'
               '<numFmt numFmtId="164" formatCode="dd/mm/yyyy"/><numFmt numFmtId="165" formatCode="h:mm"/>'
               '<numFmt numFmtId="166" formatCode="[h]:mm:ss"/></numFmts>'
               '<fonts count="1"><font/></fonts><fills count="1"><fill><patternFill patternType="none"/></fill></fills>'
               '<borders count="1"><border/></borders><cellStyleXfs count="1"><xf/></cellStyleXfs>'
               '<cellXfs count="5"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/>'
               '<xf numFmtId="165"/><xf numFmtId="166"/></cellXfs></styleSheet>' % NS)
    with zipfile.ZipFile(ruta, "w", zipfile.ZIP_DEFLATED) as z:
        z.writestr("[Content_Types].xml",
                   '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">'
                   '<Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/>'
                   '<Default Extension="xml" ContentType="application/xml"/>%s</Types>' % "".join(tipos))
        z.writestr("_rels/.rels", '<Relationships xmlns="%s"><Relationship Id="rId1" Type="%s/officeDocument" '
                   'Target="xl/workbook.xml"/></Relationships>' % (NS_P, NS_R))
        z.writestr("xl/workbook.xml", '<workbook xmlns="%s" xmlns:r="%s"><workbookPr/><sheets>%s</sheets></workbook>'
                   % (NS, NS_R, lista))
        z.writestr("xl/_rels/workbook.xml.rels", '<Relationships xmlns="%s">%s</Relationships>' % (NS_P, relaciones))
        z.writestr("xl/styles.xml", estilos)
        z.writestr("xl/sharedStrings.xml", '<sst xmlns="%s">%s</sst>' % (NS, "".join(compartidas)))
        for i, xml in enumerate(hojas):
            z.writestr("xl/worksheets/sheet%d.xml" % (i + 1), xml)


# ------------------------------------------------------------------ .xls (BIFF8 dentro de OLE2)
def _registro(tipo, datos=b""):
    return struct.pack("<HH", tipo, len(datos)) + datos


def _cadena(s, ancho=2):
    return struct.pack("<H" if ancho == 2 else "<B", len(s)) + b"\x01" + s.encode("utf-16-le")


def _formula_xls(pos, calculado):
    cola = struct.pack("<HIH", 0, 0, 3) + b"\x1e\x01\x00"   # la fórmula «=1»
    despues = b""
    if isinstance(calculado, str):
        if calculado:
            resultado = b"\x00\x00\x00\x00\x00\x00\xff\xff"
            despues = _registro(0x0207, _cadena(calculado))
        else:
            resultado = b"\x03\x00\x00\x00\x00\x00\xff\xff"
    elif isinstance(calculado, bool):
        resultado = bytes((1, 0, int(calculado), 0, 0, 0, 0xFF, 0xFF))
    elif calculado is None:
        resultado = bytes((2, 0, 0x2A, 0, 0, 0, 0xFF, 0xFF))  # xlrd no recalcula: queda #N/A
    else:
        resultado = struct.pack("<d", calculado)
    return _registro(0x0006, pos + resultado + cola) + despues


def _celda_xls(v, f, c):
    pos = struct.pack("<HHH", f, c, 0)
    if isinstance(v, (Vacia, Crudo)):
        return _registro(0x0201, pos)
    if isinstance(v, Error):
        return _registro(0x0205, pos + bytes((ERRORES_XLS.get(v.codigo, 0x2A), 1)))
    if isinstance(v, Fecha):
        estilo = ESTILOS_FECHA[v.formato]
        return _registro(0x0203, struct.pack("<HHHd", f, c, estilo, v.serie))
    if isinstance(v, Formula):
        return _formula_xls(pos, v.calculado)
    if isinstance(v, bool):
        return _registro(0x0205, pos + bytes((int(v), 0)))
    if isinstance(v, int) and -(1 << 29) <= v < (1 << 29) and (f + c) % 2:
        return _registro(0x027E, pos + struct.pack("<i", (v << 2) | 2))     # RK entero
    if isinstance(v, (int, float)):
        return _registro(0x0203, pos + struct.pack("<d", v))
    return _registro(0x0204, pos + _cadena(v))


def _flujo_xls(libro):
    bof = lambda tipo: _registro(0x0809, struct.pack("<HHHHII", 0x0600, tipo, 0x0DBB, 0x07CC, 0, 6))  # noqa: E731
    hojas = []
    for filas in libro.values():
        celdas = b"".join(_celda_xls(v, f, c) for f, fila in enumerate(filas)
                          for c, v in enumerate(fila) if v is not None)
        ancho = max((len(f) for f in filas), default=0)
        medidas = _registro(0x0200, struct.pack("<IIHHH", 0, len(filas), 0, ancho, 0))
        hojas.append(bof(0x0010) + medidas + celdas + _registro(0x000A))
    formatos = b"".join(_registro(0x041E, struct.pack("<H", i) + _cadena(s))
                        for i, s in ((164, "dd/mm/yyyy"), (165, "h:mm"), (166, "[h]:mm:ss")))
    xf = b"".join(_registro(0x00E0, struct.pack("<HHHBBBBIIH", 0, fmt, 0, 0, 0, 0, 0, 0, 0, 0))
                  for fmt in (0, 14, 164, 165, 166))

    def globales(posiciones):
        lista = b"".join(_registro(0x0085, struct.pack("<IBB", p, 0, 0) + _cadena(n, ancho=1))
                         for p, n in zip(posiciones, libro))
        return (bof(0x0005) + _registro(0x0042, struct.pack("<H", 1200)) + _registro(0x0022, b"\x00\x00")
                + formatos + xf + lista + _registro(0x000A))

    posiciones, p = [], len(globales([0] * len(libro)))
    for h in hojas:
        posiciones.append(p)
        p += len(h)
    return globales(posiciones) + b"".join(hojas)


def escribir_xls(ruta, libro):
    flujo = _flujo_xls(libro)
    flujo += b"\x00" * (max(4096, -(-len(flujo) // 512) * 512) - len(flujo))   # sin mini-FAT
    datos = len(flujo) // 512
    fats = 1
    while fats * 128 < fats + 1 + datos:
        fats += 1
    fin, libre, nadie = 0xFFFFFFFE, 0xFFFFFFFF, 0xFFFFFFFF
    fat = [0xFFFFFFFD] * fats + [fin] + [fats + 2 + i for i in range(datos - 1)] + [fin]
    fat += [libre] * (fats * 128 - len(fat))
    difat = list(range(fats)) + [libre] * (109 - fats)
    cabecera = (bytes.fromhex("D0CF11E0A1B11AE1") + bytes(16)
                + struct.pack("<HHHHH", 0x3E, 3, 0xFFFE, 9, 6) + bytes(6)
                + struct.pack("<IIIIIIIII", 0, fats, fats, 0, 4096, fin, 0, fin, 0)
                + struct.pack("<109I", *difat))

    def entrada(nombre, tipo, hijo, inicio, tamano):
        crudo = (nombre + "\0").encode("utf-16-le") if nombre else b""
        return (crudo.ljust(64, b"\0") + struct.pack("<HBBIII", len(crudo), tipo, 1, nadie, nadie, hijo)
                + bytes(36) + struct.pack("<IQ", inicio, tamano))

    directorio = (entrada("Root Entry", 5, 1, fin, 0) + entrada("Workbook", 2, nadie, fats + 1, len(flujo))
                  + entrada("", 0, nadie, 0, 0) * 2)
    with open(ruta, "wb") as f:
        f.write(cabecera + struct.pack("<%dI" % len(fat), *fat) + directorio + flujo)


# ------------------------------------------------------------------ libros base
def libro_de_cargas():
    sobrecarga = [
        [None, "INGENIERO", None, "   Proyecto:", None, "Proyecto inventado"],
        [None, None, None, "   Fecha :", None, Fecha(45904)],
        [None, "Cuantificación de Sobre Carga"], [None, "ENTREPISO"],
        [None, "  Carga Muerta", "h (m)", "d [ton/m³]", "w [ton/m²]", "qd (ton/m²)"],
        [None, "Losa de 12", 0.12, 2.4, 0.288, 0.469], [None, "Losa de 15", 0.15, 2.4, 0.36, 0.541], [],
        [None, "Pesos Propios"], [None, "     Mosaicos", 0.03, 2.3, 0.069], [None, "     Pañete ", 0.02, 2, 0.04],
        [None, "  Carga Viva"], [None, "     Entrepiso", None, "ql =", 0.2, "ton/m²"],
        [None, "qu= 1.2qd + 1.6ql", "ACI-318"], [None, "Descripción", "qd[ton/m²]", "ql[ton/m²]", "qu[ton/m²]"],
        [None, "Interior (h=0.12)", 0.469, 0.2, 0.8828], [], [None, "nota suelta", 1, 2, 3],
        [None, "Cuantificación de Sobre Carga"], [None, "TECHO"], [None, "Losa de 12", 0.12, 2.4, 0.288, 0.472],
        [None, "Pesos Propios"], [None, "     Fino", 0.08, 1.8, 0.144], [None, "  Carga Viva"],
        [None, "     Techo Plano", None, "ql =", 0.1], [None, "Descripción", "qd", "ql", "qu"],
        [None, "Techo (h=0.12)", 0.472, 0.1, 0.7264],
    ]
    espesor = [
        ["Cant. de Losas:", 2, "Fy =", 4200, "Kg/cm²"],
        ["LOSA", "Lx", "Ly", "Cond.", "K", "Ln", "b", "h [cm]", None, None, None, "bw"],
        [1, 6.85, 5.2, "2D", "N.A.", 6.85, 1.3, 0.1551, "Usar h =", 0.2, None, 0.3],
        [2, 2.3, 5.2, "1D", 10, 2.3, 2.2, 0.23, "Usar h =", 0.15, None, 0.3],
        [3, 0, 0], [-4, 1.125, 2.675, 7, 0.125, -0.001, 1, 0.375],
        [5, 3.005, 1e16, None, 1e-05, "x", 1, "sin dato"], ["total"],
    ]
    carga = [
        ["Cant. de Losas:", 3, "Fy =", 4200],
        ["LOSA", "Lx                (m)", "Ly                (m)", "Espesor (m)", "Espesor Eq. (m)",
         "Area      (m²)", "Q mamp    (Ton)", "Qmap     (Ton/m2)", "Q muerta     (Ton/m2)",
         "Q viva     (Ton/m2)", "Q última     (Ton/m2)"],
        [1, 6.85, 5.2, 0.2, 0.13, 35.62, 4.212, 0.1182, 0.6112, 0.2, 1.0535],
        [2, 2.3, 5.2, 0.15, 0.15, 11.96, 5.996, 0.5013, 1.0423, 0.2, 1.5708],
        [7, 1.005, 2.015, None, None, "s/d", 0.125, -0.0, 2.345, 1, 100],
    ]
    return {"Cargas": sobrecarga, "Espesor N1": espesor, "Carga N1": carga, "Portada": [["nada"]]}


def _en(celdas, filas=14, columnas=12):
    h = [[None] * columnas for _ in range(filas)]
    for (r, c), v in celdas.items():
        h[r][c] = v
    while h and all(v is None for v in h[-1]):
        h.pop()
    for fila in h:
        while fila and fila[-1] is None:
            fila.pop()
    return h


def libro_de_espectro():
    imprimir = {(0, 3): "   Proyecto:", (0, 4): "Edificio inventado", (1, 2): "   Uso:", (1, 4): "Apartamentos",
                (2, 2): "   Ubicación :", (2, 4): " Ciudad X ", (13, 9): "fin"}
    pares = [("   No. De Pisos :", 5), ("Altura de 1er Entrepiso", 3.5), ("Altura otros entrepisos", 3),
             ("Altura Total de Edificio", 15.5), ("Dirección x-x", 40.0), ("Dirección y-y", 22.35)]
    for n, (rotulo, v) in enumerate(pares):
        imprimir[(3 + n, 2)] = rotulo
        imprimir[(3 + n, 4)] = v
    parametros = [("I=", "IV", "Categoría"), ("Z=", 2.0, "Zona"), ("U=", 3, "Uso"), ("S=", 1.5, "Suelo"),
                  ("Sistema Estructural =", "Muros", None), ("Rd=", 5, None),
                  ("Rd (final)=", 4.0, "No se aplicó reducción"), ("Ss =", 1.55, None), ("S1 =", 0.75, None),
                  ("Fa =", 1.0, None), ("Fv =", 1.3, None), ("SDS", 7.521, "Sds= Fa x 2/3 Ss x g"),
                  ("SD1", 5.271, None), ("To =", 0.14, None), ("Ts =", 0.7, None)]
    hoja = _en(imprimir)
    for rotulo, v, nota in parametros:
        hoja.append([None, rotulo, v, nota])
    cuasi = _en({
        (0, 0): "CORTANTE BASAL", (0, 2): "No. De Pisos", (0, 3): 5,
        (1, 0): "Carga Muerta:", (1, 2): 3524.47, (1, 5): "Altura Total de Edificio", (1, 7): 15.5,
        (2, 0): "Entrepisos:", (2, 1): 0.15, (2, 2): 570.65, (2, 5): "Dirección x-x", (2, 6): 40,
        (3, 0): "Carga Total de Edificio:", (3, 2): 3618.13, (3, 5): "Dirección y-y", (3, 6): 22,
        (4, 0): "Ta =", (4, 1): 0.57, (4, 3): "Ta =", (4, 4): 0.58,
        (5, 0): "V x-x =", (5, 1): 693.47, (5, 3): "V y-y =", (5, 4): 700.0,
        (6, 0): "V x-x (65%) =", (6, 1): 450.76, (6, 3): "V y-y (65%) =", (6, 4): 455,
        (7, 0): "Ex-x", (7, 1): 504.99, (7, 2): "OK", (7, 3): 0.8926,
        (8, 0): "Ey-y", (8, 1): 500, (8, 2): 0.9, (8, 5): "Ct=", (8, 6): 0.046,
        (9, 0): "Sistema Estructural Sismo Resistente", (9, 1): " Muros ", (9, 2): "de corte",
        (10, 0): "Totales", (10, 1): 100.5, (10, 2): "Común", (10, 3): 0.25, (10, 4): 80,
        (11, 0): "Techo", (11, 1): 0.1, (11, 2): 45.5, (11, 3): "X=", (11, 4): 0.75, (11, 5): "Ko=", (11, 6): 1,
        (12, 0): "Tx1 =", (12, 1): 0.6, (12, 2): "Ty1 =", (12, 3): 0.61, (12, 4): "Tx =", (12, 5): 0.62,
        (12, 6): "Ty =", (12, 7): 0.63, (13, 0): "CBX =", (13, 1): 0.19, (13, 2): "CBY =", (13, 3): 0.2,
    })
    tabla = [["Período", "Aceleración", None, "PERIODO ", "aceleración:"],
             [0.0, 0.75, None, 0.5, 1.88], [0.01, 0.83, None, 0.51, 1.87], [0.5000001, 1.5, None, 0.0, 0.76],
             ["fin"], [9.0, 9.0]]
    return {"Datos": [["   Uso:", "Otro"]], "Imprimir (1)": hoja, "Cuasiestatico": cuasi, "Imprimir (3)": tabla}


def libro_de_art38():
    cab = ["Story", "Point", None, None, "Ratio X-X", None, None, "Ratio Y-Y", None, None]
    filas = [["título"], cab,
             [2.0, "A", None, None, 1.01, 1.02, None, 1.1, 1.11, "Ok", "Ok"],
             [None, "B", None, None, 9.0],
             [1, " a ", None, None, 1.04, 1.04, None, 1.05, 1.06, " Ok ", "  ", 7],
             [0, "A", None, None, Error(), Error(), None, Error(), Error()]]
    return {"Point Drift ": [["nada"]], "Art.38(2)": filas, "Art.38(1)": filas, "ART 38 (10)": filas}
