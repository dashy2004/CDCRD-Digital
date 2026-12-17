# CSiBridge MCP v0.1.0 - misma estructura que mcp/safe/src/server.py.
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
for f in (b.get_model_info, b.get_units, b.set_units, b.guardar_copia, b.abrir_modelo,
          b.get_points, b.get_frames, b.list_tables, b.get_table_data, b.perfil_carga,
          b.desconectar):
    mcp.tool()(f)

if __name__ == "__main__":
    mcp.run()
