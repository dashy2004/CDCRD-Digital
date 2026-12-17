"""Carriles, vehiculos de cargas.py y casos de carga movil (Bridge Modeler + LoadCases.Moving). kN, m.

SetVerticalLoads de CSiBridge 27.1 IGNORA sus factores de escala y devuelve 0 (docs/pruebas-vivas,
05-factor-de-eje). Por eso la amplificacion dinamica va multiplicada en las cargas de eje y anotada en el
vehiculo, y la lectura de vuelta exige que los factores sigan en 1.
"""
from __future__ import annotations

from cargas import AVISOS, obtener_perfil
from comun import TOL, ErrorApi, finito, herramienta, igual, llamar, nombre_valido, ok, positivo

DELANTE, DETRAS, FIJA, VARIABLE = 1, 2, 3, 4        # tipo de tramo de carga
CARRIL_COMPLETO, ANCHO_FIJO = 2, 3                  # ancho de la carga uniforme
UN_PUNTO, DOS_PUNTOS = 1, 2                         # reparto transversal del eje
COMPONENTES = ("camion", "tandem")
CLASES_DE_USUARIO = 1
PASO_A_LO_LARGO, PASO_A_LO_ANCHO = 3.0, 3.0          # m, discretizacion del carril usada en la prueba viva
MIN_POR_LUZ, MIN_POR_CARRIL = 4.0, 10.0             # divisiones minimas por luz y por carril
TABLA_CASOS = "Case - Moving Load 1 - Lane Assignments"


def tramos(perfil: dict, componente: str) -> list[tuple]:
    """(tipo, separacion minima, separacion maxima, eje en kN sin amplificar) por tramo."""
    if componente == "camion":
        p, (s1, (smin, smax)) = perfil["camion_kN"], perfil["camion_sep_m"]
        return [(DELANTE, 0.0, 0.0, p[0]), (FIJA, s1, 0.0, p[1]), (VARIABLE, smin, smax, p[2]), (DETRAS, 0.0, 0.0, 0.0)]
    if componente == "tandem":
        p = perfil["tandem_kN"]
        return [(DELANTE, 0.0, 0.0, p[0]), (FIJA, perfil["tandem_sep_m"], 0.0, p[1]), (DETRAS, 0.0, 0.0, 0.0)]
    raise ValueError("componente debe ser uno de: " + ", ".join(COMPONENTES))


class CargaViva:
    """Mixin de Bridge: usa _bm(), _alta(), _nombres() y _editable()."""

    @herramienta
    def crear_carril(self, nombre: str, eje: str, estacion_inicial: float, estacion_final: float,
                     desfase: float, ancho: float) -> dict:
        """Carril recto de ancho constante a lo largo del eje. desfase: del eje al centro del carril (m)."""
        ini, fin = finito("estacion_inicial", estacion_inicial), finito("estacion_final", estacion_final)
        desfase, ancho = finito("desfase", desfase), positivo("ancho", ancho)
        if fin <= ini:
            raise ValueError("estacion_final debe ser mayor que estacion_inicial")
        bm = self._bm()
        if eje not in self._nombres(bm.LayoutLine):
            raise ValueError("no existe el eje '%s'" % eje)
        e = llamar("GetGeneralData", bm.LayoutLine.GetGeneralData, eje)
        if ini < e[9] - TOL or fin > e[10] + TOL:
            raise ValueError("el eje va de la estacion %s a la %s" % (e[9], e[10]))
        nombre, ln = nombre_valido("carril", nombre), bm.Lane
        if nombre in self._nombres(ln):
            raise ErrorApi("el carril '%s' ya existe; use otro nombre" % nombre)
        self._crear("carril", nombre, ln.AddNewFromLayoutLine, nombre, eje)
        llamar("SetLaneFromLayoutLine", ln.SetLaneFromLayoutLine, nombre, 2, [eje, eje], [ini, fin],
               [desfase, desfase], [ancho, ancho], [0.0, 0.0], 0, "Default", False, False,
               PASO_A_LO_LARGO, PASO_A_LO_ANCHO, True, True, MIN_POR_LUZ, MIN_POR_CARRIL, -1, "")
        # Color y Notes entran aunque sea una lectura: asi lo exige la biblioteca de tipos.
        g = llamar("GetLaneFromLayoutLine", ln.GetLaneFromLayoutLine, nombre, 0, [], [], [], [], [], 0, "",
                   False, False, 0.0, 0.0, False, False, 0.0, 0.0, 0, "")
        igual("estaciones", g[2], [ini, fin])
        igual("desfase", g[3], [desfase, desfase])
        igual("ancho", g[4], [ancho, ancho])
        return ok(carril=nombre, eje=eje, estaciones=[ini, fin], desfase=desfase, ancho=ancho)

    @herramienta
    def crear_vehiculo(self, perfil: str, componente: str, ancho_eje: float | None = None,
                       ancho_carga_carril: float | None = None) -> dict:
        """Crea '<perfil>-CAMION' o '<perfil>-TANDEM' con la carga de carril simultanea del perfil.
        Los anchos transversales no estan en cargas.py y no se suponen: sin ancho_eje el eje es puntual; sin
        ancho_carga_carril la carga de carril ocupa todo el ancho del carril."""
        perfil, datos = obtener_perfil(perfil)
        filas = tramos(datos, componente)
        eje = None if ancho_eje is None else positivo("ancho_eje", ancho_eje)
        franja = None if ancho_carga_carril is None else positivo("ancho_carga_carril", ancho_carga_carril)
        im, n = 1 + datos["IM"], len(filas)
        tipos, dmin, dmax, p = (list(c) for c in zip(*filas))
        ejes = [v * im for v in p]
        carril = [datos["carril_kN_m"]] * n
        vh = self._bm().Vehicle
        nombre = self._alta("vehiculo", vh, "%s-%s" % (perfil, componente.upper()))
        tipo_franja = [CARRIL_COMPLETO if franja is None else ANCHO_FIJO] * n
        tipo_eje = [UN_PUNTO if eje is None else DOS_PUNTOS] * n
        llamar("SetVerticalLoads", vh.SetVerticalLoads, nombre, 1.0, 1.0, n, tipos, dmin, dmax, carril,
               tipo_franja, [franja or 0.0] * n, ejes, tipo_eje, [eje or 0.0] * n)
        g = llamar("GetVerticalLoads", vh.GetVerticalLoads, nombre)
        igual("factores de escala", g[:2], [1.0, 1.0])
        for que, i, esperado in (("tipos de tramo", 3, tipos), ("separacion minima", 4, dmin),
                                 ("separacion maxima", 5, dmax), ("carga de carril", 6, carril), ("ejes", 9, ejes)):
            igual(que, g[i], esperado)
        igual("ancho de la carga de carril", g[7], tipo_franja)
        igual("reparto del eje", g[10][:n - 1], tipo_eje[:n - 1])   # el tramo trasero no lleva eje
        if franja is not None:
            igual("metros de la carga de carril", g[8], [franja] * n)
        if eje is not None:
            igual("metros entre ruedas", g[11][:n - 1], [eje] * (n - 1))
        nota = "Ejes multiplicados por 1+IM=%.2f; carga de carril sin amplificar. Perfil %s." % (im, perfil)
        llamar("SetNotes", vh.SetNotes, nombre, nota)
        return ok(vehiculo=nombre, perfil=perfil, ejes_con_IM_kN=list(g[9][:n - 1]), ejes_sin_IM_kN=p[:n - 1],
                  IM=datos["IM"], carril_kN_m=datos["carril_kN_m"], fuente=datos["fuente"],
                  reparto_eje="puntual" if eje is None else "dos puntos a %g m" % eje,
                  ancho_carga_carril="todo el carril" if franja is None else "%g m" % franja,
                  aviso=AVISOS.get(perfil, ""))

    @herramienta
    def crear_caso_movil(self, nombre: str, perfil: str, carriles: list[str]) -> dict:
        """Caso de carga movil con el camion y el tandem del perfil (envolvente) en los carriles dados, con los
        factores de presencia multiple del perfil. Antes hay que crear los dos vehiculos con crear_vehiculo."""
        perfil, datos = obtener_perfil(perfil)
        nombre, carriles = nombre_valido("caso", nombre), list(carriles)
        presencia = datos["presencia_multiple"]
        if not carriles or len(set(carriles)) != len(carriles) or len(carriles) > max(presencia):
            raise ValueError("carriles: de 1 a %d nombres sin repetir" % max(presencia))
        m, bm = self._editable(), self._bm()
        vehiculos = ["%s-%s" % (perfil, c.upper()) for c in COMPONENTES]
        for que, coleccion, pedidos in (("vehiculo", bm.Vehicle, vehiculos), ("carril", bm.Lane, carriles)):
            faltan = sorted(set(pedidos) - set(self._nombres(coleccion)))
            if faltan:
                raise ValueError("%s sin definir: %s" % (que, ", ".join(faltan)))
        if nombre in self._nombres(m.LoadCases):
            raise ErrorApi("el caso '%s' ya existe; use otro nombre" % nombre)
        clase = "CLASE-" + nombre
        vc = bm.VehicleClass
        if clase in self._nombres(vc, CLASES_DE_USUARIO):
            raise ErrorApi("la clase '%s' ya existe; use otro nombre de caso" % clase)
        self._crear("clase", clase, vc.AddNew, clase, vehiculos, [1.0, 1.0])
        mv, factores = m.LoadCases.Moving, [presencia[i + 1] for i in range(len(carriles))]
        llamar("Moving.SetCase", mv.SetCase, nombre)
        self.altas = (*self.altas, "caso '%s'" % nombre)
        llamar("Moving.SetLoads", mv.SetLoads, nombre, 1, [clase], [1.0], [0.0], [0.0])
        llamar("Moving.SetLanesLoaded", mv.SetLanesLoaded, nombre, 1, len(carriles), carriles)
        llamar("Moving.SetMultiLaneSF", mv.SetMultiLaneSF, nombre, len(carriles), factores)
        igual("clase del caso", self._clases_del_caso(m, nombre), [clase])
        igual("carriles", llamar("Moving.GetLanesLoaded", mv.GetLanesLoaded, nombre, 1)[1], carriles)
        igual("presencia multiple", llamar("Moving.GetMultiLaneSF", mv.GetMultiLaneSF, nombre)[1], factores)
        return ok(caso=nombre, perfil=perfil, clase=clase, vehiculos=vehiculos, carriles=carriles,
                  presencia_multiple=factores, aviso=AVISOS.get(perfil, ""))

    @staticmethod
    def _clases_del_caso(m, caso: str) -> list[str]:
        """Clases de vehiculo del caso, leidas de la tabla: Moving.GetLoads devuelve 1 incluso en casos validos."""
        r = llamar("tabla " + TABLA_CASOS, m.DatabaseTables.GetTableForDisplayArray, TABLA_CASOS, [], "All")
        campos, datos = list(r[2]), list(r[4] or ())
        filas = [dict(zip(campos, datos[i:i + len(campos)])) for i in range(0, len(datos), len(campos))]
        return [f["VehClass"] for f in filas if f["Case"] == caso]
