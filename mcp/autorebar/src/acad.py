# AutoRebar MCP - conexion con AutoCAD por COM (ActiveX) y envio de comandos.
#
# Vias usadas, todas publicas:
#   * ActiveX de AutoCAD (AcadApplication, AcadDocument.PostCommand, GetAcadState,
#     SelectionSets con filtro de XData, GetXData, Blocks, SaveAs).
#   * La linea de comandos de AutoCAD: los comandos de AutoRebar se lanzan igual
#     que los teclearia una persona, con sus respuestas en orden.
#   * LOGFILEMODE: AutoCAD copia la linea de comandos a un .log; de ahi sale la
#     transcripcion que devuelve cada herramienta.
#   * Accesibilidad de Windows (UI Automation) para los formularios que AutoRebar
#     abre (Edit, arSettings): ver formulario.ps1.
# No se carga ni se llama areb.dll.

import ctypes
import logging
import os
import subprocess
import time
from ctypes import wintypes

import pythoncom
import win32com.client
import win32con
import win32gui
import win32process
from win32com.client import VARIANT

logger = logging.getLogger('autorebar_mcp_server')

SRC_DIR = os.path.dirname(os.path.abspath(__file__))
RPC_OCUPADO = (-2147418111, -2147417846)   # RPC_E_CALL_REJECTED, RPC_E_SERVERCALL_RETRYLATER
CLASES_MODALES = ('WindowsForms10', '#32770')


class ErrorAutoCad(RuntimeError):
    pass


class _CopyData(ctypes.Structure):
    _fields_ = [("dwData", ctypes.c_void_p), ("cbData", wintypes.DWORD), ("lpData", ctypes.c_wchar_p)]


def _reintentar(fn, intentos=40, pausa=0.25):
    """AutoCAD rechaza llamadas COM mientras esta ocupado: se reintenta un rato."""
    ultimo = None
    for _ in range(intentos):
        try:
            return fn()
        except pythoncom.com_error as e:
            ultimo = e
            if e.hresult in RPC_OCUPADO:
                time.sleep(pausa)
                continue
            raise
        except AttributeError as e:      # pywin32 lo lanza si GetIDsOfNames fue rechazado
            ultimo = e
            time.sleep(pausa)
    raise ErrorAutoCad("AutoCAD esta ocupado (comando o dialogo abierto): %r" % (ultimo,))


def punto(p):
    """[x, y] o [x, y, z] -> texto que la linea de comandos entiende como punto."""
    return ",".join(repr(round(float(v), 6)) for v in p)


def por_handle(handle):
    """Respuesta a un aviso 'Select ...': el objeto con ese handle."""
    h = str(handle).strip().upper()
    if not h or any(c not in "0123456789ABCDEF" for c in h):
        raise ValueError("handle invalido: %r" % (handle,))
    return '(handent "%s")' % h


class AutoCad:
    def __init__(self, prog_id="AutoCAD.Application", espera_comando=25.0):
        self.prog_id = prog_id
        self.espera_comando = espera_comando
        self._app = None

    # ------------------------------------------------------------ conexion
    def app(self):
        if self._app is not None:
            try:
                self._app.GetAcadState()          # responde aunque haya un comando activo
                return self._app
            except Exception:
                self._app = None
        e = None
        # El ProgID generico no siempre esta registrado: se prueban tambien los de version
        # (26 = AutoCAD 2027, 25 = 2025/2026), que son los que AutoRebar 3.5 admite.
        for pid in dict.fromkeys([self.prog_id, "AutoCAD.Application.26", "AutoCAD.Application.25"]):
            try:
                self._app = win32com.client.GetActiveObject(pid)
                break
            except pythoncom.com_error as err:
                e = err
        if self._app is None:
            raise ErrorAutoCad(
                "No hay un AutoCAD abierto al que conectarse (%s). Abra AutoCAD 2027 con AutoRebar. "
                "Si esta abierto y sigue sin verse, AutoCAD y este servidor corren con distinto nivel de "
                "privilegio (uno como administrador y el otro no): abralos igual." % (e.strerror,))
        return self._app

    def doc(self):
        a = self.app()
        if _reintentar(lambda: a.Documents.Count) == 0:
            raise ErrorAutoCad("AutoCAD no tiene ningun dibujo abierto.")
        return _reintentar(lambda: a.ActiveDocument)

    def inactivo(self):
        try:
            return bool(self.app().GetAcadState().IsQuiescent)
        except Exception:
            return False

    def hwnd(self):
        a = self.app()
        return _reintentar(lambda: a.HWND)

    def pid(self):
        return win32process.GetWindowThreadProcessId(self.hwnd())[1]

    # ------------------------------------------------------------ ventanas
    def dialogos(self):
        """Ventanas modales visibles de AutoCAD (formularios de AutoRebar, avisos)."""
        principal = self.hwnd()
        pid, out = win32process.GetWindowThreadProcessId(principal)[1], []

        def cb(h, _):
            if h != principal and win32gui.IsWindowVisible(h) \
                    and win32process.GetWindowThreadProcessId(h)[1] == pid:
                clase = win32gui.GetClassName(h)
                if clase.startswith(CLASES_MODALES):
                    out.append({"hwnd": h, "titulo": win32gui.GetWindowText(h).replace("\r\n", " "),
                                "clase": clase})
            return True
        win32gui.EnumWindows(cb, None)
        return out

    def cerrar_dialogo(self, hwnd):
        """Cierra una ventana con WM_CLOSE (equivale a la X; no pulsa ningun boton)."""
        win32gui.PostMessage(hwnd, win32con.WM_CLOSE, 0, 0)

    def cancelar(self):
        """ESC ESC a la linea de comandos, aunque COM este rechazando llamadas."""
        texto = "\x1b\x1b"
        cds = _CopyData(1, (len(texto) + 1) * 2, texto)
        res = wintypes.DWORD()
        ctypes.windll.user32.SendMessageTimeoutW(self.hwnd(), win32con.WM_COPYDATA, 0,
                                                 ctypes.byref(cds), 2, 5000, ctypes.byref(res))

    def formulario(self, titulo, poner=None, pulsar=None, volcar=False):
        """Rellena/lee un formulario de AutoRebar por accesibilidad (formulario.ps1)."""
        args = ["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass", "-File",
                os.path.join(SRC_DIR, "formulario.ps1"), "-IdProceso", str(self.pid()), "-Titulo", titulo]
        if poner:
            args += ["-Poner", "\x1f".join("%s=%s" % (k, v) for k, v in poner.items())]
        if pulsar:
            args += ["-Pulsar", pulsar]
        if volcar:
            args += ["-Volcar"]
        r = subprocess.run(args, capture_output=True, text=True, timeout=90, encoding="utf-8", errors="replace")
        lineas = [x for x in r.stdout.splitlines() if x.strip()]
        return {"ok": r.returncode == 0, "codigo": r.returncode, "salida": lineas,
                "error": r.stderr.strip()[:500] or None}

    def esperar_dialogo(self, contiene, segundos=8.0):
        fin = time.time() + segundos
        while time.time() < fin:
            for d in self.dialogos():
                if contiene.lower() in d["titulo"].lower():
                    return d
            time.sleep(0.25)
        return None

    # ------------------------------------------------------------ comandos
    def _log(self):
        d = self.doc()
        previo = _reintentar(lambda: d.GetVariable("LOGFILEMODE"))
        if not previo:
            _reintentar(lambda: d.SetVariable("LOGFILEMODE", 1))
        ruta = _reintentar(lambda: d.GetVariable("LOGFILENAME"))
        return ruta, previo

    @staticmethod
    def _leer_log(ruta, desde):
        try:
            with open(ruta, "r", encoding="mbcs", errors="replace") as f:
                f.seek(desde)
                return [x.rstrip() for x in f.read().splitlines() if x.strip()]
        except OSError:
            return []

    def comando(self, respuestas, espera=None, dialogo_esperado=None):
        """Envia un comando con todas sus respuestas y espera a que AutoCAD quede libre.

        respuestas: lista de textos; cada uno se termina con Enter. El primero es
        el comando (con '_' delante). Un '' es un Enter solo. OJO: un Enter de mas
        repite el ultimo comando, asi que la lista debe ser exacta.
        dialogo_esperado: parte del titulo de un formulario que el comando abre a
        proposito; si aparece se devuelve estado 'dialogo' sin cancelar nada.
        Devuelve estado ('ok', 'dialogo', 'colgado') y la transcripcion del log.
        """
        espera = espera or self.espera_comando
        if not self.inactivo():
            abiertos = self.dialogos()
            raise ErrorAutoCad("AutoCAD no esta libre antes de empezar. Dialogos abiertos: %s"
                               % ([x["titulo"] for x in abiertos] or "ninguno (hay un comando activo)"))
        d = self.doc()
        ruta, previo = self._log()
        desde = os.path.getsize(ruta) if os.path.exists(ruta) else 0
        texto = "".join(str(r) + "\n" for r in respuestas)
        _reintentar(lambda: d.PostCommand(texto))
        estado, dialogo = "colgado", None
        fin = time.time() + espera
        time.sleep(0.4)
        while time.time() < fin:
            ds = self.dialogos()
            if ds:
                dialogo = ds[0]
                estado = "dialogo"
                break
            if self.inactivo():
                time.sleep(0.3)               # que termine de volcar el log
                if self.inactivo():
                    estado = "ok"
                    break
            time.sleep(0.2)
        if estado == "colgado":
            self.cancelar()                    # el comando seguia pidiendo algo
            time.sleep(0.6)
        elif estado == "dialogo" and not (dialogo_esperado and
                                          dialogo_esperado.lower() in dialogo["titulo"].lower()):
            estado = "dialogo_inesperado"
        transcripcion = self._leer_log(ruta, desde)
        if estado in ("ok", "colgado") and not previo:
            try:
                _reintentar(lambda: d.SetVariable("LOGFILEMODE", 0), intentos=8)
            except Exception:
                pass
        res = {"estado": estado, "transcripcion": transcripcion[-40:]}
        if dialogo:
            res["dialogo"] = dialogo
        if any("Unknown command" in x for x in transcripcion):
            res["aviso"] = "AutoCAD recibio respuestas fuera de un comando (Unknown command): revise la secuencia."
            if estado == "ok":
                res["estado"] = "secuencia_incorrecta"
        return res

    # ------------------------------------------------------------ lectura
    def seleccionar_por_xdata(self, aplicacion):
        """Objetos del dibujo que llevan XData de una aplicacion registrada (p. ej. AReb.RebarX)."""
        d = self.doc()
        nombre = "CDCRD_AREB_TMP"
        try:
            d.SelectionSets.Item(nombre).Delete()
        except Exception:
            pass
        ss = d.SelectionSets.Add(nombre)
        try:
            tipos = VARIANT(pythoncom.VT_ARRAY | pythoncom.VT_I2, [1001])
            datos = VARIANT(pythoncom.VT_ARRAY | pythoncom.VT_VARIANT, [aplicacion])
            ss.Select(5, None, None, tipos, datos)       # 5 = acSelectionSetAll
            return [ss.Item(i) for i in range(ss.Count)]
        finally:
            try:
                ss.Delete()
            except Exception:
                pass

    @staticmethod
    def xdata(ent, aplicacion):
        t, v = ent.GetXData(aplicacion)
        return list(v) if v else []
