"""Capturas automaticas de la ventana de CSiBridge. Sin IA y sin internet.

La API solo tiene RefreshView/RefreshWindow: la vista se fija con clics enviados a la
ventana (no mueven el raton) y sus dialogos, y la imagen se toma con PrintWindow.
Las posiciones de la cinta son las de CSiBridge v27 a 96 ppp con la pestana Home; en otra
version o escala se detiene con un error y la memoria lo anota como no capturado.
Deja la ventana en vista 3D extruida. No guarda ni modifica el modelo.
"""
from __future__ import annotations

import ctypes
import os
import time

PPP = 96
ICONO_3D = (91, 116)
ICONO_DISPLAY_OPTIONS = (143, 137)
MENU_MAS_VISTA = (258, 125)
ITEM_SET_3D_VIEW = (60, 13)
ICONO_RESPUESTA_PUENTE = (648, 96)
ALTO_CINTA = 195          # debajo empieza el dibujo
ALTO_PIE = 42             # barra de estado y su borde
MARGEN_LATERAL = 16       # bordes de la ventana
RECORTE_DIAGRAMA = (30, 110, 870, 537)   # caso, respuesta y grafico del dialogo
VISTAS = [
    # archivo, titulo, tipo de vista, (planta, elevacion) o None para la 3D por defecto
    ("vista-3d.png", "Vista 3D extruida del modelo", "Extrude", None),
    ("alzado.png", "Alzado: vigas y tendones (vista extruida; parte de los tendones queda oculta)", "Extrude", (270, 0)),
    ("seccion.png", "Vista de extremo: sección transversal (vista extruida)", "Extrude", (180, 0)),
]


class Ventana:
    def __init__(self, archivo_modelo: str):
        import win32gui
        import win32process

        ctypes.windll.user32.SetProcessDPIAware()
        nombre = os.path.splitext(os.path.basename(archivo_modelo))[0]
        halladas = []

        def ver(h, _):
            t = win32gui.GetWindowText(h)
            if win32gui.IsWindowVisible(h) and t.startswith("CSiBridge v") and " - %s " % nombre in t + " ":
                halladas.append(h)

        win32gui.EnumWindows(ver, None)
        if len(halladas) != 1:
            raise RuntimeError("se esperaba una ventana de CSiBridge con «%s» y hay %d" % (nombre, len(halladas)))
        self.h = halladas[0]
        self.pid = win32process.GetWindowThreadProcessId(self.h)[1]
        if win32gui.IsIconic(self.h):
            win32gui.ShowWindow(self.h, 4)          # restaurar sin activar
            time.sleep(3)
        if ctypes.windll.user32.GetDpiForWindow(self.h) != PPP:
            raise RuntimeError("la captura solo esta calibrada a 96 ppp (escala 100 %)")
        l, _t, r, _b = win32gui.GetWindowRect(self.h)
        if r - l < 900:
            raise RuntimeError("la ventana de CSiBridge es demasiado estrecha: maximicela")

    def emergentes(self) -> list:
        import win32gui
        import win32process
        halladas = []

        def ver(h, _):
            if h != self.h and win32gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1] == self.pid:
                l, t, r, b = win32gui.GetWindowRect(h)
                if r > l and b > t:
                    halladas.append((h, win32gui.GetWindowText(h), (r - l) * (b - t)))

        win32gui.EnumWindows(ver, None)
        return halladas

    def clic(self, punto, ventana=None, espera: float = 2.0) -> None:
        import win32api
        import win32con
        import win32gui

        h = ventana or self.h
        l, t = win32gui.GetWindowRect(h)[:2]
        sx, sy = l + punto[0], t + punto[1]
        while True:
            hijo = win32gui.ChildWindowFromPointEx(h, win32gui.ScreenToClient(h, (sx, sy)), 1)
            if not hijo or hijo == h:
                break
            h = hijo
        lp = win32api.MAKELONG(*win32gui.ScreenToClient(h, (sx, sy)))
        win32gui.PostMessage(h, win32con.WM_MOUSEMOVE, 0, lp)
        win32gui.PostMessage(h, win32con.WM_LBUTTONDOWN, 1, lp)
        win32gui.PostMessage(h, win32con.WM_LBUTTONUP, 0, lp)
        time.sleep(espera)

    def apartar_puntero(self, punto) -> None:
        """Lleva el puntero virtual a una zona vacia del dibujo para que no salga el rotulo de «snap»."""
        import win32api
        import win32con
        import win32gui

        l, t = win32gui.GetWindowRect(self.h)[:2]
        sx, sy = l + punto[0], t + punto[1]
        h = self.h
        while True:
            hijo = win32gui.ChildWindowFromPointEx(h, win32gui.ScreenToClient(h, (sx, sy)), 1)
            if not hijo or hijo == h:
                break
            h = hijo
        win32gui.PostMessage(h, win32con.WM_MOUSEMOVE, 0, win32api.MAKELONG(*win32gui.ScreenToClient(h, (sx, sy))))
        time.sleep(1)

    def dialogo(self, titulo: str, limite: float = 15.0):
        fin = time.time() + limite
        while time.time() < fin:
            for h, t, _a in self.emergentes():
                if t == titulo:
                    from pywinauto import Desktop
                    return h, Desktop(backend="uia").window(handle=h)
            time.sleep(0.5)
        raise RuntimeError("no se abrio el dialogo «%s»" % titulo)

    def foto(self, h=None):
        import win32gui
        import win32ui
        from PIL import Image

        h = h or self.h
        l, t, r, b = win32gui.GetWindowRect(h)
        ancho, alto = r - l, b - t
        hdc = win32gui.GetWindowDC(h)
        origen = win32ui.CreateDCFromHandle(hdc)
        memoria = origen.CreateCompatibleDC()
        mapa = win32ui.CreateBitmap()
        try:
            mapa.CreateCompatibleBitmap(origen, ancho, alto)
            memoria.SelectObject(mapa)
            if not ctypes.windll.user32.PrintWindow(h, memoria.GetSafeHdc(), 2):
                raise RuntimeError("PrintWindow fallo")
            return Image.frombuffer("RGB", (ancho, alto), mapa.GetBitmapBits(True), "raw", "BGRX", 0, 1)
        finally:
            win32gui.DeleteObject(mapa.GetHandle())
            memoria.DeleteDC()
            origen.DeleteDC()
            win32gui.ReleaseDC(h, hdc)


def _boton(dialogo, texto: str):
    # Los dialogos WPF tienen ademas la «X» de la barra llamada Close: se toma el de mas abajo.
    botones = [c for c in dialogo.descendants(control_type="Button") if c.window_text() == texto]
    return max(botones, key=lambda c: c.rectangle().top)


def _tipo_de_vista(v: Ventana, tipo: str) -> None:
    v.clic(ICONO_DISPLAY_OPTIONS)
    _h, d = v.dialogo("Display Options")
    [c for c in d.descendants(control_type="TabItem") if c.window_text() == "General Options"][0].select()
    [c for c in d.descendants(control_type="RadioButton") if c.window_text() == tipo][0].select()
    _boton(d, "OK").invoke()
    time.sleep(3)


def _angulos(v: Ventana, planta: int, elevacion: int) -> None:
    antes = {h for h, _t, _a in v.emergentes()}
    v.clic(MENU_MAS_VISTA)
    nuevas = [(a, h) for h, _t, a in v.emergentes() if h not in antes]
    if not nuevas:
        raise RuntimeError("no se abrio el menu de vista")
    v.clic(ITEM_SET_3D_VIEW, ventana=min(nuevas)[1])     # la mayor es la sombra del menu
    _h, d = v.dialogo("Set 3D View")
    campos = sorted(d.descendants(control_type="Edit"), key=lambda e: e.rectangle().top)
    campos[0].set_edit_text(str(planta))
    campos[1].set_edit_text(str(elevacion))
    campos[2].set_edit_text("0")          # sin perspectiva: alzado y seccion a escala
    _boton(d, "OK").invoke()
    time.sleep(3)


def _recortar(imagen, margen: int = 30):
    """Quita el blanco alrededor del dibujo; si no hay nada dibujado, es un error."""
    from PIL import Image, ImageChops
    caja = ImageChops.difference(imagen, Image.new("RGB", imagen.size, "white")).getbbox()
    if not caja:
        raise RuntimeError("la captura salio en blanco")
    return imagen.crop((max(caja[0] - margen, 0), max(caja[1] - margen, 0),
                        min(caja[2] + margen, imagen.width), min(caja[3] + margen, imagen.height)))


def _diagramas(v: Ventana, casos: list, carpeta: str) -> list:
    from pywinauto.controls.win32_controls import ComboBoxWrapper

    v.clic(ICONO_RESPUESTA_PUENTE)
    h, d = v.dialogo("Bridge Object Response Display")
    combos = {c.element_info.automation_id: ComboBoxWrapper(c.handle)
              for c in d.descendants(control_type="ComboBox")}
    salida = []
    try:
        combos["cboResultType"].select("Force")
        time.sleep(1)
        for respuesta, archivo, nombre in (("Moment About Horizontal Axis  (M3)", "M3", "momento M3"),
                                           ("Shear Vertical  (V2)", "V2", "cortante V2")):
            combos["cboComp"].select(respuesta)
            time.sleep(1)
            for i, caso in enumerate(casos, 1):
                if caso not in combos["cboLoad"].item_texts():
                    continue
                combos["cboLoad"].select(caso)
                time.sleep(3)
                envolvente = [c for c in d.descendants(control_type="RadioButton")
                              if c.window_text() == "Envelope Max/Min" and c.is_enabled()]
                if envolvente:
                    envolvente[0].select()
                    time.sleep(2)
                ruta = "diagrama-%s-%d.png" % (archivo, i)
                v.foto(h).crop(RECORTE_DIAGRAMA).save(os.path.join(carpeta, ruta))
                salida.append({"archivo": "capturas/" + ruta,
                               "titulo": "Diagrama de %s, sección completa, caso %s%s" % (
                                   nombre, caso, " (envolvente)" if envolvente else "")})
    finally:
        _boton(d, "Done").invoke()
        time.sleep(2)
    return salida


def capturar(bridge, datos: dict, salida: str) -> list:
    """Devuelve [{'archivo', 'titulo'}] relativos a `salida`; lo que falle queda en datos['no_leido']."""
    carpeta = os.path.join(salida, "capturas")
    os.makedirs(carpeta, exist_ok=True)
    v = Ventana(bridge._modelo().GetModelFilename(True))
    lista, actual = [], None
    for archivo, titulo, tipo, angulos in VISTAS:
        try:
            if tipo != actual:
                _tipo_de_vista(v, tipo)
                actual = tipo
            if angulos:
                _angulos(v, *angulos)
            else:
                v.clic(ICONO_3D, espera=3)
            v.apartar_puntero((40, ALTO_CINTA + 30))
            imagen = v.foto()
            imagen = imagen.crop((MARGEN_LATERAL, ALTO_CINTA, imagen.width - MARGEN_LATERAL, imagen.height - ALTO_PIE))
            _recortar(imagen).save(os.path.join(carpeta, archivo))
            lista.append({"archivo": "capturas/" + archivo, "titulo": titulo})
        except Exception as e:
            datos["no_leido"].append("Captura «%s»: falló (%s)." % (titulo, str(e)[:160]))
    casos = [c["nombre"] for c in datos["casos"] if c["por_etapas"] or c["tipo"] == 9] or ["DEAD"]
    try:
        v.clic(ICONO_3D)
        lista += _diagramas(v, casos, carpeta)
    except Exception as e:
        datos["no_leido"].append("Diagramas de fuerzas: fallaron (%s)." % str(e)[:160])
    return lista
