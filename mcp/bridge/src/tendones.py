"""Tendones parabolicos de postensado en un tablero de vigas I prefabricadas (Bridge Modeler). kN, m.

Probado en vivo el 2026-12-17: trazado igual a la parabola pedida y fuerza a lo largo de la viga igual a
T0*exp(-(K*x + mu*alfa)) dentro de 0.2 %. Trampas de la API que este modulo rodea:
  - AddNew no devuelve el nombre real del tendon: se obtiene comparando Count antes y despues.
  - SetVerticalLayout no cambia el numero de puntos: antes hay que dar forma con QuickStartVerticalLayout.
  - CopyToAllGirders copia a las DEMAS vigas; pedirle que borre el original deja una viga sin cable.
"""
from __future__ import annotations

from comun import ErrorApi, finito, herramienta, igual, llamar, nombre_valido, ok, positivo

PRETENSADO = 34                              # eLoadPatternType.Prestress
VIGA_I_PREFABRICADA = 11
COMO_ELEMENTOS = 2
PARABOLA_4_PUNTOS = 6                        # forma de QuickStartVerticalLayout: inicio, centro, fin, fin
TIPOS, LONGITUDES = [1, 5, 4, 2], [1, 2, 2, 2]
TESADO = {"inicio": 1, "fin": 2, "ambos": 3}
POR_TENSION = 1
TOLERANCIA_PERFIL = 1e-3                     # m
AVISO_ACORTAMIENTO = ("perdida_acortamiento se resta ADEMAS del acortamiento que ya calcula el analisis con el "
                      "tendon como elemento: queda contado dos veces.")
DISCRETIZACION = 1.0                         # m, largo maximo de elemento de tendon (modelado, no norma)
AVISO_ELEMENTOS = ("El tendon se modela como elemento: al analizar, el acortamiento del hormigon le quita "
                   "fuerza (del orden del 9 % en el centro en la prueba viva). Lea la fuerza con "
                   "leer_fuerzas_por_viga antes de usarla.")


class Tendones:
    """Mixin de Bridge: usa _editable(), _bm(), _nombres() y self.altas."""

    @herramienta
    def crear_patron_pretensado(self, nombre: str) -> dict:
        """Patron de carga de tipo pretensado, con su caso estatico lineal del mismo nombre."""
        nombre, m = nombre_valido("patron", nombre), self._editable()
        if nombre in self._nombres(m.LoadPatterns) + self._nombres(m.LoadCases):
            raise ErrorApi("ya existe un patron o un caso llamado '%s'; use otro nombre" % nombre)
        llamar("LoadPatterns.Add", m.LoadPatterns.Add, nombre, PRETENSADO, 0.0, True)
        self.altas = (*self.altas, "patron '%s'" % nombre)
        for que, coleccion in (("patron", m.LoadPatterns), ("caso", m.LoadCases)):
            if nombre not in self._nombres(coleccion):
                raise ErrorApi("el %s '%s' no aparece al leer de vuelta" % (que, nombre))
        return ok(patron=nombre, caso=nombre)

    @staticmethod
    def _tendones(ta, puente: str) -> list:
        n, nombres = llamar("Count", ta.Count, puente)[:2]
        return [t for t in (nombres or ())[:n] if t]

    def _viga_del_tablero(self, m, puente: str) -> dict:
        """Luz unica, tablero de vigas I y eje: lo que hace falta para situar el cable."""
        bm = m.BridgeModeler_1
        if puente not in self._nombres(bm.BridgeObject):
            raise ValueError("no existe el puente '%s'" % puente)
        luces = llamar("GetSpanLayout", bm.BridgeObject.GetSpanLayout, puente)
        _luz, tableros, varia = llamar("GetDeckSectionAssigns", bm.BridgeObject.GetDeckSectionAssigns, puente)[:3]
        if len(luces[1]) != 1:
            raise ValueError("esta herramienta solo cubre puentes de una luz")
        if any(varia or ()):
            raise ValueError("el tablero varia a lo largo de la luz; esta herramienta no lo cubre")
        n, nombres, tipos = llamar("GetNameList", bm.DeckSection.GetNameList)[:3]
        if dict(zip(nombres[:n], tipos[:n])).get(tableros[0]) != VIGA_I_PREFABRICADA:
            raise ValueError("el tablero '%s' no es de vigas I prefabricadas" % tableros[0])
        t = bm.DeckSection.PrecastConcreteIGirder
        vigas = llamar("GetGeneralData", t.GetGeneralData, tableros[0])[1] + 2
        losa, _constante, cartelas = llamar("GetSlabThicknessData", t.GetSlabThicknessData, tableros[0])[:3]
        if any(abs(c) > 1e-9 for c in (cartelas or ())[:vigas]):
            raise ValueError("el tablero tiene cartela entre viga y losa; esta herramienta no la cubre")
        secciones = llamar("GetGirderSectionProperties", t.GetGirderSectionProperties, tableros[0])[1]
        cantos = {llamar("GetPrecastI_1", m.PropFrame.GetPrecastI_1, s)[3][0] for s in set(secciones[:vigas])}
        if len(cantos) != 1:
            raise ValueError("las vigas tienen cantos distintos")
        canto = cantos.pop()
        eje = llamar("GetLayoutLine", bm.BridgeObject.GetLayoutLine, puente)[0]
        g = llamar("GetGeneralData", bm.LayoutLine.GetGeneralData, eje)
        if abs(g[9]) > 1e-9:
            raise ValueError("el eje tiene pendiente; esta herramienta solo cubre ejes horizontales")
        return {"luz": luces[3][0], "vigas": vigas, "canto": canto, "fondo": g[6] - losa - canto}

    @staticmethod
    def _por_viga_de_tendones(ta, puente: str, tendones: list) -> dict:
        """Cuantos tendones tiene cada viga."""
        cuenta: dict = {}
        for t in tendones:
            viga = llamar("GetGeneralParameters", ta.GetGeneralParameters, puente, t)[0]
            cuenta[viga] = cuenta.get(viga, 0) + 1
        return cuenta

    @herramienta
    def crear_tendon_parabolico(self, puente: str, nombre: str, viga: int, material: str, area: float,
                                cota_centro: float, cota_anclaje: float, tension_gato: float, patron: str,
                                tesado: str, mu: float, k: float, hundimiento_cuna: float,
                                perdida_acortamiento: float = 0.0, perdida_fluencia: float = 0.0,
                                perdida_retraccion: float = 0.0, perdida_relajacion: float = 0.0) -> dict:
        """Tendon parabolico simetrico en una viga de un puente de una luz con vigas I prefabricadas.
        cota_centro y cota_anclaje: altura del cable sobre el FONDO de la viga, en el centro de la luz y en los
        dos anclajes (m). viga: 1 es la de la izquierda mirando hacia delante. area en m2; tension_gato y las
        perdidas diferidas en kPa; k en 1/m; hundimiento_cuna en m. tesado: 'inicio', 'fin' o 'ambos'.
        mu, k y hundimiento_cuna son obligatorios: los valores por defecto de CSiBridge no son los de ninguna
        memoria (0.15, 0.0002 por pie y 6.35 mm). Las perdidas diferidas valen 0 si no se dan; CSiBridge las
        resta uniformes a lo largo del cable. No declare perdida_acortamiento: con el tendon como elemento el
        analisis ya la incluye y se contaria dos veces.
        Limites: una luz, eje horizontal, tablero constante y sin cartela. La cota del fondo de la viga se
        calcula como cota del eje menos losa y canto; con peralte o desfase vertical no vale."""
        if tesado not in TESADO:
            raise ValueError("tesado debe ser uno de: " + ", ".join(TESADO))
        area, gato = positivo("area", area), positivo("tension_gato", tension_gato)
        yv, yp = finito("cota_centro", cota_centro), finito("cota_anclaje", cota_anclaje)
        perdidas = [finito(q, v) for q, v in (
            ("mu", mu), ("k", k), ("hundimiento_cuna", hundimiento_cuna), ("perdida_acortamiento", perdida_acortamiento),
            ("perdida_fluencia", perdida_fluencia), ("perdida_retraccion", perdida_retraccion),
            ("perdida_relajacion", perdida_relajacion))]
        if min(perdidas) < 0:
            raise ValueError("mu, k, hundimiento_cuna y las perdidas no pueden ser negativos")
        nombre, material = nombre_valido("tendon", nombre), nombre_valido("material", material)
        m = self._editable()
        d = self._viga_del_tablero(m, puente)
        if isinstance(viga, bool) or not isinstance(viga, int) or not 1 <= viga <= d["vigas"]:
            raise ValueError("viga debe ser un entero de 1 a %d" % d["vigas"])
        if not (0 < yv < d["canto"] and 0 < yp < d["canto"]):
            raise ValueError("las cotas del cable deben quedar dentro del canto de la viga (%g m)" % d["canto"])
        if patron not in self._nombres(m.LoadPatterns):
            raise ValueError("no existe el patron '%s'; use crear_patron_pretensado" % patron)
        if material not in self._nombres(m.PropMaterial):
            raise ValueError("no existe el material '%s'" % material)
        ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
        antes = self._tendones(ta, puente)
        if nombre in antes:
            raise ErrorApi("el tendon '%s' ya existe; use otro nombre" % nombre)
        try:
            llamar("AddNew", ta.AddNew, puente, nombre)
        finally:
            nuevos = sorted(set(self._tendones(ta, puente)) - set(antes))
            self.altas = (*self.altas, *("tendon '%s'" % t for t in nuevos))
        if len(nuevos) != 1:
            raise ErrorApi("AddNew devolvio 0 pero no aparecio exactamente un tendon nuevo: %s" % nuevos)
        if nuevos[0] != nombre:
            llamar("ChangeName", ta.ChangeName, puente, nuevos[0], nombre)
            self.altas = (*self.altas[:-1], "tendon '%s'" % nombre)
        llamar("SetGeneralParameters", ta.SetGeneralParameters, puente, nombre, viga, COMO_ELEMENTOS)
        llamar("SetTendonParameters", ta.SetTendonParameters, puente, nombre, TESADO[tesado], material, area,
               DISCRETIZACION)
        llamar("QuickStartVerticalLayout", ta.QuickStartVerticalLayout, puente, nombre, PARABOLA_4_PUNTOS, 0)
        forma = llamar("GetVerticalLayout", ta.GetVerticalLayout, puente, nombre)
        igual("forma del trazado", forma[1], TIPOS)
        perfil = llamar("GetTabulatedTendonProfile", ta.GetTabulatedTendonProfile, puente, nombre)
        referencia = perfil[3][0] - forma[4][0]             # cota global del plano desde el que mide CSiBridge
        distancias = [0.0, d["luz"] / 2, d["luz"], d["luz"]]
        cotas = [d["fondo"] + y - referencia for y in (yp, yv, yp, yp)]
        llamar("SetVerticalLayout", ta.SetVerticalLayout, puente, nombre, 4, TIPOS, LONGITUDES, distancias, cotas,
               [0.0] * 4)
        llamar("SetTendonLossParameters", ta.SetTendonLossParameters, puente, nombre, *perdidas)
        llamar("SetTendonLoad", ta.SetTendonLoad, puente, nombre, patron, POR_TENSION, gato)
        igual("viga y modelado", llamar("GetGeneralParameters", ta.GetGeneralParameters, puente, nombre),
              [viga, COMO_ELEMENTOS])
        igual("parametros", llamar("GetTendonParameters", ta.GetTendonParameters, puente, nombre),
              [TESADO[tesado], material, area, DISCRETIZACION])
        v = llamar("GetVerticalLayout", ta.GetVerticalLayout, puente, nombre)
        igual("puntos del trazado", v[0], 4)
        igual("distancias del trazado", v[3], distancias)
        igual("cotas del trazado", v[4], cotas)
        igual("perdidas", llamar("GetTendonLossParameters", ta.GetTendonLossParameters, puente, nombre), perdidas)
        igual("carga", llamar("GetTendonLoad", ta.GetTendonLoad, puente, nombre), [patron, POR_TENSION, gato])
        perfil = llamar("GetTabulatedTendonProfile", ta.GetTabulatedTendonProfile, puente, nombre)
        medio = d["luz"] / 2                            # perfil[4] es la distancia a lo largo del tendon
        error = max(abs((z - d["fondo"]) - (yv + (yp - yv) * ((s - medio) / medio)**2))
                    for s, z in zip(perfil[4][:perfil[0]], perfil[3][:perfil[0]]))
        if error > TOLERANCIA_PERFIL:
            raise ErrorApi("el perfil guardado se aparta %.3f m de la parabola pedida" % error)
        return ok(tendon=nombre, puente=puente, viga=viga, area_m2=area, tension_gato_kPa=gato,
                  fuerza_gato_kN=gato * area, tesado=tesado, mu=perdidas[0], k_por_m=perdidas[1],
                  hundimiento_cuna_m=perdidas[2], perdidas_diferidas_kPa=dict(zip(
                      ("acortamiento", "fluencia", "retraccion", "relajacion"), perdidas[3:])),
                  flecha_m=yp - yv, error_perfil_m=error,
                  aviso=AVISO_ELEMENTOS + (" " + AVISO_ACORTAMIENTO if perdidas[3] > 0 else ""))

    @herramienta
    def copiar_tendon_a_las_demas_vigas(self, puente: str, tendon: str) -> dict:
        """Copia un tendon a todas las demas vigas del puente, con el mismo trazado, perdidas y carga.
        El original se conserva. Los nombres de las copias los pone CSiBridge. Se niega si las demas vigas no
        tienen justo un tendon menos que la del original: asi no se copia dos veces el mismo cable."""
        m = self._editable()
        d = self._viga_del_tablero(m, puente)
        ta = m.BridgeModeler_1.BridgeObject.PrestressTendonAssign
        antes = self._tendones(ta, puente)
        if tendon not in antes:
            raise ValueError("no existe el tendon '%s'" % tendon)
        todas = range(1, d["vigas"] + 1)
        previo = self._por_viga_de_tendones(ta, puente, antes)
        origen = llamar("GetGeneralParameters", ta.GetGeneralParameters, puente, tendon)[0]
        if origen not in todas:
            raise ValueError("el tendon '%s' no esta asignado a una viga" % tendon)
        if any(previo.get(v, 0) != previo[origen] - 1 for v in todas if v != origen):
            raise ValueError("las demas vigas deben tener un tendon menos que la viga %d (%d); hay %s: "
                             "parece que este cable ya se copio" % (origen, previo[origen], dict(sorted(previo.items()))))
        try:
            llamar("CopyToAllGirders", ta.CopyToAllGirders, puente, tendon, False, [])
        finally:
            nuevos = sorted(set(self._tendones(ta, puente)) - set(antes))
            self.altas = tuple("tendon '%s'" % t for t in nuevos)
        ahora = self._por_viga_de_tendones(ta, puente, antes + nuevos)
        if len(nuevos) != d["vigas"] - 1 or any(ahora.get(v, 0) != previo[origen] for v in todas):
            raise ErrorApi("tras copiar no queda el mismo numero de tendones en cada viga: %s"
                           % dict(sorted(ahora.items())))
        carga = llamar("GetTendonLoad", ta.GetTendonLoad, puente, tendon)
        for t in nuevos:
            igual("carga de " + t, llamar("GetTendonLoad", ta.GetTendonLoad, puente, t), carga)
        return ok(puente=puente, original=tendon, copias=nuevos, tendones_en_el_puente=len(antes) + len(nuevos))

