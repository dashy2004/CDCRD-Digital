# AutoRebar MCP - v0.1.0
# Servidor MCP para AutoRebar 2027 (extension de AutoCAD para acero de refuerzo).
# Mismo patron que mcp/safe/src/server.py: logging antes de la configuracion, log
# junto al script, sys.path explicito y registro de herramientas por bloque.

import json
import logging
import os
import sys

SRC_DIR = os.path.dirname(os.path.abspath(__file__))
if SRC_DIR not in sys.path:
    sys.path.insert(0, SRC_DIR)

logging.basicConfig(
    level=logging.INFO,
    format='%(asctime)s - %(name)s - %(levelname)s - %(message)s',
    handlers=[
        logging.StreamHandler(sys.stderr),   # stdout esta reservado al protocolo MCP
        logging.FileHandler(os.path.join(SRC_DIR, 'autorebar_mcp.log'), encoding='utf-8'),
    ])
logger = logging.getLogger('autorebar_mcp_server')
logger.info("Iniciando servidor AutoRebar MCP")

from mcp.server.fastmcp import FastMCP          # noqa: E402
from autorebar import AutoRebar                 # noqa: E402

with open(os.path.join(SRC_DIR, 'config.json'), encoding='utf-8') as f:
    config = json.load(f)

mcp = FastMCP(config["server_name"], dependencies=["pywin32"])


@mcp.resource("config://app")
def get_config() -> str:
    """Configuracion activa del servidor."""
    return json.dumps(config, indent=2, ensure_ascii=False)


ar = AutoRebar(prog_id=config.get("prog_id", "AutoCAD.Application"),
               espera_comando=float(config.get("espera_comando_s", 25)))
logger.info("Registrando herramientas de AutoRebar...")

# Conexion y dibujo
ar_estado = mcp.tool()(ar.ar_estado)
ar_cerrar_dialogos = mcp.tool()(ar.ar_cerrar_dialogos)
ar_nuevo_dibujo = mcp.tool()(ar.ar_nuevo_dibujo)
ar_guardar = mcp.tool()(ar.ar_guardar)
ar_ajustes = mcp.tool()(ar.ar_ajustes)

# Crear
ar_crear_barra = mcp.tool()(ar.ar_crear_barra)
ar_barra_desde_polilinea = mcp.tool()(ar.ar_barra_desde_polilinea)
ar_crear_estribo = mcp.tool()(ar.ar_crear_estribo)
ar_crear_barra_en_seccion = mcp.tool()(ar.ar_crear_barra_en_seccion)
ar_crear_marca = mcp.tool()(ar.ar_crear_marca)

# Editar
ar_editar_marca = mcp.tool()(ar.ar_editar_marca)
ar_editar_barra = mcp.tool()(ar.ar_editar_barra)
ar_borrar = mcp.tool()(ar.ar_borrar)

# Planilla, cantidades y pesos
ar_listar = mcp.tool()(ar.ar_listar)
ar_planilla = mcp.tool()(ar.ar_planilla)
ar_leer_planilla = mcp.tool()(ar.ar_leer_planilla)
ar_exportar_csv = mcp.tool()(ar.ar_exportar_csv)
ar_verificar_pesos = mcp.tool()(ar.ar_verificar_pesos)

# Enlace con el armado que sale de ETABS
ar_dibujar_armado = mcp.tool()(ar.ar_dibujar_armado)

# Cualquier otro comando
ar_comando = mcp.tool()(ar.ar_comando)

if __name__ == "__main__":
    logger.info("Servidor AutoRebar MCP listo (stdio)")
    mcp.run()
