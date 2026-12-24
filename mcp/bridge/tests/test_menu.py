"""exportar_ifc y exportar_dxf bajo el turno. Los clics (exportar_menu) estan sustituidos: aqui se prueba la puerta."""
import sys
import types
import uuid

import pytest

import Bridge as modulo
import exportar_menu
import server
import ventana
from Bridge import Bridge
from com_falso import Mundo
from procesos_win import Proceso
from turno import Turno

CSI = Proceso(4242, 111)


class Contado:
    def __init__(self, real):
        self.__dict__.update(real=real, toques=0)

    def __getattr__(self, nombre):
        self.__dict__["toques"] += 1
        return getattr(self.real, nombre)


@pytest.fixture
def mesa(tmp_path, monkeypatch):
    """Bridge con turno real, CSiBridge simulado y los clics sustituidos por un registro."""
    monkeypatch.setattr(modulo, "CARPETA_SEGURA", str(tmp_path))
    modelo = tmp_path / "copia.bdb"
    modelo.write_bytes(b"modelo")
    mundo = Contado(Mundo(str(modelo)))
    t = Turno(carpeta=str(tmp_path / "turno"), nombre="prueba-" + uuid.uuid4().hex, lock_manual="", listar=lambda: [CSI])
    b = Bridge(turno=t)
    b._conectar = lambda pid: b.__dict__.update(_obj=object(), _model=mundo, _pid=pid)
    clics = []

    def falso(formato):
        def exportar(modelo_abierto, salida, opcion, pid=None):
            clics.append((formato, modelo_abierto, salida, opcion, pid))
            with open(salida, "x", encoding="utf-8") as f:
                f.write(formato)
            return {"archivo": salida, "bytes": len(formato), "dialogos": [{"dialogo": "X", "respuesta": "OK", "texto": ""}]}
        return exportar
    monkeypatch.setattr(exportar_menu, "exportar_ifc", falso("ifc"))
    monkeypatch.setattr(exportar_menu, "exportar_dxf", falso("dxf"))
    yield types.SimpleNamespace(b=b, mundo=mundo, clics=clics, tmp=tmp_path, modelo=modelo, turno=t)
    t.cerrar()


def test_sin_turno_no_hay_ni_un_clic(mesa):
    for herramienta, args in ((mesa.b.exportar_ifc, {"ruta": str(mesa.tmp / "a.ifc")}),
                              (mesa.b.exportar_dxf, {"ruta": str(mesa.tmp / "a.dxf"), "vista": "xy"})):
        r = server.con_turno(mesa.b, herramienta)(**args)
        assert r["sin_turno"] and "tomar_turno" in r["error"]
        r = herramienta(**args)                               # tambien sin el envoltorio del servidor
        assert not r["ok"] and "no tiene el turno" in r["error"]
    assert mesa.clics == [] and mesa.mundo.toques == 0 and not list(mesa.tmp.glob("a.*"))


def test_con_turno_exporta_sobre_la_instancia_y_el_modelo_del_turno(mesa):
    assert mesa.b.tomar_turno("sesion A", "exportar el IFC")["ok"]
    ifc, dxf = str(mesa.tmp / "puente.ifc"), str(mesa.tmp / "salida" / "puente.dxf")
    r = mesa.b.exportar_ifc(ifc, analitico=True)
    assert r["ok"] and r["archivo"] == ifc and r["modelo"] == str(mesa.modelo) and r["modelo_intacto"]
    assert r["dialogos"] == [{"dialogo": "X", "respuesta": "OK", "texto": ""}]
    (mesa.tmp / "salida").mkdir()
    assert mesa.b.exportar_dxf(dxf, vista="xz")["ok"] and mesa.b.exportar_dxf(str(mesa.tmp / "b.dxf"))["ok"]
    assert mesa.clics == [("ifc", str(mesa.modelo), ifc, True, 4242), ("dxf", str(mesa.modelo), dxf, "xz", 4242),
                          ("dxf", str(mesa.modelo), str(mesa.tmp / "b.dxf"), None, 4242)]


def test_la_salida_es_una_ruta_nueva_de_la_carpeta_segura(mesa, tmp_path_factory):
    mesa.b.tomar_turno("A", "exportar")
    fuera = tmp_path_factory.mktemp("fuera") / "a.ifc"
    ya = mesa.tmp / "ya.dxf"
    ya.write_text("no tocar", encoding="utf-8")
    assert "solo se escribe dentro de" in mesa.b.exportar_ifc(str(fuera))["error"]
    assert "debe terminar en .ifc" in mesa.b.exportar_ifc(str(mesa.tmp / "a.dxf"))["error"]
    assert "debe terminar en .dxf" in mesa.b.exportar_dxf(str(mesa.tmp / "a.ifc"))["error"]
    assert "no se sobrescribe" in mesa.b.exportar_dxf(str(ya))["error"] and ya.read_text(encoding="utf-8") == "no tocar"
    assert "vista debe ser una de" in mesa.b.exportar_dxf(str(mesa.tmp / "b.dxf"), vista="planta")["error"]
    assert mesa.clics == [] and not fuera.exists()


def test_solo_sobre_una_copia_de_la_carpeta_segura(mesa, tmp_path_factory):
    mesa.b.tomar_turno("A", "exportar")
    ajeno = tmp_path_factory.mktemp("ajeno") / "modelo-de-la-persona.bdb"
    ajeno.write_bytes(b"x")
    mesa.mundo.real.archivo = str(ajeno)
    assert mesa.b.tomar_turno("A", "exportar")["ok"]          # el turno se puede tener sobre cualquier modelo...
    r = mesa.b.exportar_ifc(str(mesa.tmp / "a.ifc"))
    assert not r["ok"] and "no esta en" in r["error"] and mesa.clics == []     # ...pero no se le envian clics


def test_si_el_modelo_cambia_por_fuera_no_hay_clics(mesa):
    mesa.b.tomar_turno("A", "exportar")
    (mesa.tmp / "otro.bdb").write_bytes(b"otro")
    mesa.mundo.real.archivo = str(mesa.tmp / "otro.bdb")      # alguien abrio otro modelo en la instancia
    r = mesa.b.exportar_dxf(str(mesa.tmp / "a.dxf"))
    assert not r["ok"] and "cambió fuera de este servidor" in r["error"] and mesa.clics == []


def test_avisa_si_el_archivo_del_modelo_cambio_al_exportar(mesa, monkeypatch):
    mesa.b.tomar_turno("A", "exportar")

    def guarda_el_modelo(modelo_abierto, salida, opcion, pid=None):
        with open(modelo_abierto, "ab") as f:
            f.write(b"!")
        return {"archivo": salida, "bytes": 0, "dialogos": []}
    monkeypatch.setattr(exportar_menu, "exportar_ifc", guarda_el_modelo)
    r = mesa.b.exportar_ifc(str(mesa.tmp / "a.ifc"))
    assert not r["ok"] and "el archivo del modelo CAMBIO durante la exportacion" in r["error"]


def test_un_fallo_de_los_dialogos_se_devuelve_y_no_se_llama_mas_a_csibridge(mesa, monkeypatch):
    mesa.b.tomar_turno("A", "exportar")

    def aviso_inesperado(*a, **k):
        raise RuntimeError("aviso inesperado de CSiBridge: X | dialogos: CSiBridge -> Cancel | sin cerrar: ninguno")
    monkeypatch.setattr(exportar_menu, "exportar_dxf", aviso_inesperado)
    antes = mesa.mundo.toques
    r = mesa.b.exportar_dxf(str(mesa.tmp / "a.dxf"))
    assert not r["ok"] and "aviso inesperado de CSiBridge" in r["error"] and "CSiBridge -> Cancel" in r["error"]
    assert mesa.mundo.toques - antes <= 3          # solo las comprobaciones previas: tras el fallo, ninguna llamada
    assert mesa.b.estado_turno()["mio"]            # el turno sigue siendo suyo para mirar que paso


def test_la_ventana_de_otro_proceso_no_se_toca(monkeypatch):
    monkeypatch.undo()                              # aqui se prueba Ventana de verdad, con Windows sustituido
    gui = types.SimpleNamespace(
        EnumWindows=lambda ver, _: ver(77, None), IsWindowVisible=lambda h: True,
        GetWindowText=lambda h: "CSiBridge v27.1.0 Advanced 64-bit - copia  [X]")
    monkeypatch.setitem(sys.modules, "win32gui", gui)
    monkeypatch.setitem(sys.modules, "win32process", types.SimpleNamespace(GetWindowThreadProcessId=lambda h: (1, 999)))
    monkeypatch.setattr(ventana.ctypes, "windll", types.SimpleNamespace(
        user32=types.SimpleNamespace(SetProcessDPIAware=lambda: 1)), raising=False)
    with pytest.raises(RuntimeError, match="es del proceso 999 y el turno es del 4242: no se pulsa nada"):
        ventana.Ventana(r"C:\x\copia.bdb", pid=4242)
    with pytest.raises(RuntimeError, match="se esperaba una ventana de CSiBridge v27 con «otro» y hay 0"):
        ventana.Ventana(r"C:\x\otro.bdb", pid=4242)


def test_la_linea_de_comandos_pasa_por_el_turno(monkeypatch, capsys):
    pasos = []

    class Falso:
        def tomar_turno(self, sesion, para):
            pasos.append(("tomar", sesion, para))
            return {"ok": sesion != "ocupada", "error": "CSiBridge está ocupado por «otra»"}

        def exportar_ifc(self, ruta, analitico):
            pasos.append(("ifc", ruta, analitico))
            return {"ok": True, "archivo": ruta}

        def exportar_dxf(self, ruta, vista):
            pasos.append(("dxf", ruta, vista))
            return {"ok": False, "error": "quedo abierto: X"}

        def soltar_turno(self):
            pasos.append(("soltar",))
    monkeypatch.setattr(modulo, "Bridge", Falso)
    assert exportar_menu.main(["ifc", "--salida", "a.ifc", "--sesion", "ocupada"]) == 1
    assert "ocupado por «otra»" in capsys.readouterr().err and pasos == [("tomar", "ocupada", "exportar ifc por menu")]
    pasos.clear()
    assert exportar_menu.main(["ifc", "--salida", "a.ifc", "--sesion", "S", "--analitico"]) == 0
    assert exportar_menu.main(["dxf", "--salida", "a.dxf", "--sesion", "S", "--vista", "xy"]) == 1
    assert pasos == [("tomar", "S", "exportar ifc por menu"), ("ifc", "a.ifc", True), ("soltar",),
                     ("tomar", "S", "exportar dxf por menu"), ("dxf", "a.dxf", "xy"), ("soltar",)]
    with pytest.raises(SystemExit):
        exportar_menu.main(["ifc", "--salida", "a.ifc"])      # sin decir quien toma el turno
