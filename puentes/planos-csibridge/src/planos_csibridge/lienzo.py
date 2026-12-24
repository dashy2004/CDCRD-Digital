"""Capas, estilos y trazos basicos. El dibujo va en metros a tamano real; el papel, en milimetros."""
from __future__ import annotations

import math

import ezdxf
from ezdxf.enums import TextEntityAlignment as Alinea

ID = "PLANO_ID"             # nombre de los datos extendidos que identifican cada medida
FUENTE = "ROTULO"
# capa: (color ACI, tipo de linea, grosor en centesimas de mm)
CAPAS = {
    "P-LOSA": (4, "CONTINUOUS", 50),
    "P-VIGA": (3, "CONTINUOUS", 50),
    "P-VIGA-OCULTA": (8, "DASHED", 18),
    "P-EJE": (1, "CENTER", 13),
    "P-APOYO": (6, "CONTINUOUS", 35),
    "P-CABLE": (5, "CONTINUOUS", 35),
    "P-PILA": (30, "CONTINUOUS", 50),
    "P-PILA-OCULTA": (30, "DASHED", 25),
    "P-CALZADA": (9, "CONTINUOUS", 18),
    "P-CARRIL": (9, "DASHED", 13),
    "P-SOMBREADO": (254, "CONTINUOUS", 0),
    "P-COTA": (2, "CONTINUOUS", 13),
    "P-TEXTO": (7, "CONTINUOUS", 25),
    "P-TABLA": (7, "CONTINUOUS", 18),
    "P-MARCO": (7, "CONTINUOUS", 70),
    "P-VENTANA": (9, "CONTINUOUS", 0),
}
GRIS = (222, 222, 222)      # hormigon cortado
TXT = 2.5                   # alto de texto en papel, mm
TRAZO = 0.45                # tamano de los trazos discontinuos en papel
_ANCLA = {Alinea.MIDDLE_LEFT: 4, Alinea.MIDDLE_CENTER: 5, Alinea.MIDDLE_RIGHT: 6}
_ESCAPE = str.maketrans({"\\": "\\\\", "{": "\\{", "}": "\\}", "^": "^ "})


def rotulo(hoja, t: str, p, alto: float, alinea=Alinea.MIDDLE_CENTER, giro=0.0, capa="P-TEXTO"):
    """Texto de una linea, como MTEXT.

    Un TEXT centrado guarda ademas su punto de insercion y el DWG que hace ODA no lo recalcula:
    AutoCAD lo muestra corrido. MTEXT solo guarda el punto de anclaje.
    """
    e = hoja.add_mtext(t.translate(_ESCAPE), dxfattribs={"layer": capa, "style": FUENTE, "char_height": alto, "rotation": giro})
    e.set_location(p, attachment_point=_ANCLA[alinea])
    return e


def decimales(valor: float) -> int:
    """Dos decimales si bastan; si no, tres."""
    return 2 if abs(valor - round(valor, 2)) < 5e-5 else 3


def cifra(valor: float) -> str:
    return f"{valor:.{decimales(valor)}f}"


def estacion(e: float) -> str:
    """Estacion en kilometros mas metros: 1234.5 -> 1+234.50."""
    centimetros = round(abs(e) * 100)
    signo = "-" if e < 0 and centimetros else ""
    return f"{signo}{centimetros // 100_000}+{centimetros % 100_000 / 100:06.2f}"


def nuevo_documento():
    doc = ezdxf.new("R2018", setup=["linetypes"], units=ezdxf.units.M)
    doc.header["$MEASUREMENT"] = 1
    doc.header["$PSLTSCALE"] = 0        # el tipo de linea se escala por entidad, igual en modelo y papel
    doc.header["$LTSCALE"] = 1.0
    doc.header["$LWDISPLAY"] = 1
    doc.styles.add(FUENTE, font="arial.ttf")
    doc.appids.add(ID)
    for nombre, (color, linea, grosor) in CAPAS.items():
        doc.layers.add(nombre, color=color, linetype=linea, lineweight=grosor)
    doc.layers.get("P-VENTANA").dxf.plot = 0
    return doc


def _estilo_cota(doc, escala: int, dec: int, factor: float) -> str:
    """Estilo de cota para una escala. `factor` corrige las vistas con la vertical ampliada."""
    nombre = f"COTA-{escala}-D{dec}" + (f"-V{round(1 / factor)}" if factor != 1 else "")
    if nombre not in doc.dimstyles:
        e = doc.dimstyles.add(nombre)
        e.dxf.dimtxsty = FUENTE
        for campo, valor in dict(dimscale=escala / 1000, dimtxt=TXT, dimtsz=1.2, dimasz=2.0, dimexe=1.2, dimexo=1.5,
                                 dimdle=0.0, dimgap=0.8, dimtad=1, dimtih=0, dimtoh=0, dimtofl=1, dimzin=0,
                                 dimdec=dec, dimlfac=factor, dimdsep=ord("."), dimlunit=2, dimclrt=7,
                                 dimclrd=0, dimclre=0).items():
            e.dxf.set(campo, valor)
    return nombre


def marcar(entidad, clave: str) -> None:
    entidad.set_xdata(ID, [(1000, clave)])


class Lienzo:
    """Dibuja en el espacio modelo, corrido a un origen y pensado para una escala 1:N.

    `ampliar` multiplica la vertical (perfil de cables). Las cotas verticales la descuentan con
    DIMLFAC, asi que siguen midiendo el valor real y se actualizan solas al editar.
    """

    def __init__(self, doc, origen: tuple[float, float], escala: int, ampliar: float = 1.0):
        self.doc, self.msp = doc, doc.modelspace()
        self.ox, self.oy = origen
        self.escala, self.ampliar = escala, ampliar

    def mm(self, papel: float) -> float:
        """Milimetros de papel en metros del dibujo."""
        return papel * self.escala / 1000

    def pt(self, x: float, y: float) -> tuple[float, float]:
        return self.ox + x, self.oy + y * self.ampliar

    def _trazo(self, capa: str) -> dict:
        return {"layer": capa, "ltscale": TRAZO * self.escala / 100}

    def linea(self, a, b, capa: str):
        return self.msp.add_line(self.pt(*a), self.pt(*b), dxfattribs=self._trazo(capa))

    def poli(self, puntos, capa: str, cerrada=False, clave: str = "", relleno=False):
        pts = [self.pt(*p) for p in puntos]
        if relleno:
            # color verdadero: monochrome.ctb volveria negro un color de indice
            h = self.msp.add_hatch(color=256, dxfattribs={"layer": "P-SOMBREADO"})
            h.rgb = GRIS
            h.paths.add_polyline_path(pts, is_closed=True)
        e = self.msp.add_lwpolyline(pts, close=cerrada, dxfattribs=self._trazo(capa))
        e.dxf.flags |= 128              # el trazo sigue de un vertice a otro; si no, AutoCAD dibuja continuas las curvas
        if clave:
            marcar(e, clave)
        return e

    def circulo(self, c, radio: float, capa: str, clave: str = ""):
        e = self.msp.add_circle(self.pt(*c), radio, dxfattribs=self._trazo(capa))
        if clave:
            marcar(e, clave)
        return e

    def texto(self, t: str, p, alto=TXT, alinea=Alinea.MIDDLE_CENTER, giro=0.0, dx=0.0, dy=0.0, capa="P-TEXTO", clave=""):
        """Texto con el alto y el corrimiento (dx, dy) en milimetros de papel."""
        x, y = self.pt(*p)
        e = rotulo(self.msp, t, (x + self.mm(dx), y + self.mm(dy)), self.mm(alto), alinea, giro, capa)
        if clave:
            marcar(e, clave)
        return e

    def _cierra(self, cota, clave: str):
        cota.render()
        marcar(cota.dimension, clave)
        return cota.dimension

    def cota_h(self, x1, x2, y, sep: float, clave: str):
        """Cota horizontal a `sep` mm de papel de la linea y (negativo: por debajo)."""
        a, b = self.pt(x1, y), self.pt(x2, y)
        return self._cierra(self.msp.add_linear_dim(
            base=(a[0], a[1] + self.mm(sep)), p1=a, p2=b,
            dimstyle=_estilo_cota(self.doc, self.escala, decimales(abs(x2 - x1)), 1.0), dxfattribs={"layer": "P-COTA"}), clave)

    def cota_v(self, y1, y2, x, sep: float, clave: str):
        """Cota vertical a `sep` mm de papel de la linea x (negativo: a la izquierda)."""
        a, b = self.pt(x, y1), self.pt(x, y2)
        return self._cierra(self.msp.add_linear_dim(
            base=(a[0] + self.mm(sep), a[1]), p1=a, p2=b, angle=90,
            dimstyle=_estilo_cota(self.doc, self.escala, decimales(abs(y2 - y1)), 1 / self.ampliar), dxfattribs={"layer": "P-COTA"}), clave)

    def cadena_h(self, xs, y, sep, claves):
        for a, b, clave in zip(xs, xs[1:], claves, strict=False):
            self.cota_h(a, b, y, sep, clave)

    def cadena_v(self, ys, x, sep, claves):
        for a, b, clave in zip(ys, ys[1:], claves, strict=False):
            self.cota_v(a, b, x, sep, clave)

    def cota_entre(self, a, b, clave: str):
        """Cota paralela a la recta entre dos puntos, sobre ella."""
        a, b = self.pt(*a), self.pt(*b)
        return self._cierra(self.msp.add_aligned_dim(
            p1=a, p2=b, distance=0, dimstyle=_estilo_cota(self.doc, self.escala, decimales(math.dist(a, b)), 1.0),
            dxfattribs={"layer": "P-COTA"}), clave)

    def altura(self, x, y, y_base, sep: float, clave: str):
        """Cota por ordenada: altura del punto sobre y_base, escrita a `sep` mm."""
        return self._cierra(self.msp.add_ordinate_y_dim(
            feature_location=self.pt(x, y), offset=(self.mm(sep), 0), origin=self.pt(0, y_base),
            dimstyle=_estilo_cota(self.doc, self.escala, 3, 1 / self.ampliar), dxfattribs={"layer": "P-COTA"}), clave)

    def nivel(self, x, z, sep: float, etiqueta: str, clave: str, absoluta: bool = False):
        """Marca de nivel con su triangulo. Una cota absoluta se escribe con tres decimales y sin signo de mas."""
        px, py = self.pt(x, z)
        s, d = self.mm(1.6), self.mm(sep)
        attr = {"layer": "P-COTA"}
        self.msp.add_line((px, py), (px + d, py), dxfattribs=attr)
        cx = px + d * 0.8
        self.msp.add_lwpolyline([(cx, py), (cx - s, py + 1.6 * s), (cx + s, py + 1.6 * s)], close=True, dxfattribs=attr)
        lado = 1 if sep > 0 else -1
        valor = f"{z:.3f}" if absoluta else f"{'+' if z >= 0 else ''}{cifra(z)}"
        self.texto(f"{etiqueta}{valor}", (x, z), dx=sep + lado, dy=0,
                   alinea=Alinea.MIDDLE_LEFT if lado > 0 else Alinea.MIDDLE_RIGHT, clave=clave)


class LienzoGirado(Lienzo):
    """Dibuja en coordenadas reales; la ventana gira la vista para que el puente quede acostado.

    `giro` son los grados del puente respecto al este. Los textos se escriben con ese angulo y los
    corrimientos en milimetros se dan como se veran en el papel.
    """

    def __init__(self, doc, escala: int, giro: float):
        super().__init__(doc, (0.0, 0.0), escala)
        self.giro, self.vistos = giro, []

    def girar(self, x: float, y: float, sentido: int = 1) -> tuple[float, float]:
        """Del papel al terreno (sentido 1) o del terreno al papel (-1)."""
        c, s = math.cos(math.radians(self.giro)), sentido * math.sin(math.radians(self.giro))
        return x * c - y * s, x * s + y * c

    def pt(self, x: float, y: float) -> tuple[float, float]:
        self.vistos.append(self.girar(x, y, -1))
        return x, y

    def corrido(self, p, dx: float, dy: float) -> tuple[float, float]:
        """El punto p movido (dx, dy) milimetros de papel."""
        x, y = self.girar(self.mm(dx), self.mm(dy))
        return p[0] + x, p[1] + y

    def texto(self, t: str, p, alto=TXT, alinea=Alinea.MIDDLE_CENTER, giro=0.0, dx=0.0, dy=0.0, capa="P-TEXTO", clave=""):
        return super().texto(t, self.corrido(p, dx, dy), alto, alinea, self.giro + giro, 0.0, 0.0, capa, clave)

    @property
    def rango(self) -> tuple[float, float, float, float]:
        """Rectangulo, en el dibujo ya girado, que encierra todo lo trazado."""
        xs, ys = zip(*self.vistos)
        return min(xs), min(ys), max(xs), max(ys)
