"""Arma la memoria en Word desde datos.json ya calculado. Sin red ni IA.

Estilo tomado de calculo/memoria-diseno/generar.py (mismas fuentes, color y tablas), reducido.
"""
from __future__ import annotations

import os

from docx import Document
from docx.enum.table import WD_TABLE_ALIGNMENT
from docx.enum.text import WD_ALIGN_PARAGRAPH, WD_BREAK
from docx.oxml import OxmlElement
from docx.oxml.ns import qn
from docx.shared import Cm, Pt, RGBColor

from calculos import CUMPLE, NO_CUMPLE, REVISAR, Memoria, num

F_TXT, F_UI = "Cambria", "Segoe UI"
TEAL, TINTA, GRIS = RGBColor(0x0F, 0x5C, 0x66), RGBColor(0x1F, 0x29, 0x33), RGBColor(0x5F, 0x6B, 0x76)
FILL_HEAD, FILL_WARN, TEAL_HEX = "EAF2F3", "FBE9E7", "0F5C66"
ANCHO = 17.0


def _el(tag, **attrs):
    e = OxmlElement(tag)
    for k, v in attrs.items():
        e.set(qn("w:" + k), str(v))
    return e


class Documento:
    def __init__(self, marca: str):
        self.doc = Document()
        self.cap = self.tab = self.fig = 0
        sec = self.doc.sections[0]
        sec.page_width, sec.page_height = Cm(21.59), Cm(27.94)
        for lado in ("left_margin", "right_margin"):
            setattr(sec, lado, Cm(2.2))
        sec.top_margin = sec.bottom_margin = Cm(2.0)
        normal = self.doc.styles["Normal"]
        normal.font.name, normal.font.size, normal.font.color.rgb = F_TXT, Pt(10.5), TINTA
        for nivel, pt in ((1, 15), (2, 12)):
            s = self.doc.styles["Heading %d" % nivel]
            s.font.name, s.font.size, s.font.color.rgb = F_UI, Pt(pt), TEAL
            rf = s.element.rPr.rFonts
            for a in ("w:ascii", "w:hAnsi", "w:cs", "w:eastAsia"):
                rf.set(qn(a), F_UI)
            for a in ("w:asciiTheme", "w:hAnsiTheme", "w:cstheme", "w:eastAsiaTheme"):
                rf.attrib.pop(qn(a), None)
        pie = sec.footer.paragraphs[0]
        pie.alignment = WD_ALIGN_PARAGRAPH.RIGHT
        self._run(pie, (marca + "  ·  " if marca else "") + "Página ", 8, color=GRIS, font=F_UI)
        self._campo(pie, "PAGE")

    def _run(self, p, texto, pt=None, bold=None, italic=None, color=None, font=None):
        r = p.add_run(str(texto))
        if pt:
            r.font.size = Pt(pt)
        if font:
            r.font.name = font
        r.bold, r.italic = bold, italic
        if color is not None:
            r.font.color.rgb = color
        return r

    def _campo(self, p, instr):
        r = self._run(p, "", 8, color=GRIS, font=F_UI)
        r._r.append(_el("w:fldChar", fldCharType="begin"))
        t = OxmlElement("w:instrText")
        t.text = instr
        r._r.append(t)
        r._r.append(_el("w:fldChar", fldCharType="separate"))
        x = OxmlElement("w:t")
        x.text = "1"
        r._r.append(x)
        r._r.append(_el("w:fldChar", fldCharType="end"))

    def par(self, texto, pt=10.5, bold=False, italic=False, color=None, align="l", after=6, font=None, keep=False):
        p = self.doc.add_paragraph()
        p.paragraph_format.space_after = Pt(after)
        p.paragraph_format.keep_with_next = keep
        p.alignment = {"l": WD_ALIGN_PARAGRAPH.LEFT, "c": WD_ALIGN_PARAGRAPH.CENTER,
                       "j": WD_ALIGN_PARAGRAPH.JUSTIFY}[align]
        self._run(p, texto, pt, bold, italic, color, font)
        return p

    def nota(self, texto):
        return self.par(texto, 8, italic=True, color=GRIS, font=F_UI)

    def h1(self, texto, salto=True):
        self.cap, self.tab, self.fig = self.cap + 1, 0, 0
        p = self.doc.add_heading("%d. %s" % (self.cap, texto), level=1)
        p.paragraph_format.page_break_before = salto

    def h2(self, texto):
        self.doc.add_heading(texto, level=2)

    def salto(self):
        self.doc.add_paragraph().add_run().add_break(WD_BREAK.PAGE)

    def _celda(self, c, texto, pt, bold=False, align="c", color=None, fill=None):
        c.text = ""
        p = c.paragraphs[0]
        p.paragraph_format.space_after = p.paragraph_format.space_before = Pt(0)
        p.paragraph_format.line_spacing = 1.0
        p.alignment = {"c": WD_ALIGN_PARAGRAPH.CENTER, "l": WD_ALIGN_PARAGRAPH.LEFT}[align]
        self._run(p, texto, pt, bold, None, color if color is not None else TINTA, F_UI)
        if fill:
            c._tc.get_or_add_tcPr().append(_el("w:shd", val="clear", color="auto", fill=fill))

    def tabla(self, titulo, cab, filas, anchos, warn=(), pt=8.5, izq=(0,)):
        if titulo:
            self.tab += 1
            p = self.par("", after=3, keep=True)
            self._run(p, "Tabla %d.%d  " % (self.cap, self.tab), 8.5, True, color=TEAL, font=F_UI)
            self._run(p, titulo, 8.5, color=TINTA, font=F_UI)
        t = self.doc.add_table(rows=1, cols=len(cab))
        t.alignment = WD_TABLE_ALIGNMENT.CENTER
        t.autofit = False
        b = OxmlElement("w:tblBorders")
        for lado in ("top", "left", "bottom", "right", "insideH", "insideV"):
            if lado in ("left", "right", "insideV"):
                b.append(_el("w:" + lado, val="nil"))
            else:
                b.append(_el("w:" + lado, val="single", sz=8 if lado != "insideH" else 2, color=TEAL_HEX))
        t._tbl.tblPr.append(b)
        k = ANCHO / sum(anchos)
        for i, h in enumerate(cab):
            self._celda(t.rows[0].cells[i], h, pt, True, "l" if i in izq else "c", TEAL, FILL_HEAD)
            t.rows[0].cells[i].width = Cm(anchos[i] * k)
        t.rows[0]._tr.get_or_add_trPr().append(_el("w:tblHeader", val="true"))
        for ri, fila in enumerate(filas):
            celdas = t.add_row().cells
            for i, v in enumerate(fila):
                self._celda(celdas[i], v, pt, align="l" if i in izq else "c", fill=FILL_WARN if ri in warn else None)
                celdas[i].width = Cm(anchos[i] * k)
        for ri, row in enumerate(t.rows):
            row._tr.get_or_add_trPr().append(_el("w:cantSplit", val="true"))
            if ri < len(t.rows) - 1 and (len(t.rows) <= 16 or ri < 3):
                for c in row.cells:
                    c.paragraphs[0].paragraph_format.keep_with_next = True
        self.par("", 4, after=2)

    def figura(self, ruta, titulo, alto_max=19.0):
        from PIL import Image
        w, h = Image.open(ruta).size
        ancho = min(ANCHO, alto_max * w / h)
        p = self.par("", after=2, align="c", keep=True)
        p.add_run().add_picture(ruta, width=Cm(ancho))
        self.fig += 1
        p = self.par("", after=10, align="c")
        self._run(p, "Figura %d.%d  " % (self.cap, self.fig), 8.5, True, color=TEAL, font=F_UI)
        self._run(p, titulo, 8.5, color=TINTA, font=F_UI)


def _v(x, nd=2, unidad=""):
    return "—" if x is None else num(x, nd) + unidad


def generar(datos: dict, cfg: dict, salida: str, carpeta_datos: str) -> Memoria:
    mem = Memoria(datos, cfg).calcular()
    marca = cfg.get("marca", "BORRADOR")
    d = Documento(marca)
    puente = datos.get("puente") or {}
    tab, viga = mem.tablero, mem.viga
    res = datos.get("resultados") or {}

    # ---- portada y resumen ---------------------------------------------------
    d.par("MEMORIA DE DISEÑO DE PUENTE", 11, True, color=TEAL, font=F_UI, after=4)
    d.par(cfg.get("titulo") or "Puente " + puente.get("nombre", ""), 20, True, font=F_UI, after=2)
    d.par(cfg.get("subtitulo", ""), 11, color=GRIS, font=F_UI, after=14)
    modelo = datos.get("modelo", {})
    d.tabla(None, ["Dato", "Valor"], [
        ["Modelo de origen", modelo.get("archivo", "—")],
        ["Programa", "CSiBridge " + str(modelo.get("version", "—"))],
        ["Datos leídos el", modelo.get("fecha", "—")],
        ["Unidades", "kN, m, °C; tensiones en kPa (negativo = compresión)"],
        ["Elaboró", cfg.get("elaboro") or "(pendiente)"],
        ["Revisó", cfg.get("reviso") or "(pendiente)"],
        ["Estado", cfg.get("estado", "Borrador para revisión")]], [4, 13], pt=9, izq=(0, 1))
    n_no = sum(1 for l in mem.limites if l["veredicto"] == NO_CUMPLE)
    n_rev = sum(1 for c in mem.comprobaciones if c["veredicto"] == REVISAR)
    d.h2("Resumen")
    d.tabla(None, ["Grupo", "Resultado"], [
        ["Contraste del modelo con el cálculo a mano",
         "%d de %d coinciden" % (len(mem.comprobaciones) - n_rev, len(mem.comprobaciones))],
        ["Límites de tensión declarados",
         "%d de %d cumplen; %d NO CUMPLEN" % (len(mem.limites) - n_no, len(mem.limites), n_no)
         if mem.limites else "no evaluados"],
        ["Puntos sin comprobar", "%d (último capítulo)" % (len(mem.pendientes) + len(FUERA))]],
        [9, 8], warn=tuple(i for i, malo in ((0, n_rev), (1, n_no or not mem.limites)) if malo), pt=9, izq=(0, 1))
    d.nota("Documento generado por programa desde el modelo, sin asistente de IA. No sustituye la revisión ni la "
           "firma del ingeniero responsable. " + cfg.get("aviso", ""))

    # ---- 1. datos de entrada ---------------------------------------------------
    d.h1("Datos de entrada")
    d.h2("Geometría")
    d.tabla("Geometría del puente", ["Parámetro", "Valor"], [
        ["Luces", " + ".join(num(x, 2) for x in puente.get("luces", [])) + " m"],
        ["Ancho total del tablero", _v(tab.get("ancho"), 2, " m")],
        ["Número de vigas", str(tab.get("vigas", "—"))],
        ["Separación entre vigas", _v(tab.get("separacion"), 2, " m")],
        ["Voladizo (eje de viga a borde)", _v(tab.get("voladizo"), 3, " m")],
        ["Espesor de losa", _v(tab.get("losa"), 3, " m")],
        ["Sección de viga", "%s (%s)" % (viga.get("seccion", "—"), viga.get("material", "—"))]], [7, 10], izq=(0,))
    if "canto" in viga:
        d.tabla("Dimensiones de la viga I (m)",
                ["Canto", "Ala", "e ala", "Cartela sup.", "Alma", "Cartela inf.", "Bulbo", "e bulbo"],
                [[num(viga[k], 3) for k in ("canto", "ancho_ala", "espesor_ala", "cartela_superior", "alma",
                                            "cartela_inferior", "ancho_bulbo", "espesor_bulbo")]], [1] * 8, izq=())
    d.h2("Materiales")
    d.tabla("Materiales del modelo", ["Material", "f'c (kPa)", "E (kPa)", "Peso (kN/m³)"],
            [[n, _v(m.get("fc"), 0), _v(m.get("E"), 0), _v(m.get("peso"), 2)]
             for n, m in datos.get("materiales", {}).items()], [5, 4, 4, 4])
    if datos.get("tendones"):
        d.h2("Pretensado")
        grupos: dict = {}
        for t in datos["tendones"]:
            clave = (t["area"], t["tension_gato"], t["y_centro"], t["y_anclaje"], t["mu"], t["k"], t["cuna"],
                     t.get("tesado"))
            grupos.setdefault(clave, []).append(t)
        d.tabla("Tendones (agrupados por trazado; alturas sobre el fondo de la viga)",
                ["Cant.", "Área (m²)", "σ gato (kPa)", "y centro (m)", "y anclaje (m)", "μ", "k (1/m)", "Cuña (mm)",
                 "Tesado"],
                [[str(len(g)), num(k[0], 6), num(k[1], 0), num(k[2], 3), num(k[3], 3), num(k[4], 2), "%g" % k[5],
                  num(k[6] * 1000, 2), k[7] or "—"] for k, g in grupos.items()], [1.2, 2, 2.2, 1.8, 1.8, 1, 1.5, 1.5, 1.4],
                izq=())
    d.h2("Cargas, casos y vehículos")
    if datos.get("cargas"):
        d.tabla("Cargas permanentes sobre el tablero", ["Patrón", "Tipo", "Definición", "Valor", "Ancho (m)",
                                                        "Desde – hasta (m)"],
                [[c["patron"], c["tipo"], c.get("nombre", ""),
                  num(c["valor"], 3) + (" kN/m²" if c["tipo"] == "superficie" else " kN/m"),
                  _v(c.get("ancho"), 2), "%s – %s" % (num(c["desde"], 2), num(c["hasta"], 2))]
                 for c in datos["cargas"] if c["valor"]], [3, 2.4, 3.4, 3, 2, 3], izq=(0,))
    ceros = sum(1 for c in datos.get("cargas", []) if not c["valor"])
    if ceros:
        d.par("Se omiten de la tabla %d cargas del modelo con valor cero." % ceros, italic=True)
    if datos.get("casos"):
        d.tabla("Casos de carga del modelo", ["Caso", "Clase"], [[c["nombre"], c.get("clase", "—")]
                for c in datos["casos"]], [8, 9], izq=(0, 1))
    if datos.get("vehiculos"):
        d.tabla("Vehículos (tal como están en el modelo, con factores ya aplicados)",
                ["Vehículo", "Ejes (kN)", "Separaciones (m)", "Carril (kN/m)"],
                [[v["nombre"], "; ".join(num(x, 1) for x in v["ejes"]) or "—",
                  "; ".join(num(x, 2) for x in v["separaciones"]) or "—", "; ".join(num(x, 2) for x in v["carril"]) or "—"]
                 for v in datos["vehiculos"]], [4, 5, 5, 3])
    if datos.get("combinaciones"):
        d.tabla("Combinaciones", ["Combinación", "Composición"],
                [[n, " + ".join("%g·%s" % (f, c) for c, f in m)] for n, m in datos["combinaciones"].items()], [5, 12],
                izq=(0, 1))

    # ---- 2. modelo y capturas --------------------------------------------------
    d.h1("Modelo")
    capturas = [(os.path.join(carpeta_datos, c["archivo"]), c["titulo"]) for c in datos.get("capturas", [])]
    for ruta, titulo in capturas:
        if os.path.isfile(ruta):
            d.figura(ruta, titulo, 9.0)
        else:
            mem.pendientes.append("Falta la captura «%s»." % titulo)
    if not capturas:
        d.par("No hay capturas del modelo.", italic=True)
        mem.pendientes.append("Sin capturas del modelo en esta corrida.")
    d.h2("Diagnóstico automático del modelo")
    if datos.get("diagnostico"):
        d.tabla("Avisos", ["Aviso", "Dónde", "Por qué"],
                [[a["aviso"], a["donde"], a["por_que"]] for a in datos["diagnostico"]], [4, 4, 9], izq=(0, 1, 2))
    else:
        d.par("Sin avisos de las trampas conocidas. Eso no prueba que el modelo esté bien.")

    # ---- 3. comprobaciones -------------------------------------------------------
    d.h1("Cálculo a mano y contraste con el modelo")
    d.par("Cada resultado esperado se calcula solo con los datos de entrada del capítulo 1 (salvo donde dice "
          "«del modelo») y se compara con lo leído de CSiBridge.")
    for grupo in ("Sección", "Cargas", "Etapas"):
        cs = [c for c in mem.comprobaciones if c["grupo"] == grupo]
        if not cs:
            continue
        d.h2(grupo)
        for c in cs:
            nd = 6 if c["unidad"] == "m⁴" else 4 if c["unidad"] == "m²" else 1
            d.par(c["que"], 10.5, True, after=2, keep=True)
            d.par("%s\n%s" % (c["formula"], c["sustitucion"]), 9.5, after=2, keep=True)
            d.tabla(None, ["Esperado", "Leído del modelo", "Diferencia", "Tolerancia", "Veredicto"],
                    [[num(c["esperado"], nd) + " " + c["unidad"], num(c["leido"], nd) + " " + c["unidad"],
                      "—" if c["dif"] is None else "%+.2f %%" % c["dif"], "±%g %%" % c["tol"], c["veredicto"]]],
                    [4, 4, 3, 3, 3], warn=(0,) if c["veredicto"] == REVISAR else (), izq=())
    pre = getattr(mem, "pretensado", None)
    if pre:
        d.h2("Fuerza de pretensado en el centro de la luz")
        d.par("P(L/2) = Σ Aₚ·σ gato · e^−(μ·α + k·L/2), con α = 4·(y anclaje − y centro)/L", 9.5, after=2, keep=True)
        filas = [["Viga", str(pre["viga"])], ["Cables", str(pre["cables"])],
                 ["P por fricción", num(pre["P_friccion"], 0) + " kN"],
                 ["Excentricidad del grupo, e = yb − y", num(pre["e"], 4) + " m"]]
        if "P_modelo" in pre:
            filas += [["P del modelo tras el tesado", num(pre["P_modelo"], 0) + " kN"],
                      ["Diferencia (acortamiento elástico, cuña y lo que calcule el análisis)",
                       num(pre["perdida_pct"], 1) + " %"]]
        d.tabla("Fuerza de los cables", ["Magnitud", "Valor"], filas, [11, 6])
        d.nota("La diferencia de fuerza es informativa: no tiene límite declarado.")

    # ---- 4. resultados -------------------------------------------------------------
    d.h1("Resultados del análisis")
    base = res.get("reacciones_base") or {}
    if base:
        d.tabla("Reacción vertical total en la base", ["Caso", "FZ (kN)"],
                [[c, num(v, 1)] for c, v in base.items()], [9, 8])
    for caso, por_viga in (res.get("tensiones") or {}).items():
        filas = []
        for v, puntos in sorted(por_viga.items(), key=lambda kv: int(kv[0])):
            for punto, s in puntos.items():
                nombre = {"viga_inf": "Viga, fondo", "viga_sup": "Viga, arriba", "losa_sup": "Losa, arriba"}[punto]
                if s.get("por_paso"):
                    vals = " / ".join(num(x, 0) for x in s["por_paso"])
                elif s.get("max_por_paso"):
                    vals = "máx %s / mín %s" % (num(s["max_por_paso"][-1], 0), num(s["min_por_paso"][-1], 0))
                else:
                    vals = "máx %s / mín %s" % (num(s["max"], 0), num(s["min"], 0))
                filas.append([v, nombre, vals])
        d.tabla("Tensiones en el centro de la luz, caso «%s» (kPa%s)" % (caso, "; por etapa" if any(
            s.get("por_paso") for p in por_viga.values() for s in p.values()) else ""),
                ["Viga", "Punto", "Tensión"], filas, [1.5, 3.5, 12], izq=(1,))
    for caso, por_viga in (res.get("fuerzas_viga") or {}).items():
        filas = []
        for v, f in sorted(por_viga.items(), key=lambda kv: int(kv[0])):
            if f.get("M_por_paso"):
                filas.append([v, " / ".join(num(x, 0) for x in f["N_por_paso"]),
                              " / ".join(num(x, 0) for x in f["M_por_paso"])])
            else:
                filas.append([v, "%s / %s" % (_v(f.get("N_max"), 0), _v(f.get("N_min"), 0)),
                              "%s / %s" % (_v(f.get("M_max"), 0), _v(f.get("M_min"), 0))])
        if all(x == "— / —" for f in filas for x in f[1:]):
            continue      # CSiBridge no da fuerzas de viga para este caso
        por_etapa = any(f.get("M_por_paso") for f in por_viga.values())
        d.tabla("Fuerzas del hormigón por viga, caso «%s» (%s)" % (caso, "por etapa" if por_etapa else "máx / mín"),
                ["Viga", "N (kN)", "M3 (kN·m)"], filas, [1.5, 7.5, 8], izq=())

    # ---- 5. cumple / no cumple ----------------------------------------------------
    d.h1("Cumple / no cumple")
    if mem.limites:
        d.tabla("Límites de tensión declarados",
                ["Comprobación", "Viga", "σ (kPa)", "Criterio", "Veredicto"],
                [[l["que"], str(l["viga"]), num(l["valor"], 0), l["formula"], l["veredicto"]] for l in mem.limites],
                [6, 1.2, 2.2, 4.6, 2.6], warn=tuple(i for i, l in enumerate(mem.limites) if l["veredicto"] != CUMPLE))
        d.h2("De dónde sale cada límite")
        vistos = {}
        for l in mem.limites:
            vistos[l["que"]] = l["fuente"]
        d.tabla("Origen de los límites", ["Comprobación", "Origen declarado"], [[k, v] for k, v in vistos.items()],
                [6, 11], izq=(0, 1))
    else:
        d.par("No se evaluó ningún límite.", italic=True)

    # ---- 6. no comprobado -------------------------------------------------------------
    leidas = [int(v) for por_viga in (res.get("tensiones") or {}).values() for v in por_viga]
    total = (datos.get("puente") or {}).get("tablero", {}).get("vigas")
    if leidas and total and max(leidas) < total:
        mem.pendientes.append("Tensiones y límites: solo vigas 1 a %d de %d; se supone simetría transversal, "
                              "que no se comprueba." % (max(leidas), total))
    d.h1("Lo no comprobado")
    d.par("Esta memoria no cubre lo siguiente. Hay que resolverlo por otra vía antes de usar el diseño.")
    for x in mem.pendientes + list(cfg.get("no_comprobado_extra", [])) + FUERA:
        p = d.doc.add_paragraph(style="List Bullet")
        p.add_run(x)
    d.doc.save(salida)
    return mem


FUERA = [
    "Resistencia última a flexión y a cortante; armadura pasiva.",
    "Secciones distintas del centro de la luz, zonas de anclaje y sección de apoyo.",
    "Flechas y contraflechas contra un límite.",
    "Pérdidas diferidas (fluencia, retracción, relajación) salvo las declaradas en el modelo.",
    "Apoyos, subestructura, cimentaciones, juntas y barandas.",
    "Sismo, viento, temperatura, frenado y fatiga.",
    "Vigencia del reglamento y de la carga viva usados en el modelo.",
]
