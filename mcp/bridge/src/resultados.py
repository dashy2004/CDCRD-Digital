"""Analisis sobre un archivo nuevo y lectura de resultados. kN, m.

RunAnalysis guarda el modelo en disco, por eso analizar exige una ruta nueva en la carpeta segura.
"""
from __future__ import annotations

import math

from comun import ErrorApi, err, herramienta, igual, llamar, ok

CASO_MOVIL = 9              # eLoadCaseType.MovingLoad
ESTATICO_NO_LINEAL, POR_ETAPAS = 2, 2    # asi identifica CSiBridge 27 un caso por etapas: tipo 2, subtipo 2
CASO_POR_ETAPAS = 16        # eLoadCaseType.StagedConstruction: figura en la enumeracion; en vivo no se devuelve
PASO_A_PASO = 2             # SetOptionNLStatic: un resultado por etapa guardada
VALORES_MULTIPLES = 2       # SetOptionMultiValuedCombo: maximo y minimo por etapa. Con 1 (envolvente) mezcla etapas
PARES = ("Max Step", "Min Step")
CASO_TERMINADO = 4
RESPUESTA_TOTAL = 1         # ResponseType de BridgeSuperCutForces: sin documentar; comprobado por estatica
LADOS = {1: "antes", 2: "despues"}
SEIS = (True,) * 6
PROMEDIADA = 1              # StressAveraging: con 0 la tension sale multiplicada por el numero de vigas
TABLEROS = {7: ("BASConcTBeam", None), 11: ("BASPrecastComp", {"viga": 1, "losa": 2})}
GRUPO, TODO = 2, "ALL"       # JointReact por grupo; 'ALL' es el grupo de todos los objetos
REACCION_MINIMA = 1e-3      # kN: por debajo, el nudo no es un apoyo
AVISO_APOYOS = ("En carga movil cada apoyo tiene su propio maximo: la suma de varios apoyos no es simultanea y "
                "sobrestima el total. Un apoyo de un solo nudo (pila de una columna) si es exacto.")
AVISO_VIGA = ("Cada viga incluye su franja de losa. Las fuerzas son las del hormigon: no incluyen la de los "
              "tendones modelados como elementos.")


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

    def _seleccionar(self, caso: str, admite_combinacion: bool = False):
        m = self._en_carpeta_segura()          # elegir el caso de salida cambia el modelo abierto
        salida = m.Results.Setup
        if caso in self._nombres(m.RespCombo):
            if not admite_combinacion:
                raise ValueError("'%s' es una combinacion: use leer_fuerzas_por_viga o leer_tensiones_viga" % caso)
            n, tipos, miembros = llamar("GetCaseList", m.RespCombo.GetCaseList, caso)[:3]
            estados = self._estados(m)
            malos = [c for t, c in zip(tipos[:n], miembros[:n]) if t != 0 or estados.get(c) != CASO_TERMINADO]
            if malos:
                raise ErrorApi("la combinacion '%s' tiene miembros sin analizar o que no son casos: %s"
                               % (caso, ", ".join(malos)))
            llamar("DeselectAll", salida.DeselectAllCasesAndCombosForOutput)
            llamar("SetComboSelectedForOutput", salida.SetComboSelectedForOutput, caso, True)
            # Sin estas dos opciones la combinacion mezcla etapas de construccion con la carga viva.
            for que, fijar, leer, valor in (
                    ("pasos", salida.SetOptionNLStatic, salida.GetOptionNLStatic, PASO_A_PASO),
                    ("valores multiples", salida.SetOptionMultiValuedCombo, salida.GetOptionMultiValuedCombo,
                     VALORES_MULTIPLES)):
                llamar("opcion de " + que, fijar, valor)
                igual("opcion de " + que, llamar("lectura de la opcion de " + que, leer)[0], valor)
            return m
        if self._estados(m).get(caso) != CASO_TERMINADO:
            raise ErrorApi("el caso '%s' no existe o no esta analizado" % caso)
        llamar("DeselectAll", salida.DeselectAllCasesAndCombosForOutput)
        llamar("SetCaseSelectedForOutput", salida.SetCaseSelectedForOutput, caso, True)
        if self._es_por_etapas(m, caso):
            llamar("SetOptionNLStatic", m.Results.Setup.SetOptionNLStatic, PASO_A_PASO)   # un valor por etapa
            igual("opcion de salida por pasos", llamar("GetOptionNLStatic", m.Results.Setup.GetOptionNLStatic)[0],
                  PASO_A_PASO)
        return m

    @staticmethod
    def _es_por_etapas(m, caso: str) -> bool:
        tipo, subtipo = llamar("GetTypeOAPI_1", m.LoadCases.GetTypeOAPI_1, caso)[:2]
        return tipo == CASO_POR_ETAPAS or (tipo == ESTATICO_NO_LINEAL and subtipo == POR_ETAPAS)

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
        if self._es_por_etapas(m, caso):
            raise ValueError("en un caso por etapas use leer_fuerzas_por_viga, que da un valor por etapa")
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

    @staticmethod
    def _eje_vertical(m, nudo: str) -> tuple:
        """(indice del eje local vertical, signo). Los nudos del Bridge Modeler tienen los ejes girados: en una
        pila el eje 1 es el vertical. Si ninguno lo es, no se puede leer la vertical de una envolvente."""
        a, b, c = (math.radians(v) for v in llamar("GetLocalAxes", m.PointObj.GetLocalAxes, nudo)[:3])
        # Fila Z de Rz(a)*Ry(b)*Rx(c): componente global Z de cada eje local.
        fila = (-math.sin(b), math.cos(b) * math.sin(c), math.cos(b) * math.cos(c))
        for i, v in enumerate(fila):
            if abs(abs(v) - 1) < 1e-6:
                return i, (1 if v > 0 else -1)
        raise ErrorApi("el nudo %s no tiene ningun eje local vertical" % nudo)

    @herramienta
    def leer_reacciones_apoyo(self, caso: str) -> dict:
        """Reaccion vertical de cada nudo de apoyo (kN, positiva hacia arriba), con sus coordenadas. Vale para
        carga movil, donde leer_reaccion_base no sirve. En un caso estatico comprueba que la suma da la reaccion
        de base. En un caso por etapas da la del final de cada etapa."""
        m = self._seleccionar(caso)
        movil = llamar("GetTypeOAPI_1", m.LoadCases.GetTypeOAPI_1, caso)[0] == CASO_MOVIL
        j = llamar("JointReact", m.Results.JointReact, TODO, GRUPO)
        por_nudo: dict = {}
        for i in range(j[0]):
            por_nudo.setdefault(j[1][i], []).append((j[4][i], (j[6][i], j[7][i], j[8][i])))
        apoyos = []
        for nudo, filas in por_nudo.items():
            if max(abs(v) for _, f in filas for v in f) < REACCION_MINIMA:
                continue
            eje, signo = self._eje_vertical(m, nudo)
            verticales = [signo * f[eje] for _, f in filas]
            x, y, z = llamar("GetCoordCartesian", m.PointObj.GetCoordCartesian, nudo)[:3]
            apoyo = {"nudo": nudo, "x": x, "y": y, "z": z}
            if len(filas) > 1 and all(t == "Step" for t, _ in filas):
                apoyo["vertical_por_paso"] = verticales
            else:
                apoyo.update(vertical_max=max(verticales), vertical_min=min(verticales))
            apoyos.append(apoyo)
        if not apoyos:
            raise ErrorApi("ningun nudo tiene reaccion en el caso '%s'" % caso)
        apoyos.sort(key=lambda p: (p["x"], p["y"], p["z"]))
        estatico = not movil and all("vertical_max" in p and p["vertical_max"] == p["vertical_min"] for p in apoyos)
        if estatico:
            suma, base = sum(p["vertical_max"] for p in apoyos), llamar("BaseReact", m.Results.BaseReact)[6][0]
            if abs(suma - base) > 1e-3 * max(1.0, abs(base)):
                raise ErrorApi("la suma de los apoyos (%.1f) no da la reaccion de base (%.1f)" % (suma, base))
        return ok(caso=caso, apoyos=apoyos, suma_igual_a_la_base=estatico, aviso=AVISO_APOYOS if movil else "",
                  unidades=m.GetPresentUnits())

    def _por_viga(self, puente: str, caso: str, estacion: float):
        """(modelo, interfaz de seccion, interfaz de resultados, partes, indice de corte, lado, numero de vigas)."""
        m = self._seleccionar(caso, admite_combinacion=True)
        bm = m.BridgeModeler_1
        if puente not in self._nombres(bm.BridgeObject):
            raise ValueError("no existe el puente '%s'" % puente)
        tablero = llamar("GetDeckSectionAssigns", bm.BridgeObject.GetDeckSectionAssigns, puente)[1][0]
        n, nombres, tipos = llamar("GetNameList", bm.DeckSection.GetNameList)[:3]
        tipo = dict(zip(nombres[:n], tipos[:n])).get(tablero)
        if tipo not in TABLEROS:
            raise ValueError("solo hay resultados por viga para tableros de vigas T y de vigas I prefabricadas")
        interfaz, partes = TABLEROS[tipo]
        sup = m.BridgeAdvancedSuper
        seccion, resultados = getattr(sup, interfaz), getattr(m.Results, interfaz + "Result")
        cortes = [(i, *llamar("GetSuperCutLocation", sup.GetSuperCutLocation, puente, i)[:2])
                  for i in range(llamar("CountSuperCut", sup.CountSuperCut, puente)[0])]
        cerca = [c for c in cortes if abs(c[2] - estacion) < 1e-6]
        if not cerca:
            raise ValueError("no hay corte en la estacion %s; las hay en: %s"
                             % (estacion, ", ".join("%g" % e for e in sorted({round(c[2], 6) for c in cortes}))))
        corte, lado, _ = cerca[0]
        vigas = int(llamar("GetSuperCutSectionValues", seccion.GetSuperCutSectionValues, puente, corte, 1)[0])
        return m, seccion, resultados, partes, corte, lado, vigas

    @staticmethod
    def _son_pasos(r) -> bool:
        """Varios resultados que son etapas guardadas (y no maximo y minimo de una envolvente)."""
        return r[0] > 1 and all(t == "Step" for t in r[2])

    @staticmethod
    def _son_pares(r) -> bool:
        """Maximo y minimo por etapa, como salen las combinaciones con un caso por etapas."""
        return r[0] > 1 and r[0] % 2 == 0 and all(t in PARES for t in r[2])

    @staticmethod
    def _por_pares(valores) -> tuple:
        """(maximos, minimos) por etapa. No se fia de las etiquetas: en vivo vienen cruzadas con los valores."""
        v = list(valores)
        return ([max(v[i], v[i + 1]) for i in range(0, len(v), 2)], [min(v[i], v[i + 1]) for i in range(0, len(v), 2)])

    @herramienta
    def leer_fuerzas_por_viga(self, puente: str, caso: str, estacion: float) -> dict:
        """Axil N, cortante V2 y momento M3 de cada viga en un corte, de izquierda a derecha, y el total del
        tablero. En un caso estatico la suma de las vigas da el total; en uno de carga movil no, porque cada
        viga tiene su propia posicion pesima. M3 positivo tracciona el fondo. En un caso por etapas da ademas
        N y M al final de cada etapa, referidos al centro de gravedad de la seccion compuesta."""
        m, _seccion, res, _partes, corte, lado, vigas = self._por_viga(puente, caso, estacion)
        total = llamar("BridgeSuperCutForces", m.Results.BridgeSuperCutForces, puente, corte, *SEIS, RESPUESTA_TOTAL)
        filas, crudas = [], []
        for g in range(vigas):
            f = llamar("BridgeSuperCutForcesGirder", res.BridgeSuperCutForcesGirder, puente, corte, g, *SEIS,
                       RESPUESTA_TOTAL)
            if not f[0]:
                raise ErrorApi("sin resultados para la viga %d" % (g + 1))
            crudas.append(f)
        pasos, estatico, pares = self._son_pasos(total), total[0] == 1, self._son_pares(total)
        if pasos or estatico:                               # valores simultaneos: la suma debe dar el total
            for i in range(total[0]):
                suma = sum(f[9][i] for f in crudas)
                if abs(suma - total[9][i]) > 1e-3 * max(1.0, abs(total[9][i])):
                    raise ErrorApi("la suma de las vigas (%.1f) no da el total del tablero (%.1f)" % (suma, total[9][i]))
        for g, f in enumerate(crudas):
            if pares:
                fila = {"viga": g + 1}
                for clave, i in (("N", 4), ("V", 5), ("M", 9)):
                    fila[clave + "_max_por_paso"], fila[clave + "_min_por_paso"] = self._por_pares(f[i])
                filas.append(fila)
            elif pasos:                                     # por etapa: sin maximos, que no son una envolvente
                filas.append({"viga": g + 1, "N_por_paso": list(f[4]), "V_por_paso": list(f[5]),
                              "M_por_paso": list(f[9])})
            else:
                filas.append({"viga": g + 1, "N_max": max(f[4]), "N_min": min(f[4]), "V_max": max(f[5]),
                              "V_min": min(f[5]), "M_max": max(f[9]), "M_min": min(f[9])})
        if pares:
            resumen = dict(zip(("M_max_por_paso", "M_min_por_paso"), self._por_pares(total[9])))
        elif pasos:
            resumen = {"N_por_paso": list(total[4]), "M_por_paso": list(total[9])}
        else:
            resumen = {"N_max": max(total[4]), "N_min": min(total[4]), "M_max": max(total[9]), "M_min": min(total[9])}
        numeros = list(total[3]) if pasos else sorted(set(total[3])) if pares else []
        return ok(puente=puente, caso=caso, estacion=estacion, lado=LADOS.get(lado, lado), vigas=filas,
                  pasos=numeros, total=resumen, suma_igual_al_total=pasos or estatico,
                  aviso=AVISO_VIGA, unidades=m.GetPresentUnits())

    @herramienta
    def leer_tensiones_viga(self, puente: str, caso: str, estacion: float, viga: int) -> dict:
        """Tension longitudinal en los puntos de control de una viga en un corte (kPa en kN, m). Positiva es
        traccion. x, y se miden desde la esquina inferior izquierda de la seccion del tablero. En vigas I
        prefabricadas se dan por separado la viga y su losa. En un caso por etapas, tension_por_paso trae el
        valor al final de cada etapa. En una combinacion que lo incluya, tension_max_por_paso y
        tension_min_por_paso: el estado de servicio es el ULTIMO paso; los anteriores suman la carga viva a
        etapas de construccion y no son estados reales."""
        m, seccion, res, partes, corte, lado, vigas = self._por_viga(puente, caso, estacion)
        if isinstance(viga, bool) or not isinstance(viga, int) or not 1 <= viga <= vigas:
            raise ValueError("viga debe ser un entero de 1 a %d" % vigas)
        g, puntos = viga - 1, []
        for parte, codigo in (partes or {"viga": None}).items():
            extra = () if codigo is None else (codigo,)
            n = llamar("CountSuperCutStressPointGirder", seccion.CountSuperCutStressPointGirder, puente, corte, g,
                       *extra)[0]
            leer = seccion.GetSuperCutStressPointGirder if codigo is None else seccion.GetSuperCutStressPointGirder_1
            for i in range(n):
                q = llamar("punto", leer, puente, corte, g, *extra, i)
                s = llamar("BridgeSuperCutLongitStressGirder", res.BridgeSuperCutLongitStressGirder, puente, corte,
                           g, *extra, PROMEDIADA, i)
                if not s[0]:
                    raise ErrorApi("sin tension en el punto %d" % i)
                punto = {"parte": parte, "x": q[0], "y": q[1], "material": q[2], "borde": q[4]}   # q[4]: TOP o BOTTOM
                if self._son_pares(s):
                    punto["tension_max_por_paso"], punto["tension_min_por_paso"] = self._por_pares(s[4])
                elif self._son_pasos(s):
                    punto["tension_por_paso"] = list(s[4])
                else:
                    punto.update(tension_max=max(s[4]), tension_min=min(s[4]))
                puntos.append(punto)
        if not puntos:
            raise ErrorApi("la viga %d no tiene puntos de tension en ese corte" % viga)
        return ok(puente=puente, caso=caso, estacion=estacion, lado=LADOS.get(lado, lado), viga=viga, puntos=puntos,
                  aviso=AVISO_VIGA, unidades=m.GetPresentUnits())
