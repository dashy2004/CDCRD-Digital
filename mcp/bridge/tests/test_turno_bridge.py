"""El turno visto desde las herramientas: sin turno no se toca CSiBridge; con turno, cada llamada comprueba
instancia y modelo. COM simulado; el mutex es real."""
import os
import uuid

import pytest

import Bridge as modulo
import server
from Bridge import Bridge
from com_falso import Mundo
from procesos_win import Proceso
from turno import Turno

CSI = Proceso(4242, 111)


class Contado:
    """Cuenta cada acceso al modelo simulado: 'no tocar nada' es toques == 0."""

    def __init__(self, real):
        self.__dict__.update(real=real, toques=0)

    def __getattr__(self, nombre):
        self.__dict__["toques"] += 1
        return getattr(self.real, nombre)


@pytest.fixture
def mesa(tmp_path, monkeypatch):
    monkeypatch.setattr(modulo, "CARPETA_SEGURA", str(tmp_path))
    nombre, vivos, creados = "prueba-" + uuid.uuid4().hex, [CSI], []

    def nuevo(archivo="viga.bdb", **kw):
        mundo = Contado(Mundo(str(tmp_path / archivo)))
        t = Turno(carpeta=str(tmp_path / "turno"), nombre=nombre, lock_manual="", listar=lambda: list(vivos))
        b = Bridge(turno=t, **kw)
        b.conexiones = []

        def conectar(pid):
            b.conexiones.append(pid)
            b._obj, b._model, b._pid = object(), mundo, pid
        b._conectar = conectar
        b._arrancar = lambda: pytest.fail("este servidor no debe arrancar CSiBridge")
        creados.append(t)
        return b, mundo
    nuevo.vivos, nuevo.tmp = vivos, tmp_path
    yield nuevo
    for t in creados:
        t.cerrar()


def test_sin_turno_ninguna_herramienta_toca_csibridge(mesa):
    b, mundo = mesa()
    for f in (b.get_model_info, b.get_units, b.get_points, b.listar_puente, b.list_tables):
        r = f()
        assert not r["ok"] and "no tiene el turno" in r["error"] and "tomar_turno" in r["error"], f.__name__
    assert not b.set_units("kN, mm, C")["ok"] and not b.crear_estribo("E")["ok"]
    assert mundo.toques == 0 and b.conexiones == [] and b._model is None


def test_el_envoltorio_del_servidor_rechaza_todas_las_herramientas_sin_turno(mesa):
    import inspect
    b, mundo = mesa()
    probadas = 0
    for f in server.herramientas(b):
        if f.__name__ in server.SIN_TURNO:
            continue
        g = server.con_turno(b, f)
        assert inspect.signature(g) == inspect.signature(f)          # el MCP ve los mismos argumentos
        r = g(**{p: None for p in inspect.signature(f).parameters})
        assert r == {"ok": False, "error": r["error"], "sin_turno": True} and "tomar_turno" in r["error"], f.__name__
        probadas += 1
    assert probadas == len(server.herramientas(b)) - len(server.SIN_TURNO) >= 44
    assert mundo.toques == 0
    assert {f.__name__ for f in server.herramientas(b)} >= server.SIN_TURNO


def test_tomar_turno_fija_instancia_y_modelo_y_abre_las_herramientas(mesa):
    b, mundo = mesa()
    r = b.tomar_turno("sesion A", "leer unidades")
    assert r["ok"] and r["pid_csibridge"] == 4242 and r["modelo"].endswith("viga.bdb")
    assert r["turno"]["dueno"] == "sesion A" and r["turno"]["inicio_csibridge"] == 111
    assert b.conexiones == [4242]                                    # se engancha por PID
    assert b.get_units() == {"ok": True, "unidades": 6}
    e = b.estado_turno()
    assert e["ok"] and e["mio"] and e["conectado"] and e["ocupante"]["modelo"].endswith("viga.bdb")


def test_el_segundo_servidor_recibe_ocupado_y_no_toca_nada(mesa):
    (a, mundo_a), (b, mundo_b) = mesa(), mesa()
    assert a.tomar_turno("sesion A", "leer")["ok"]
    r = b.tomar_turno("sesion B", "escribir")
    assert not r["ok"] and "ocupado por «sesion A» desde" in r["error"] and r["puesto"] == 1
    r = b.set_units("kN, mm, C")
    assert not r["ok"] and "ocupado por «sesion A»" in r["error"]
    assert mundo_b.toques == 0 and b.conexiones == [] and mundo_b.real.unidades == 6
    assert a.soltar_turno()["ok"] and a._model is None
    assert b.tomar_turno("sesion B", "escribir")["ok"] and b.set_units("kN, mm, C")["ok"]
    assert not a.get_units()["ok"]


def test_si_el_modelo_cambia_por_fuera_la_llamada_se_niega(mesa):
    b, mundo = mesa()
    b.tomar_turno("A", "leer")
    mundo.real.archivo = str(mesa.tmp / "otro.bdb")                  # alguien abrio otro modelo en la instancia
    antes = len(mundo.real.llamadas)
    r = b.crear_estribo("E")
    assert not r["ok"] and "cambió fuera de este servidor" in r["error"] and "otro.bdb" in r["error"]
    assert len(mundo.real.llamadas) == antes                         # no llego a escribir
    assert b.tomar_turno("A", "sigo con el modelo nuevo")["modelo"].endswith("otro.bdb")
    assert b.get_units()["ok"]


def test_abrir_y_guardar_con_este_servidor_actualizan_el_modelo_del_turno(mesa):
    b, mundo = mesa()
    (mesa.tmp / "viga.bdb").write_bytes(b"")
    (mesa.tmp / "base.bdb").write_bytes(b"")
    b.tomar_turno("A", "trabajar sobre copia")
    assert b.abrir_modelo(str(mesa.tmp / "base.bdb"))["ok"] and b.get_units()["ok"]
    copia = str(mesa.tmp / "copia.bdb")
    assert b.guardar_copia(copia)["ok"] and b.get_units()["ok"]
    assert b.estado_turno()["ocupante"]["modelo"] == copia


def test_si_la_instancia_cambia_se_sueltan_las_referencias(mesa):
    b, mundo = mesa()
    b.tomar_turno("A", "leer")
    mesa.vivos[:] = [Proceso(5000, 222)]                             # cerraron CSiBridge y abrieron otro
    r = b.get_units()
    assert not r["ok"] and "cambió de instancia" in r["error"] and b._model is None
    assert b.tomar_turno("A", "leer")["pid_csibridge"] == 5000 and b.conexiones == [4242, 5000]


def test_con_dos_instancias_no_se_toma_el_turno_ni_se_toca_ninguna(mesa):
    b, mundo = mesa()
    mesa.vivos[:] = [CSI, Proceso(5000, 222)]
    r = b.tomar_turno("A", "leer")
    assert not r["ok"] and "Hay 2 instancias" in r["error"] and "No se tomó el turno" in r["error"]
    assert b.estado_turno()["libre"] and mundo.toques == 0


def test_modelo_esperado_distinto_no_toma_el_turno(mesa):
    b, mundo = mesa()
    r = b.tomar_turno("A", "leer", modelo_esperado="viga40-desde-cero")
    assert not r["ok"] and "Se esperaba el modelo «viga40-desde-cero»" in r["error"] and b.estado_turno()["libre"]
    assert b.tomar_turno("A", "leer", modelo_esperado="VIGA")["ok"]
    assert b.tomar_turno("A", "leer", modelo_esperado=str(mesa.tmp / "viga.bdb"))["ok"]
    assert not b.tomar_turno("A", "leer", modelo_esperado=str(mesa.tmp / "x" / "viga.bdb"))["ok"]


def test_sin_csibridge_abierto_nunca_se_arranca_uno(mesa):
    b, mundo = mesa()
    mesa.vivos[:] = []
    r = b.tomar_turno("A", "esperar a que lo abran")
    assert r["ok"] and r["pid_csibridge"] is None and "no arranca instancias" in r["aviso"]
    r = b.get_units()
    assert not r["ok"] and "No hay CSiBridge abierto" in r["error"]
    mesa.vivos[:] = [CSI]
    assert "Llame otra vez a tomar_turno" in b.get_units()["error"]
    assert b.tomar_turno("A", "ahora si")["pid_csibridge"] == 4242 and b.get_units()["ok"]


def test_arranque_solo_con_auto_start_y_sin_ninguna_instancia(mesa):
    b, mundo = mesa(auto_start=True)
    arranques = []
    b._arrancar = lambda: (arranques.append(1), mesa.vivos.append(CSI))
    assert b.tomar_turno("A", "leer")["ok"] and arranques == []       # ya habia una: no arranca otra
    b.soltar_turno()
    mesa.vivos[:] = []
    assert b.tomar_turno("A", "leer")["ok"] and arranques == [1]


def test_desconectar_no_suelta_el_turno(mesa):
    b, mundo = mesa()
    b.tomar_turno("A", "leer")
    assert b.desconectar()["ok"] and b._model is None and b.estado_turno()["mio"]
    assert b.get_units()["ok"] and b.conexiones == [4242, 4242]


def test_bridge_sin_turno_solo_sirve_con_modelo_simulado():
    b = Bridge(turno=None)
    assert "modelo simulado" in b.get_model_info()["error"]
    assert not b.tomar_turno("A", "x")["ok"] and not b.estado_turno()["ok"] and not b.soltar_turno()["ok"]
    assert os.environ.get("CSIBRIDGE_TURNO_DIR") is None
