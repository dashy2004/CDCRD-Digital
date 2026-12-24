"""Capturas automaticas de la ventana de CSiBridge. Sin IA y sin internet.

La API solo tiene RefreshView/RefreshWindow: la vista se fija con clics enviados a la
ventana (no mueven el raton) y sus dialogos, y la imagen se toma con PrintWindow.
Las posiciones de la cinta son las de CSiBridge v27 a 96 ppp con la pestana Home; en otra
version o escala se detiene con un error y la memoria lo anota como no capturado.
Deja la ventana en vista 3D extruida. No guarda ni modifica el modelo.
"""
from __future__ import annotations

import os
import sys
import time

# El manejo de la ventana (clics, dialogos, imagen y aviso de escala o tamano) es el del puente MCP.
sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), "..", "..", "mcp", "bridge", "src"))
from ventana import Ventana, esperar_reposo  # noqa: E402

ICONO_3D = (91, 116)
ICONO_DISPLAY_OPTIONS = (143, 137)
MENU_MAS_VISTA = (258, 125)
ITEM_SET_3D_VIEW = (60, 13)
ICONO_RESPUESTA_PUENTE = (648, 96)
ICONO_SIN_DEFORMAR = (620, 95)
ICONO_DEFORMADA = (672, 95)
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
    v.clic(ITEM_SET_3D_VIEW, ventana=v.abrir_menu(MENU_MAS_VISTA))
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


def _con_limpieza(v: Ventana, paso):
    """Ejecuta `paso` cuando la PC esta en reposo; si falla, cancela lo que haya dejado abierto."""
    esperar_reposo()
    antes = {e[0] for e in v.emergentes()}
    try:
        return paso()
    except Exception:
        v.cerrar_nuevas(antes)
        raise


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


def _foto_del_dibujo(v: Ventana):
    v.apartar_puntero((40, ALTO_CINTA + 30))
    imagen = v.foto()
    return _recortar(imagen.crop((MARGEN_LATERAL, ALTO_CINTA, imagen.width - MARGEN_LATERAL, imagen.height - ALTO_PIE)))


def _deformadas(v: Ventana, casos: list, carpeta: str, datos: dict) -> list:
    """Deformada en alzado de cada caso; al terminar deja la estructura sin deformar."""
    salida = []
    previas = {e[0] for e in v.emergentes()}
    try:
        _angulos(v, 270, 0)
        for i, caso in enumerate(casos, 1):
            v.clic(ICONO_DEFORMADA)
            _h, d = v.dialogo("Display Deformed Shape")
            combo = d.descendants(control_type="ComboBox")[0]
            try:
                combo.select(caso)
                if combo.selected_text() != caso:
                    raise RuntimeError("quedo en %s" % combo.selected_text())
            except Exception as e:
                datos["no_leido"].append("Deformada del caso %s: no se pudo elegir (%s)." % (caso, str(e)[:100]))
                _boton(d, "Close").invoke()
                time.sleep(2)
                continue
            # Casos por etapas: se pide un paso enorme y el programa se queda en el ultimo (estado final).
            paso = [r for r in d.descendants(control_type="RadioButton") if r.window_text() == "Step" and r.is_enabled()]
            if paso:
                paso[0].select()
                campo = d.descendants(control_type="Edit")[0]
                if not campo.get_value().isdigit():
                    raise RuntimeError("el primer campo del dialogo no es el numero de paso")
                campo.set_edit_text("999")
                time.sleep(1)
            _boton(d, "OK").invoke()
            time.sleep(4)
            archivo = "deformada-%d.png" % i
            _foto_del_dibujo(v).save(os.path.join(carpeta, archivo))
            salida.append({"archivo": "capturas/" + archivo,
                           "titulo": "Deformada en alzado, caso %s%s (escala automática del programa)"
                                     % (caso, ", estado final" if paso else " (envolvente)")})
    finally:
        v.cerrar_nuevas(previas)                    # nunca pulsar la cinta con un dialogo abierto
        v.clic(ICONO_SIN_DEFORMAR, espera=3)
    return salida


def capturar(bridge, datos: dict, salida: str) -> list:
    """Devuelve [{'archivo', 'titulo'}] relativos a `salida`; lo que falle queda en datos['no_leido']."""
    carpeta = os.path.join(salida, "capturas")
    os.makedirs(carpeta, exist_ok=True)
    v = Ventana(bridge._modelo().GetModelFilename(True))
    lista, actual = [], None
    v.clic(ICONO_SIN_DEFORMAR, espera=3)      # por si quedo una deformada en pantalla
    for archivo, titulo, tipo, angulos in VISTAS:
        try:
            if tipo != actual:
                _con_limpieza(v, lambda: _tipo_de_vista(v, tipo))
                actual = tipo
            if angulos:
                _con_limpieza(v, lambda: _angulos(v, *angulos))
            else:
                v.clic(ICONO_3D, espera=3)
            _foto_del_dibujo(v).save(os.path.join(carpeta, archivo))
            lista.append({"archivo": "capturas/" + archivo, "titulo": titulo})
        except Exception as e:
            datos["no_leido"].append("Captura «%s»: falló (%s)." % (titulo, str(e)[:160]))
    casos = [c["nombre"] for c in datos["casos"] if c["por_etapas"] or c["tipo"] == 9] or ["DEAD"]
    try:
        lista += _con_limpieza(v, lambda: _deformadas(v, casos, carpeta, datos))
    except Exception as e:
        datos["no_leido"].append("Deformadas: fallaron (%s)." % str(e)[:160])
    try:
        v.clic(ICONO_3D)
        lista += _con_limpieza(v, lambda: _diagramas(v, casos, carpeta))
    except Exception as e:
        datos["no_leido"].append("Diagramas de fuerzas: fallaron (%s)." % str(e)[:160])
    return lista
