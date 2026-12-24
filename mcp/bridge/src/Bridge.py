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
from modelador import Modelador
from prefabricado import Prefabricado
from resultados import Resultados
from tendones import Tendones

logger = logging.getLogger('bridge_mcp_server')

UNIDADES = ["kN, m, C", "kN, mm, C", "kgf, m, C", "Ton, m, C", "N, mm, C", "kip, ft, F"]
# [P] eUnits de CSi: 1 lb_in_F ... 4 kip_ft_F, 5 kN_mm_C, 6 kN_m_C, 9 N_mm_C, 10 N_m_C
_UNITS_CODE = {"kN, mm, C": 5, "kN, m, C": 6, "kgf, mm, C": 7, "kgf, m, C": 8,
               "N, mm, C": 9, "N, m, C": 10, "Ton, mm, C": 11, "Ton, m, C": 12}
CARPETA_SEGURA = r"C:\Documentos\AIQ-CSiBridge"


def _en_carpeta(ruta):
    """Dentro de la carpeta segura, resolviendo '..', enlaces y uniones."""
    return os.path.realpath(ruta).lower().startswith(os.path.realpath(CARPETA_SEGURA).lower() + os.sep)


class Bridge(Modelador, Prefabricado, Tendones, Etapas, CargasPuente, Combinaciones, Diagnostico, CargaViva, Resultados):
    def __init__(self, auto_start=False, exe_path="", prog_id="", helper_prog_id=""):
        self.auto_start = auto_start
        self.exe_path = exe_path
        self.prog_id = prog_id or "CSI.CSiBridge.API.SapObject"
        self.helper_prog_id = helper_prog_id or "CSiBridge1.Helper"
        self._obj = None
        self._model = None
        self.altas = ()         # lo creado por la herramienta en curso (ver comun.herramienta)

    # ---- conexion -------------------------------------------------------
    @_com_call
    def _modelo(self):
        if self._model is not None:
            return self._model
        helper = comtypes.client.CreateObject(self.helper_prog_id)
        # Solo se conecta a la instancia que Emil ya dejo abierta; no arranca otra
        # salvo auto_start (ApplicationStart se colgo antes, buzon 1752/1753).
        try:
            self._obj = helper.GetObject(self.prog_id)
        except Exception as e:
            if not self.auto_start:
                raise RuntimeError("No hay CSiBridge abierto y auto_start=false: %s" % e)
            self._obj = helper.CreateObject(self.exe_path)
            self._obj.ApplicationStart()
        self._model = self._obj.SapModel
        return self._model

    @_com_call
    def desconectar(self):
        """Solo suelta la referencia; NUNCA cierra CSiBridge."""
        self._obj = None
        self._model = None
        return _ok()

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

    def _guardar_nuevo(self, ruta):
        """Guarda en una ruta nueva de la carpeta segura; nunca sobrescribe."""
        ruta = os.path.abspath(ruta)
        if not _en_carpeta(ruta):
            raise ValueError("solo se guarda dentro de " + CARPETA_SEGURA)
        if not ruta.lower().endswith(".bdb"):
            raise ValueError("la ruta debe terminar en .bdb")
        if os.path.exists(ruta):
            raise ValueError("el archivo ya existe; no se sobrescribe")
        llamar("File.Save", self._modelo().File.Save, ruta)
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
            llamar("File.OpenFile", self._modelo().File.OpenFile, ruta)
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
