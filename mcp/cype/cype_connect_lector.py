"""Lector: JSON de geometria de CYPE Connect (.mgun) -> modelo neutro. Sirve para la ida y vuelta.

CYPE Connect no guarda apoyos, tipo de barra ni giro de origen: quedan en None y en `avisos`.
"""
from __future__ import annotations

import json
from pathlib import Path

import modelo_neutro as mn

_FORMAS = {"rolledI": ("I", {"ancho_ala": "flangeWidth", "espesor_ala": "flangeThickness", "canto": "overallDepth",
                             "espesor_alma": "webThickness"}),
           "circularTube": ("tubo_circular", {"diametro": "diameter", "espesor": "thickness"}),
           "rectangularTube": ("tubo_rectangular", {"ancho": "width", "canto": "depth", "espesor": "thickness"})}


def desde_cype_connect(ruta: str) -> dict:
    m = json.loads(Path(ruta).read_text(encoding="utf-8"))["model"]
    org = lambda tipo, nombre, guid=None: {"programa": "CYPE Connect", "tipo": tipo, "nombre": nombre, "guid": guid}  # noqa: E731
    mats = [{"id": x["id"], "origen": org("material", x["name"]), "tipo": "acero", "E_MPa": x["steel"]["E"],
             "poisson": x["steel"]["poissonCoef"], "alfa": x["steel"]["thermalExpansion"],
             "peso_kN_m3": x["steel"]["unitWeight"], "fy_MPa": x["steel"]["fy"], "fu_MPa": x["steel"]["fu"]}
            for x in m["materials"]]
    material_de = {b["sectionId"]: b["materialId"] for b in m["members"]}
    secs = []
    for x in m["sections"]:
        forma, campos = _FORMAS[x["type"]]
        d = x[x["type"]]
        secs.append({"id": x["id"], "origen": org(x["type"], d["name"]), "material": material_de.get(x["id"]),
                     "forma": forma, "catalogo": d["name"], "serie": d["series"],
                     "medidas_m": {k: d[v] for k, v in campos.items()}, "propiedades": None})
    por_xyz = {mn._clave((x["x"], x["y"], x["z"])): x for x in m["nodes"]}
    nudos = [{"id": "N" + x["name"], "origen": org("node", x["name"], x["guid"]), "x": x["x"], "y": x["y"],
              "z": x["z"], "apoyo": None} for x in m["nodes"]]
    barras = []
    for b in m["members"]:
        pi, pj = (b["x1"], b["y1"], b["z1"]), (b["x2"], b["y2"], b["z2"])
        barras.append({"id": b["guid"], "origen": org("member", b["guid"], b["guid"]), "tipo": None,
                       "nudo_i": "N" + por_xyz[mn._clave(pi)]["name"], "nudo_j": "N" + por_xyz[mn._clave(pj)]["name"],
                       "seccion": b["sectionId"], "eje_2": None, "eje_2_origen": None, "giro_origen_grados": None,
                       "punto_insercion": b.get("insertionPoint"), "desfases_m": None, "articulaciones": None})
    return {"contrato": mn.CONTRATO, "version": mn.VERSION, "representacion": "analitica",
            "unidades": dict(mn.UNIDADES), "origen": {"programa": "CYPE Connect", "archivo": Path(ruta).name},
            "materiales": mats, "secciones": secs, "listas_autoseleccion": [], "nudos": nudos, "barras": barras, "casos": [],
            "combinaciones": [], "espectro": None, "resultados": {},
            "avisos": ["CYPE Connect no guarda apoyos, tipo de barra, ejes de origen ni nombres de origen (null)."]}
