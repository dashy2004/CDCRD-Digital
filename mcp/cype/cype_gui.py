"""Manejo de los programas de CYPE por sus ventanas, porque no publican API.

Las ventanas de CYPE (clase `CypeAplicacion`) tienen controles Win32 hijos con texto: se pueden
listar, pulsar y fotografiar sin mover el raton. Listar y capturar no traen la ventana al frente.
El area de dibujo no tiene controles: ahi hace falta captura y raton.
"""
from __future__ import annotations

import ctypes
import os
import subprocess
import time
from pathlib import Path

import win32con
import win32gui
import win32process
import win32ui
from PIL import Image

RAIZ = Path(os.environ.get("CYPE_RAIZ", r"C:\CYPE Ingenieros\Version 2027\CYPE Menu"))
AJENOS = {"uninstall.exe", "checklic.exe", "checkbim.exe", "cycrashreporter.exe"}
BM_CLICK = 0x00F5


def programas() -> list[dict]:
    """Programas de CYPE instalados: nombre, version, ejecutable y si estan abiertos."""
    abiertos = {v["proceso"].lower() for v in ventanas(controles=False)}
    res = []
    for carpeta in [RAIZ, *sorted(RAIZ.glob("app_*"))]:
        exes = [e for e in carpeta.glob("*.exe") if e.name.lower() not in AJENOS]
        if not exes:
            continue
        ver = (carpeta / "version.ins")
        res.append({"nombre": exes[0].stem, "version": ver.read_text().strip() if ver.exists() else None,
                    "ejecutable": str(exes[0]), "abierto": exes[0].name.lower() in abiertos})
    return res


def _ruta_proceso(pid: int) -> str:
    h = ctypes.windll.kernel32.OpenProcess(0x1000, False, pid)
    if not h:
        return ""
    try:
        buf = ctypes.create_unicode_buffer(520)
        n = ctypes.c_ulong(520)
        ok = ctypes.windll.kernel32.QueryFullProcessImageNameW(h, 0, buf, ctypes.byref(n))
        return buf.value if ok else ""
    finally:
        ctypes.windll.kernel32.CloseHandle(h)


def controles(hwnd: int, con_vacios: bool = False) -> list[dict]:
    """Controles hijos visibles de una ventana, con su texto, clase y rectangulo en pantalla."""
    res: list[dict] = []

    def cada(h, _):
        if not win32gui.IsWindowVisible(h):
            return True
        texto = win32gui.GetWindowText(h)
        if texto or con_vacios:
            res.append({"hwnd": h, "clase": win32gui.GetClassName(h), "texto": texto,
                        "activo": bool(win32gui.IsWindowEnabled(h)), "rect": list(win32gui.GetWindowRect(h))})
        return True

    try:
        win32gui.EnumChildWindows(hwnd, cada, None)
    except win32gui.error:
        pass
    return res


def ventanas(controles_: bool | None = None, controles: bool = True) -> list[dict]:
    """Ventanas y dialogos visibles de procesos de CYPE (los que corren desde la carpeta de CYPE)."""
    con = controles if controles_ is None else controles_
    res: list[dict] = []

    def cada(h, _):
        if not win32gui.IsWindowVisible(h):
            return True
        _, pid = win32process.GetWindowThreadProcessId(h)
        ruta = _ruta_proceso(pid)
        if "cype ingenieros" not in ruta.lower() and "cypemenu" not in ruta.lower():
            return True
        v = {"hwnd": h, "titulo": win32gui.GetWindowText(h), "clase": win32gui.GetClassName(h),
             "proceso": Path(ruta).name, "pid": pid, "minimizada": bool(win32gui.IsIconic(h)),
             "activa": bool(win32gui.IsWindowEnabled(h)), "rect": list(win32gui.GetWindowRect(h))}
        if con:
            v["controles"] = globals()["controles"](h)
        res.append(v)
        return True

    win32gui.EnumWindows(cada, None)
    return res


def buscar_control(hwnd: int, texto: str, clase: str | None = None) -> dict:
    """El control cuyo texto es `texto` (o lo contiene, si no hay exacto). Falla si hay duda."""
    todos = controles(hwnd)
    cand = [c for c in todos if c["texto"].strip().lower() == texto.strip().lower()]
    if not cand:
        cand = [c for c in todos if texto.strip().lower() in c["texto"].lower()]
    if clase:
        cand = [c for c in cand if c["clase"].lower() == clase.lower()]
    if len(cand) != 1:
        raise LookupError(f"'{texto}': {len(cand)} controles en la ventana {hwnd}: "
                          + "; ".join(repr(c["texto"]) for c in cand[:8]))
    return cand[0]


def pulsar(hwnd: int, texto: str) -> dict:
    """Pulsa el boton con ese texto enviando BM_CLICK: no mueve el raton ni exige foco."""
    c = buscar_control(hwnd, texto, "Button")
    if not c["activo"]:
        raise RuntimeError(f"El boton '{c['texto']}' esta desactivado.")
    win32gui.PostMessage(c["hwnd"], BM_CLICK, 0, 0)
    return c


def escribir(hwnd_control: int, texto: str) -> str:
    """Pone texto en un control de edicion y lo relee."""
    win32gui.SendMessage(hwnd_control, win32con.WM_SETTEXT, 0, texto)
    return win32gui.GetWindowText(hwnd_control)


def capturar(hwnd: int, archivo: str) -> dict:
    """Guarda en PNG lo que pinta la ventana, aunque este tapada (no si esta minimizada)."""
    if win32gui.IsIconic(hwnd):
        raise RuntimeError("La ventana esta minimizada: no pinta nada que capturar.")
    x0, y0, x1, y1 = win32gui.GetWindowRect(hwnd)
    ancho, alto = x1 - x0, y1 - y0
    dc_v = win32gui.GetWindowDC(hwnd)
    dc = win32ui.CreateDCFromHandle(dc_v)
    mem = dc.CreateCompatibleDC()
    bmp = win32ui.CreateBitmap()
    bmp.CreateCompatibleBitmap(dc, ancho, alto)
    mem.SelectObject(bmp)
    ok = ctypes.windll.user32.PrintWindow(hwnd, mem.GetSafeHdc(), 2)   # 2 = PW_RENDERFULLCONTENT
    info, bits = bmp.GetInfo(), bmp.GetBitmapBits(True)
    Image.frombuffer("RGB", (info["bmWidth"], info["bmHeight"]), bits, "raw", "BGRX", 0, 1).save(archivo)
    win32gui.DeleteObject(bmp.GetHandle())
    mem.DeleteDC()
    dc.DeleteDC()
    win32gui.ReleaseDC(hwnd, dc_v)
    return {"archivo": archivo, "ancho": ancho, "alto": alto, "pintada": bool(ok)}


def abrir(nombre: str, archivo: str | None = None, espera_s: float = 20.0) -> dict:
    """Abre un programa instalado (y una obra, si se da). No abre otra copia si ya esta abierto."""
    prog = next((p for p in programas() if p["nombre"].lower() == nombre.lower()), None)
    if prog is None:
        raise LookupError(f"'{nombre}' no esta instalado. Hay: " + ", ".join(p["nombre"] for p in programas()))
    if prog["abierto"] and archivo is None:
        return {"ya_abierto": True, **prog}
    subprocess.Popen([prog["ejecutable"]] + ([archivo] if archivo else []))
    exe = Path(prog["ejecutable"]).name.lower()
    fin = time.time() + espera_s
    while time.time() < fin:
        for v in ventanas(controles=False):
            if v["proceso"].lower() == exe and v["clase"] == "CypeAplicacion":
                return {"ya_abierto": False, "ventana": v, **prog}
        time.sleep(0.5)
    raise TimeoutError(f"{nombre} no mostro su ventana en {espera_s} s.")


if __name__ == "__main__":
    import json
    import sys

    if len(sys.argv) > 1 and sys.argv[1] == "programas":
        print(json.dumps(programas(), ensure_ascii=False, indent=1))
    else:
        for v in ventanas():
            print(f"== {v['titulo']!r} [{v['clase']}] hwnd={v['hwnd']} {v['proceso']} min={v['minimizada']} act={v['activa']}")
            for c in v["controles"]:
                print(f"   [{c['clase']}] {c['texto']!r} hwnd={c['hwnd']} act={c['activo']}")
