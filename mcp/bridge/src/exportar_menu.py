"""Exporta IFC y DXF desde CSiBridge por su menu: la API no lo hace. Sin IA y sin internet.

  python exportar_menu.py ifc --salida C:\\ruta\\puente.ifc [--analitico]
  python exportar_menu.py dxf --salida C:\\ruta\\puente.dxf [--vista xy|xz|yz]

Actua sobre el modelo abierto, no lo guarda ni lo cambia. Usar solo sobre una copia y con el
turno de CSiBridge tomado. No sobrescribe: si el archivo existe, se detiene. Comprueba que lo
exportado existe y se puede leer (ifcopenshell, ezdxf) y devuelve que trae.

Las funciones de este modulo no piden el turno: lo hacen las herramientas exportar_ifc y
exportar_dxf del servidor (menu.py), que son la puerta. La linea de comandos pasa por ellas.
"""
from __future__ import annotations

import argparse
import collections
import json
import os
import sys
import time

os.environ.setdefault("OPENBLAS_NUM_THREADS", "1")   # numpy (ezdxf, ifcopenshell) con poca RAM

from ventana import Ventana, esperar_reposo

# Posiciones dentro de la ventana y de los menus desplegados (CSiBridge v27, 96 ppp).
BOTON_ARCHIVO = (33, 65)
MENU_ARCHIVO_TAMANO, MENU_EXPORTAR = (527, 591), (70, 263)
SUBMENU_TAMANO = (363, 640)
ITEM_DXF, ITEM_IFC = (100, 405), (100, 455)
CAPAS_DXF = {"JOINTS", "FRAMES", "NLLINKS", "SHELLS", "SOLIDS", "TEXT"}   # las que propone CSiBridge
VISTAS = {"3d": (91, 116), "xy": (117, 116), "xz": (143, 116), "yz": (169, 116)}


def _tamano(v: Ventana, h) -> tuple:
    for e, _t, ancho, alto in v.emergentes():
        if e == h:
            return ancho, alto
    return 0, 0


def _menu_exportar(v: Ventana, item: tuple) -> None:
    archivo = v.abrir_menu(BOTON_ARCHIVO, reintento=True)
    if _tamano(v, archivo) != MENU_ARCHIVO_TAMANO:
        raise RuntimeError("el menu File no mide lo esperado: version o idioma distinto, no se pulsa a ciegas")
    sub = v.abrir_menu(MENU_EXPORTAR, ventana=archivo)
    if _tamano(v, sub) != SUBMENU_TAMANO:
        raise RuntimeError("el submenu Export no mide lo esperado: no se pulsa a ciegas")
    v.clic(item, ventana=sub)


def _esperar_archivo(ruta: str, limite: float = 120.0) -> int:
    fin, anterior = time.time() + limite, -1
    while time.time() < fin:
        tamano = os.path.getsize(ruta) if os.path.isfile(ruta) else -1
        if tamano > 0 and tamano == anterior:
            return tamano
        anterior = tamano
        time.sleep(2)
    raise RuntimeError("no aparecio %s" % ruta)


def _aceptar(boton) -> None:
    """El OK bloquea mientras exporta y UIA puede dar tiempo agotado: lo que vale es que salga el archivo."""
    try:
        boton.invoke()
    except Exception:
        pass


def _es_aviso_del_ifc(textos: list, ruta: str) -> str:
    """Los dos avisos con que CSiBridge termina un IFC, vistos en vivo. Cualquier otro texto no se contesta."""
    for t in textos:
        if "check the log file" in t:
            return "Please check the log file"
        if t.strip().lower() == (ruta + " written out.").lower():
            return "written out."
    return ""


def _cerrar_aviso_de_registro(v: Ventana, antes: set, ruta: str = "") -> None:
    """El IFC termina con «<ruta> written out.» o con «Please check the log file»: se contesta OK y se
    espera a que cierre tambien el dialogo de exportar."""
    import win32gui

    for _ in range(10):
        nuevas = [e for e in v.emergentes() if e[0] not in antes]
        if not nuevas:
            return
        for h, _t, _a, _b in nuevas:
            hijos: list = []
            win32gui.EnumChildWindows(h, lambda c, _: hijos.append((c, win32gui.GetWindowText(c))), None)
            aviso = _es_aviso_del_ifc([t for _c, t in hijos], ruta)
            if aviso:
                for c, texto in hijos:
                    if texto in ("OK", "&OK"):
                        v.anotar("aviso del IFC", "OK", aviso)
                        v.pulsar(c)
        time.sleep(2)


def _sin_dialogos(v: Ventana, antes: set) -> None:
    """Terminar con una ventana abierta es un fallo: bloquea la API y estorba a la persona."""
    time.sleep(1)
    abiertas = [e[1] for e in v.emergentes() if e[0] not in antes]
    if abiertas:
        raise RuntimeError("quedo abierto: %s" % ", ".join(t or "(sin titulo)" for t in abiertas))


def _abortar(v: Ventana, antes: set, error: Exception):
    """Cancela lo abierto y relanza con la lista de dialogos vistos."""
    quedan = v.cerrar_nuevas(antes)
    detalle = "; ".join("%(dialogo)s -> %(respuesta)s %(texto)s" % d for d in v.registro)
    # Si el fallo fue a media escritura puede quedar un archivo parcial: no se borra, se usa otro nombre.
    raise RuntimeError("%s | dialogos: %s | sin cerrar: %s" % (error, detalle or "ninguno", quedan or "ninguno")) from error


def _comprobar_destino(ruta: str, extension: str) -> str:
    ruta = os.path.abspath(ruta)
    if not ruta.lower().endswith(extension):
        raise ValueError("la salida debe terminar en %s" % extension)
    if os.path.exists(ruta):
        raise RuntimeError("ya existe %s: elija otro nombre" % ruta)
    os.makedirs(os.path.dirname(ruta), exist_ok=True)
    return ruta


def resumen_ifc(ruta: str) -> dict:
    import ifcopenshell

    f = ifcopenshell.open(ruta)
    return {"esquema": f.schema, "elementos": dict(collections.Counter(e.is_a() for e in f.by_type("IfcElement"))),
            "analitico": len(f.by_type("IfcStructuralMember"))}


def resumen_dxf(ruta: str) -> dict:
    import ezdxf
    from ezdxf import bbox

    m = ezdxf.readfile(ruta).modelspace()
    caja = bbox.extents(m)
    return {"entidades": dict(collections.Counter("%s:%s" % (e.dxftype(), e.dxf.layer) for e in m)),
            "minimo": [round(x, 3) for x in caja.extmin] if caja.has_data else None,
            "maximo": [round(x, 3) for x in caja.extmax] if caja.has_data else None}


def exportar_ifc(modelo: str, salida: str, analitico: bool = False, pid: int | None = None) -> dict:
    ruta = _comprobar_destino(salida, ".ifc")
    v = Ventana(modelo, pid)
    antes = {e[0] for e in v.emergentes()}
    esperar_reposo()
    try:
        _menu_exportar(v, ITEM_IFC)
        _h, d = v.dialogo("Create IFC File")

        def control(nombre):
            return [c for c in d.descendants() if c.element_info.automation_id == nombre][0]

        control("RadioButtonEntireModel").select()
        control("IFCAnalyticalRadioButton" if analitico else "IFCPhysicalRadioButton").select()
        control("IFC2x4RadioButton").select()          # «IFC 4» en pantalla
        casilla = control("IFCFilenameTextBox")
        casilla.set_edit_text(ruta)
        if casilla.get_value() != ruta:
            raise RuntimeError("la casilla del IFC no conserva la ruta")
        v.anotar("Create IFC File", "OK", "modelo entero, IFC 4, " + ("analitico" if analitico else "arquitectonico"))
        _aceptar(control("cmdOK"))
        _esperar_archivo(ruta)
        _cerrar_aviso_de_registro(v, antes, ruta)
        _sin_dialogos(v, antes)
    except Exception as e:
        _abortar(v, antes, e)
    registro = os.path.splitext(ruta)[0] + ".ifcexp.log"
    avisos = ""
    if os.path.isfile(registro):
        with open(registro, encoding="utf-8", errors="replace") as f:
            avisos = f.read().strip()[:2000]
    return {"archivo": ruta, "bytes": os.path.getsize(ruta), **resumen_ifc(ruta), "registro": avisos,
            "dialogos": v.registro}


def _sin_capas_de_otro_archivo(v: Ventana) -> None:
    """Contesta «No» a «retrieve layer names from an existing DXF file?», solo si es esa pregunta."""
    import win32gui

    h = v.esperar_dialogo("CSiBridge")
    textos: list = []
    win32gui.EnumChildWindows(h, lambda c, _: textos.append(win32gui.GetWindowText(c)), None)
    if not any("retrieve layer names" in t for t in textos):
        raise RuntimeError("aviso inesperado de CSiBridge: %s" % " ".join(t for t in textos if t))
    v.anotar("CSiBridge", "No", "retrieve layer names from an existing DXF file?")
    v.boton(h, 7)                                       # IDNO
    time.sleep(2)


def exportar_dxf(modelo: str, salida: str, vista: str | None = None, pid: int | None = None) -> dict:
    """`vista`: None deja la activa; «xy», «xz», «yz» la fijan antes y al final se vuelve a 3D.

    El DXF refleja lo que esta en pantalla: con la vista extruida lleva ademas las polilineas de las vigas.
    """
    ruta = _comprobar_destino(salida, ".dxf")
    v = Ventana(modelo, pid)
    antes = {e[0] for e in v.emergentes()}
    esperar_reposo()
    try:
        if vista:
            v.clic(VISTAS[vista], espera=3)
        _menu_exportar(v, ITEM_DXF)
        v.dialogo_de_archivo("Save AutoCAD .DXF File As", ruta)
        v.anotar("Save AutoCAD .DXF File As", "Save", ruta)
        _sin_capas_de_otro_archivo(v)
        _h, d = v.dialogo("DXF Export")
        v.anotar("DXF Export", "OK", "capas propuestas")
        _aceptar([c for c in d.descendants(control_type="Button") if c.element_info.automation_id == "cmdOK"][0])
        _esperar_archivo(ruta)
        _sin_dialogos(v, antes)
    except Exception as e:
        _abortar(v, antes, e)
    finally:
        if vista and vista != "3d" and all(e[0] in antes for e in v.emergentes()):
            v.clic(VISTAS["3d"])                   # con un dialogo aun abierto no se pulsa nada
    resumen = resumen_dxf(ruta)
    raras = sorted({k.split(":", 1)[1] for k in resumen["entidades"]} - CAPAS_DXF)
    return {"archivo": ruta, "bytes": os.path.getsize(ruta), "vista": vista or "activa", **resumen,
            "capas_inesperadas": raras, "dialogos": v.registro}


def main(argv=None) -> int:
    from Bridge import Bridge

    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("formato", choices=("ifc", "dxf"))
    ap.add_argument("--salida", required=True)
    ap.add_argument("--sesion", required=True, help="quien toma el turno de CSiBridge")
    ap.add_argument("--analitico", action="store_true", help="IFC de analisis estructural en vez de arquitectonico")
    ap.add_argument("--vista", choices=sorted(VISTAS), help="DXF: fija la vista antes de exportar")
    args = ap.parse_args(argv)
    puente = Bridge()
    turno = puente.tomar_turno(args.sesion, "exportar %s por menu" % args.formato)
    if not turno["ok"]:
        sys.stderr.write(turno["error"] + "\n")
        return 1
    try:
        r = (puente.exportar_ifc(args.salida, args.analitico) if args.formato == "ifc"
             else puente.exportar_dxf(args.salida, args.vista or ""))
    finally:
        puente.soltar_turno()
    sys.stdout.write(json.dumps(r, ensure_ascii=False, indent=2) + "\n")
    return 0 if r["ok"] else 1


if __name__ == "__main__":
    sys.exit(main())
