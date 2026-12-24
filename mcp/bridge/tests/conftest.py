"""Aislamiento: ningun test usa COM real."""
import sys
import threading
import types
from pathlib import Path
from unittest.mock import MagicMock, patch

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / 'src'))
com = types.ModuleType('comtypes')
com.client = types.ModuleType('comtypes.client')
def _forbidden(*a, **k):
    raise AssertionError('Este test intento usar COM real')
com.CoInitialize = _forbidden
com.client.CreateObject = _forbidden
sys.modules['comtypes'] = com
sys.modules['comtypes.client'] = com.client

import comthread
from Bridge import Bridge


@pytest.fixture(autouse=True)
def no_com_thread():
    with patch.object(comthread, 'get_executor', return_value=None), \
         patch.object(comthread, '_COM_THREAD_ID', threading.get_ident()):
        yield


@pytest.fixture(autouse=True)
def sin_ventana_real(monkeypatch):
    """Ningun test envia clics a un CSiBridge de verdad: la ventana real queda prohibida."""
    import ventana

    def prohibida(*a, **k):
        raise AssertionError('Este test intento tocar la ventana real de CSiBridge')
    monkeypatch.setattr(ventana.Ventana, '__init__', prohibida)      # sin ventana no hay a quien enviar clics


@pytest.fixture
def puente():
    m = MagicMock(name='SapModel')
    st = {'u': 6}
    m.GetVersion.return_value = ('27.1.0', 27.1, 0)
    m.GetModelFilename.return_value = r'C:\Documentos\AIQ-CSiBridge\puente-prueba.bdb'
    m.GetModelIsLocked.return_value = False
    m.GetPresentUnits.side_effect = lambda: st['u']
    m.SetPresentUnits.side_effect = lambda v: st.__setitem__('u', v) or 0
    m.PointObj.GetNameList.return_value = (2, ['1', '2'], 0)
    m.PointObj.GetCoordCartesian.side_effect = lambda n: (0. if n == '1' else 25., 0., 0., 0)
    m.FrameObj.GetNameList.return_value = (1, ['F1'], 0)
    m.FrameObj.GetPoints.return_value = ('1', '2', 0)
    m.FrameObj.GetSection.return_value = ('V80x160', '', 0)
    b = Bridge(turno=None)
    b._model = m
    return b, m
