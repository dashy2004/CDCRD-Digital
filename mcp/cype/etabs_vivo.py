"""Comprobacion contra ETABS abierto por su OAPI (documentada por CSI): ejes locales leidos del programa.

Lanza una instancia propia de la version pedida, crea en un modelo NUEVO las barras del modelo
neutro, lee `FrameObj.GetTransformationMatrix` de cada una y la compara con `eje_2` calculado.
No guarda nada y cierra solo la instancia que lanzo. Uso: python etabs_vivo.py modelo.e2k [24]
(File.OpenFile de un .e2k inventado devolvio 0 en ETABS 24.0.0 pero no creo ninguna barra.)
"""
from __future__ import annotations

import json
import sys

import modelo_neutro as mn


def ejes_leidos(neutro: dict, version: str = "24", giros: dict[str, float] | None = None) -> dict:
    """Crea las barras del modelo neutro en un modelo NUEVO de ETABS (sin secciones ni cargas), les
    pone el giro de `giros` (id -> grados) y lee la matriz de ejes locales de cada una."""
    import comtypes.client
    exe = rf"C:\Program Files\Computers and Structures\ETABS {version}\ETABS.exe"
    helper = comtypes.client.CreateObject("ETABSv1.Helper")
    helper = helper.QueryInterface(comtypes.gen.ETABSv1.cHelper)
    etabs = helper.CreateObject(exe)
    etabs.ApplicationStart()
    try:
        sap = etabs.SapModel
        info = {"version": sap.GetVersion()[0], "retornos": {"InitializeNewModel": sap.InitializeNewModel(6),  # kN, m, C
                                                             "NewBlank": sap.File.NewBlank()}, "barras": {}}
        xyz = {p["id"]: (p["x"], p["y"], p["z"]) for p in neutro["nudos"]}
        for b in neutro["barras"]:
            r = sap.FrameObj.AddByCoord(*xyz[b["nudo_i"]], *xyz[b["nudo_j"]], "")
            nombre, giro = r[0], (giros or {}).get(b["id"], 0.0)
            if giro:
                info["retornos"][f"SetLocalAxes {b['id']}"] = sap.FrameObj.SetLocalAxes(nombre, giro)
            m = sap.FrameObj.GetTransformationMatrix(nombre, [0.0] * 9, True)
            valores = m[0]                               # 3x3 por filas: columnas = ejes 1, 2, 3 en globales
            info["barras"][b["id"]] = {"nombre_etabs": nombre, "giro": giro, "ret": m[-1],
                                       "eje_2": [round(valores[k], 9) + 0.0 for k in (1, 4, 7)]}
        return info
    finally:
        etabs.ApplicationExit(False)


if __name__ == "__main__":
    n = mn.desde_etabs(sys.argv[1])
    giros = {"C2@P1": 30.0, "B2@P1": 20.0}               # una columna y una viga giradas, para probar la regla
    leido = ejes_leidos(n, sys.argv[2] if len(sys.argv) > 2 else "24", giros)
    xyz = {p["id"]: (p["x"], p["y"], p["z"]) for p in n["nudos"]}
    for b in n["barras"]:
        d = leido["barras"][b["id"]]
        d["eje_2_calculado"] = mn.eje_2_csi(xyz[b["nudo_i"]], xyz[b["nudo_j"]], giros.get(b["id"], 0.0))
        d["igual"] = max(abs(a - c) for a, c in zip(d["eje_2"], d["eje_2_calculado"])) < 1e-6
    print(json.dumps(leido, indent=1))
