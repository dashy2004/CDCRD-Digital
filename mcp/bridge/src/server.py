# CSiBridge MCP v0.5.0 - misma estructura que mcp/safe/src/server.py.
import json
import logging
import os
import sys

SRC_DIR = os.path.dirname(os.path.abspath(__file__))
if SRC_DIR not in sys.path:
    sys.path.insert(0, SRC_DIR)

logging.basicConfig(level=logging.INFO,
                    format='%(asctime)s - %(name)s - %(levelname)s - %(message)s',
                    handlers=[logging.StreamHandler(sys.stderr),
                              logging.FileHandler(os.path.join(SRC_DIR, 'bridge_mcp.log'), encoding='utf-8')])
logger = logging.getLogger('bridge_mcp_server')

from mcp.server.fastmcp import FastMCP   # noqa: E402
from config import Config                # noqa: E402
from Bridge import Bridge                 # noqa: E402

config = Config()
mcp = FastMCP(config.serverName, dependencies=["comtypes"])


@mcp.resource("config://app")
def get_config() -> str:
    return json.dumps(config.data, indent=2, ensure_ascii=False)


b = Bridge(auto_start=config.autoStart, exe_path=config.exePath,
           prog_id=config.progId, helper_prog_id=config.helperProgId)
# Solo herramientas cuyo camino paso la prueba viva. Lo demas esta en docs/BACKLOG-HERRAMIENTAS.md.
HERRAMIENTAS = (
    b.get_model_info, b.get_units, b.set_units, b.guardar_copia, b.abrir_modelo,
    b.get_points, b.get_frames, b.list_tables, b.get_table_data, b.perfil_carga, b.desconectar,
    b.listar_puente, b.crear_eje, b.crear_tablero_vigas_t, b.crear_apoyo, b.crear_estribo,
    b.crear_pila, b.crear_diafragma, b.crear_puente, b.agregar_diafragma, b.actualizar_puente,
    b.crear_carril, b.crear_vehiculo, b.crear_caso_movil,
    b.analizar, b.desbloquear_modelo, b.leer_reaccion_base, b.leer_fuerzas_tablero,
    b.crear_seccion_viga_i, b.crear_tablero_vigas_i, b.crear_patron_pretensado, b.crear_tendon_parabolico,
    b.copiar_tendon_a_las_demas_vigas, b.crear_grupo_etapa, b.cargar_losa_fresca, b.crear_caso_por_etapas,
    b.leer_fuerzas_por_viga, b.leer_tensiones_viga,
    b.crear_vehiculo_dos_camiones, b.crear_caso_movil_sobre_etapas,
    b.crear_patron_carga_permanente, b.cargar_tablero_superficie, b.cargar_tablero_linea,
    b.leer_reacciones_apoyo, b.crear_combinacion, b.diagnosticar_modelo,
)
for f in HERRAMIENTAS:
    mcp.tool()(f)

if __name__ == "__main__":
    mcp.run()
