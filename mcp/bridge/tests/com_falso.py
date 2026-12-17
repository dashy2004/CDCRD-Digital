"""SapModel simulado con memoria: lo que se escribe con SetX se lee con GetX.

Copia solo las formas de respuesta vistas en vivo (docs/pruebas-vivas). Sirve para probar la logica de las
herramientas, no el comportamiento de CSiBridge. fallas = {"Metodo": codigo}; altera = {"Metodo": funcion};
no_guarda = {"SetX"}: devuelve 0 y guarda otra cosa, como hizo CSiBridge con los factores del vehiculo.
"""
from __future__ import annotations

import threading
from types import SimpleNamespace

CLAVES = {"SubstructureAssignment": 2, "BentAssignment": 2, "BentLocation": 2, "LanesLoaded": 2}


def distinto(v):
    """Mismo tipo y tamano, otro valor."""
    if isinstance(v, (list, tuple)):
        return [distinto(x) for x in v]
    return (not v) if isinstance(v, bool) else v + "-X" if isinstance(v, str) else v + 1


class Objeto:
    """Coleccion o asignacion generica. claves_apoyo: argumentos que identifican un BearingAssignment."""

    def __init__(self, mundo, claves_apoyo: int = 2, **hijos):
        self.__dict__.update(mundo=mundo, claves=claves_apoyo, nombres=[], datos={}, **hijos)

    def GetNameList(self, *_):
        return [len(self.nombres), tuple(self.nombres) or (None,), 0]

    def __getattr__(self, metodo):
        if metodo.startswith("__"):
            raise AttributeError(metodo)
        return lambda *args: self._llamar(metodo, args)

    def _llamar(self, metodo, args):
        self.mundo.llamadas.append((metodo, args))
        self.mundo.hilos.add(threading.get_ident())
        if metodo in self.mundo.fallas:
            return [self.mundo.fallas[metodo]] if metodo.startswith("Get") else self.mundo.fallas[metodo]
        tema = metodo[3:]
        if metodo.startswith("AddNew"):
            self.nombres.append(args[0])
            return [args[0], 0]
        if metodo.startswith("Set"):
            n = self.claves if tema == "BearingAssignment" else CLAVES.get(tema, 1)
            self.datos[(tema, *args[:n])] = distinto(args[n:]) if metodo in self.mundo.no_guarda else list(args[n:])
            return 0
        if metodo.startswith("Get"):
            n = self.claves if tema == "BearingAssignment" else CLAVES.get(tema, 1)
            salida = self.datos.get((tema, *args[:n]))
            salida = [1] if salida is None else [*salida, 0]
            return self.mundo.altera.get(metodo, lambda s: s)(salida)
        raise AssertionError("metodo sin simular: " + metodo)


class Secciones(Objeto):
    """PropFrame: las propiedades salen de las medidas guardadas, como en CSiBridge."""

    def GetNameList(self, *_):
        nombres = [k[1] for k in self.datos if k[0] == "PrecastI_1"]
        return [len(nombres), tuple(nombres) or (None,), 0]

    def GetPrecastI_1(self, nombre):
        return self.mundo.altera.get("GetPrecastI_1", lambda s: s)(["", *self.datos[("PrecastI_1", nombre)], 0])

    def GetSectProps(self, nombre):
        from prefabricado import propiedades_viga_i
        _mat, b, d, t = self.datos[("PrecastI_1", nombre)][:4]
        p = propiedades_viga_i(d[0], b[0], d[1], d[3], t[0], b[1], d[5], d[4])
        salida = [p["area"], 0.0, 0.0, 0.0, 0.0, p["inercia"], 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0]
        return self.mundo.altera.get("GetSectProps", lambda s: s)(salida)


class Eje(Objeto):
    def GetGeneralData(self, nombre):
        x, y, z = self.datos[("GeneralData", nombre)][1:4]
        fin = self.datos[("HorizontalLayoutData", nombre)][2][-1]
        return ["GLOBAL", x, y, z, 0.0, 0.0, 0.0, 0.0, "N900000E", 0.0, fin, 0]


class Tableros(Objeto):
    aviso = ""

    def CheckParametricDeckSection(self, _nombre):
        return [self.aviso, 1 if self.aviso else 0]


class Diafragmas(Objeto):
    def AddNew(self, puente, luz, distancia, *_):
        if "DiaphragmAssign" not in self.mundo.no_guarda:
            self.nombres.append((luz, distancia))
        return ["", self.mundo.fallas.get("DiaphragmAssign", 0)]

    def Count(self, _puente):
        return [len(self.nombres), tuple(n[0] for n in self.nombres), tuple(n[1] for n in self.nombres), 0]


class Puentes(Objeto):
    def GetSpanLayout(self, nombre):
        inicio, luces, largos = self.datos[("SpanLayoutByLength", nombre)]
        return [inicio, tuple(luces), tuple(inicio + sum(largos[:i + 1]) for i in range(len(largos))), tuple(largos), 0]

    def Update(self, *args):
        self.mundo.llamadas.append(("Update", args))
        self.mundo.pendientes = []
        return self.mundo.fallas.get("Update", 0)

    def GetBridgeObjectsWithPendingChanges(self):
        p = self.mundo.pendientes
        return [len(p), tuple(p) or (None,), 0]


class Mundo:
    """SapModel simulado."""

    def __init__(self, archivo: str):
        self.archivo, self.bloqueado, self.unidades = archivo, False, 6
        self.llamadas, self.fallas, self.altera, self.pendientes, self.estados = [], {}, {}, [], {}
        self.no_guarda, self.hilos, self.n_areas = set(), set(), 7
        self.cortes, self.fuerzas, self.base, self.casos_moviles = [], {}, [], set()
        diaf = Diafragmas(self)
        self.BridgeModeler_1 = SimpleNamespace(
            LayoutLine=Eje(self), DeckSection=Tableros(self, ConcreteTeeBeam=Objeto(self), PrecastConcreteIGirder=Objeto(self)), Bearing=Objeto(self),
            Abutment=Objeto(self), Bent=Objeto(self), Diaphragm=Objeto(self), Lane=Objeto(self),
            Vehicle=Objeto(self), VehicleClass=Objeto(self),
            BridgeObject=Puentes(self, AbutmentAssign=Objeto(self), BentAssign=Objeto(self, 3), DiaphragmAssign=diaf))
        self.AreaObj = self.LinkObj = SimpleNamespace(Count=lambda: self.n_areas)
        self.PropFrame = Secciones(self)
        self.FrameObj = SimpleNamespace(Count=lambda _tipo: 2)
        self.LoadCases = SimpleNamespace(Moving=Objeto(self), GetNameList=lambda *_: self._casos(),
                                         GetTypeOAPI_1=lambda c: [9 if c in self.casos_moviles else 1, 0, 1, 0, 0, 0])
        self.DatabaseTables = SimpleNamespace(GetTableForDisplayArray=self._tabla)
        self.File = SimpleNamespace(Save=self._guardar, OpenFile=self._abrir)
        self.Analyze = SimpleNamespace(
            SetRunCaseFlag=lambda *a: self._anotar("SetRunCaseFlag", a), RunAnalysis=lambda: self._anotar("RunAnalysis", ()),
            GetCaseStatus=lambda: [len(self.estados), tuple(self.estados), tuple(self.estados.values()), 0])
        self.Results = SimpleNamespace(
            Setup=SimpleNamespace(DeselectAllCasesAndCombosForOutput=lambda: 0,
                                  SetCaseSelectedForOutput=lambda *a: self._anotar("Seleccion", a)),
            BaseReact=lambda: [len(self.base), ("C",) * len(self.base), *zip(*self.base), 0.0, 0.0, 0.0, 0]
            if self.base else [0] + [()] * 9 + [0.0] * 3 + [0],
            BridgeSuperCutForces=lambda _p, i, *_: self.fuerzas[i])
        self.BridgeAdvancedSuper = SimpleNamespace(
            CountSuperCut=lambda _p: [len(self.cortes), 0],
            GetSuperCutLocation=lambda _p, i: [*self.cortes[i], 5.0, 1.0, 0.0, 0.0, 0.0, 0])

    def _anotar(self, metodo, args):
        self.llamadas.append((metodo, args))
        return self.fallas.get(metodo, 0)

    def _casos(self):
        nombres = ["DEAD"] + [k[1] for k in self.LoadCases.Moving.datos if k[0] == "Case"]
        return [len(nombres), tuple(nombres), 0]

    def _tabla(self, _nombre, _campos, _grupo):
        filas = [(k[1], v[1][0]) for k, v in self.LoadCases.Moving.datos.items() if k[0] == "Loads"]
        return [(), 1, ("Case", "VehClass"), len(filas), tuple(x for f in filas for x in f), 0]

    def _guardar(self, ruta):
        self.llamadas.append(("Save", (ruta,)))
        if not self.fallas.get("SaveSinArchivo"):
            with open(ruta, "xb"):
                pass
            self.archivo = ruta
        return self.fallas.get("Save", 0)

    def _abrir(self, ruta):
        self.archivo = ruta
        return self.fallas.get("OpenFile", 0)

    def GetModelFilename(self, _con_ruta=True):
        return self.archivo

    def GetModelIsLocked(self):
        return self.bloqueado

    def SetModelIsLocked(self, valor):
        self.bloqueado = valor
        return 0

    def GetPresentUnits(self):
        self.hilos.add(threading.get_ident())
        return self.unidades

    def SetPresentUnits(self, valor):
        self.unidades = self.unidades if "SetPresentUnits" in self.no_guarda else valor
        return self.fallas.get("SetPresentUnits", 0)

    def veces(self, metodo: str) -> int:
        return sum(1 for m, _ in self.llamadas if m == metodo)

    def argumentos(self, metodo: str) -> tuple:
        return next(a for m, a in reversed(self.llamadas) if m == metodo)
