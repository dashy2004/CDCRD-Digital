"""Diagnostico del modelo abierto: busca, sin modificar nada, las trampas vistas en las pruebas vivas.

No es una revision de diseno. Cada aviso dice que mirar y por que; que no haya avisos no prueba que el modelo
este bien.
"""
from __future__ import annotations

from comun import herramienta, llamar, ok
from carga_viva import DOS_CAMIONES

APOYO_POR_DEFECTO, CABEZAL_POR_DEFECTO = -1.8288, -2.4384        # 6 y 8 pies, en m
TENDON_POR_DEFECTO = (0.15, 0.0002 / 0.3048, 0.00635)              # mu, k (1/m) y cuna de un tendon nuevo
CASO_MOVIL, NO_LINEAL, POR_ETAPAS = 9, 2, 2
TOL = 1e-4


def _es(valor: float, referencia: float) -> bool:
    return abs(valor - referencia) < TOL * max(1.0, abs(referencia))


class Diagnostico:
    """Mixin de Bridge: usa _modelo(), _nombres(), _pendientes(), _tendones() y _clases_del_caso()."""

    @herramienta
    def diagnosticar_modelo(self) -> dict:
        """Revisa el modelo abierto, sin cambiarlo, y lista avisos: cotas de apoyo por defecto, puentes sin
        actualizar, carga movil sin la regla del 90 % en puentes continuos, vehiculos de biblioteca, tendones con
        los parametros por defecto de CSiBridge, acortamiento declarado y pretensado sin etapas. Que no haya
        avisos no prueba que el modelo este bien."""
        m = self._modelo()
        bm = m.BridgeModeler_1
        avisos: list[dict] = []

        def avisa(que: str, donde: str, por_que: str) -> None:
            avisos.append({"aviso": que, "donde": donde, "por_que": por_que})

        puentes = self._nombres(bm.BridgeObject)
        for p in self._pendientes(bm.BridgeObject):
            avisa("puente sin actualizar", p, "el modelo enlazado no refleja los ultimos cambios")
        casos = self._nombres(m.LoadCases)
        tipos = {c: tuple(llamar("GetTypeOAPI_1", m.LoadCases.GetTypeOAPI_1, c)[:2]) for c in casos}
        hay_etapas = any(t == (NO_LINEAL, POR_ETAPAS) for t in tipos.values())
        continuo, tendones = False, 0
        for p in puentes:
            luces = list(llamar("GetSpanLayout", bm.BridgeObject.GetSpanLayout, p)[1])
            continuo = continuo or len(luces) > 1
            self._cotas(bm.BridgeObject, p, luces, avisa)
            tendones += self._revisar_tendones(bm.BridgeObject.PrestressTendonAssign, p, avisa)
        if tendones and not hay_etapas:
            avisa("pretensado sin caso por etapas", "%d tendones" % tendones,
                  "todo actua sobre la seccion compuesta y la losa recibe tension del tesado")
        vehiculos = self._nombres(bm.Vehicle)
        for v in vehiculos:
            g = llamar("GetVerticalLoads", bm.Vehicle.GetVerticalLoads, v)
            if not (_es(g[0], 1.0) and _es(g[1], 1.0)):
                avisa("vehiculo con factores de escala", "%s (%g y %g)" % (v, g[0], g[1]),
                      "es de biblioteca, no de un perfil declarado; el HL-93 de CSI no es el de la Unidad II del MOPC")
        if continuo:
            for c in (c for c, t in tipos.items() if t[0] == CASO_MOVIL):
                miembros = [x for clase in self._clases_del_caso(m, c)
                            for x in llamar("GetVehicleClass", bm.VehicleClass.GetVehicleClass, clase)[1]]
                if not any(x.endswith(DOS_CAMIONES) for x in miembros):
                    avisa("carga movil sin la regla del 90 %", c,
                          "en un puente continuo el momento negativo sobre pilas y la reaccion de pilas "
                          "interiores quedan cortos (Unidad II, Art. 69)")
        return ok(archivo=m.GetModelFilename(True), bloqueado=bool(m.GetModelIsLocked()), puentes=puentes,
                  casos=len(casos), vehiculos=len(vehiculos), tendones=tendones, caso_por_etapas=hay_etapas,
                  avisos=avisos, nota="Sin avisos no significa modelo correcto: solo se buscan trampas conocidas.")

    @staticmethod
    def _cotas(bo, puente: str, luces: list, avisa) -> None:
        for lado, nombre in ((1, "estribo inicial"), (2, "estribo final")):
            z = llamar("GetBearingAssignment", bo.AbutmentAssign.GetBearingAssignment, puente, lado)[3]
            zc = llamar("GetSubstructureAssignment", bo.AbutmentAssign.GetSubstructureAssignment, puente, lado)[2]
            if _es(z, APOYO_POR_DEFECTO) or _es(zc, CABEZAL_POR_DEFECTO):
                avisa("cota de apoyo por defecto", "%s, %s (apoyo %g, cabezal %g)" % (puente, nombre, z, zc),
                      "CSiBridge pone 6 y 8 pies bajo el eje, sin relacion con el canto del tablero")
        for luz in luces[:-1]:
            z = llamar("GetBearingAssignment", bo.BentAssign.GetBearingAssignment, puente, luz, 1)[3]
            zc = llamar("GetBentLocation", bo.BentAssign.GetBentLocation, puente, luz)[0]
            if _es(z, APOYO_POR_DEFECTO) or _es(zc, CABEZAL_POR_DEFECTO):
                avisa("cota de apoyo por defecto",
                      "%s, pila al final de %s (apoyo %g, cabezal %g)" % (puente, luz, z, zc),
                      "CSiBridge pone 6 y 8 pies bajo el eje, sin relacion con el canto del tablero")

    def _revisar_tendones(self, ta, puente: str, avisa) -> int:
        nombres = self._tendones(ta, puente)
        por_defecto, declarado = [], []
        for t in nombres:
            g = llamar("GetTendonLossParameters", ta.GetTendonLossParameters, puente, t)
            if all(_es(a, b) for a, b in zip(g[:3], TENDON_POR_DEFECTO)):
                por_defecto.append(t)
            if g[3] > 0 and llamar("GetGeneralParameters", ta.GetGeneralParameters, puente, t)[1] == 2:
                declarado.append(t)
        if por_defecto:
            avisa("tendon con las perdidas por defecto de CSiBridge", "%s: %d tendones" % (puente, len(por_defecto)),
                  "mu 0.15, k 0.0002 por pie y cuna de 6.35 mm no salen de ninguna memoria")
        if declarado:
            avisa("acortamiento elastico declarado en tendones modelados como elemento",
                  "%s: %d tendones" % (puente, len(declarado)), "el analisis ya lo calcula: queda contado dos veces")
        return len(nombres)
