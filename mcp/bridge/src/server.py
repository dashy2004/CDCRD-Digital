# CSiBridge MCP v0.7.0 - misma estructura que mcp/safe/src/server.py.
import functools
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
from turno import ErrorTurno             # noqa: E402

def herramientas(b: Bridge) -> tuple:
    """Solo herramientas cuyo camino paso la prueba viva. Lo demas esta en docs/BACKLOG-HERRAMIENTAS.md."""
    return (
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
        b.exportar_puente_json, b.exportar_tablas, b.exportar_ifc, b.exportar_dxf,
        b.estado_turno, b.tomar_turno, b.soltar_turno,
    )


# No tocan CSiBridge, o son las que gestionan el turno: no lo exigen.
SIN_TURNO = frozenset({"perfil_carga", "desconectar", "estado_turno", "tomar_turno", "soltar_turno"})


def con_turno(b: Bridge, f):
    """Rechaza la llamada si este proceso no tiene el turno, antes de ejecutar nada, y evita que el turno
    caduque mientras dura. Bridge._modelo lo comprueba otra vez, con la instancia y el modelo."""
    if f.__name__ in SIN_TURNO:
        return f

    @functools.wraps(f)
    def envoltura(*args, **kwargs):
        try:
            with b.turno.llamada():
                return f(*args, **kwargs)
        except ErrorTurno as e:
            return {"ok": False, "error": str(e), "sin_turno": True}
    return envoltura


def registrar(servidor: FastMCP, b: Bridge) -> None:
    for f in herramientas(b):
        servidor.tool()(con_turno(b, f))


def construir() -> FastMCP:
    """El servidor completo: configuracion, recurso y herramientas tras el turno."""
    config = Config()
    servidor = FastMCP(config.serverName, dependencies=["comtypes"])

    @servidor.resource("config://app")
    def get_config() -> str:
        return json.dumps(config.data, indent=2, ensure_ascii=False)

    registrar(servidor, Bridge(auto_start=config.autoStart, exe_path=config.exePath,
                               prog_id=config.progId, helper_prog_id=config.helperProgId))
    return servidor


if __name__ == "__main__":
    construir().run()
