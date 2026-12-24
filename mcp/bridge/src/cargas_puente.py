"""Cargas permanentes sobre el tablero (carpeta, barandas), como cargas del objeto de puente. kN, m.

Probado en vivo el 2026-12-21: la reaccion del caso estatico es igual a la carga puesta y, aplicada como ultima
etapa sobre el grupo de la losa, la tension en el fondo de la viga coincide con N/A + M*y/I de la seccion compuesta.
CSiBridge reparte la carga por el modelo: no es el reparto uniforme entre vigas de un calculo a mano.
"""
from __future__ import annotations

from comun import ErrorApi, finito, herramienta, igual, llamar, nombre_valido, ok

TIPOS_DE_PATRON = {"DC": 2, "DW": 40}        # eLoadPatternType: SuperDead y DeadWearing
FUERZA, GRAVEDAD = 1, 10
BORDES = {"izquierdo": 1, "derecho": 2}
TABLEROS_CON_ANCHO = {7: ("ConcreteTeeBeam", 3), 11: ("PrecastConcreteIGirder", 2)}   # interfaz e indice del ancho
SIN_VARIACION = "None"


class CargasPuente:
    """Mixin de Bridge: usa _editable(), _bm(), _nombres() y self.altas."""

    @herramienta
    def crear_patron_carga_permanente(self, nombre: str, tipo: str) -> dict:
        """Patron de carga permanente posterior, con su caso estatico del mismo nombre. tipo: 'DC' (componentes
        y accesorios, como barandas) o 'DW' (capa de rodadura y servicios)."""
        if tipo not in TIPOS_DE_PATRON:
            raise ValueError("tipo debe ser uno de: " + ", ".join(TIPOS_DE_PATRON))
        nombre, m = nombre_valido("patron", nombre), self._editable()
        if nombre in self._nombres(m.LoadPatterns) + self._nombres(m.LoadCases):
            raise ErrorApi("ya existe un patron o un caso llamado '%s'; use otro nombre" % nombre)
        llamar("LoadPatterns.Add", m.LoadPatterns.Add, nombre, TIPOS_DE_PATRON[tipo], 0.0, True)
        self.altas = (*self.altas, "patron '%s'" % nombre)
        for que, coleccion in (("patron", m.LoadPatterns), ("caso", m.LoadCases)):
            if nombre not in self._nombres(coleccion):
                raise ErrorApi("el %s '%s' no aparece al leer de vuelta" % (que, nombre))
        return ok(patron=nombre, caso=nombre, tipo=tipo)

    def _tramo_y_ancho(self, m, puente: str, patron: str) -> tuple:
        """(estacion inicial, estacion final, ancho del tablero) de un puente de tablero constante."""
        bm = m.BridgeModeler_1
        if puente not in self._nombres(bm.BridgeObject):
            raise ValueError("no existe el puente '%s'" % puente)
        if patron not in self._nombres(m.LoadPatterns):
            raise ValueError("no existe el patron '%s'" % patron)
        luces = llamar("GetSpanLayout", bm.BridgeObject.GetSpanLayout, puente)
        _n, tableros, varia = llamar("GetDeckSectionAssigns", bm.BridgeObject.GetDeckSectionAssigns, puente)[:3]
        if len(set(tableros)) != 1 or any(varia or ()):
            raise ValueError("el tablero cambia a lo largo del puente; esta herramienta no lo cubre")
        n, nombres, tipos = llamar("GetNameList", bm.DeckSection.GetNameList)[:3]
        tipo = dict(zip(nombres[:n], tipos[:n])).get(tableros[0])
        if tipo not in TABLEROS_CON_ANCHO:
            raise ValueError("solo se cubren tableros de vigas T y de vigas I prefabricadas")
        interfaz, indice = TABLEROS_CON_ANCHO[tipo]
        seccion = getattr(bm.DeckSection, interfaz)
        ancho = llamar("GetGeneralData", seccion.GetGeneralData, tableros[0])[indice]
        return luces[0], luces[2][-1], ancho

    @herramienta
    def cargar_tablero_superficie(self, puente: str, patron: str, nombre: str, carga: float,
                                  margen_izquierdo: float, margen_derecho: float) -> dict:
        """Carga uniforme hacia abajo (kN/m2) sobre una franja del tablero, en toda la longitud del puente.
        margen_izquierdo y margen_derecho: distancia de cada borde del tablero al borde de la franja (m);
        izquierda mirando hacia delante. Despues hay que llamar a actualizar_puente."""
        q = finito("carga", carga)
        izq, der = finito("margen_izquierdo", margen_izquierdo), finito("margen_derecho", margen_derecho)
        nombre, m = nombre_valido("carga", nombre), self._editable()
        ini, fin, ancho = self._tramo_y_ancho(m, puente, patron)
        if q <= 0 or izq < 0 or der < 0 or izq + der >= ancho:
            raise ValueError("carga mayor que 0 y margenes no negativos que sumen menos que el ancho (%g m)" % ancho)
        bm = m.BridgeModeler_1
        da, asignar = bm.LoadDistribution.Area, bm.BridgeObject.LoadAssignArea
        if nombre in self._nombres(da):
            raise ErrorApi("la distribucion '%s' ya existe; use otro nombre" % nombre)
        igual("nombre", llamar("AddNew", da.AddNew, nombre)[0], nombre)
        self.altas = (*self.altas, "distribucion '%s'" % nombre)
        datos = [FUERZA, "GLOBAL", GRAVEDAD, q, q, BORDES["izquierdo"], izq, BORDES["derecho"], der]
        llamar("SetLoadDistribution", da.SetLoadDistribution, nombre, *datos)
        leido = llamar("GetLoadDistribution", da.GetLoadDistribution, nombre)
        igual("distribucion", [leido[0], str(leido[1]).upper(), *leido[2:]], datos)
        antes = llamar("GetAssigns", asignar.GetAssigns, puente)[0]
        llamar("LoadAssignArea.AddNew", asignar.AddNew, puente, patron, nombre, ini, fin, SIN_VARIACION, SIN_VARIACION)
        g = llamar("GetAssigns", asignar.GetAssigns, puente)
        mias = [f for f in zip(*g[1:5]) if f[1] == nombre]
        if g[0] != antes + 1 or mias != [(patron, nombre, ini, fin)]:
            raise ErrorApi("la asignacion no aparece igual al leer el puente: %s" % mias)
        franja = ancho - izq - der
        return ok(carga=nombre, puente=puente, patron=patron, kN_m2=q, ancho_franja_m=franja,
                  total_kN=q * franja * (fin - ini), siguiente="actualizar_puente")

    @herramienta
    def cargar_tablero_linea(self, puente: str, patron: str, nombre: str, carga: float, borde: str,
                             distancia: float) -> dict:
        """Carga lineal hacia abajo (kN/m) a lo largo de todo el puente, paralela al eje. borde: 'izquierdo' o
        'derecho'; distancia: de ese borde del tablero a la linea de carga (m). Despues, actualizar_puente."""
        if borde not in BORDES:
            raise ValueError("borde debe ser uno de: " + ", ".join(BORDES))
        q, d = finito("carga", carga), finito("distancia", distancia)
        nombre, m = nombre_valido("carga", nombre), self._editable()
        ini, fin, ancho = self._tramo_y_ancho(m, puente, patron)
        if q <= 0 or not 0 <= d <= ancho:
            raise ValueError("carga mayor que 0 y distancia entre 0 y el ancho del tablero (%g m)" % ancho)
        bm = m.BridgeModeler_1
        dl, asignar = bm.LoadDistribution.Line, bm.BridgeObject.LoadAssignLine
        if nombre in self._nombres(dl):
            raise ErrorApi("la distribucion '%s' ya existe; use otro nombre" % nombre)
        igual("nombre", llamar("AddNew", dl.AddNew, nombre)[0], nombre)
        self.altas = (*self.altas, "distribucion '%s'" % nombre)
        datos = [FUERZA, "GLOBAL", GRAVEDAD, q, BORDES[borde], d]
        llamar("SetLoadDistribution", dl.SetLoadDistribution, nombre, *datos)
        leido = llamar("GetLoadDistribution", dl.GetLoadDistribution, nombre)
        igual("distribucion", [leido[0], str(leido[1]).upper(), *leido[2:]], datos)
        antes = llamar("GetAssigns", asignar.GetAssigns, puente)[0]
        llamar("LoadAssignLine.AddNew", asignar.AddNew, puente, patron, nombre, ini, fin, SIN_VARIACION)
        g = llamar("GetAssigns", asignar.GetAssigns, puente)
        mias = [f for f in zip(*g[1:5]) if f[1] == nombre]
        if g[0] != antes + 1 or mias != [(patron, nombre, ini, fin)]:
            raise ErrorApi("la asignacion no aparece igual al leer el puente: %s" % mias)
        return ok(carga=nombre, puente=puente, patron=patron, kN_m=q, borde=borde, distancia_m=d,
                  total_kN=q * (fin - ini), siguiente="actualizar_puente")
