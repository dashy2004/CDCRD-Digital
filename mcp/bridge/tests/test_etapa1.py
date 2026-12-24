import pytest
from cargas import PERFILES


def test_info_y_unidades(puente):
    b, m = puente
    r = b.get_model_info()
    assert r['ok'] and r['version'] == '27.1.0' and r['unidades'] == 6
    r = b.set_units("kN, mm, C")
    assert r['ok'] and r['confirmado']
    assert not b.set_units("furlongs")['ok']


def test_geometria(puente):
    b, _ = puente
    assert b.get_points()['puntos'][1]['x'] == 25.
    f = b.get_frames()['frames'][0]
    assert (f['p1'], f['p2'], f['seccion']) == ('1', '2', 'V80x160')


def test_solo_copias_en_carpeta_segura(puente):
    b, m = puente
    assert not b.guardar_copia(r"C:\Otro\x.bdb")['ok']
    assert not b.abrir_modelo(r"C:\Otro\x.bdb")['ok']
    m.File.Save.assert_not_called()


def test_no_sobrescribe(puente, tmp_path, monkeypatch):
    # Carpeta segura temporal y archivo propio: no depende del disco de ninguna maquina.
    import Bridge as bridge_mod
    monkeypatch.setattr(bridge_mod, 'CARPETA_SEGURA', str(tmp_path))
    existente = tmp_path / 'puente-prueba.bdb'
    existente.write_bytes(b'x')
    b, m = puente
    r = b.guardar_copia(str(existente))
    assert not r['ok'] and 'existe' in r['error']
    m.File.Save.assert_not_called()


def test_desconectar_no_cierra(puente):
    b, m = puente
    b.desconectar()
    assert b._model is None
    m.ApplicationExit.assert_not_called()


def test_perfil_obligatorio_y_declarado(puente):
    b, _ = puente
    assert not b.perfil_carga("")['ok']
    assert not b.perfil_carga("HL-93")['ok']
    a = b.perfil_carga("AASHTO")
    assert a['perfil'] == 'AASHTO' and a['datos']['carril_kN_m'] == 9.3
    mo = b.perfil_carga("MOPC-U2")['datos']
    assert mo['tandem_kN'] == [176.0, 176.0]
    assert 1.5 < mo['carril_kN_m'] / PERFILES['AASHTO']['carril_kN_m'] < 1.7
