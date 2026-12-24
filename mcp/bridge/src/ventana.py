"""Maneja la ventana de CSiBridge para lo que la API no da. Sin IA y sin internet.

Clics enviados a la ventana (no mueven el raton), dialogos por sus controles e imagen con
PrintWindow. Las posiciones de cinta y menus son las de CSiBridge v27 a 96 ppp; en otra version
o escala se detiene con un error en vez de adivinar.

Aviso: los dialogos modales de CSiBridge toman el teclado. Antes de abrir uno se espera a que
la persona deje de usar la PC (`esperar_reposo`), y el texto se escribe y se relee en la casilla.
"""
from __future__ import annotations

import ctypes
import os
import time

PPP = 96
ANCHO_MINIMO = 900
_WM_GETTEXT, _WM_COMMAND, _WM_CLOSE = 0x000D, 0x0111, 0x0010
_CASILLAS_ARCHIVO = (1001, 1148)        # «File name» en los dialogos de guardar y de abrir


def segundos_sin_uso() -> float:
    class Ultima(ctypes.Structure):
        _fields_ = [("cbSize", ctypes.c_uint), ("dwTime", ctypes.c_uint)]

    u = Ultima(ctypes.sizeof(Ultima), 0)
    ctypes.windll.user32.GetLastInputInfo(ctypes.byref(u))
    return (ctypes.windll.kernel32.GetTickCount() - u.dwTime) / 1000.0


def esperar_reposo(segundos: float = 5.0, limite: float = 300.0) -> None:
    fin = time.time() + limite
    while segundos_sin_uso() < segundos:
        if time.time() > fin:
            raise RuntimeError("la PC esta en uso: no se abren dialogos para no capturar lo que se teclea")
        time.sleep(1)


class Ventana:
    def __init__(self, archivo_modelo: str, pid: int | None = None):
        """`pid`: el proceso de CSiBridge que tiene el turno. Si la ventana hallada es de otro, no se toca."""
        import win32gui
        import win32process

        ctypes.windll.user32.SetProcessDPIAware()
        nombre = os.path.splitext(os.path.basename(archivo_modelo))[0]
        halladas = []

        def ver(h, _):
            t = win32gui.GetWindowText(h)
            if win32gui.IsWindowVisible(h) and t.startswith("CSiBridge v27.") and " - %s " % nombre in t + " ":
                halladas.append(h)

        win32gui.EnumWindows(ver, None)
        if len(halladas) != 1:
            raise RuntimeError("se esperaba una ventana de CSiBridge v27 con «%s» y hay %d" % (nombre, len(halladas)))
        self.h = halladas[0]
        self.pid = win32process.GetWindowThreadProcessId(self.h)[1]
        if pid is not None and self.pid != pid:
            raise RuntimeError("la ventana de «%s» es del proceso %d y el turno es del %d: no se pulsa nada"
                               % (nombre, self.pid, pid))
        self.registro: list = []
        self.comprobar()

    def comprobar(self) -> None:
        """Restaura si esta minimizada y avisa si la escala o el ancho no sirven para los clics."""
        import win32gui

        if win32gui.IsIconic(self.h):
            win32gui.ShowWindow(self.h, 4)          # restaurar sin activar
            time.sleep(3)
        ppp = ctypes.windll.user32.GetDpiForWindow(self.h)
        if ppp != PPP:
            raise RuntimeError("escala de pantalla %d ppp: los clics solo estan calibrados a 96 (100 %%)" % ppp)
        l, _t, r, _b = win32gui.GetWindowRect(self.h)
        if r - l < ANCHO_MINIMO:
            raise RuntimeError("la ventana de CSiBridge mide %d px de ancho: hacen falta %d" % (r - l, ANCHO_MINIMO))

    def emergentes(self) -> list:
        """[(hwnd, titulo, ancho, alto)] de las otras ventanas visibles del mismo proceso."""
        import win32gui
        import win32process
        halladas = []

        def ver(h, _):
            if h != self.h and win32gui.IsWindowVisible(h) and win32process.GetWindowThreadProcessId(h)[1] == self.pid:
                l, t, r, b = win32gui.GetWindowRect(h)
                if r > l and b > t:
                    halladas.append((h, win32gui.GetWindowText(h), r - l, b - t))

        win32gui.EnumWindows(ver, None)
        return halladas

    def _hijo_en(self, h, punto):
        import win32gui

        l, t = win32gui.GetWindowRect(h)[:2]
        sx, sy = l + punto[0], t + punto[1]
        while True:
            hijo = win32gui.ChildWindowFromPointEx(h, win32gui.ScreenToClient(h, (sx, sy)), 1)
            if not hijo or hijo == h:
                break
            h = hijo
        return h, win32gui.ScreenToClient(h, (sx, sy))

    def clic(self, punto, ventana=None, espera: float = 2.0) -> None:
        import win32api
        import win32con
        import win32gui

        h, (cx, cy) = self._hijo_en(ventana or self.h, punto)
        lp = win32api.MAKELONG(cx, cy)
        win32gui.PostMessage(h, win32con.WM_MOUSEMOVE, 0, lp)
        win32gui.PostMessage(h, win32con.WM_LBUTTONDOWN, 1, lp)
        win32gui.PostMessage(h, win32con.WM_LBUTTONUP, 0, lp)
        time.sleep(espera)

    def apartar_puntero(self, punto) -> None:
        """Lleva el puntero virtual a una zona vacia para que no salga el rotulo de «snap»."""
        import win32api
        import win32con
        import win32gui

        h, (cx, cy) = self._hijo_en(self.h, punto)
        win32gui.PostMessage(h, win32con.WM_MOUSEMOVE, 0, win32api.MAKELONG(cx, cy))
        time.sleep(1)

    def abrir_menu(self, punto, ventana=None, reintento: bool = False) -> int:
        """Clic que despliega un menu; devuelve su ventana (la menor de las nuevas; la mayor es la sombra).

        En la ventana principal no pulsa si esta deshabilitada (dialogo modal abierto, o CSiBridge ocupado).
        Si el menu no aparece espera un poco mas, por si CSiBridge iba lento, y con `reintento` repite el clic
        UNA vez, y solo si sigue sin haber ninguna ventana nueva: un segundo clic sobre un menu abierto lo cerraria.
        """
        if ventana is None and not self.habilitada():
            raise RuntimeError("la ventana de CSiBridge no acepta clics: tiene un dialogo abierto o esta ocupada")
        antes = {e[0] for e in self.emergentes()}

        def nuevas() -> list:
            return [(a * b, h) for h, _t, a, b in self.emergentes() if h not in antes]

        self.clic(punto, ventana=ventana)
        halladas = nuevas()
        if not halladas:
            time.sleep(3)
            halladas = nuevas()
        if not halladas and reintento:
            self.anotar("menu", "reintento", "no se desplego al pulsar en %s" % (punto,))
            self.clic(punto, ventana=ventana, espera=3.0)
            halladas = nuevas()
        if not halladas:
            raise RuntimeError("no se abrio el menu al pulsar en %s" % (punto,))
        return min(halladas)[1]

    def habilitada(self) -> bool:
        import win32gui

        return bool(win32gui.IsWindowEnabled(self.h)) and not win32gui.IsIconic(self.h)

    def esperar_dialogo(self, titulo: str, limite: float = 20.0) -> int:
        fin = time.time() + limite
        while time.time() < fin:
            for h, t, _a, _b in self.emergentes():
                if t == titulo:
                    return h
            time.sleep(0.5)
        abiertos = sorted({t for _h, t, _a, _b in self.emergentes() if t})
        raise RuntimeError("no se abrio el dialogo «%s» (abiertos: %s)" % (titulo, ", ".join(abiertos) or "ninguno"))

    def dialogo(self, titulo: str, limite: float = 20.0):
        from pywinauto import Desktop

        h = self.esperar_dialogo(titulo, limite)
        return h, Desktop(backend="uia").window(handle=h)

    def boton(self, h, identificador: int) -> None:
        """Pulsa un boton de un dialogo de Windows aunque no este activo (BM_CLICK ahi no sirve)."""
        import win32gui

        win32gui.PostMessage(h, _WM_COMMAND, identificador, win32gui.GetDlgItem(h, identificador))

    def pulsar(self, hwnd_boton) -> None:
        """Clic enviado a un boton (sirve en los avisos de Windows, donde WM_COMMAND no llega)."""
        import win32api
        import win32con
        import win32gui

        r = win32gui.GetClientRect(hwnd_boton)
        lp = win32api.MAKELONG(r[2] // 2, r[3] // 2)
        win32gui.PostMessage(hwnd_boton, win32con.WM_LBUTTONDOWN, 1, lp)
        win32gui.PostMessage(hwnd_boton, win32con.WM_LBUTTONUP, 0, lp)

    def rechazar_reemplazo(self) -> None:
        """Contesta «No» a «Confirm Save As»: nunca se sobrescribe."""
        import win32gui

        for h, t, _a, _b in self.emergentes():
            if t == "Confirm Save As":
                botones: list = []
                win32gui.EnumChildWindows(h, lambda c, _: botones.append(c)
                                          if win32gui.GetWindowText(c) == "&No" else None, None)
                for b in botones:
                    self.pulsar(b)
                time.sleep(2)

    def hijos(self, h) -> list:
        """[(hwnd, texto)] de los controles de una ventana."""
        import win32gui
        halladas: list = []
        win32gui.EnumChildWindows(h, lambda c, _: halladas.append((c, win32gui.GetWindowText(c))), None)
        return halladas

    def anotar(self, dialogo: str, respuesta: str, texto: str = "") -> None:
        """Deja constancia de cada dialogo visto y de lo que se contesto."""
        self.registro.append({"dialogo": dialogo, "respuesta": respuesta, "texto": texto[:400]})

    def cerrar_nuevas(self, antes: set) -> list:
        """Cierra lo abierto despues de `antes` eligiendo «No» o «Cancel», nunca «Yes» ni «OK».

        Devuelve los titulos de lo que no se dejo cerrar.
        """
        import win32gui

        for _ in range(4):
            nuevas = [e for e in self.emergentes() if e[0] not in antes]
            if not nuevas:
                return []
            for h, titulo, _a, _b in reversed(nuevas):
                if not win32gui.IsWindow(h):
                    continue
                hijos = self.hijos(h)
                salidas = [(t.replace("&", ""), c) for c, t in hijos if t.replace("&", "") in ("No", "Cancel")]
                salidas.sort(key=lambda s: s[0] != "No")
                if titulo or hijos:
                    self.anotar(titulo, salidas[0][0] if salidas else "cerrar",
                                " ".join(t for _c, t in hijos if t))
                if salidas:
                    self.pulsar(salidas[0][1])
                else:
                    win32gui.PostMessage(h, _WM_CLOSE, 0, 0)
                    if not titulo and not hijos:          # menu desplegado: se cierra con Escape
                        win32gui.PostMessage(h, 0x0100, 0x1B, 0)
                        win32gui.PostMessage(h, 0x0101, 0x1B, 0)
                time.sleep(1.5)
        return [e[1] for e in self.emergentes() if e[0] not in antes]

    def dialogo_de_archivo(self, titulo: str, ruta: str) -> None:
        """Escribe `ruta` en la casilla «File name», la relee y pulsa Guardar o Abrir."""
        import win32gui

        h = self.esperar_dialogo(titulo)
        casillas = []

        def ver(c, _):
            if (win32gui.GetClassName(c) == "Edit" and win32gui.IsWindowVisible(c)
                    and win32gui.GetDlgCtrlID(c) in _CASILLAS_ARCHIVO):
                casillas.append(c)

        win32gui.EnumChildWindows(h, ver, None)
        if not casillas:
            raise RuntimeError("«%s» no tiene casilla de nombre de archivo" % titulo)
        # La ruta se «teclea» en la casilla con mensajes: si solo se le cambia el texto, el dialogo de
        # Windows la muestra pero guarda con el nombre que traia.
        import win32con
        ctypes.windll.user32.SendMessageW(casillas[0], win32con.EM_SETSEL, 0, -1)
        for letra in ruta:
            win32gui.PostMessage(casillas[0], win32con.WM_CHAR, ord(letra), 0)
        time.sleep(1.5)
        leido = ctypes.create_unicode_buffer(1024)
        ctypes.windll.user32.SendMessageW(casillas[0], _WM_GETTEXT, 1024, leido)
        if leido.value != ruta:
            raise RuntimeError("la casilla de «%s» no conserva la ruta (dice «%s»)" % (titulo, leido.value))
        self.boton(h, 1)
        fin = time.time() + 20
        while win32gui.IsWindow(h) and win32gui.IsWindowVisible(h):
            if any(t == "Confirm Save As" for _h, t, _a, _b in self.emergentes()):
                self.anotar("Confirm Save As", "No")
                self.rechazar_reemplazo()
                raise RuntimeError("«%s» pidio reemplazar otro archivo: no tomo la ruta" % titulo)
            if time.time() > fin:
                raise RuntimeError("«%s» no se cerro" % titulo)
            time.sleep(0.5)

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
