"""Lo de exportar_menu y ventana que se puede probar sin CSiBridge."""
import os
import sys

import pytest

sys.path.insert(0, os.path.join(os.path.dirname(__file__), "..", "src"))
import exportar_menu as ex  # noqa: E402
import ventana  # noqa: E402


def test_destino_no_sobrescribe(tmp_path):
    ya = tmp_path / "puente.dxf"
    ya.write_text("x")
    with pytest.raises(RuntimeError, match="ya existe"):
        ex._comprobar_destino(str(ya), ".dxf")


def test_destino_exige_la_extension(tmp_path):
    with pytest.raises(ValueError):
        ex._comprobar_destino(str(tmp_path / "puente.txt"), ".ifc")


def test_destino_crea_la_carpeta(tmp_path):
    ruta = ex._comprobar_destino(str(tmp_path / "nueva" / "puente.ifc"), ".ifc")
    assert os.path.isdir(os.path.dirname(ruta))


def test_resumen_dxf_cuenta_por_capa_y_mide(tmp_path):
    ezdxf = pytest.importorskip("ezdxf")
    doc = ezdxf.new("R2000")
    doc.modelspace().add_line((0, 0, 0), (40, 0, 0), dxfattribs={"layer": "FRAMES"})
    ruta = str(tmp_path / "a.dxf")
    doc.saveas(ruta)
    r = ex.resumen_dxf(ruta)
    assert r["entidades"] == {"LINE:FRAMES": 1}
    assert r["maximo"] == [40.0, 0.0, 0.0]


def test_esperar_archivo_falla_si_no_aparece(tmp_path, monkeypatch):
    monkeypatch.setattr(ex.time, "sleep", lambda s: None)
    with pytest.raises(RuntimeError, match="no aparecio"):
        ex._esperar_archivo(str(tmp_path / "nada.ifc"), limite=0.01)


def test_reposo_se_rinde_si_la_pc_sigue_en_uso(monkeypatch):
    monkeypatch.setattr(ventana, "segundos_sin_uso", lambda: 0.0)
    monkeypatch.setattr(ventana.time, "sleep", lambda s: None)
    with pytest.raises(RuntimeError, match="en uso"):
        ventana.esperar_reposo(5, limite=0.01)


def test_solo_se_contestan_los_dos_avisos_conocidos_del_ifc():
    ruta = r"C:\salida\puente.ifc"
    assert ex._es_aviso_del_ifc(["OK", ruta + " written out."], ruta) == "written out."
    assert ex._es_aviso_del_ifc(["OK", ruta.upper() + " written out."], ruta) == "written out."
    assert ex._es_aviso_del_ifc(["&OK", "Export finished. Please check the log file for warnings."], ruta) == "Please check the log file"
    assert ex._es_aviso_del_ifc(["OK", r"C:\otra\cosa.ifc written out."], ruta) == ""       # de otro archivo: no se contesta
    assert ex._es_aviso_del_ifc(["Yes", "No", "Do you want to save the model?"], ruta) == ""
    assert ex._es_aviso_del_ifc([], ruta) == ""


def _ventana_falsa(monkeypatch, aparece_tras, habilitada=True):
    """Ventana sin Windows: el menu (ventana 9) aparece cuando se han hecho `aparece_tras` consultas."""
    v = object.__new__(ventana.Ventana)
    v.__dict__.update(h=1, pid=4242, registro=[], clics=[], consultas=0)

    def emergentes():
        v.consultas += 1
        return [(9, "", 100, 200), (8, "", 110, 210)] if v.consultas > aparece_tras else []
    monkeypatch.setattr(v, "emergentes", emergentes, raising=False)
    monkeypatch.setattr(v, "clic", lambda punto, ventana=None, espera=2.0: v.clics.append(punto), raising=False)
    monkeypatch.setattr(v, "habilitada", lambda: habilitada, raising=False)
    monkeypatch.setattr(ventana.time, "sleep", lambda s: None)
    return v


def test_el_menu_que_se_abre_a_la_primera_no_se_vuelve_a_pulsar(monkeypatch):
    v = _ventana_falsa(monkeypatch, aparece_tras=1)
    assert v.abrir_menu((33, 65), reintento=True) == 9 and v.clics == [(33, 65)] and v.registro == []


def test_un_menu_lento_se_espera_sin_repetir_el_clic(monkeypatch):
    v = _ventana_falsa(monkeypatch, aparece_tras=2)        # no esta tras el clic; si tras la espera
    assert v.abrir_menu((33, 65), reintento=True) == 9 and v.clics == [(33, 65)]


def test_si_no_se_despliega_se_reintenta_una_sola_vez(monkeypatch):
    v = _ventana_falsa(monkeypatch, aparece_tras=3)        # aparece tras el segundo clic
    assert v.abrir_menu((33, 65), reintento=True) == 9 and v.clics == [(33, 65), (33, 65)]
    assert v.registro == [{"dialogo": "menu", "respuesta": "reintento", "texto": "no se desplego al pulsar en (33, 65)"}]
    v = _ventana_falsa(monkeypatch, aparece_tras=99)
    with pytest.raises(RuntimeError, match="no se abrio el menu"):
        v.abrir_menu((33, 65), reintento=True)
    assert v.clics == [(33, 65), (33, 65)]                 # nunca un tercero
    v = _ventana_falsa(monkeypatch, aparece_tras=99)
    with pytest.raises(RuntimeError, match="no se abrio el menu"):
        v.abrir_menu((70, 263), ventana=9)                 # un submenu no se reintenta
    assert v.clics == [(70, 263)]


def test_con_la_ventana_deshabilitada_no_se_pulsa(monkeypatch):
    v = _ventana_falsa(monkeypatch, aparece_tras=1, habilitada=False)
    with pytest.raises(RuntimeError, match="no acepta clics"):
        v.abrir_menu((33, 65), reintento=True)
    assert v.clics == []
