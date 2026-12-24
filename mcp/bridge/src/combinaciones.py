"""Combinaciones lineales de casos (suma con factores). No lleva factores de ningun reglamento: los da quien llama.

Probado en vivo el 2026-12-21: una combinacion de un caso por etapas mas 0.8 de carga viva da en el fondo de la viga
lo mismo que la suma a mano, leida paso a paso. Se puede definir con el modelo bloqueado; queda en memoria y solo
pasa a disco si se guarda el modelo.
"""
from __future__ import annotations

from comun import ErrorApi, finito, herramienta, igual, llamar, nombre_valido, ok

SUMA_LINEAL, ES_CASO = 0, 0


class Combinaciones:
    """Mixin de Bridge: usa _en_carpeta_segura() y _nombres()."""

    @herramienta
    def crear_combinacion(self, nombre: str, casos: list[list]) -> dict:
        """Combinacion de suma lineal. casos: [[caso, factor], ...], con al menos dos casos ya definidos. Los
        factores son los del reglamento que aplique y los da quien llama. Para leerla, use leer_tensiones_viga
        o leer_fuerzas_por_viga con el nombre de la combinacion."""
        nombre, m = nombre_valido("combinacion", nombre), self._en_carpeta_segura()
        try:
            pares = [(nombre_valido("caso", c), finito("factor", f)) for c, f in casos]
        except (TypeError, ValueError) as e:
            raise ValueError("casos debe ser una lista de [caso, factor]: %s" % e) from e
        definidos = self._nombres(m.LoadCases)
        faltan = sorted({c for c, _ in pares} - set(definidos))
        if len(pares) < 2 or faltan or len({c for c, _ in pares}) != len(pares) or any(f == 0 for _, f in pares):
            raise ValueError("hacen falta dos o mas casos definidos, sin repetir y con factor distinto de 0%s"
                             % ("; sin definir: " + ", ".join(faltan) if faltan else ""))
        rc = m.RespCombo
        if nombre in self._nombres(rc) + definidos:
            raise ErrorApi("ya existe una combinacion o un caso llamado '%s'; use otro nombre" % nombre)
        llamar("RespCombo.Add", rc.Add, nombre, SUMA_LINEAL)
        self.altas = (*self.altas, "combinacion '%s'" % nombre)
        for caso, factor in pares:
            llamar("SetCaseList " + caso, rc.SetCaseList, nombre, ES_CASO, caso, factor)
        igual("tipo de combinacion", llamar("GetTypeOAPI", rc.GetTypeOAPI, nombre)[0], SUMA_LINEAL)
        g = llamar("GetCaseList", rc.GetCaseList, nombre)
        igual("casos de la combinacion", g[2], [c for c, _ in pares])
        igual("factores de la combinacion", g[3], [f for _, f in pares])
        return ok(combinacion=nombre, casos=[list(p) for p in pares], bloqueado=bool(m.GetModelIsLocked()),
                  aviso="Queda en memoria: se pierde al abrir otro modelo si no se guarda este.")
