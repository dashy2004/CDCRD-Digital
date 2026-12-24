"""Dos clientes MCP a la vez, cada uno con su proceso servidor (como dos sesiones de Claude): uno toma el turno
y el otro recibe «ocupado» sin tocar el modelo. Procesos y mutex reales; solo CSiBridge es simulado."""
import asyncio
import json
import os
import sys
import uuid
from contextlib import AsyncExitStack
from pathlib import Path

from mcp import ClientSession, StdioServerParameters
from mcp.client.stdio import stdio_client

SERVIDOR = str(Path(__file__).with_name("servidor_simulado.py"))


async def _llamar(cliente: ClientSession, herramienta: str, **args) -> dict:
    r = await cliente.call_tool(herramienta, args)
    return json.loads(r.content[0].text)


async def _dos_clientes(tmp_path) -> None:
    entorno = {**os.environ, "PRUEBA_CARPETA": str(tmp_path / "turno"), "PRUEBA_MUTEX": "prueba-" + uuid.uuid4().hex,
               "PRUEBA_MODELO": str(tmp_path / "viga.bdb")}
    parametros = StdioServerParameters(command=sys.executable, args=[SERVIDOR], env=entorno)
    async with AsyncExitStack() as pila:
        clientes = []
        for _ in range(2):
            lee, escribe = await pila.enter_async_context(stdio_client(parametros))
            c = await pila.enter_async_context(ClientSession(lee, escribe))
            await c.initialize()
            clientes.append(c)
        uno, dos = clientes
        pids = {(await _llamar(c, "toques_al_modelo"))["pid"] for c in clientes}
        assert len(pids) == 2                                         # dos procesos servidor distintos

        nombres = {h.name for h in (await uno.list_tools()).tools}
        assert {"estado_turno", "tomar_turno", "soltar_turno", "get_model_info"} <= nombres
        assert (await _llamar(uno, "estado_turno"))["libre"] and (await _llamar(dos, "estado_turno"))["libre"]

        # Los dos piden a la vez: solo uno lo consigue.
        r1, r2 = await asyncio.gather(_llamar(uno, "tomar_turno", sesion="sesion UNO", para="leer el modelo"),
                                      _llamar(dos, "tomar_turno", sesion="sesion DOS", para="cambiar unidades"))
        assert [r1["ok"], r2["ok"]].count(True) == 1
        (gana, quien), (pierde, otro) = ((uno, "sesion UNO"), (dos, "sesion DOS")) if r1["ok"] else (
            (dos, "sesion DOS"), (uno, "sesion UNO"))
        rechazo = r2 if r1["ok"] else r1
        assert "ocupado por «%s» desde" % quien in rechazo["error"] and rechazo["puesto"] == 1

        # El que no tiene turno: lectura y escritura rechazadas, a la vez que el dueno trabaja.
        lectura, escritura, del_dueno = await asyncio.gather(
            _llamar(pierde, "get_model_info"), _llamar(pierde, "set_units", unidades="kN, mm, C"),
            _llamar(gana, "get_units"))
        assert del_dueno == {"ok": True, "unidades": 6}
        for r in (lectura, escritura):
            assert not r["ok"] and r["sin_turno"] and "ocupado por «%s»" % quien in r["error"]
        assert (await _llamar(pierde, "toques_al_modelo")) | {"pid": 0} == {"toques": 0, "unidades": 6, "pid": 0}
        assert (await _llamar(gana, "toques_al_modelo"))["toques"] > 0
        estado = await _llamar(pierde, "estado_turno")
        assert not estado["libre"] and not estado["mio"] and estado["ocupante"]["dueno"] == quien
        assert estado["ocupante"]["pid_csibridge"] == 4242 and estado["ocupante"]["modelo"].endswith("viga.bdb")
        assert [e["dueno"] for e in estado["cola"]] == [otro]

        # Al soltar, pasa al que esperaba; el anterior queda fuera.
        assert (await _llamar(gana, "soltar_turno"))["tenia"]
        assert (await _llamar(pierde, "tomar_turno", sesion=otro, para="cambiar unidades"))["ok"]
        assert (await _llamar(pierde, "get_units")) == {"ok": True, "unidades": 6}
        assert (await _llamar(pierde, "toques_al_modelo"))["toques"] > 0
        r = await _llamar(gana, "get_units")
        assert not r["ok"] and "ocupado por «%s»" % otro in r["error"]


def test_dos_clientes_a_la_vez(tmp_path):
    asyncio.run(asyncio.wait_for(_dos_clientes(tmp_path), 120))


async def _servidor_real(tmp_path) -> None:
    """server.py tal como lo arranca Claude: que no muera al montar el recurso y las herramientas."""
    real = str(Path(__file__).resolve().parents[1] / "src" / "server.py")
    entorno = {**os.environ, "CSIBRIDGE_TURNO_DIR": str(tmp_path / "turno"), "CSIBRIDGE_LOCK_MANUAL": ""}
    async with stdio_client(StdioServerParameters(command=sys.executable, args=[real], env=entorno)) as (lee, escribe):
        async with ClientSession(lee, escribe) as c:
            await c.initialize()
            nombres = {h.name for h in (await c.list_tools()).tools}
            assert {"tomar_turno", "soltar_turno", "estado_turno", "exportar_puente_json", "exportar_tablas", "exportar_ifc", "exportar_dxf",
                    "get_model_info", "analizar"} <= nombres and len(nombres) == 53
            recurso = await c.read_resource("config://app")
            assert json.loads(recurso.contents[0].text)["server"]["version"] == "0.7.0"


def test_el_servidor_real_arranca_con_sus_herramientas(tmp_path):
    asyncio.run(asyncio.wait_for(_servidor_real(tmp_path), 120))
