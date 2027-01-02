# CYPE MCP - v0.1.0 (local, sin publicar)
# Servidor MCP para los programas de CYPE 2027. CYPE no publica API: las herramientas manejan sus
# ventanas (controles Win32 con texto) y preparan los archivos que CYPE importa. Mismo patron que
# mcp/tekla: logging a stderr, registro por bloques, carpetas de escritura permitidas.

import json
import logging
import os
import sys
from pathlib import Path

AQUI = os.path.dirname(os.path.abspath(__file__))
if AQUI not in sys.path:
    sys.path.insert(0, AQUI)

logging.basicConfig(level=logging.INFO, format="%(asctime)s - %(name)s - %(levelname)s - %(message)s",
                    handlers=[logging.StreamHandler(sys.stderr),
                              logging.FileHandler(os.path.join(AQUI, "cype_mcp.log"), encoding="utf-8")])
logger = logging.getLogger("cype_mcp_server")

from mcp.server.fastmcp import FastMCP   # noqa: E402

import cype_gui                            # noqa: E402
import ifc_analitico                       # noqa: E402
import json_cype_connect                   # noqa: E402
import ifc_para_cypecad                    # noqa: E402
import sismo_cdcrd                         # noqa: E402

PERMITIDAS = [Path(os.path.expandvars(r)).resolve() for r in
              os.environ.get("CYPE_MCP_RUTAS", r"%TEMP%\cype-mcp-pruebas").split(";") if r.strip()]
mcp = FastMCP("CYPE MCP", dependencies=["pillow", "pywin32", "ifcopenshell"])


def _exigir_permitida(ruta: str) -> str:
    p = Path(ruta).resolve()
    if not any(p == r or r in p.parents for r in PERMITIDAS):
        raise PermissionError(f"'{p}' esta fuera de las carpetas de escritura permitidas (CYPE_MCP_RUTAS): "
                              + "; ".join(map(str, PERMITIDAS)))
    p.parent.mkdir(parents=True, exist_ok=True)
    return str(p)


# Sesion e inventario
@mcp.tool()
def cype_estado() -> dict:
    """Programas de CYPE instalados (nombre, version, ejecutable, si estan abiertos) y ventanas abiertas."""
    return {"programas": cype_gui.programas(), "ventanas": cype_gui.ventanas(controles=False)}


@mcp.tool()
def cype_abrir_programa(nombre: str, archivo: str = "") -> dict:
    """Abre un programa instalado, con una obra si se da `archivo`. Si ya esta abierto no abre otra copia.
    La ventana aparece en pantalla: no usar mientras el usuario comparte pantalla."""
    return cype_gui.abrir(nombre, archivo or None)


# Ventanas
@mcp.tool()
def cype_ventanas(titulo_contiene: str = "") -> list[dict]:
    """Ventanas y dialogos de CYPE con sus controles con texto (botones, rotulos, casillas de edicion).
    No trae nada al frente. Un dialogo modal deja la ventana principal con `activa` en falso."""
    return [v for v in cype_gui.ventanas() if titulo_contiene.lower() in v["titulo"].lower()]


@mcp.tool()
def cype_pulsar(ventana: int, boton: str) -> dict:
    """Pulsa el boton de texto `boton` en la ventana `ventana` (hwnd de cype_ventanas), sin mover el raton.
    Lea antes el texto del dialogo: la respuesta puede guardar, descartar o aceptar un contrato."""
    return cype_gui.pulsar(ventana, boton)


@mcp.tool()
def cype_escribir(control: int, texto: str) -> str:
    """Escribe `texto` en una casilla de edicion (hwnd del control) y devuelve lo que quedo escrito."""
    return cype_gui.escribir(control, texto)


@mcp.tool()
def cype_capturar(ventana: int, archivo: str) -> dict:
    """Guarda en PNG lo que pinta la ventana, aunque este tapada. `archivo` dentro de las carpetas permitidas."""
    return cype_gui.capturar(ventana, _exigir_permitida(archivo))


# Archivos que CYPE importa
@mcp.tool()
def cype_ifc_analitico_desde_etabs(modelo_e2k: str, salida_ifc: str, material: str = "",
                                   tipos: str = "COLUMN,BEAM,BRACE") -> dict:
    """Del texto de ETABS (.e2k o .$et) a un IFC 2x3 de analisis (nudos, barras, apoyos, perfiles) para la
    entrada automatica de CYPE 3D. `material`: acero | hormigon | vacio. No lleva muros ni losas."""
    return ifc_analitico.convertir(modelo_e2k, _exigir_permitida(salida_ifc), set(tipos.upper().split(",")),
                                   None, material or None)


@mcp.tool()
def cype_ifc_para_cypecad(entrada_ifc: str, salida_ifc: str) -> dict:
    """Deja un IFC de estructura con lo que CYPECAD lee (niveles, pilares, losas, cimientos, muros, vigas)
    y sin armaduras. CYPECAD no convierte las vigas ni los muros de carga: van como referencia."""
    return ifc_para_cypecad.filtrar(entrada_ifc, _exigir_permitida(salida_ifc))


@mcp.tool()
def cype_json_cype_connect(modelo_e2k: str, carpeta_salida: str, nombre: str, esfuerzos_csv: str = "",
                           tipos: str = "COLUMN,BEAM,BRACE", sismicas: str = "") -> dict:
    """Del texto de ETABS al JSON de CYPE Connect / StruBIM Steel: geometria (.mgun) y, con la tabla
    'Element Forces' de ETABS en CSV (kN, m), esfuerzos (.mar3du). Solo barras de acero. Valida contra la
    guia oficial; no lo sube a BIMserver.center ni lo abre en CYPE."""
    r = json_cype_connect.escribir(modelo_e2k, _exigir_permitida(carpeta_salida), nombre, esfuerzos_csv or None,
                                   set(tipos.upper().split(",")), None, tuple(c for c in sismicas.split(",") if c))
    return {c: v for c, v in r.items() if c != "barras_etabs"}


# Sismo
@mcp.tool()
def cype_espectro_cdcrd(carpeta_salida: str, Ss: float, S1: float, Fa: float, Fv: float, I: float = 1.0,
                        R: float = 1.0, campo_cercano: bool = False, comparar_con_e2k: str = "",
                        funcion: str = "CDCRD-D") -> dict:
    """Espectro de diseño del CDCRD (cl. 2.9.4) en archivos de texto (T, Sa) para darlo a CYPE como espectro
    del usuario. Ss, S1, Fa y Fv los da quien llama: salen del mapa y de las Tablas 7 y 8 del Volumen I.
    Si se da `comparar_con_e2k`, compara con la funcion de espectro que lleva ese modelo de ETABS."""
    p = sismo_cdcrd.parametros(Ss, S1, Fa, Fv, campo_cercano)
    extra = {"I": I, "R": R, "Cs_meseta": round(p["SDS"] * I / R, 5)}
    if comparar_con_e2k:
        extra["comparacion_etabs"] = sismo_cdcrd.comparar_con_etabs(comparar_con_e2k, funcion, p)
    _exigir_permitida(os.path.join(carpeta_salida, "x"))
    return {"parametros": p, **extra,
            "archivos": sismo_cdcrd.escribir(carpeta_salida, p, sismo_cdcrd.tabla(p, I, R), extra)}


if __name__ == "__main__":
    logger.info("Servidor CYPE MCP listo. Escritura permitida en: %s", json.dumps([str(r) for r in PERMITIDAS]))
    mcp.run()
