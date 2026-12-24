"""La lectura en vivo pasa por el turno del servidor. Con el servidor real y CSiBridge simulado."""
import os
import subprocess
import sys
from pathlib import Path

import pytest
from planos_csibridge import turno_csibridge as tc
from planos_csibridge.lectura import ErrorLectura


class Servidor:
    def __init__(self, respuesta):
        self.respuesta, self.accesos, self.sueltas, self.modelo = respuesta, 0, 0, type("M", (), {"dato": 7})()

    def tomar_turno(self, sesion, para, modelo_esperado):
        self.pedido = (sesion, modelo_esperado)
        return self.respuesta

    def _modelo(self):
        self.accesos += 1
        return self.modelo

    def soltar_turno(self):
        self.sueltas += 1


@pytest.fixture
def con(monkeypatch):
    def preparar(respuesta):
        s = Servidor(respuesta)
        monkeypatch.setenv(tc.LOCK_TEXTO, "")
        monkeypatch.setattr(tc, "carpeta_servidor", lambda c: c)
        monkeypatch.setattr(tc, "cargar", lambda c: (s, lambda fn: fn))
        return s
    return preparar


def test_cada_acceso_pasa_por_la_puerta_y_el_turno_se_suelta(con):
    s = con({"ok": True, "pid_csibridge": 10})
    assert tc.leer_con_turno(lambda m: {"suma": m.dato + m.dato}, "yo", "viga.bdb") == {"suma": 14}
    assert (s.accesos, s.sueltas, s.pedido) == (2, 1, ("yo", "viga.bdb"))


def test_ocupado_no_lee_ni_suelta_lo_ajeno(con):
    s = con({"ok": False, "error": "ocupado por X"})
    with pytest.raises(ErrorLectura, match="ocupado por X"):
        tc.leer_con_turno(lambda m: m.dato, "yo", "viga.bdb")
    assert (s.accesos, s.sueltas) == (0, 0)


@pytest.mark.parametrize("pid", [None, 10])
def test_si_falla_tambien_suelta(con, pid):
    s = con({"ok": True, "pid_csibridge": pid})
    with pytest.raises((ErrorLectura, AttributeError)):
        tc.leer_con_turno(lambda m: m.no_existe, "yo", "viga.bdb")
    assert s.sueltas == 1


@pytest.mark.parametrize("valor", [None, "Z:/no/existe/csibridge.lock"])
def test_sin_lock_de_texto_no_se_conecta(con, monkeypatch, valor):
    s = con({"ok": True, "pid_csibridge": 10})
    monkeypatch.delenv(tc.LOCK_TEXTO) if valor is None else monkeypatch.setenv(tc.LOCK_TEXTO, valor)
    with pytest.raises(ErrorLectura, match=tc.LOCK_TEXTO):
        tc.leer_con_turno(lambda m: m.dato, "yo", "viga.bdb")
    assert not hasattr(s, "pedido")


def test_sin_servidor_no_hay_otra_via(tmp_path):
    with pytest.raises(ErrorLectura, match="foto"):
        tc.carpeta_servidor(tmp_path)


def test_ningun_modulo_se_conecta_por_su_cuenta():
    fuentes = [p.read_text(encoding="utf-8") for p in Path(tc.__file__).parent.glob("*.py")]
    assert not [1 for t in fuentes if "GetObject" in t or "CreateObject" in t or "comtypes" in t]


GUION = """
import sys
from pathlib import Path
carpeta, turno_dir, caso = sys.argv[1:4]
sys.path.insert(0, carpeta)
import Bridge as B, turno as T
from procesos_win import Proceso
from planos_csibridge import turno_csibridge as tc
class M:
    n = "C:/modelos/viga.bdb"
    def GetModelFilename(self, r): return self.n
    def GetPresentUnits(self): return 6
def nuevo(): return T.Turno(carpeta=turno_dir, nombre="PRUEBA-" + Path(turno_dir).name, listar=lambda: [Proceso(4242, 1)])
m, t = M(), nuevo()
b = B.Bridge(turno=t)
b._conectar = lambda pid: (setattr(b, "_model", m), setattr(b, "_pid", pid))
tc.cargar = lambda c: (b, __import__("comthread").com_call)
def leer(x):
    assert not t.estado()["libre"]
    if caso == "cambia": m.n = "C:/modelos/otro.bdb"
    return {"u": x.GetPresentUnits()}
if caso == "texto": Path(turno_dir, "a-mano.lock").write_text("sesion: AJENA")
if caso == "ocupado":
    otro = nuevo(); assert otro.pedir("OTRA", "algo")["concedido"]
try: print("LEIDO", tc.leer_con_turno(leer, "yo", "ajeno.bdb" if caso == "ajeno" else "viga.bdb", Path(carpeta)))
except Exception as e: print("ERROR", e)
print("MIO", t.estado()["mio"])
"""


@pytest.mark.parametrize("caso, dice", [("bien", "LEIDO {'u': 6}"), ("ocupado", "OTRA"), ("texto", "AJENA"), ("ajeno", "Se esperaba el modelo"),
                                        ("cambia", "otro.bdb")])
def test_con_el_servidor_real(tmp_path, caso, dice):
    """Turno propio de la prueba (carpeta y mutex distintos): no toca el turno de trabajo ni CSiBridge."""
    try:
        carpeta = tc.carpeta_servidor()
    except ErrorLectura:
        pytest.skip(f"sin el servidor mcp/bridge en esta copia; se indica con {tc.VARIABLE}")
    pytest.importorskip("comtypes")
    env = {**os.environ, "PYTHONPATH": str(Path(tc.__file__).parents[1]), "PYTHONUTF8": "1",
           tc.LOCK_TEXTO: str(tmp_path / "a-mano.lock")}
    r = subprocess.run([sys.executable, "-c", GUION, str(carpeta), str(tmp_path), caso], capture_output=True,
                       encoding="utf-8", env=env, timeout=60)
    assert r.returncode == 0, r.stderr
    assert dice in r.stdout and "MIO False" in r.stdout, r.stdout
    assert (tmp_path / "a-mano.lock").exists() == (caso == "texto")      # el propio se borra; el ajeno se respeta
    assert ("LEIDO" in r.stdout) == (caso == "bien")
