"""Etapas constructivas de un puente de vigas I prefabricadas: grupos, losa fresca y caso por etapas. kN, m.

Probado en vivo el 2026-12-17: la tension en el fondo y en la cara superior de una viga interior coincide con el
calculo a mano dentro de 0.2 % al final de cada etapa (viga sola, tesado, losa fresca, seccion compuesta), y la
losa queda sin tension porque se activa despues de cargar.

CSiBridge nombra los grupos generados '<puente>grupo'. La carga de losa fresca se pone en las barras del modelo
enlazado, asi que actualizar_puente la borra: hay que volver a llamarla.
"""
from __future__ import annotations

from comun import ErrorApi, finito, herramienta, igual, llamar, nombre_valido, ok
from tendones import VIGA_I_PREFABRICADA

# Posicion de cada bandera en AddNewMixed, tras la losa superior (0): vigas, losa inferior, diafragmas,
# rotulas, apoyos de estribo, columnas, cabezales, apoyos de pila, tendones, zapatas, pilotes y cierres.
# "apoyos" lleva tambien los de pila y la cimentacion: sin ellos la etapa queda sin sustentar.
MIXTO = {"vigas": (1,), "diafragmas": (3,), "apoyos": (5, 8, 10, 11), "pilas": (6, 7), "tendones": (9,)}
COMPONENTES = ("vigas", "diafragmas", "apoyos", "pilas", "tendones", "losa")
BARRA, FUERZA, GRAVEDAD, OTRA = 2, 1, 10, 8
AGREGAR, CARGAR_SI_NUEVO, CARGAR = 1, 3, 4
AL_FINAL_DE_CADA_ETAPA = 1
PESO_POR_VOLUMEN = 1


def grupo_generado(puente: str, grupo: str) -> str:
    return "<%s>%s" % (puente, grupo)


class Etapas:
    """Mixin de Bridge: usa _editable(), _bm(), _nombres() y self.altas."""

    @herramienta
    def crear_grupo_etapa(self, puente: str, nombre: str, componentes: list[str]) -> dict:
        """Grupo de construccion del puente, en toda su longitud. componentes: uno o varios de 'vigas',
        'diafragmas', 'apoyos' (con la cimentacion), 'pilas', 'tendones', o solo 'losa'. El grupo de objetos se
        llama '<puente>nombre' y aparece al actualizar el puente."""
        nombre, comp = nombre_valido("grupo", nombre), list(componentes)
        if not comp or set(comp) - set(COMPONENTES) or len(set(comp)) != len(comp):
            raise ValueError("componentes: uno o varios, sin repetir, de " + ", ".join(COMPONENTES))
        if "losa" in comp and len(comp) > 1:
            raise ValueError("la losa va en un grupo propio, para poder activarla despues de cargarla")
        bm = self._bm()
        if puente not in self._nombres(bm.BridgeObject):
            raise ValueError("no existe el puente '%s'" % puente)
        bo, sg = bm.BridgeObject, bm.BridgeObject.StagedConstructionGroup
        if nombre in self._grupos_etapa(sg, puente):
            raise ErrorApi("el grupo '%s' ya existe; use otro nombre" % nombre)
        g = llamar("GetSpanLayout", bo.GetSpanLayout, puente)
        tramo = (1, [g[1][0]], [0.0], [g[1][-1]], [g[3][-1]])
        if comp == ["losa"]:
            llamar("AddNewTopSlab", sg.AddNewTopSlab, puente, nombre, 1, [0], *tramo[1:])
        else:
            banderas = [False] * 14
            for c in comp:
                for i in MIXTO[c]:
                    banderas[i] = True
            llamar("AddNewMixed", sg.AddNewMixed, puente, nombre, *tramo, *banderas)
        self.altas = (*self.altas, "grupo '%s'" % nombre)
        if nombre not in self._grupos_etapa(sg, puente):
            raise ErrorApi("el grupo '%s' no aparece al leer el puente de vuelta" % nombre)
        if comp == ["losa"]:
            igual("tramos del grupo", llamar("GetAssignsTopSlab", sg.GetAssignsTopSlab, puente, nombre)[0], 1)
        else:
            leido = llamar("GetAssignsMixed", sg.GetAssignsMixed, puente, nombre)
            igual("tramos del grupo", leido[0], 1)
            igual("componentes del grupo", [bool(x) for x in leido[6:20]], banderas)
        return ok(grupo=nombre, grupo_de_objetos=grupo_generado(puente, nombre), componentes=comp,
                  siguiente="actualizar_puente para que el grupo tenga objetos")

    @staticmethod
    def _grupos_etapa(sg, puente: str) -> list:
        n, nombres = llamar("GetNameList", sg.GetNameList, puente)[:2]
        return list(nombres or ())[:n]

    @staticmethod
    def _objetos(m, grupo: str, tipo: int) -> list:
        if grupo not in Etapas._nombres_de_grupos(m):
            raise ValueError("no existe el grupo de objetos '%s'; actualice el puente" % grupo)
        n, tipos, nombres = llamar("GetAssignments", m.GroupDef.GetAssignments, grupo)[:3]
        return [o for t, o in zip((tipos or ())[:n], (nombres or ())[:n]) if t == tipo]

    @staticmethod
    def _nombres_de_grupos(m) -> list:
        n, nombres = llamar("GroupDef.GetNameList", m.GroupDef.GetNameList)[:2]
        return list(nombres or ())[:n]

    @herramienta
    def cargar_losa_fresca(self, puente: str, grupo_vigas: str, patron: str) -> dict:
        """Pone el peso de la losa como carga lineal sobre las barras de viga, repartido por ancho tributario,
        en un patron NUEVO. Sirve para cargar la viga sola antes de activar la losa. grupo_vigas: el nombre
        corto del grupo de etapa que contiene las vigas. actualizar_puente borra esta carga."""
        patron, m = nombre_valido("patron", patron), self._editable()
        bm = m.BridgeModeler_1
        _luces, tableros, varia = llamar("GetDeckSectionAssigns", bm.BridgeObject.GetDeckSectionAssigns, puente)[:3]
        tablero = tableros[0]
        n, nombres, tipos = llamar("GetNameList", bm.DeckSection.GetNameList)[:3]
        if dict(zip(nombres[:n], tipos[:n])).get(tablero) != VIGA_I_PREFABRICADA:
            raise ValueError("el tablero '%s' no es de vigas I prefabricadas" % tablero)
        if len(set(tableros)) != 1 or any(varia or ()):
            raise ValueError("el tablero cambia a lo largo del puente; esta herramienta no lo cubre")
        t = bm.DeckSection.PrecastConcreteIGirder
        material, interiores, ancho = llamar("GetGeneralData", t.GetGeneralData, tablero)[:3]
        losa, _constante, cartelas = llamar("GetSlabThicknessData", t.GetSlabThicknessData, tablero)[:3]
        constante, separaciones = llamar("GetGirderSpacingData", t.GetGirderSpacingData, tablero)[:2]
        separacion = separaciones[0]
        voladizo = llamar("GetLeftOverhangDimensions", t.GetLeftOverhangDimensions, tablero)[0]
        derecho = llamar("GetRightOverhangDimensions", t.GetRightOverhangDimensions, tablero)[0]
        if (any(abs(c) > 1e-9 for c in (cartelas or ())[:interiores + 2]) or abs(derecho - voladizo) > 1e-9
                or not (constante or len({round(s, 6) for s in separaciones[:interiores + 1]}) == 1)):
            raise ValueError("hacen falta separacion constante, voladizos iguales y ninguna cartela entre viga "
                             "y losa")
        peso = llamar("GetWeightAndMass", m.PropMaterial.GetWeightAndMass, material, 0.0, 0.0, 0.0)[0]
        luz = sum(llamar("GetSpanLayout", bm.BridgeObject.GetSpanLayout, puente)[3])
        barras = self._objetos(m, grupo_generado(puente, grupo_vigas), BARRA)
        if patron in self._nombres(m.LoadPatterns):
            raise ErrorApi("el patron '%s' ya existe; use otro nombre" % patron)
        por_y: dict = {}
        largo: dict = {}
        for barra in barras:
            p1, p2 = llamar("GetPoints", m.FrameObj.GetPoints, barra)[:2]
            a = llamar("GetCoordCartesian", m.PointObj.GetCoordCartesian, p1)
            c = llamar("GetCoordCartesian", m.PointObj.GetCoordCartesian, p2)
            if abs(a[1] - c[1]) > 1e-6:
                raise ValueError("las vigas no van segun el eje X global; esta herramienta no cubre ese caso")
            y = round(a[1], 4)
            por_y[y] = (*por_y.get(y, ()), barra)
            largo[barra] = abs(c[0] - a[0])
        if len(por_y) != interiores + 2:
            raise ErrorApi("el grupo tiene barras en %d lineas y el tablero tiene %d vigas"
                           % (len(por_y), interiores + 2))
        llamar("LoadPatterns.Add", m.LoadPatterns.Add, patron, OTRA, 0.0, False)
        self.altas = (*self.altas, "patron '%s'" % patron)
        lineas, total = sorted(por_y), 0.0
        for i, y in enumerate(lineas):
            tributario = separacion if 0 < i < len(lineas) - 1 else separacion / 2 + voladizo
            w = tributario * losa * peso
            for barra in por_y[y]:
                llamar("SetLoadDistributed", m.FrameObj.SetLoadDistributed, barra, patron, FUERZA, GRAVEDAD, 0.0, 1.0,
                       w, w, "Global", True, True, 0)
                leido = llamar("GetLoadDistributed", m.FrameObj.GetLoadDistributed, barra)
                mias = [(d, r1, r2, v1, v2) for p, d, r1, r2, v1, v2 in
                        zip(leido[2], leido[5], leido[6], leido[7], leido[10], leido[11]) if p == patron]
                igual("carga leida en la barra %s" % barra, mias, [(GRAVEDAD, 0.0, 1.0, w, w)])
                total += mias[0][3] * largo[barra]
        if abs(total - ancho * losa * luz * peso) > 1e-6 * max(1.0, total):
            raise ErrorApi("la carga puesta suma %.2f kN y la losa pesa %.2f" % (total, ancho * losa * luz * peso))
        return ok(patron=patron, vigas=len(lineas), barras=len(barras), carga_total_kN=total,
                  aviso="actualizar_puente borra esta carga: vuelva a llamar a cargar_losa_fresca despues.")

    @herramienta
    def crear_caso_por_etapas(self, nombre: str, puente: str, etapas: list[dict]) -> dict:
        """Caso estatico no lineal por etapas, guardando el resultado al final de cada una. etapas: lista de
        {'nombre': str, 'agregar': [grupos], 'cargar': [[grupo, patron, factor], ...]}, con los nombres cortos
        de los grupos de etapa. Lo que se carga en la misma etapa en que se agrega solo carga lo nuevo."""
        nombre, m = nombre_valido("caso", nombre), self._editable()
        if nombre in self._nombres(m.LoadCases):
            raise ErrorApi("el caso '%s' ya existe; use otro nombre" % nombre)
        if not etapas:
            raise ValueError("hace falta al menos una etapa")
        grupos, patrones, plan, activos = self._nombres_de_grupos(m), self._nombres(m.LoadPatterns), [], set()
        for e in etapas:
            try:
                agregar = [grupo_generado(puente, g) for g in e.get("agregar", [])]
                ternas = [tuple(c) for c in e.get("cargar", [])]
                if any(len(c) != 3 for c in ternas):
                    raise TypeError("carga sin grupo, patron y factor")
            except (AttributeError, TypeError) as error:
                raise ValueError("cada etapa es {'nombre', 'agregar': [grupos], 'cargar': [[grupo, patron, factor]]}"
                                 ) from error
            cargas = [(grupo_generado(puente, g), p, finito("factor", f)) for g, p, f in ternas]
            if any(c[2] == 0 for c in cargas) or len(set(agregar)) != len(agregar) or set(agregar) & activos:
                raise ValueError("etapa '%s': factor 0, o grupo repetido o ya agregado" % e.get("nombre"))
            activos |= set(agregar)
            sin_estructura = sorted({c[0] for c in cargas} - activos)
            if sin_estructura:
                raise ValueError("etapa '%s': carga grupos que aun no se agregaron: %s"
                                 % (e.get("nombre"), ", ".join(sin_estructura)))
            faltan = sorted({g for g in agregar + [c[0] for c in cargas] if g not in grupos}
                            | {"patron " + c[1] for c in cargas if c[1] not in patrones})
            if faltan:
                raise ValueError("etapa '%s': sin definir %s" % (e.get("nombre"), ", ".join(faltan)))
            if not agregar and not cargas:
                raise ValueError("etapa '%s': no agrega ni carga nada" % e.get("nombre"))
            ops = [(AGREGAR, g, None, None, 1.0) for g in agregar]
            ops += [(CARGAR_SI_NUEVO if g in agregar else CARGAR, g, "Load", p, f) for g, p, f in cargas]
            plan.append((nombre_valido("nombre de etapa", e.get("nombre")), ops))
        if len({p[0] for p in plan}) != len(plan):
            raise ValueError("hay nombres de etapa repetidos")
        sc, n = m.LoadCases.StaticNonlinearStaged, len(plan)
        llamar("SetCase", sc.SetCase, nombre)
        self.altas = (*self.altas, "caso '%s'" % nombre)
        llamar("SetStageDefinitions_2", sc.SetStageDefinitions_2, nombre, n, [0.0] * n, [True] * n,
               [p[0] for p in plan], [""] * n)
        for i, (_, ops) in enumerate(plan, 1):
            k = len(ops)
            llamar("SetStageData_2", sc.SetStageData_2, nombre, i, k, [o[0] for o in ops], ["Group"] * k,
                   [o[1] for o in ops], [0.0] * k, [o[2] or "" for o in ops], [o[3] or "" for o in ops],
                   [o[4] for o in ops])
        llamar("SetResultsSaved", sc.SetResultsSaved, nombre, AL_FINAL_DE_CADA_ETAPA, 1, 1)
        igual("etapas", llamar("GetStageDefinitions_2", sc.GetStageDefinitions_2, nombre)[3], [p[0] for p in plan])
        for i, (_, ops) in enumerate(plan, 1):
            g = llamar("GetStageData_2", sc.GetStageData_2, nombre, i)
            igual("operaciones de la etapa %d" % i, g[2], [o[0] for o in ops])
            igual("grupos de la etapa %d" % i, g[4], [o[1] for o in ops])
            igual("patrones de la etapa %d" % i, [x or None for x in g[7]], [o[3] for o in ops])
            cargas = [j for j, o in enumerate(ops) if o[0] != AGREGAR]      # al agregar, CSiBridge lee factor 0
            igual("factores de la etapa %d" % i, [g[8][j] for j in cargas], [ops[j][4] for j in cargas])
        igual("guardado por etapa", llamar("GetResultsSaved", sc.GetResultsSaved, nombre)[0], AL_FINAL_DE_CADA_ETAPA)
        return ok(caso=nombre, etapas=[p[0] for p in plan],
                  siguiente="analizar; despues leer_tensiones_viga da un valor por etapa")
