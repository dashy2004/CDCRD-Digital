"""Windows por ctypes, sin dependencias: procesos por nombre (con su hora de arranque) y mutex con nombre.

El PID solo no identifica un proceso: Windows los reutiliza. Por eso cada proceso va con su hora de arranque.
"""
from __future__ import annotations

import ctypes
from ctypes import wintypes
from dataclasses import dataclass

_k32 = ctypes.WinDLL("kernel32", use_last_error=True)

TH32CS_SNAPPROCESS = 0x2
PROCESS_QUERY_LIMITED_INFORMATION = 0x1000
WAIT_OBJECT_0, WAIT_ABANDONED = 0x0, 0x80
_INVALIDO = ctypes.c_void_p(-1).value


class _Entrada(ctypes.Structure):
    _fields_ = [("dwSize", wintypes.DWORD), ("cntUsage", wintypes.DWORD), ("th32ProcessID", wintypes.DWORD),
                ("th32DefaultHeapID", ctypes.c_size_t), ("th32ModuleID", wintypes.DWORD),
                ("cntThreads", wintypes.DWORD), ("th32ParentProcessID", wintypes.DWORD),
                ("pcPriClassBase", wintypes.LONG), ("dwFlags", wintypes.DWORD),
                ("szExeFile", wintypes.WCHAR * 260)]


_k32.CreateToolhelp32Snapshot.argtypes = [wintypes.DWORD, wintypes.DWORD]
_k32.CreateToolhelp32Snapshot.restype = wintypes.HANDLE
_k32.Process32FirstW.argtypes = _k32.Process32NextW.argtypes = [wintypes.HANDLE, ctypes.POINTER(_Entrada)]
_k32.Process32FirstW.restype = _k32.Process32NextW.restype = wintypes.BOOL
_k32.OpenProcess.argtypes = [wintypes.DWORD, wintypes.BOOL, wintypes.DWORD]
_k32.OpenProcess.restype = wintypes.HANDLE
_k32.GetProcessTimes.argtypes = [wintypes.HANDLE] + [ctypes.POINTER(wintypes.FILETIME)] * 4
_k32.GetProcessTimes.restype = wintypes.BOOL
_k32.CloseHandle.argtypes = [wintypes.HANDLE]
_k32.CloseHandle.restype = wintypes.BOOL
_k32.CreateMutexW.argtypes = [wintypes.LPVOID, wintypes.BOOL, wintypes.LPCWSTR]
_k32.CreateMutexW.restype = wintypes.HANDLE
_k32.WaitForSingleObject.argtypes = [wintypes.HANDLE, wintypes.DWORD]
_k32.WaitForSingleObject.restype = wintypes.DWORD
_k32.ReleaseMutex.argtypes = [wintypes.HANDLE]
_k32.ReleaseMutex.restype = wintypes.BOOL


@dataclass(frozen=True)
class Proceso:
    pid: int
    inicio: int          # hora de arranque en ticks de FILETIME; 0 si Windows no la deja leer


def inicio_de(pid: int) -> int:
    """Hora de arranque del proceso, o 0 si no existe o no se puede leer."""
    h = _k32.OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, False, pid)
    if not h:
        return 0
    try:
        creado, salida, nucleo, usuario = (wintypes.FILETIME() for _ in range(4))
        if not _k32.GetProcessTimes(h, creado, salida, nucleo, usuario):
            return 0
        return (creado.dwHighDateTime << 32) | creado.dwLowDateTime
    finally:
        _k32.CloseHandle(h)


def procesos_por_nombre(ejecutable: str) -> list[Proceso]:
    """Procesos vivos cuyo ejecutable se llama asi (sin distinguir mayusculas), ordenados por PID."""
    foto = _k32.CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)
    if not foto or foto == _INVALIDO:
        raise OSError(ctypes.get_last_error(), "no se pudo listar los procesos")
    try:
        e = _Entrada()
        e.dwSize = ctypes.sizeof(_Entrada)
        pids = []
        sigue = _k32.Process32FirstW(foto, ctypes.byref(e))
        while sigue:
            if e.szExeFile.lower() == ejecutable.lower():
                pids.append(e.th32ProcessID)
            sigue = _k32.Process32NextW(foto, ctypes.byref(e))
    finally:
        _k32.CloseHandle(foto)
    return [Proceso(pid, inicio_de(pid)) for pid in sorted(pids)]


def proceso_vivo(pid: int, inicio: int) -> bool:
    """El mismo proceso sigue vivo: mismo PID y misma hora de arranque."""
    actual = inicio_de(pid)
    return actual != 0 and (inicio == 0 or actual == inicio)


class Mutex:
    """Mutex con nombre. Pertenece a un HILO: se toma y se suelta desde el mismo. Si el hilo o el proceso
    mueren sin soltarlo, Windows lo deja libre (abandonado) para el siguiente."""

    def __init__(self, nombre: str):
        self.nombre = nombre
        self._h = _k32.CreateMutexW(None, False, nombre)
        if not self._h:
            raise OSError(ctypes.get_last_error(), "no se pudo abrir el mutex " + nombre)

    def tomar(self, espera_ms: int = 0) -> bool:
        return _k32.WaitForSingleObject(self._h, espera_ms) in (WAIT_OBJECT_0, WAIT_ABANDONED)

    def soltar(self) -> None:
        if not _k32.ReleaseMutex(self._h):
            raise OSError(ctypes.get_last_error(), "este hilo no tiene el mutex " + self.nombre)
