"""La hoja A1: marco, ventanas a escala, tablas, notas y cajetin. En milimetros de papel."""
from __future__ import annotations

from ezdxf.enums import TextEntityAlignment as Alinea

from .lienzo import TXT, marcar, rotulo
from .modelo import NoSoportado
from .vistas import Vista

ANCHO, ALTO = 841.0, 594.0
IZQ, DER, ABAJO, ARRIBA = 25.0, 831.0, 10.0, 584.0
AIRE = 22.0                 # separacion extra entre vistas
CAJETIN = 40.0              # alto de la franja inferior
CAMPOS = {"proyecto": "PUENTE DE UNA LUZ, VIGAS I POSTENSADAS", "ubicacion": "", "dibujo": "", "reviso": "",
          "revision": "0", "fecha": "", "aviso": "PRELIMINAR. NO VÁLIDO PARA CONSTRUCCIÓN"}


def completar(campos: dict | None) -> dict:
    """Los campos del cajetin, con los que faltan en su valor de costumbre."""
    sobran = set(campos or {}) - set(CAMPOS)
    if sobran:
        raise ValueError(f"campos de cajetin desconocidos: {sorted(sobran)}; se admiten {sorted(CAMPOS)}")
    return {**CAMPOS, **(campos or {})}


def _choca(a, b) -> bool:
    return a[0] < b[2] - 0.01 and b[0] < a[2] - 0.01 and a[1] < b[3] - 0.01 and b[1] < a[3] - 0.01


def escalas(opciones, caben):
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
        self.hoja.main_viewport().dxf.layer = "0"                       # AutoCAD la exige ahi; ezdxf la pone en otra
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

    def ventana(self, v: Vista, x: float, y: float) -> float:
        """Pone una vista con su esquina superior izquierda en (x, y). Devuelve la y que queda libre debajo."""
        ancho, alto = v.papel
        x0, y0, x1, y1 = v.caja
        self.ocupar(v.titulo, x, y - alto - 12, x + ancho, y)
        vp = self.hoja.add_viewport(center=(x + ancho / 2, y - alto / 2), size=(ancho, alto),
                                    view_center_point=((x0 + x1) / 2, (y0 + y1) / 2), view_height=y1 - y0,
                                    dxfattribs={"layer": "P-VENTANA", "view_twist_angle": v.giro})
        vp.dxf.flags |= 16384                               # bloqueada: el zoom no cambia la escala
        cx, base = x + ancho / 2, y - alto - 4
        marcar(self.texto(v.titulo, cx, base, 4.0, Alinea.MIDDLE_CENTER), f"titulo:{self.nombre}:{len(self.ocupado)}")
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


def cajetin(h: Papel, campos: dict, contenido: str, escalas: str, numero: str) -> None:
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
