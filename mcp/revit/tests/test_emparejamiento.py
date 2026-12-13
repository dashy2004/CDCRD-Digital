"""Token de emparejamiento con mcp-server-for-revit-python; sin Revit ni red.

Cifra un token con DPAPI del usuario actual, igual que el boton MCP > Bridge >
Connect de la extension, y comprueba que el servidor lo recupera. Solo Windows.
"""
import ctypes
import importlib
import os
import pathlib
import sys
import tempfile
import unittest
from unittest import mock

SRC = pathlib.Path(__file__).resolve().parents[1] / "src"


def _proteger(datos: bytes) -> bytes:
    from ctypes import wintypes

    class Blob(ctypes.Structure):
        _fields_ = [("size", wintypes.DWORD), ("data", ctypes.POINTER(ctypes.c_ubyte))]

    buf = ctypes.create_string_buffer(datos, len(datos))
    origen = Blob(len(datos), ctypes.cast(buf, ctypes.POINTER(ctypes.c_ubyte)))
    destino = Blob()
    crypt32 = ctypes.WinDLL("crypt32")
    kernel32 = ctypes.WinDLL("kernel32")
    kernel32.LocalFree.argtypes = [ctypes.c_void_p]
    crypt32.CryptProtectData.argtypes = [
        ctypes.POINTER(Blob), ctypes.c_void_p, ctypes.POINTER(Blob), ctypes.c_void_p,
        ctypes.c_void_p, wintypes.DWORD, ctypes.POINTER(Blob)]
    if not crypt32.CryptProtectData(ctypes.byref(origen), None, None, None, None, 1,
                                    ctypes.byref(destino)):
        raise OSError("CryptProtectData fallo")
    try:
        return ctypes.string_at(destino.data, destino.size)
    finally:
        kernel32.LocalFree(ctypes.cast(destino.data, ctypes.c_void_p))


@unittest.skipUnless(os.name == "nt", "DPAPI solo existe en Windows")
class TokenEmparejamiento(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        sys.path.insert(0, str(SRC))
        try:
            cls.server = importlib.import_module("server")
        except ImportError as e:  # sin el SDK mcp instalado
            raise unittest.SkipTest(str(e))

    def _con_archivo(self, contenido):
        tmp = tempfile.TemporaryDirectory()
        self.addCleanup(tmp.cleanup)
        if contenido is not None:
            carpeta = pathlib.Path(tmp.name, "RevitMCPPython")
            carpeta.mkdir()
            (carpeta / "pairing.dpapi").write_bytes(contenido)
        return mock.patch.dict(os.environ, {"LOCALAPPDATA": tmp.name})

    def test_lee_token_cifrado(self):
        token = "0123456789abcdef" * 4
        cifrado = _proteger(token.encode("ascii"))
        self.assertNotIn(token.encode("ascii"), cifrado)
        with self._con_archivo(cifrado):
            self.assertEqual(self.server._token_emparejamiento(), token)

    def test_sin_emparejar_no_hay_token(self):
        with self._con_archivo(None):
            self.assertIsNone(self.server._token_emparejamiento())

    def test_archivo_ilegible_no_hay_token(self):
        with self._con_archivo(b"no es dpapi"):
            self.assertIsNone(self.server._token_emparejamiento())

    def test_token_con_formato_invalido_se_descarta(self):
        with self._con_archivo(_proteger(b"corto")):
            self.assertIsNone(self.server._token_emparejamiento())


if __name__ == "__main__":
    unittest.main()
