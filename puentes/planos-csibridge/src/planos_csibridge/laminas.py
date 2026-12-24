"""Laminas en papel A1: ventanas a escala, tablas, notas y cajetin."""
from __future__ import annotations

from ezdxf.enums import TextEntityAlignment as Alinea

from . import vistas
from .lienzo import TXT, cifra, marcar, nuevo_documento, rotulo
from .modelo import NoSoportado, Puente
from .propiedades import seccion_poligono, volumenes

ANCHO, ALTO = 841.0, 594.0
IZQ, DER, ABAJO, ARRIBA = 25.0, 831.0, 10.0, 584.0
AIRE = 22.0                 # separacion extra entre vistas
CAJETIN = 40.0              # alto de la franja inferior
CAMPOS = {"proyecto": "PUENTE DE UNA LUZ, VIGAS I POSTENSADAS", "ubicacion": "", "dibujo": "", "reviso": "",
          "revision": "0", "fecha": "", "aviso": "PRELIMINAR. NO VÁLIDO PARA CONSTRUCCIÓN"}


def _choca(a, b) -> bool:
    return a[0] < b[2] - 0.01 and b[0] < a[2] - 0.01 and a[1] < b[3] - 0.01 and b[1] < a[3] - 0.01


def _escalas(opciones, caben):
    """La escala mas grande con la que todo cabe."""
    for n in opciones:
        if caben(n):
            return n
    raise NoSoportado(f"el puente no cabe en A1 a 1:{opciones[-1]}")


class Papel:
    """Trazos en una presentacion, en milimetros. Rechaza lo que se sale del marco o se encima."""

    def __init__(self, doc, nombre: str):
        self.nombre, self.ocupado = nombre, []
        self.hoja = doc.layouts.new(nombre)
        self.hoja.page_setup(size=(ANCHO, ALTO), margins=(0, 0, 0, 0), units="mm")
        self.hoja.dxf.plot_layout_flags |= 128              # imprimir con grosores de linea
        self.hoja.dxf.layout_flags &= ~1                    # PSLTSCALE se guarda en cada presentacion
        self.hoja.set_plot_style("monochrome.ctb")

    def linea(self, x0, y0, x1, y1, capa="P-TABLA"):
        self.hoja.add_line((x0, y0), (x1, y1), dxfattribs={"layer": capa})

    def caja(self, x0, y0, x1, y1, capa="P-MARCO"):
        self.hoja.add_lwpolyline([(x0, y0), (x1, y0), (x1, y1), (x0, y1)], close=True, dxfattribs={"layer": capa})

    def texto(self, t, x, y, alto=TXT, alinea=Alinea.MIDDLE_LEFT):
        if t:
            return rotulo(self.hoja, t, (x, y), alto, alinea)
        return None

    def ocupar(self, que: str, x0, y0, x1, y1) -> None:
        caja = (x0, y0, x1, y1)
        if x0 < IZQ or y0 < ABAJO + CAJETIN or x1 > DER or y1 > ARRIBA:
            raise NoSoportado(f"{que} no cabe en la lamina {self.nombre}")
        for otro, c in self.ocupado:
            if _choca(caja, c):
                raise NoSoportado(f"{que} se encima con {otro} en la lamina {self.nombre}")
        self.ocupado.append((que, caja))

    def ventana(self, v: vistas.Vista, x: float, y: float) -> float:
        """Pone una vista con su esquina superior izquierda en (x, y). Devuelve la y que queda libre debajo."""
        ancho, alto = v.papel
        x0, y0, x1, y1 = v.caja
        self.ocupar(v.titulo, x, y - alto - 12, x + ancho, y)
        vp = self.hoja.add_viewport(center=(x + ancho / 2, y - alto / 2), size=(ancho, alto),
                                    view_center_point=((x0 + x1) / 2, (y0 + y1) / 2), view_height=y1 - y0,
                                    dxfattribs={"layer": "P-VENTANA"})
        vp.dxf.flags |= 16384                               # bloqueada: el zoom no cambia la escala
        cx, base = x + ancho / 2, y - alto - 4
        self.texto(v.titulo, cx, base, 4.0, Alinea.MIDDLE_CENTER)
        largo = max(30.0, len(v.titulo) * 1.7)
        self.linea(cx - largo, base - 3.5, cx + largo, base - 3.5, "P-MARCO")
        self.texto(f"ESCALA {v.escala}", cx, base - 6.5, TXT, Alinea.MIDDLE_CENTER)
        return base - 14 - AIRE

    def tabla(self, titulo: str, x: float, y: float, anchos, filas, clave: str, alto=5.5) -> float:
        """Tabla con la primera fila de encabezado. Devuelve la y que queda libre debajo.

        Cada celda lleva la clave `tabla:clave:fila:columna`, para contrastarla.
        """
        self.ocupar(titulo, x, y - 7 - len(filas) * alto, x + sum(anchos), y)
        self.texto(titulo, x, y - 3, 3.5)
        y -= 7
        total = sum(anchos)
        for i in range(len(filas) + 1):
            self.linea(x, y - i * alto, x + total, y - i * alto)
        cx = x
        for j, ancho in enumerate([*anchos, 0]):
            self.linea(cx, y, cx, y - len(filas) * alto)
            for i, fila in enumerate(filas if ancho else []):
                primera = j == 0 and i > 0
                celda = self.texto(str(fila[j]), cx + 1.5 if primera else cx + ancho / 2, y - (i + 0.5) * alto, 2.2,
                                   Alinea.MIDDLE_LEFT if primera else Alinea.MIDDLE_CENTER)
                marcar(celda, f"tabla:{clave}:{i}:{j}")
            cx += ancho
        return y - len(filas) * alto - 8

    def notas(self, x: float, y: float, lineas) -> float:
        trozos = [t for nota in lineas for t in nota.split("\n")]
        self.ocupar("NOTAS", x, y - 10 - 4.6 * len(trozos), x + 6 + max(map(len, trozos)) * TXT * 0.6, y)
        self.texto("NOTAS", x, y - 3, 3.5)
        y -= 10
        for i, nota in enumerate(lineas, 1):
            for k, trozo in enumerate(nota.split("\n")):
                self.texto(f"{i}." if k == 0 else "", x, y)
                self.texto(trozo, x + 6, y)
                y -= 4.6
        return y - 4


def _cabe(campo: str, texto: str, alto: float, ancho: float) -> None:
    if len(texto) * alto * 0.75 > ancho - 4:
        raise ValueError(f"el texto de {campo} no cabe en el cajetin: {len(texto)} letras")


def _cajetin(h: Papel, campos: dict, contenido: str, escalas: str, numero: str) -> None:
    h.caja(0, 0, ANCHO, ALTO, "P-VENTANA")
    h.caja(IZQ, ABAJO, DER, ARRIBA)
    alto = ABAJO + CAJETIN
    h.linea(IZQ, alto, DER, alto, "P-MARCO")
    celdas = [(190, "PROYECTO", campos["proyecto"]), (90, "UBICACIÓN", campos["ubicacion"]),
              (176, "CONTENIDO", contenido), (70, "ESCALAS (A1)", escalas), (50, "DIBUJÓ", campos["dibujo"]),
              (50, "REVISÓ", campos["reviso"]), (50, "FECHA", campos["fecha"]), (50, "REVISIÓN", campos["revision"]),
              (80, "LÁMINA", numero)]
    x = IZQ
    for ancho, rotulo, valor in celdas:
        h.texto(rotulo, x + 2, alto - 4, 2.0)
        grande = rotulo == "LÁMINA"
        for i, trozo in enumerate(str(valor).split("\n")):
            _cabe(rotulo, trozo, 8.0 if grande else 3.2, ancho)
            h.texto(trozo, x + ancho / 2, ABAJO + (17 if grande else 21) - 5 * i, 8.0 if grande else 3.2, Alinea.MIDDLE_CENTER)
        x += ancho
        if x < DER - 1:
            h.linea(x, ABAJO, x, alto, "P-MARCO")
    _cabe("AVISO", campos["aviso"], 3.0, 190)
    h.texto(campos["aviso"], IZQ + 95, ABAJO + 5, 3.0, Alinea.MIDDLE_CENTER)


def _mpa(kpa: float) -> str:
    return f"{kpa / 1000:.1f} MPa ({kpa / 98.0665:.0f} kg/cm²)"


def _lamina_general(doc, p: Puente, campos: dict, sx: float) -> None:
    h = Papel(doc, "P-01")
    canto, x = p.z_rasante - p.z_fondo, 545
    m = _escalas((25, 50, 75, 100), lambda m: p.ancho * 1000 / m <= 400)
    libre = ARRIBA - 14 - ABAJO - CAJETIN - 3 * (14 + AIRE) - canto * 1000 / m - 40
    n = _escalas((50, 75, 100, 125, 150, 200, 250),
                 lambda n: p.luz * 1000 / n + 57 <= x - IZQ - 10 and (p.ancho + canto) * 1000 / n + 100 <= libre)
    y = h.ventana(vistas.elevacion(doc, p, (0, -sx), n), IZQ + 5, ARRIBA - 14)
    y = h.ventana(vistas.planta(doc, p, (0, 0), n), IZQ + 5, y)
    h.ventana(vistas.seccion(doc, p, (2 * sx, 0), m, detalle=False), IZQ + 75, y)
    vol_losa, vol_vigas = volumenes(p)
    y = h.tabla("DATOS GENERALES", x, ARRIBA - 8, (95, 85), [
        ("CONCEPTO", "VALOR"), ("Luz entre ejes de apoyo", f"{cifra(p.luz)} m"), ("Ancho del tablero", f"{cifra(p.ancho)} m"),
        ("Vigas", vistas.resumen_vigas(p)),
        ("Canto total", f"{cifra(canto)} m"),
        ("Cables de postensado", f"{len(p.cables_de(1))} por viga, {len(p.cables)} en total")], "general")
    y = h.tabla("MATERIALES", x, y, (95, 85), [
        ("ELEMENTO", "RESISTENCIA"), ("Hormigón de las vigas, f'c", _mpa(p.fc[p.vigas[0].material])),
        ("Hormigón de la losa, f'c", _mpa(p.fc[p.losa.material])),
        *([("Acero de postensado, fpu", _mpa(p.fpu))] if p.cables else [])], "materiales")
    y = h.tabla("VOLÚMENES TEÓRICOS DE HORMIGÓN", x, y, (95, 85), [
        ("ELEMENTO", "m³"), ("Losa", f"{vol_losa:.2f}"), (f"Vigas ({len(p.vigas)})", f"{vol_vigas:.2f}"),
        ("Total", f"{vol_losa + vol_vigas:.2f}")], "volumenes")
    h.notas(x, y, [
        "Cotas y niveles en metros. El nivel 0.00 es la cara superior\nde la losa en el eje de trazo"
        + (f" (cota {p.cota:.3f} del modelo)." if abs(p.cota) > 1e-4 else "."),
        "Geometría leída del modelo de análisis de CSiBridge.",
        "La viga se dibuja entre ejes de apoyo, sin su prolongación.",
        "Del estribo solo se muestra el nivel de asiento.",
        "No se dibujan barreras, capa de rodadura, diafragmas, juntas\nni armadura pasiva.",
        "Volúmenes sin huecos de vainas ni cabezales macizos."])
    _cajetin(h, campos, "PLANTA, ELEVACIÓN Y SECCIÓN", f"1:{n}   1:{m}", "P-01")


def _lamina_seccion(doc, p: Puente, campos: dict, sx: float) -> None:
    h = Papel(doc, "P-02")
    n = _escalas((10, 20, 25, 50), lambda n: p.ancho * 1000 / n + 38 <= DER - IZQ)
    v = vistas.seccion(doc, p, (2 * sx, -sx), n, detalle=True)
    y = h.ventana(v, (IZQ + DER - v.papel[0]) / 2, ARRIBA - 8)
    ala = max(p.vigas[0].ancho_en(z) for z in p.vigas[0].niveles)
    canto = p.vigas[0].niveles[-1] - p.vigas[0].niveles[0]
    m = _escalas((5, 10, 20, 25), lambda m: ala * 1000 / m <= 260 and canto * 1000 / m + 50 <= y - ABAJO - CAJETIN)
    d = vistas.detalle_viga(doc, p, (2 * sx, -2 * sx), m)
    h.ventana(d, IZQ + 90, y)
    a, yb, inercia = seccion_poligono(p.vigas[0].puntos)
    zf = p.z_fondo
    x = 440
    y = h.tabla("PROPIEDADES DE LA VIGA (SECCIÓN SIMPLE)", x, y - 5, (110, 70), [
        ("PROPIEDAD", "VALOR"), ("Área", f"{a:.4f} m²"), ("Inercia respecto al eje horizontal", f"{inercia:.5f} m⁴"),
        ("Centro de gravedad sobre el fondo", f"{yb - zf:.4f} m"), ("Módulo inferior", f"{inercia / (yb - zf):.5f} m³"),
        ("Módulo superior", f"{inercia / (p.vigas[0].niveles[-1] - yb):.5f} m³")], "propiedades")
    h.notas(x, y, ["Cotas en metros.", "Sección vista hacia el avance del eje: V-1 queda a la izquierda.",
                   "Propiedades calculadas con el contorno dibujado, sin descontar vainas."])
    _cajetin(h, campos, "SECCIÓN TRANSVERSAL Y VIGA", f"1:{n}   1:{m}", "P-02")


def _lamina_cables(doc, p: Puente, campos: dict, sx: float) -> None:
    h = Papel(doc, "P-03")
    cables = p.cables_de(1)
    x = 520
    n = _escalas((50, 75, 100, 125, 150, 200, 250), lambda n: p.luz * 1000 / n + 68 <= x - IZQ - 10)
    y = h.ventana(vistas.perfil_cables(doc, p, (0, -2 * sx), n), IZQ + 5, ARRIBA - 14)
    ala = max(p.vigas[0].ancho_en(z) for z in p.vigas[0].niveles)
    canto = p.vigas[0].niveles[-1] - p.vigas[0].niveles[0]
    m = _escalas((5, 10, 20, 25), lambda m: ala * 1000 / m + 44 <= 215 and canto * 1000 / m + 36 <= y - ABAJO - CAJETIN)
    centro = min((x for x, *_ in cables[0].puntos), key=lambda x: abs(x - p.luz / 2))
    v1 = vistas.corte_cables(doc, p, (3 * sx, 0), 0.0, "SECCIÓN EN EL ANCLAJE", m)
    v2 = vistas.corte_cables(doc, p, (3 * sx, -sx), centro, "SECCIÓN EN EL CENTRO DE LA LUZ", m)
    h.ventana(v1, IZQ + 20, y)
    h.ventana(v2, IZQ + 40 + v1.papel[0], y)
    y = h.tabla("CABLES DE CADA VIGA", x, ARRIBA - 8, (20, 40, 50, 50, 50, 50), [
        ("CABLE", "ÁREA (mm²)", "TENSIÓN (MPa)", "FUERZA (kN)", "FRICCIÓN μ", "DESVIACIÓN k (1/m)"),
        *((f"C{i}", f"{c.area * 1e6:.0f}", f"{c.tension / 1000:.1f}", f"{c.fuerza:.1f}", f"{c.friccion:g}", f"{c.desviacion:g}")
          for i, c in enumerate(cables, 1))], "cables")
    y = h.notas(x, y, [
        "Tensión y fuerza en el gato, antes de pérdidas.",
        "Alturas medidas del fondo de la viga al eje del cable.",
        "La vertical del trazado está ampliada 5 veces. Sus cotas dan el valor real.",
        "Las alturas de la tabla son las del modelo; entre ellas el cable es una parábola.",
        "El círculo de los cortes tiene el área del acero, no el diámetro de la vaina.",
        "El modelo pone todos los cables en el eje del alma. Las curvas en planta,\nlos anclajes y la vaina se definen en el detalle del sistema de postensado."])
    h.tabla("ALTURA DEL CABLE SOBRE EL FONDO DE LA VIGA (m)", x, y, (40, *(34 for _ in cables)), [
        ("DISTANCIA (m)", *(f"C{i}" for i in range(1, len(cables) + 1))),
        *((f"{x_:.2f}", *(f"{c.z_en(x_) - p.z_fondo:.3f}" for c in cables)) for x_, *_ in cables[0].puntos)], "alturas")
    _cajetin(h, campos, "TRAZADO DE LOS CABLES", f"H 1:{n}  V 1:{n // 5}\n1:{m}", "P-03")


def dibujar(p: Puente, campos: dict | None = None):
    """Documento DXF completo del puente."""
    sobran = set(campos or {}) - set(CAMPOS)
    if sobran:
        raise ValueError(f"campos de cajetin desconocidos: {sorted(sobran)}; se admiten {sorted(CAMPOS)}")
    todos = {**CAMPOS, **(campos or {})}
    doc = nuevo_documento()
    sx = p.luz + p.ancho + 40                           # separa las vistas en el espacio modelo
    _lamina_general(doc, p, todos, sx)
    _lamina_seccion(doc, p, todos, sx)
    if p.cables:
        _lamina_cables(doc, p, todos, sx)
    doc.layouts.delete("Layout1")
    doc.set_modelspace_vport(height=80, center=(p.luz / 2, 0))
    return doc
