# CSiBridge MCP - cargador de configuracion (misma forma que mcp/safe/src/config.py).
import json
import logging
import os

logger = logging.getLogger('bridge_mcp_server')

DEFAULTS = {
    "server": {"name": "CSiBridge MCP", "version": "0.4.0"},
    # [H] ProgID comprobado en vivo en la desktop el 2026-12-15 (buzon 1753):
    # "CSI.CSiBridge.API.SapObject" funciona; "csiBridgeObject" devuelve null.
    "bridge": {"prog_id": "CSI.CSiBridge.API.SapObject",
               "helper_prog_id": "CSiBridge1.Helper",
               "auto_start": False, "exe_path": ""},
}


class Config:
    def __init__(self, path=None):
        path = path or os.path.join(os.path.dirname(os.path.abspath(__file__)), 'config.json')
        try:
            with open(path, 'r', encoding='utf-8') as f:
                self.data = json.load(f)
        except Exception as e:
            logger.error("No se pudo leer config.json (%s). Usando valores por defecto.", e)
            self.data = json.loads(json.dumps(DEFAULTS))
        b = self.data.get("bridge", {})
        self.serverName = self.data.get("server", {}).get("name", "CSiBridge MCP")
        self.serverVersion = self.data.get("server", {}).get("version", "0.4.0")
        self.progId = b.get("prog_id", "")
        self.helperProgId = b.get("helper_prog_id", "")
        self.autoStart = bool(b.get("auto_start", False))
        self.exePath = b.get("exe_path", "")
