# CSiBridge MCP v0.2.0 - conexion, estado, unidades, abrir/guardar copia, lectura de
# geometria y tablas. El Bridge Modeler, la carga viva y los resultados (etapa 2) estan
# en modelador.py, carga_viva.py y resultados.py.
# [H] Conexion y lecturas comprobadas en vivo en CSiBridge 27.1.0 el 2026-12-17
#     (docs/pruebas-vivas). Los tests con COM simulado NO equivalen a verificacion viva.
import logging
import os

import comtypes.client

from carga_viva import CargaViva
from cargas import obtener_perfil, PERFILES
from cargas_puente import CargasPuente
from combinaciones import Combinaciones
from comthread import com_call as _com_call
from comun import KN_M_C, ErrorApi, err as _err, igual, llamar, ok as _ok
from diagnostico import Diagnostico
from etapas import Etapas
from foto import Foto
from menu import ExportarPorMenu
from modelador import Modelador
from prefabricado import Prefabricado
from resultados import Resultados
from tendones import Tendones
from turno import ErrorTurno, Turno, _misma_ruta

logger = logging.getLogger('bridge_mcp_server')

UNIDADES = ["kN, m, C", "kN, mm, C", "kgf, m, C", "Ton, m, C", "N, mm, C", "kip, ft, F"]
# [P] eUnits de CSi: 1 lb_in_F ... 4 kip_ft_F, 5 kN_mm_C, 6 kN_m_C, 9 N_mm_C, 10 N_m_C
_UNITS_CODE = {"kN, mm, C": 5, "kN, m, C": 6, "kgf, mm, C": 7, "kgf, m, C": 8,
               "N, mm, C": 9, "N, m, C": 10, "Ton, mm, C": 11, "Ton, m, C": 12}
CARPETA_SEGURA = r"C:\Documentos\AIQ-CSiBridge"
TURNO_REAL = "real"


def _coincide(esperado, actual):
    """Ruta completa si se dio con carpeta; si no, el nombre del archivo sin extension."""
    if os.sep in esperado or "/" in esperado:
        return _misma_ruta(esperado, actual)
    nombre = lambda r: os.path.splitext(os.path.basename(r))[0].lower()      # noqa: E731
    return nombre(esperado) == nombre(actual)


def _en_carpeta(ruta):
    """Dentro de la carpeta segura, resolviendo '..', enlaces y uniones."""
    return os.path.realpath(ruta).lower().startswith(os.path.realpath(CARPETA_SEGURA).lower() + os.sep)


class Bridge(Modelador, Prefabricado, Tendones, Etapas, CargasPuente, Combinaciones, Diagnostico, CargaViva, Resultados,
             Foto, ExportarPorMenu):
    def __init__(self, auto_start=False, exe_path="", prog_id="", helper_prog_id="", turno=TURNO_REAL):
        self.auto_start = auto_start
        self.exe_path = exe_path
        self.prog_id = prog_id or "CSI.CSiBridge.API.SapObject"
        self.helper_prog_id = helper_prog_id or "CSiBridge1.Helper"
        self._obj = None
        self._model = None
        self._pid = None        # PID de la instancia a la que apunta _model
        self.altas = ()         # lo creado por la herramienta en curso (ver comun.herramienta)
        # turno=None es solo para las pruebas con COM simulado: sin turno no hay conexion real.
        self.turno = Turno() if turno == TURNO_REAL else turno

    # ---- conexion -------------------------------------------------------
    @_com_call
    def _modelo(self):
        """La unica puerta a CSiBridge. En CADA llamada comprueba que este proceso tiene el turno, que la
        instancia viva es la del turno (PID y hora de arranque) y que el modelo abierto es el del turno."""
        t = self.turno
        if t is None:
            if self._model is None:
                raise RuntimeError("Bridge sin turno solo sirve con un modelo simulado")
            return self._model
        try:
            unico = t.comprobar_instancia()
        except ErrorTurno:
            self._soltar_referencias()          # apuntaban a una instancia que ya no es la del turno
            raise
        if self._model is None or self._pid != unico.pid:
            self._conectar(unico.pid)
        t.comprobar_modelo(self._model.GetModelFilename(True) or "")
        return self._model

    def _conectar(self, pid):
        """Se engancha a ESA instancia, por PID. Nunca arranca otra."""
        helper = comtypes.client.CreateObject(self.helper_prog_id)
        try:
            obj = helper.GetObjectProcess(self.prog_id, pid)
        except Exception as e:
            # Valido solo porque comprobar_instancia ya exigio que haya una unica instancia.
            logger.warning("GetObjectProcess(%s) fallo (%s); se usa GetObject", pid, e)
            obj = helper.GetObject(self.prog_id)
        if obj is None:
            raise RuntimeError("CSiBridge (PID %s) no responde por la API" % pid)
        self._obj, self._model, self._pid = obj, obj.SapModel, pid

    def _arrancar(self):
        """[sin probar] Arranca CSiBridge solo si auto_start, con el turno tomado y sin ninguna instancia."""
        if self.turno.instancias():
            raise ErrorTurno("ya hay una instancia de CSiBridge: no se arranca otra")
        helper = comtypes.client.CreateObject(self.helper_prog_id)
        self._obj = helper.CreateObject(self.exe_path)
        self._obj.ApplicationStart()
        self._model = self._obj.SapModel

    def _soltar_referencias(self):
        self._obj = self._model = self._pid = None

    def _refijar_modelo(self):
        """Tras abrir o guardar con ESTE servidor, el modelo del turno pasa a ser el que quedo abierto."""
        if self.turno is not None and self._model is not None:
            self.turno.fijar_modelo(self._model.GetModelFilename(True) or "")

    @_com_call
    def desconectar(self):
        """Solo suelta la referencia; NUNCA cierra CSiBridge. No suelta el turno: para eso, soltar_turno."""
        self._soltar_referencias()
        return _ok()

    # ---- turno ------------------------------------------------------------
    def estado_turno(self):
        """Quien tiene CSiBridge, quien espera en la cola y cuantas instancias hay. No necesita turno ni
        toca CSiBridge."""
        if self.turno is None:
            return _err("este servidor corre sin turno (modo de pruebas)")
        try:
            return _ok(**self.turno.estado(), conectado=self._model is not None)
        except Exception as e:
            return _err(str(e))

    @_com_call
    def tomar_turno(self, sesion: str, para: str, minutos_sin_uso: int = 20, modelo_esperado: str = ""):
        """Toma el turno de CSiBridge: obligatorio antes de cualquier otra herramienta, tambien de lectura.
        sesion: titulo o id de quien lo toma. para: que va a hacer. minutos_sin_uso: tras ese tiempo sin
        llamadas el turno caduca solo (1 a 120). modelo_esperado: ruta o nombre del .bdb que debe estar
        abierto; si hay otro, no se toma el turno. Si esta ocupado, responde quien lo tiene y deja a esta
        sesion en la cola: vuelva a llamar para tomarlo cuando quede libre. Llamarla de nuevo con el turno
        ya tomado lo renueva y vuelve a fijar instancia y modelo."""
        t = self.turno
        if t is None:
            return _err("este servidor corre sin turno (modo de pruebas)")
        try:
            r = t.pedir(sesion, para, minutos_sin_uso)
        except (ValueError, ErrorTurno, OSError) as e:
            return _err(str(e))
        if not r["concedido"]:
            return _err(r["mensaje"], ocupante=r["ocupante"], puesto=r["puesto"], cola=r["cola"])
        try:
            return self._fijar_turno(r["mensaje"], modelo_esperado)
        except Exception as e:
            self._soltar_referencias()
            t.soltar()
            return _err("%s No se tomó el turno." % e)

    def _fijar_turno(self, mensaje, modelo_esperado):
        t = self.turno
        vivos = t.instancias()
        if len(vivos) > 1:
            raise ErrorTurno("Hay %d instancias de CSiBridge (PID %s) y solo cabe una; cierre la que sobra (lo decide "
                             "Emil)." % (len(vivos), ", ".join(str(p.pid) for p in vivos)))
        if not vivos and self.auto_start:
            self._arrancar()
            vivos = t.instancias()
            if len(vivos) != 1:
                raise ErrorTurno("tras arrancar CSiBridge hay %d instancias." % len(vivos))
        if not vivos:
            self._soltar_referencias()
            return _ok(turno=t.fijar_instancia(None, None), pid_csibridge=None, modelo=None,
                       aviso="No hay CSiBridge abierto. Ábralo y llame otra vez a tomar_turno; este servidor no "
                             "arranca instancias por su cuenta.")
        unico = vivos[0]
        self._conectar(unico.pid)
        modelo = self._model.GetModelFilename(True) or ""
        if modelo_esperado and not _coincide(modelo_esperado, modelo):
            raise ErrorTurno("Se esperaba el modelo «%s» y el abierto es «%s»." % (modelo_esperado, modelo or "sin guardar"))
        return _ok(turno=t.fijar_instancia(unico, modelo), pid_csibridge=unico.pid, modelo=modelo, mensaje=mensaje)

    @_com_call
    def soltar_turno(self):
        """Suelta el turno de CSiBridge. No cierra el programa ni guarda nada. Llamela al terminar."""
        if self.turno is None:
            return _err("este servidor corre sin turno (modo de pruebas)")
        self._soltar_referencias()
        try:
            return _ok(**self.turno.soltar())
        except Exception as e:
            return _err(str(e))

    # ---- guardas de escritura --------------------------------------------
    def _en_carpeta_segura(self):
        """Modelo abierto, solo si su archivo esta en la carpeta segura."""
        m = self._modelo()
        archivo = m.GetModelFilename(True) or ""
        if not archivo or not _en_carpeta(archivo):
            raise ErrorApi("el modelo abierto no esta en %s; abra o guarde antes una copia" % CARPETA_SEGURA)
        return m

    def _editable(self):
        """Ademas: sin bloquear y en kN, m (las cargas y medidas de las herramientas van en esas unidades)."""
        m = self._en_carpeta_segura()
        if m.GetModelIsLocked():
            raise ErrorApi("el modelo esta bloqueado por un analisis; use desbloquear_modelo")
        if m.GetPresentUnits() != KN_M_C:
            raise ErrorApi("ponga las unidades en 'kN, m, C' con set_units")
        return m

    @staticmethod
    def _ruta_nueva(ruta, extension):
        """Ruta nueva dentro de la carpeta segura, con esa extension; nunca una que ya exista."""
        ruta = os.path.abspath(ruta)
        if not _en_carpeta(ruta):
            raise ValueError("solo se escribe dentro de " + CARPETA_SEGURA)
        if not ruta.lower().endswith(extension):
            raise ValueError("la ruta debe terminar en " + extension)
        if os.path.exists(ruta):
            raise ValueError("el archivo ya existe; no se sobrescribe")
        return ruta

    def _guardar_nuevo(self, ruta):
        """Guarda en una ruta nueva de la carpeta segura; nunca sobrescribe."""
        ruta = os.path.abspath(ruta)
        if not _en_carpeta(ruta):
            raise ValueError("solo se guarda dentro de " + CARPETA_SEGURA)
        if not ruta.lower().endswith(".bdb"):
            raise ValueError("la ruta debe terminar en .bdb")
        if os.path.exists(ruta):
            raise ValueError("el archivo ya existe; no se sobrescribe")
        m = self._modelo()
        try:
            llamar("File.Save", m.File.Save, ruta)
        finally:
            self._refijar_modelo()
        if not os.path.exists(ruta):
            raise ErrorApi("CSiBridge respondio bien pero el archivo no existe: " + ruta)
        return ruta

    # ---- estado / unidades ----------------------------------------------
    @_com_call
    def get_model_info(self):
        """Archivo, version, unidades y si el modelo esta bloqueado."""
        try:
            m = self._modelo()
            ver = m.GetVersion()
            return _ok(archivo=m.GetModelFilename(), version=str(ver[0]),
                       unidades=m.GetPresentUnits(), bloqueado=bool(m.GetModelIsLocked()))
        except Exception as e:
            return _err(str(e))

    @_com_call
    def get_units(self):
        try:
            return _ok(unidades=self._modelo().GetPresentUnits())
        except Exception as e:
            return _err(str(e))

    @_com_call
    def set_units(self, unidades: str):
        """Fija unidades (eUnits); lee de vuelta para confirmar."""
        if unidades not in _UNITS_CODE:
            return _err("unidades no soportadas", opciones=sorted(_UNITS_CODE))
        try:
            m = self._en_carpeta_segura()
            llamar("SetPresentUnits", m.SetPresentUnits, _UNITS_CODE[unidades])
            leido = m.GetPresentUnits()
            igual("unidades", leido, _UNITS_CODE[unidades])
            return _ok(leido=leido, confirmado=True)
        except Exception as e:
            return _err(str(e))

    # ---- archivos: solo copias -------------------------------------------
    @_com_call
    def guardar_copia(self, ruta: str):
        """Guarda el modelo abierto como OTRA ruta dentro de la carpeta segura.
        No sobrescribe archivos existentes."""
        try:
            return _ok(archivo=self._guardar_nuevo(ruta))
        except Exception as e:
            return _err(str(e))

    @_com_call
    def abrir_modelo(self, ruta: str, reemplazar: bool = False):
        """Abre un modelo de la carpeta segura en lugar del que este en pantalla; lo no guardado se pierde.
        Si el modelo en pantalla no es de la carpeta segura, exige reemplazar=True, que solo se usa con el si
        de la persona que lo tiene abierto."""
        ruta = os.path.abspath(ruta)
        if not _en_carpeta(ruta):
            return _err("solo se abre dentro de " + CARPETA_SEGURA + " (trabaje sobre copia)")
        if not os.path.exists(ruta):
            return _err("no existe el archivo")
        try:
            actual = self._modelo().GetModelFilename(True) or ""
            if not reemplazar and not (os.path.isabs(actual) and _en_carpeta(actual)):
                return _err("en pantalla hay un modelo ajeno a la carpeta segura (%s): pida permiso y repita con "
                            "reemplazar=True" % (actual or "sin guardar"))
            m = self._modelo()
            try:
                llamar("File.OpenFile", m.File.OpenFile, ruta)
            finally:
                self._refijar_modelo()
            return _ok(archivo=ruta)
        except Exception as e:
            return _err(str(e))

    # ---- lectura de geometria --------------------------------------------
    @_com_call
    def get_points(self):
        """Nudos con coordenadas (unidades actuales)."""
        try:
            m = self._modelo()
            n, nombres, _ = m.PointObj.GetNameList()
            pts = []
            for nm in nombres or []:
                x, y, z, _r = m.PointObj.GetCoordCartesian(nm)
                pts.append({"nombre": nm, "x": x, "y": y, "z": z})
            return _ok(n=n, puntos=pts)
        except Exception as e:
            return _err(str(e))

    @_com_call
    def get_frames(self):
        """Elementos frame con sus dos nudos y seccion."""
        try:
            m = self._modelo()
            n, nombres, _ = m.FrameObj.GetNameList()
            fr = []
            for nm in nombres or []:
                p1, p2, _r = m.FrameObj.GetPoints(nm)
                sec = m.FrameObj.GetSection(nm)[0]
                fr.append({"nombre": nm, "p1": p1, "p2": p2, "seccion": sec})
            return _ok(n=n, frames=fr)
        except Exception as e:
            return _err(str(e))

    # ---- tablas ------------------------------------------------------------
    @_com_call
    def list_tables(self):
        try:
            r = self._modelo().DatabaseTables.GetAvailableTables()
            return _ok(tablas=list(r[2]) if len(r) > 2 else r)
        except Exception as e:
            return _err(str(e))

    @_com_call
    def get_table_data(self, tabla: str):
        """Lee una tabla de la base de datos (campos y filas planas)."""
        try:
            r = self._modelo().DatabaseTables.GetTableForDisplayArray(tabla, [], "All")
            # [H] orden de retorno: (campos_key, version, campos, n_registros, datos, ret)
            return _ok(tabla=tabla, bruto=[x for x in r])
        except Exception as e:
            return _err(str(e))

    # ---- cargas vehiculares: perfil declarado (se aplica en carga_viva.py) ----
    def perfil_carga(self, perfil: str):
        """Devuelve el perfil de carga viva declarado. El nombre es obligatorio."""
        try:
            nombre, p = obtener_perfil(perfil)
            return _ok(perfil=nombre, datos=p)
        except ValueError as e:
            return _err(str(e), perfiles=sorted(PERFILES))
