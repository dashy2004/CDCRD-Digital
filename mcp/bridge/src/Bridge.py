# CSiBridge MCP v0.1.0 - etapa 1: conexion, estado, unidades, abrir/guardar copia,
# lectura de geometria y tablas.
# Estado de las firmas:
#  [H] ProgID CSI.CSiBridge.API.SapObject y conexion CSiBridge1.Helper.GetObject
#      comprobados en vivo (buzon 1753).
#  [P] Firmas de SapModel.* (GetModelFilename, GetPresentUnits, PointObj/FrameObj,
#      DatabaseTables) tomadas del patron SAP2000/SAFE; sin comprobar en CSiBridge
#      27 hasta correr las pruebas vivas. Los tests con COM simulado NO equivalen
#      a verificacion viva.
import logging
import os

import comtypes.client

from comthread import com_call as _com_call
from cargas import obtener_perfil, PERFILES

logger = logging.getLogger('bridge_mcp_server')

UNIDADES = ["kN, m, C", "kN, mm, C", "kgf, m, C", "Ton, m, C", "N, mm, C", "kip, ft, F"]
# [P] eUnits de CSi: 1 lb_in_F ... 4 kip_ft_F, 5 kN_mm_C, 6 kN_m_C, 9 N_mm_C, 10 N_m_C
_UNITS_CODE = {"kN, mm, C": 5, "kN, m, C": 6, "kgf, mm, C": 7, "kgf, m, C": 8,
               "N, mm, C": 9, "N, m, C": 10, "Ton, mm, C": 11, "Ton, m, C": 12}
CARPETA_SEGURA = r"C:\Documentos\AIQ-CSiBridge"


def _ok(**kw):
    return {"ok": True, **kw}


def _err(msg, **kw):
    return {"ok": False, "error": msg, **kw}


class Bridge:
    def __init__(self, auto_start=False, exe_path="", prog_id="", helper_prog_id=""):
        self.auto_start = auto_start
        self.exe_path = exe_path
        self.prog_id = prog_id or "CSI.CSiBridge.API.SapObject"
        self.helper_prog_id = helper_prog_id or "CSiBridge1.Helper"
        self._obj = None
        self._model = None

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

    def desconectar(self):
        """Solo suelta la referencia; NUNCA cierra CSiBridge."""
        self._obj = None
        self._model = None
        return _ok()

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
            m = self._modelo()
            ret = m.SetPresentUnits(_UNITS_CODE[unidades])
            leido = m.GetPresentUnits()
            return _ok(ret=ret, leido=leido, confirmado=(leido == _UNITS_CODE[unidades]))
        except Exception as e:
            return _err(str(e))

    # ---- archivos: solo copias -------------------------------------------
    @_com_call
    def guardar_copia(self, ruta: str):
        """Guarda el modelo abierto como OTRA ruta dentro de la carpeta segura.
        No sobrescribe archivos existentes."""
        ruta = os.path.abspath(ruta)
        if not ruta.lower().startswith(CARPETA_SEGURA.lower() + os.sep):
            return _err("solo se guarda dentro de " + CARPETA_SEGURA)
        if os.path.exists(ruta):
            return _err("el archivo ya existe; no se sobrescribe")
        try:
            ret = self._modelo().File.Save(ruta)
            return _ok(ret=ret, existe=os.path.exists(ruta))
        except Exception as e:
            return _err(str(e))

    @_com_call
    def abrir_modelo(self, ruta: str):
        """Abre un modelo de la carpeta segura (el que este abierto cambia: avisar a Emil)."""
        ruta = os.path.abspath(ruta)
        if not ruta.lower().startswith(CARPETA_SEGURA.lower() + os.sep):
            return _err("solo se abre dentro de " + CARPETA_SEGURA + " (trabaje sobre copia)")
        if not os.path.exists(ruta):
            return _err("no existe el archivo")
        try:
            return _ok(ret=self._modelo().File.OpenFile(ruta))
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
            # [P] orden de retorno: (campos_key, grupo, version, campos, n_registros, datos, ret)
            return _ok(tabla=tabla, bruto=[x for x in r])
        except Exception as e:
            return _err(str(e))

    # ---- cargas vehiculares: solo perfiles (la aplicacion al modelo es etapa 2) ----
    def perfil_carga(self, perfil: str):
        """Devuelve el perfil de carga viva declarado. El nombre es obligatorio."""
        try:
            nombre, p = obtener_perfil(perfil)
            return _ok(perfil=nombre, datos=p)
        except ValueError as e:
            return _err(str(e), perfiles=sorted(PERFILES))
