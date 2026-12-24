"""Modelo simulado para la foto (puente.json): responde con las FORMAS vistas en vivo el 2026-12-24 en CSiBridge
27.1.0 (viga I postensada de una luz). Los valores son inventados y pequenos: tres vigas, dos tendones.

Cada metodo se busca por su ruta ("BridgeModeler_1.LayoutLine.GetGeneralData"). Una ruta sin simular falla con
AssertionError, que el extractor anota en no_leido: una prueba que compara no_leido lo detecta.
"""
from __future__ import annotations

from typing import Any, Callable

PUENTE, EJE, TABLERO, VIGA = "PTE", "EJE", "TAB", "VIGA-160"
RUMBO = "N900000E"
MATERIALES = {"H-VIGA": 2, "H-LOSA": 2, "TORON": 7, "ARMADURA": 6}
CASOS = {"DEAD": (1, 0, 4), "ETAPAS": (2, 2, 4), "VIVA": (9, 0, 4), "MODAL": (3, 1, 1)}     # tipo, subtipo, estado
CORTES = [(2, 0.0), (1, 15.0), (2, 15.0), (1, 30.0)]                                      # lado, estacion
VIGAS = 3
TABLAS = {
    "Frame Section Properties 01 - General": (
        ("SectionName", "Shape", "S33Top", "S33Bot"),
        [("BRD1", "Bridge Section", "7.3", "4.9"), (VIGA, "PC Conc I Girder", "0.25", "0.22")]),
    "Frame Section Properties 06 - Polygon Data": (
        ("SectionName", "Polygon", "Point", "X", "Y", "Opening", "Material"),
        [("BRD1", "1", "1", "0", "1.8", "No", "H-LOSA"), ("BRD1", "1", "2", "7.5", "1.8", "", ""),
         ("BRD1", "1", "3", "7.5", "1.6", "", ""), ("BRD1", "1", "4", "0", "1.6", "", ""),
         ("BRD1", "2", "1", "0.75", "1.6", "No", "H-VIGA"), ("BRD1", "2", "2", "1.75", "1.6", "", ""),
         ("BRD1", "2", "3", "1.25", "0", "", "")]),
    "Bridge Section Definitions 09 - PCC I Girders 1 - General": (
        ("Section", "RefPtOffX", "RefPtOffY"), [(TABLERO, "0", "0")]),
    "Bridge Object Definitions 06 - Abutments": (
        ("BridgeObj", "Location", "BearingDir"), [(PUENTE, "Start", "Default"), (PUENTE, "End", "Default")]),
    "Tabla Rota": (("A",), []),
}


class Ruta:
    """m.A.B.Metodo(args) -> modelo.llamar('A.B.Metodo', args)."""

    def __init__(self, modelo: "ModeloFoto", ruta: str):
        self.__dict__.update(_modelo=modelo, _ruta=ruta)

    def __getattr__(self, nombre: str) -> "Ruta":
        return Ruta(self._modelo, "%s.%s" % (self._ruta, nombre))

    def __call__(self, *args: Any) -> Any:
        return self._modelo.llamar(self._ruta, args)


class ModeloFoto:
    """SapModel simulado. fallas: rutas que devuelven codigo 1; pila=True anade una segunda luz con su pila."""

    def __init__(self, archivo: str, pila: bool = False):
        self.archivo, self.bloqueado, self.unidades, self.pila = archivo, True, 6, pila
        self.fallas: set[str] = set()
        self.viga_b = [1.0, 0.6, 0.4, 0.0]
        self.combos: dict[str, list] = {}
        self.caso = self.combo = None
        self.opcion_pasos, self.opcion_combo = 1, 1
        self.llamadas: list[str] = []
        self.r = self._respuestas()

    def __getattr__(self, nombre: str) -> Ruta:
        if nombre.startswith("__"):
            raise AttributeError(nombre)
        return Ruta(self, nombre)

    def llamar(self, ruta: str, args: tuple) -> Any:
        self.llamadas.append(ruta)
        if ruta in self.fallas:
            return [1]
        if ruta not in self.r:
            raise AssertionError("metodo sin simular: " + ruta)
        return self.r[ruta](*args)

    # ---- datos --------------------------------------------------------------
    @property
    def luces(self) -> list:
        return [("LUZ-1", 30.0), ("LUZ-2", 60.0)] if self.pila else [("LUZ-1", 30.0)]

    def _perfil(self, y: float) -> list:
        return [3, (0.0, 15.0, 30.0), (y, y, y), (-0.8, -1.7, -0.8), (0.0, 15.03, 30.06), 0]

    def _paso(self) -> list:
        """(tipos de paso, numeros, factor de cada fila) segun el caso seleccionado."""
        nombre = self.caso or self.combo
        if nombre == "ETAPAS":
            return [("Step", "Step"), (1.0, 2.0), (1.0, 2.0)]
        if nombre == "VIVA":
            return [("Max", "Min"), (0.0, 0.0), (3.0, -1.0)]
        return [(None,), (0.0,), (1.0,)]

    def _fuerzas(self, por_viga: bool) -> list:
        tipos, numeros, factores = self._paso()
        n, escala = len(tipos), 1.0 if por_viga else float(VIGAS)
        col = lambda base: tuple(base * f * escala for f in factores)          # noqa: E731
        return [n, (self.caso,) * n, tipos, numeros, col(-10.0), col(5.0), col(0.0), col(0.0), col(0.0), col(100.0), 0]

    def _tension(self) -> list:
        tipos, numeros, factores = self._paso()
        return [len(tipos), (self.caso,) * len(tipos), tipos, numeros, tuple(1000.0 * f for f in factores), 0]

    def _tabla(self, clave: str, _campos: Any, _grupo: str) -> list:
        campos, filas = TABLAS[clave]
        return [(), 1, campos, len(filas), tuple(x for f in filas for x in f), 0 if clave != "Tabla Rota" else 1]

    def _seleccionar(self, caso: str, _si: bool) -> int:
        self.caso, self.combo = caso, None
        return 0

    def _seleccionar_combo(self, combo: str, _si: bool) -> int:
        self.caso, self.combo = None, combo
        return 0

    def _fijar(self, atributo: str) -> Callable:
        return lambda valor: setattr(self, atributo, valor) or 0

    def _respuestas(self) -> dict:
        bo, bm, ta = "BridgeModeler_1.BridgeObject.", "BridgeModeler_1.", "BridgeModeler_1.BridgeObject.PrestressTendonAssign."
        pi, res, sup = bm + "DeckSection.PrecastConcreteIGirder.", "Results.", "BridgeAdvancedSuper."
        nombres = lambda lista: [len(lista), tuple(lista) or (None,), 0]                        # noqa: E731
        apoyo = lambda prop: [1, prop, "None", -1.8, 0.0, 0, 0.0, 0.0, 0]                       # noqa: E731
        return {
            "GetPresentUnits": lambda: self.unidades, "GetModelFilename": lambda *_: self.archivo,
            "GetModelIsLocked": lambda: self.bloqueado, "GetVersion": lambda: ["27.1.0", 27.1, 0],
            "GetProgramInfo": lambda: ["CSiBridge", "27.1.0", "Advanced with Rating", 0],
            bo + "GetNameList": lambda: nombres([PUENTE]), bo + "GetLayoutLine": lambda p: [EJE, 0],
            bo + "GetBridgeObjectsWithPendingChanges": lambda: [0, (None,), 0],
            bo + "GetSpanLayout": lambda p: [0.0, tuple(n for n, _ in self.luces), tuple(f for _, f in self.luces),
                                             (30.0,) * len(self.luces), 0],
            bo + "GetDeckSectionAssigns": lambda p: [tuple(n for n, _ in self.luces), (TABLERO,) * len(self.luces),
                                                     (False,) * len(self.luces), 0],
            bm + "LayoutLine.GetGeneralData": lambda n: ["GLOBAL", 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, RUMBO, 0.0,
                                                         self.luces[-1][1], 0],
            bm + "LayoutLine.GetHorizontalLayoutData": lambda n: [
                2, (1, 2), ("Initial Station and Bearing", "Straight at Previous Bearing to End"),
                (0.0, self.luces[-1][1]), (0.0, 0.0), (RUMBO, RUMBO), 0],
            bm + "LayoutLine.GetVerticalLayoutData": lambda n: [
                2, (1, 2), ("Initial", "Constant"), (0.0, self.luces[-1][1]), (0.0, 0.0), "GLOBAL", (0.0, 0.0), (0.0, 0.0), 0],
            bo + "SuperelevationAssign.GetOption": lambda p: [0, 0],
            bo + "SuperelevationAssign.GetConstant": lambda p: [0.0, 0],
            "PropMaterial.GetNameList": lambda: nombres(list(MATERIALES)),
            "PropMaterial.GetMaterial": lambda n: [MATERIALES[n], 255, "", "", 0],
            "PropMaterial.GetMPIsotropic": lambda n, *_: [0.0, 0.0, 0.0, 0.0, 1] if n == "ARMADURA" else [30e6, 0.2, 1e-5, 12.5e6, 0],
            "PropMaterial.GetWeightAndMass": lambda n, *_: [0.0 if n == "TORON" else 24.0, 2.4, 0],
            "PropMaterial.GetOConcrete_1": lambda n: [35000.0, False, 0.0, 2, 2, 0.002, 0.005, -0.1, 0.0, 0.0, 0],
            "PropMaterial.GetOTendon_1": lambda n: [1690000.0, 1860000.0, 2, 1, -0.1, 0],
            "PropMaterial.GetORebar_1": lambda n: [420000.0, 620000.0, 460000.0, 680000.0, 2, 2, 0.01, 0.09, -0.1, False, 0],
            bm + "DeckSection.GetNameList": lambda: [1, (TABLERO,), (11,), 0],
            pi + "GetGeneralData": lambda n: ["H-LOSA", VIGAS - 2, 7.5, 1, 0],
            pi + "GetSlabThicknessData": lambda n: [0.2, True, (0.0,) * 10, 0],
            pi + "GetGirderSectionProperties": lambda n: [True, (VIGA,) * 10, 0],
            pi + "GetGirderSpacingData": lambda n: [True, (2.5,) * 9, 0],
            pi + "GetLeftOverhangDimensions": lambda n: [1.25, 0.6, 0.2, 0],
            pi + "GetRightOverhangDimensions": lambda n: [1.25, 0.6, 0.2, 0],
            "PropFrame.GetPrecastI_1": lambda n: ["", "H-VIGA", tuple(self.viga_b), (1.6, 0.12, 0.0, 0.08, 0.2, 0.2, 0.0),
                                                  (0.2, 0.2), 0.0, 255, "", "", 0],
            "PropFrame.GetSectProps": lambda n: [0.568, 0.3, 0.4, 0.008, 0.014, 0.19, 0.05, 0.22, 0.1, 0.3, 0.16, 0.58, 0],
            "PropFrame.GetRectangle": lambda n: ["", "H-VIGA", 1.2, 1.5, 255, "", "", 0] if n == "CABEZAL" else [1],
            "PropFrame.GetCircle": lambda n: ["", "H-VIGA", 1.0, 255, "", "", 0] if n == "COLUMNA" else [1],
            "DatabaseTables.GetTableForDisplayArray": self._tabla,
            "DatabaseTables.GetAllTables": lambda: [
                4, ("Frame Section Properties 01 - General", "Tabla Rota", "Joint Reactions", "Tabla Vacia"),
                ("Secciones", "Rota", "Reacciones", "Vacia"), (1, 1, 0, 1), (False, False, False, True), 0],
            bm + "Bearing.GetNameList": lambda: [2, ("AP-FIJO", "AP-MOVIL"), (2, 2), 0],
            bm + "Bearing.GetBearingUser": lambda n: [(2, 2, 2 if n == "AP-FIJO" else 1, 1, 1, 1), (0.0,) * 6, 0],
            bo + "AbutmentAssign.GetSubstructureAssignment": lambda p, lado: [1, "ESTRIBO", -1.9, 0.0, 0],
            bo + "AbutmentAssign.GetBearingAssignment": lambda p, lado: apoyo("AP-FIJO" if lado == 1 else "AP-MOVIL"),
            bo + "BentAssign.GetBentAssignment": lambda p, luz: ["PILA", "Default", 0],
            bo + "BentAssign.GetBentLocation": lambda p, luz: [-1.9, 0.0, 0],
            bo + "BentAssign.GetBearingAssignment": lambda p, luz, lado: apoyo("AP-MOVIL"),
            bm + "Bent.GetGeneralData": lambda n: ["CABEZAL", 6.0, 1, 2, "Fixed", 0, 0],
            bm + "Bent.GetColumnData": lambda n: [("COLUMNA", "COLUMNA"), (1.5, 4.5), (8.0, 8.0), (0.0, 0.0), ("Fixed", "Fixed"), 0],
            bo + "DiaphragmAssign.GetAllDiaphragms": lambda p: [1, ("LUZ-1",), (15.0,), ("DIA",), (0,), (0,), ("Default",), (0,), 0],
            bm + "Diaphragm.GetSolid": lambda n: [0.25, 1.0, True, "", True, 0],
            ta + "Count": lambda p: [2, ("T1", "T2"), 0],
            ta + "GetGeneralParameters": lambda p, t: [int(t[1]), 2, 0],
            ta + "GetTendonParameters": lambda p, t: [1, "TORON", 0.0014, 1.0, 0],
            ta + "GetTabulatedTendonProfile": lambda p, t: self._perfil(2.5 if t == "T1" else 0.0),
            ta + "GetTendonLossParameters": lambda p, t: [0.2, 0.0007, 0.006, 0.0, 0.0, 0.0, 0.0, 0],
            ta + "GetTendonLoad": lambda p, t: ["PRETENSADO", 1, 1395000.0, 0],
            ta + "GetVerticalLayout": lambda p, t: [4, (1, 5, 4, 2), (1, 2, 2, 2), (0.0, 15.0, 30.0, 30.0),
                                                    (-0.7, -1.6, -0.7, -0.7), (0.0,) * 4, 0],
            "LoadPatterns.GetNameList": lambda: nombres(["DEAD", "PRETENSADO", "CARPETA"]),
            "LoadPatterns.GetLoadType": lambda n: [{"DEAD": 1, "PRETENSADO": 34}.get(n, 40), 0],
            "LoadPatterns.GetSelfWTMultiplier": lambda n: [1.0 if n == "DEAD" else 0.0, 0],
            bo + "LoadAssignArea.GetAssigns": lambda p: [2, ("CARPETA", "CARPETA"), ("CARPETA", "<TAB>DW1"), (0.0, 0.0),
                                                         (30.0, 30.0), ("None",) * 2, ("None",) * 2, (False, True), 0],
            bo + "LoadAssignLine.GetAssigns": lambda p: [1, ("CARPETA",), ("BARANDA",), (0.0,), (30.0,), ("None",), (False,), 0],
            bm + "LoadDistribution.Area.GetLoadDistribution": lambda n: [1, "GLOBAL", 10, 1.5, 1.5, 1, 0.5, 2, 0.5, 0],
            bm + "LoadDistribution.Line.GetLoadDistribution": lambda n: [1, "GLOBAL", 10, 6.0, 1, 0.3, 0],
            bm + "Lane.GetNameList": lambda: [2, ("C1", "C2"), (1, 1), 0],
            bm + "Vehicle.GetNameList": lambda: nombres(["CAMION"]),
            bm + "Vehicle.GetVerticalLoads": lambda n: [1.0, 1.0, 3, (1, 3, 2), (0.0, 4.3, 0.0), (0.0, 0.0, 0.0), (9.3,) * 3,
                                                        (1,) * 3, (3.0,) * 3, (35.0, 145.0, 0.0), (2,) * 3, (1.8,) * 3, 0],
            "LoadCases.GetNameList": lambda: nombres(list(CASOS)),
            "LoadCases.GetTypeOAPI_1": lambda c: [*CASOS[c][:2], 1, 0, 0, 0],
            "LoadCases.StaticNonlinearStaged.GetStageDefinitions_2": lambda c: [
                2, (0.0, 0.0), (True, True), ("E1-VIGA", "E2-LOSA"), ("", ""), 0],
            "LoadCases.StaticNonlinearStaged.GetStageData_2": lambda c, i: (
                [1, 2, (1, 3), ("Group", "Group"), ("<PTE>VIGAS",) * 2, (0.0, 0.0), (None, "Load"), (None, "DEAD"), (0.0, 1.0), 0]
                if i == 1 else [2, 1, (4,), ("Group",), ("<PTE>LOSA",), (0.0,), ("Load",), ("CARPETA",), (1.0,), 0]),
            "Analyze.GetCaseStatus": lambda: [len(CASOS), tuple(CASOS), tuple(v[2] for v in CASOS.values()), 0],
            "RespCombo.GetNameList": lambda: nombres(list(self.combos)),
            "RespCombo.GetTypeOAPI": lambda n: [0, 0],
            "RespCombo.GetCaseList": lambda n: [len(self.combos[n]), (0,) * len(self.combos[n]),
                                                tuple(c for c, _ in self.combos[n]), tuple(f for _, f in self.combos[n]), 0],
            res + "Setup.DeselectAllCasesAndCombosForOutput": lambda: 0,
            res + "Setup.SetCaseSelectedForOutput": self._seleccionar,
            res + "Setup.SetComboSelectedForOutput": self._seleccionar_combo,
            res + "Setup.SetOptionNLStatic": self._fijar("opcion_pasos"),
            res + "Setup.GetOptionNLStatic": lambda: [self.opcion_pasos, 0],
            res + "Setup.SetOptionMultiValuedCombo": self._fijar("opcion_combo"),
            res + "Setup.GetOptionMultiValuedCombo": lambda: [self.opcion_combo, 0],
            res + "BaseReact": lambda: (lambda t, n, f: [len(t), (self.caso,) * len(t), t, n, (0.0,) * len(t), (0.0,) * len(t),
                                                         tuple(3000.0 * x for x in f), (0.0,) * len(t), (0.0,) * len(t),
                                                         (0.0,) * len(t), 0.0, 0.0, 0.0, 0])(*self._paso()),
            res + "BridgeSuperCutForces": lambda p, i, *_: self._fuerzas(False),
            res + "BASPrecastCompResult.BridgeSuperCutForcesGirder": lambda p, i, g, *_: self._fuerzas(True),
            res + "BASPrecastCompResult.BridgeSuperCutLongitStressGirder": lambda *_: self._tension(),
            sup + "CountSuperCut": lambda p: [len(CORTES), 0],
            sup + "GetSuperCutLocation": lambda p, i: [*CORTES[i], 5.0, 1.0, 0.0, 0.0, 0.0, 0],
            sup + "BASPrecastComp.GetSuperCutSectionValues": lambda p, corte, item: [float(VIGAS), 0],
            sup + "BASPrecastComp.CountSuperCutStressPointGirder": lambda p, corte, g, parte: [1, 0],
            sup + "BASPrecastComp.GetSuperCutStressPointGirder_1": lambda p, corte, g, parte, i: [
                1.25 + 2.5 * g, 0.0 if parte == 1 else 1.8, "H-VIGA" if parte == 1 else "H-LOSA", 0,
                "BOTTOM" if parte == 1 else "TOP", 0],
        }
