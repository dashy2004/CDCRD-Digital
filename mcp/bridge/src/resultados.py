"""Analisis sobre un archivo nuevo y lectura de resultados. kN, m.

RunAnalysis guarda el modelo en disco, por eso analizar exige una ruta nueva en la carpeta segura.
"""
from __future__ import annotations

from comun import ErrorApi, err, herramienta, igual, llamar, ok

CASO_MOVIL = 9              # eLoadCaseType.MovingLoad
CASO_TERMINADO = 4
RESPUESTA_TOTAL = 1         # ResponseType de BridgeSuperCutForces: sin documentar; comprobado por estatica
LADOS = {1: "antes", 2: "despues"}


class Resultados:
    """Mixin de Bridge: usa _modelo(), _editable() y _guardar_nuevo()."""

    @herramienta
    def analizar(self, ruta: str, casos: list[str]) -> dict:
        """Guarda el modelo abierto en una ruta NUEVA dentro de la carpeta segura y analiza solo esos casos.
        Los resultados quedan en ese archivo y el modelo queda bloqueado."""
        m, casos = self._editable(), list(casos)
        definidos = self._nombres(m.LoadCases)
        faltan = sorted(set(casos) - set(definidos))
        if not casos or faltan:
            raise ValueError("casos sin definir: %s; disponibles: %s" % (", ".join(faltan) or "(ninguno pedido)",
                                                                         ", ".join(definidos)))
        pendientes = self._pendientes(m.BridgeModeler_1.BridgeObject)
        if pendientes:
            raise ErrorApi("puentes sin actualizar: %s; use actualizar_puente" % ", ".join(pendientes))
        ruta = self._guardar_nuevo(ruta)
        llamar("SetRunCaseFlag", m.Analyze.SetRunCaseFlag, "", False, True)
        for c in casos:
            llamar("SetRunCaseFlag " + c, m.Analyze.SetRunCaseFlag, c, True, False)
        llamar("RunAnalysis", m.Analyze.RunAnalysis)
        estados = self._estados(m)
        malos = [c for c in casos if estados.get(c) != CASO_TERMINADO]
        if malos:
            return err("casos que no terminaron: " + ", ".join(malos), estados=estados, archivo=ruta)
        return ok(archivo=ruta, casos=casos)

    @herramienta
    def desbloquear_modelo(self) -> dict:
        """Desbloquea el modelo para editarlo. BORRA los resultados del analisis del archivo abierto."""
        m = self._en_carpeta_segura()
        llamar("SetModelIsLocked", m.SetModelIsLocked, False)
        igual("bloqueado", bool(m.GetModelIsLocked()), False)
        return ok(bloqueado=False)

    @staticmethod
    def _estados(m) -> dict:
        _n, casos, estados = llamar("GetCaseStatus", m.Analyze.GetCaseStatus)
        return dict(zip(casos or (), estados or ()))

    def _seleccionar(self, caso: str):
        m = self._en_carpeta_segura()          # elegir el caso de salida cambia el modelo abierto
        if self._estados(m).get(caso) != CASO_TERMINADO:
            raise ErrorApi("el caso '%s' no existe o no esta analizado" % caso)
        llamar("DeselectAll", m.Results.Setup.DeselectAllCasesAndCombosForOutput)
        llamar("SetCaseSelectedForOutput", m.Results.Setup.SetCaseSelectedForOutput, caso, True)
        return m

    @herramienta
    def leer_reaccion_base(self, caso: str) -> dict:
        """Reaccion total en la base. No vale para casos de carga movil: CSiBridge devuelve 0 sin avisar."""
        m = self._seleccionar(caso)
        if llamar("GetTypeOAPI_1", m.LoadCases.GetTypeOAPI_1, caso)[0] == CASO_MOVIL:
            raise ValueError("CSiBridge no da reaccion de base en casos de carga movil (devuelve 0); "
                             "use leer_fuerzas_tablero")
        r = llamar("BaseReact", m.Results.BaseReact)
        if not r[0]:
            raise ErrorApi("BaseReact no devolvio filas para '%s'" % caso)
        filas = [dict(zip(("tipo", "paso", "FX", "FY", "FZ", "MX", "MY", "MZ"), f)) for f in zip(*r[2:10])]
        return ok(caso=caso, filas=filas, unidades=m.GetPresentUnits())

    @herramienta
    def leer_fuerzas_tablero(self, puente: str, caso: str) -> dict:
        """Cortante V2 y momento M3 (maximo y minimo) de todo el tablero en cada corte del objeto de puente.
        M3 positivo tracciona el fondo de la viga."""
        m = self._seleccionar(caso)
        n = llamar("CountSuperCut", m.BridgeAdvancedSuper.CountSuperCut, puente)[0]
        if not n:
            raise ErrorApi("'%s' no tiene cortes; actualice el puente y analice" % puente)
        cortes = []
        for i in range(n):
            u = llamar("GetSuperCutLocation", m.BridgeAdvancedSuper.GetSuperCutLocation, puente, i)
            r = llamar("BridgeSuperCutForces", m.Results.BridgeSuperCutForces, puente, i,
                       True, True, True, True, True, True, RESPUESTA_TOTAL)
            if not r[0]:
                raise ErrorApi("sin resultados en el corte %d" % i)
            cortes.append({"estacion": round(u[1], 6), "lado": LADOS.get(u[0], u[0]), "V_max": max(r[5]),
                           "V_min": min(r[5]), "M_max": max(r[9]), "M_min": min(r[9])})
        return ok(puente=puente, caso=caso, cortes=cortes, unidades=m.GetPresentUnits())
