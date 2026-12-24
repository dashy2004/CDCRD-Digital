"""Turno de CSiBridge: mutex real de Windows (con nombre unico por prueba), disco temporal y reloj falso."""
import json
import os
import subprocess
import sys
import textwrap
import uuid
from pathlib import Path

import pytest

from procesos_win import Proceso, inicio_de, proceso_vivo, procesos_por_nombre
from turno import ErrorTurno, Turno

SRC = str(Path(__file__).resolve().parents[1] / "src")
CSI = Proceso(4242, 111)


@pytest.fixture
def mesa(tmp_path):
    """Fabrica de turnos que comparten carpeta y mutex, como servidores distintos de una misma maquina."""
    reloj, vivos, creados = [1_000_000.0], [CSI], []
    nombre, manual = "prueba-" + uuid.uuid4().hex, str(tmp_path / "csibridge.lock")

    def nuevo(**kw) -> Turno:
        t = Turno(carpeta=str(tmp_path / "turno"), nombre=nombre, lock_manual=kw.pop("lock_manual", ""),
                  listar=lambda: list(vivos), reloj=lambda: reloj[0], **kw)
        creados.append(t)
        return t
    nuevo.reloj, nuevo.vivos, nuevo.manual, nuevo.nombre, nuevo.carpeta = reloj, vivos, manual, nombre, str(tmp_path / "turno")
    yield nuevo
    for t in creados:
        t.cerrar()


def test_libre_al_principio(mesa):
    e = mesa().estado()
    assert e["libre"] and not e["mio"] and e["ocupante"] is None and e["cola"] == [] and e["instancias"] == [4242]


def test_el_segundo_recibe_ocupado_con_dueno_hora_y_puesto(mesa):
    a, b = mesa(), mesa()
    assert a.pedir("sesion A", "leer la viga")["concedido"]
    r = b.pedir("sesion B", "exportar tablas")
    assert not r["concedido"] and r["puesto"] == 1 and r["cola"] == ["sesion B"]
    assert "ocupado por «sesion A» desde" in r["mensaje"] and "para: leer la viga" in r["mensaje"]
    assert "Su puesto en la cola: 1 de 1" in r["mensaje"]
    assert not b.estado()["libre"] and b.estado()["ocupante"]["dueno"] == "sesion A"


def test_sin_turno_cada_llamada_falla_diciendo_quien_lo_tiene(mesa):
    a, b = mesa(), mesa()
    a.pedir("sesion A", "leer")
    with pytest.raises(ErrorTurno, match="no tiene el turno.*ocupado por «sesion A».*tomar_turno"):
        b.exigir()
    with pytest.raises(ErrorTurno):
        with b.llamada():
            pytest.fail("no debe entrar sin turno")
    assert a.exigir()["dueno"] == "sesion A"


def test_pedir_exige_decir_quien_y_para_que(mesa):
    t = mesa()
    for mal in (("", "x"), ("x", "  ")):
        with pytest.raises(ValueError, match="obligatorios"):
            t.pedir(*mal)
    for minutos in (0, 121, 2.5, True):
        with pytest.raises(ValueError, match="minutos_sin_uso"):
            t.pedir("x", "y", minutos)


def test_la_cola_respeta_el_orden_de_llegada(mesa):
    a, b, c = mesa(), mesa(), mesa()
    a.pedir("A", "x")
    assert b.pedir("B", "x")["puesto"] == 1
    assert c.pedir("C", "x")["puesto"] == 2
    a.soltar()
    r = c.pedir("C", "x")                                 # libre, pero B llego antes
    assert not r["concedido"] and "libre, pero antes va «B»" in r["mensaje"]
    assert b.pedir("B", "x")["concedido"]
    assert c.pedir("C", "x")["puesto"] == 1 and c.estado()["cola"][0]["dueno"] == "C"


def test_el_puesto_en_la_cola_se_pierde_si_no_se_vuelve_a_pedir(mesa):
    a, b, c = mesa(), mesa(), mesa()
    a.pedir("A", "x")
    b.pedir("B", "x")
    mesa.reloj[0] += 601                                  # B no volvio a pedir en 10 min
    a.soltar()
    assert c.pedir("C", "x")["concedido"]


def test_caduca_solo_tras_el_plazo_sin_uso_y_el_antiguo_dueno_se_entera(mesa):
    a, b = mesa(), mesa()
    a.pedir("A", "x", 5)
    mesa.reloj[0] += 299
    assert not a.revisar_caducidad()
    mesa.reloj[0] += 2
    assert a.revisar_caducidad()
    assert b.pedir("B", "x")["concedido"]
    with pytest.raises(ErrorTurno, match="Su turno caducó tras 5 min sin uso.*ocupado por «B»"):
        a.exigir()


def test_cada_uso_renueva_el_plazo(mesa):
    a = mesa()
    a.pedir("A", "x", 5)
    for _ in range(3):
        mesa.reloj[0] += 240
        a.exigir()
    assert not a.revisar_caducidad() and a.estado()["mio"]


def test_no_caduca_con_una_llamada_en_curso(mesa):
    a = mesa()
    a.pedir("A", "x", 5)
    with a.llamada():
        mesa.reloj[0] += 3600                             # un analisis largo
        assert not a.revisar_caducidad()
    assert a.estado()["mio"]
    mesa.reloj[0] += 301
    assert a.revisar_caducidad()


def test_nadie_roba_un_turno_por_antiguedad(mesa):
    a, b = mesa(), mesa()
    a.pedir("A", "x", 5)
    mesa.reloj[0] += 86400                                # el reloj de B no decide nada: caduca el propio dueno
    assert not b.revisar_caducidad()
    assert not b.pedir("B", "x")["concedido"]
    assert a.estado()["mio"]


def test_volver_a_pedir_con_el_turno_lo_renueva(mesa):
    a = mesa()
    a.pedir("A", "leer")
    r = a.pedir("A", "ahora exportar", 30)
    assert r["concedido"] and r["renovado"] and r["registro"]["para"] == "ahora exportar"
    assert r["registro"]["caduca_sin_uso_min"] == 30


def test_soltar_deja_libre_y_borra_el_lock(mesa):
    a, b = mesa(), mesa()
    a.pedir("A", "x")
    assert os.path.exists(a.ruta_lock)
    assert a.soltar() == {"tenia": True, "dueno": "A", "minutos": 0.0, "motivo": "soltado"}
    assert not os.path.exists(a.ruta_lock) and a.soltar() == {"tenia": False}
    assert b.estado()["libre"]


def test_el_lock_dice_dueno_instancia_y_modelo(mesa):
    a = mesa()
    a.pedir("sesion A", "leer la viga", 15)
    a.fijar_instancia(CSI, r"C:\modelos\viga.bdb")
    reg = json.loads(Path(a.ruta_lock).read_text(encoding="utf-8"))
    assert (reg["dueno"], reg["para"], reg["pid_csibridge"], reg["inicio_csibridge"], reg["modelo"]) == (
        "sesion A", "leer la viga", 4242, 111, r"C:\modelos\viga.bdb")
    assert reg["pid_servidor"] == os.getpid() and reg["caduca_sin_uso_min"] == 15 and reg["ficha"] == a.ficha
    assert "TOMADO" in Path(a.ruta_bitacora).read_text(encoding="utf-8")


def test_un_lock_escrito_a_mano_se_respeta(mesa):
    Path(mesa.manual).write_text("sesion: otra\npara: capturas\n", encoding="utf-8")
    a = mesa(lock_manual=mesa.manual)
    r = a.pedir("A", "x")
    assert not r["concedido"] and "lock escrito a mano" in r["mensaje"] and "sesion: otra" in r["mensaje"]
    assert not a.estado()["libre"]
    os.remove(mesa.manual)
    assert a.pedir("A", "x")["concedido"]
    assert "sesion: A" in Path(mesa.manual).read_text(encoding="utf-8")     # espejo legible del turno
    a.soltar()
    assert not os.path.exists(mesa.manual)


def test_el_espejo_de_un_servidor_muerto_no_bloquea(mesa):
    Path(mesa.manual).write_text("sesion: fantasma\nficha_servidor: abc123\n", encoding="utf-8")
    assert mesa(lock_manual=mesa.manual).pedir("A", "x")["concedido"]


def test_si_el_proceso_muere_windows_suelta_el_turno(mesa):
    hijo = textwrap.dedent("""
        import os, sys
        sys.path.insert(0, %r)
        from turno import Turno
        t = Turno(carpeta=%r, nombre=%r, lock_manual="", listar=lambda: [])
        assert t.pedir("hijo", "morir con el turno")["concedido"]
        os._exit(3)                                       # sin soltar ni limpiar
    """) % (SRC, mesa.carpeta, mesa.nombre)
    assert subprocess.run([sys.executable, "-c", hijo], timeout=60).returncode == 3
    a = mesa()
    assert os.path.exists(a.ruta_lock)                    # el muerto dejo su lock...
    assert a.estado()["libre"]                            # ...que no vale sin el mutex
    assert a.pedir("A", "x")["concedido"]
    assert json.loads(Path(a.ruta_lock).read_text(encoding="utf-8"))["dueno"] == "A"


def test_tomado_es_para_guiones(mesa):
    a, b = mesa(), mesa()
    with a.tomado("guion", "leer") as reg:
        assert reg["dueno"] == "guion"
        with pytest.raises(ErrorTurno, match="ocupado por «guion»"):
            with b.tomado("otro", "x"):
                pytest.fail("no debe entrar")
    assert b.estado()["cola"][0]["dueno"] == "otro"       # quedo apuntado
    assert b.pedir("otro", "x")["concedido"]


def test_la_instancia_debe_ser_unica_y_la_del_turno(mesa):
    a = mesa()
    a.pedir("A", "x")
    a.fijar_instancia(CSI, "m.bdb")
    assert a.comprobar_instancia() == CSI
    mesa.vivos[:] = [CSI, Proceso(5000, 222)]
    with pytest.raises(ErrorTurno, match="Hay 2 instancias de CSiBridge .PID 4242, 5000."):
        a.comprobar_instancia()
    mesa.vivos[:] = [Proceso(5000, 222)]
    with pytest.raises(ErrorTurno, match="cambió de instancia.*PID 4242.*PID 5000"):
        a.comprobar_instancia()
    mesa.vivos[:] = [Proceso(4242, 999)]                  # mismo PID reutilizado por otro proceso
    with pytest.raises(ErrorTurno, match="cambió de instancia"):
        a.comprobar_instancia()
    mesa.vivos[:] = []
    with pytest.raises(ErrorTurno, match="No hay CSiBridge abierto"):
        a.comprobar_instancia()


def test_el_modelo_debe_ser_el_del_turno(mesa):
    a = mesa()
    a.pedir("A", "x")
    a.fijar_instancia(CSI, r"C:\m\viga.bdb")
    a.comprobar_modelo(r"c:\M\VIGA.bdb")                  # misma ruta, otra caja
    with pytest.raises(ErrorTurno, match="cambió fuera de este servidor.*viga.bdb.*otro.bdb"):
        a.comprobar_modelo(r"C:\m\otro.bdb")
    a.fijar_modelo(r"C:\m\otro.bdb")
    a.comprobar_modelo(r"C:\m\otro.bdb")
    assert json.loads(Path(a.ruta_lock).read_text(encoding="utf-8"))["modelo"] == r"C:\m\otro.bdb"


def test_procesos_de_windows():
    yo = os.getpid()
    assert yo in [p.pid for p in procesos_por_nombre(os.path.basename(sys.executable))]
    assert procesos_por_nombre("no-existe-%s.exe" % uuid.uuid4().hex) == []
    inicio = inicio_de(yo)
    assert inicio > 0 and proceso_vivo(yo, inicio) and not proceso_vivo(yo, inicio + 1)
    assert not proceso_vivo(0, 0)


def test_un_fallo_al_escribir_la_cola_no_deja_el_turno_tomado(mesa, monkeypatch):
    a, b, c = mesa(), mesa(), mesa()
    a.pedir("A", "x")
    b.pedir("B", "x")                                     # B queda en la cola: al tomar el turno hay que reescribirla
    a.soltar()
    real = b._escribir_json

    def disco_lleno(ruta, dato):
        if ruta == b.ruta_cola:
            raise OSError("disco lleno")
        real(ruta, dato)
    monkeypatch.setattr(b, "_escribir_json", disco_lleno)
    with pytest.raises(OSError, match="disco lleno"):
        b.pedir("B", "x")
    monkeypatch.undo()
    assert not b.estado()["mio"] and b._temporizador is None
    with pytest.raises(ErrorTurno, match="se soltó por un fallo al tomarlo"):
        b.exigir()
    assert b.pedir("B", "x")["concedido"]                 # sigue primero en la cola y el mutex quedo libre
    b.soltar()
    assert c.pedir("C", "x")["concedido"]


def test_renovar_vuelve_a_armar_la_caducidad_con_el_plazo_nuevo(mesa):
    a = mesa()
    a.pedir("A", "x", 120)
    assert a._temporizador.interval == 7200.0
    a.pedir("A", "x", 1)
    assert a._temporizador.interval == 60.0
    mesa.reloj[0] += 61
    assert a.revisar_caducidad()


def test_una_llamada_cuenta_antes_de_que_pueda_caducar(mesa, monkeypatch):
    a = mesa()
    a.pedir("A", "x", 5)
    mesa.reloj[0] += 600                                  # plazo vencido, el temporizador aun no ha saltado
    real, visto = a.exigir, []

    def exigir_y_dejar_pasar_al_temporizador():
        visto.append(a.revisar_caducidad())               # el temporizador salta justo aqui, con la llamada ya contada
        return real()
    monkeypatch.setattr(a, "exigir", exigir_y_dejar_pasar_al_temporizador)
    with a.llamada() as reg:
        assert reg["dueno"] == "A" and visto == [False]
    monkeypatch.undo()
    assert a.estado()["mio"]                              # la llamada renovo el uso
    mesa.reloj[0] += 301
    assert a.revisar_caducidad()
    with pytest.raises(ErrorTurno, match="caducó"):
        with a.llamada():
            pytest.fail("no debe entrar con el turno caducado")
    assert a._en_curso == 0
