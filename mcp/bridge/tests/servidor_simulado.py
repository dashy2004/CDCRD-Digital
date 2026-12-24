"""Servidor MCP de prueba: el registro y el turno de server.py, con el modelo de CSiBridge simulado.

Lo arranca test_turno_dos_clientes.py dos veces, como dos sesiones. Recibe por el entorno la carpeta del turno,
el nombre del mutex y el archivo del modelo. `toques_al_modelo` dice cuantas veces se accedio al modelo.
"""
import os
import sys
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[1]
sys.path[:0] = [str(RAIZ / "src"), str(RAIZ / "tests")]

from mcp.server.fastmcp import FastMCP      # noqa: E402

import server                                # noqa: E402
from Bridge import Bridge                    # noqa: E402
from com_falso import Mundo                  # noqa: E402
from procesos_win import Proceso             # noqa: E402
from turno import Turno                      # noqa: E402


class Contado:
    def __init__(self, real):
        self.__dict__.update(real=real, toques=0)

    def __getattr__(self, nombre):
        self.__dict__["toques"] += 1
        return getattr(self.real, nombre)


mundo = Contado(Mundo(os.environ["PRUEBA_MODELO"]))
turno = Turno(carpeta=os.environ["PRUEBA_CARPETA"], nombre=os.environ["PRUEBA_MUTEX"], lock_manual="",
              listar=lambda: [Proceso(4242, 111)])
puente = Bridge(turno=turno)


def _conectar(pid: int) -> None:
    puente._obj, puente._model, puente._pid = object(), mundo, pid


puente._conectar = _conectar
mcp = FastMCP("csibridge-simulado")
server.registrar(mcp, puente)


@mcp.tool()
def toques_al_modelo() -> dict:
    """Solo en la prueba: accesos al modelo simulado y sus unidades."""
    return {"toques": mundo.toques, "unidades": mundo.real.unidades, "pid": os.getpid()}


if __name__ == "__main__":
    mcp.run()
