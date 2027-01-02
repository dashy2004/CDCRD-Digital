"""Modelo neutro (o ETABS) -> JSON de CYPE Connect / StruBIM Steel (geometria .mgun y esfuerzos .mar3du).

Sigue la guia oficial "CYPE Connect and StruBIM Steel - JSON file specification guide"
(modelVersion 1). Donde el texto y el ejemplo de la guia no coinciden se usa el nombre
del EJEMPLO, que es un archivo completo: nodeMembersConnections, profilesGuids, nodeGuids.

Solo barras de acero. Unidades de salida: m, N/mm2, kN/m3, kN y kN.m.

El Uploader de CYPE solo deja elegir *.json: se escribe ademas una copia .json de cada archivo.
Convenio de esfuerzos (deducido del ejemplo de la guia; N, Vz y My confirmados en CYPE Connect
2027.b con un portico inventado; Vy, Mx y Mz sin confirmar): cada valor
es la accion de la barra sobre el nudo, en ejes locales de CYPE. Con los esfuerzos internos
de ETABS (P, V2, V3, T, M2, M3) y s = +1 en el extremo I, -1 en el extremo J:
  barra no vertical: x=1, z=2, y=-3  ->  [sP, -sV3, sV2, sT, -sM3, -sM2]
  barra vertical   : x=1, y=2*d, z=3*d (d = +1 si sube, -1 si baja)  ->  [sP, dsV2, dsV3, sT, -dsM2, dsM3]
El momento como vector es T e1 - M2 e2 + M3 e3 (el M2 de CSI va al reves): asi cierran fuerzas Y
momentos en los nudos de un portico 3D calculado en ETABS 24. El signo de M2 (Mz de CYPE, o My en
barras verticales) se corrigio por ese equilibrio el 2027-01-02 y NO esta confirmado en CYPE.
Se supone giro local nulo en ETABS (angulo 0); una barra con giro se rechaza.
"""
from __future__ import annotations

import argparse
import csv
import json
import math
import uuid
from pathlib import Path

import modelo_neutro as neutro

_B64 = "0123456789ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz_$"
_FUERZA_A_KN = {"N": 0.001, "KN": 1.0, "KGF": 0.00980665, "TONF": 9.80665, "LB": 0.0044482216, "KIP": 4.4482216}
_ESPACIO = uuid.UUID("6f1d0c2e-5a57-4b6e-9d0b-0c1a5e5f2027")
COLUMNAS = ("P", "V2", "V3", "T", "M2", "M3")
HERRAMIENTA = "json_cype_connect 2 (2027-01-02: M2 con signo corregido)"    # un .mar3du sin esta marca no vale


def guid(texto: str) -> str:
    """Identificador de 22 caracteres (estilo IFC), estable para un mismo texto."""
    n = uuid.uuid5(_ESPACIO, texto).int
    return "".join(_B64[(n >> (6 * i)) & 63] for i in range(21, -1, -1))


def _clave(xyz) -> tuple[int, int, int]:
    return tuple(round(c * 1000) for c in xyz)          # al milimetro


def _material(mat: dict) -> dict:
    falta = [c for c in ("E_MPa", "poisson", "alfa", "fy_MPa", "fu_MPa", "peso_kN_m3") if mat.get(c) is None]
    if falta:
        raise ValueError(f"material {mat['id']!r} sin {falta}")
    return {"id": mat["id"], "name": mat["id"], "type": "steel", "steel": {
        "E": mat["E_MPa"], "poissonCoef": mat["poisson"], "thermalExpansion": mat["alfa"],
        "unitWeight": mat["peso_kN_m3"], "fy": mat["fy_MPa"], "fu": mat["fu_MPa"]}}


def _seccion(sec: dict) -> dict | None:
    d, nombre = sec["medidas_m"], sec["catalogo"] or sec["id"]
    if sec["forma"] == "I":
        return {"id": sec["id"], "type": "rolledI", "rolledI": {
            "series": sec["serie"], "name": nombre, "flangeWidth": d["ancho_ala"], "flangeThickness": d["espesor_ala"],
            "overallDepth": d["canto"], "webThickness": d["espesor_alma"], "flangeSlope": 0.0, "filletRadius": 0.0}}
    if sec["forma"] == "tubo_circular":
        return {"id": sec["id"], "type": "circularTube", "circularTube": {
            "series": sec["serie"], "name": nombre, "diameter": d["diametro"], "thickness": d["espesor"],
            "manufacturingType": "Rolled"}}
    if sec["forma"] == "tubo_rectangular":
        return {"id": sec["id"], "type": "rectangularTube", "rectangularTube": {
            "series": sec["serie"], "name": nombre, "width": d["ancho"], "depth": d["canto"],
            "thickness": d["espesor"], "innerRadius": d["espesor"], "manufacturingType": "cold-formed"}}
    return None


_TIPO_ETABS = {"columna": "COLUMN", "viga": "BEAM", "diagonal": "BRACE"}


def geometria(entrada, tipos: set[str] | None = None, zmin: float | None = None) -> tuple[dict, dict]:
    """Escritor: modelo neutro -> (JSON de CYPE Connect, resumen). Solo barras de acero.

    `entrada` es un modelo neutro (dict) o, por comodidad, la ruta de un archivo de texto de ETABS.
    """
    n = entrada if isinstance(entrada, dict) else neutro.desde_etabs(entrada)
    tipos = tipos or {"COLUMN", "BEAM", "BRACE"}
    mat_de = {x["id"]: x for x in n["materiales"]}
    sec_de = {x["id"]: x for x in n["secciones"]}
    nudo_de = {x["id"]: x for x in n["nudos"]}
    mats, secs, nudos, barras, en_nudo = {}, {}, {}, [], {}
    resumen = {"entrada": entrada if isinstance(entrada, str) else n["origen"]["archivo"],
               "barras": 0, "por_tipo": {}, "omitidas": {}, "barras_etabs": {}}

    def omite(motivo: str):
        resumen["omitidas"][motivo] = resumen["omitidas"].get(motivo, 0) + 1

    def nudo(p: dict) -> str:
        c = _clave((p["x"], p["y"], p["z"]))
        if c not in nudos:
            nudos[c] = {"guid": guid(f"nudo {c}"), "name": str(len(nudos) + 1),
                        "x": c[0] / 1000, "y": c[1] / 1000, "z": c[2] / 1000}
        return nudos[c]["guid"]

    for b in n["barras"]:
        sec = sec_de.get(b["seccion"], {})
        mat = mat_de.get(sec.get("material"), {})
        tipo = _TIPO_ETABS.get(b["tipo"], (b["tipo"] or "sin tipo").upper())
        pi, pj = nudo_de[b["nudo_i"]], nudo_de[b["nudo_j"]]
        ci, cj = _clave((pi["x"], pi["y"], pi["z"])), _clave((pj["x"], pj["y"], pj["z"]))
        if b["tipo"] and tipo not in tipos:
            omite("tipo " + tipo)
            continue
        if mat.get("tipo") != "acero":
            omite("no es acero")
            continue
        if zmin is not None and max(pi["z"], pj["z"]) < zmin:
            omite("bajo zmin")
            continue
        if b["giro_origen_grados"]:
            omite("con giro local")
            continue
        if ci == cj:
            omite("largo nulo")
            continue
        if b["seccion"] not in secs:
            s = _seccion(sec)
            if s is None:
                omite("seccion sin medidas: " + b["seccion"])
                continue
            secs[b["seccion"]] = s
        nm = sec["material"]
        if nm not in mats:
            mats[nm] = _material(mat)
        g = guid(f"barra {b['id']}")
        gi, gj = nudo(pi), nudo(pj)
        barras.append({"guid": g, "x1": ci[0] / 1000, "y1": ci[1] / 1000, "z1": ci[2] / 1000,
                       "x2": cj[0] / 1000, "y2": cj[1] / 1000, "z2": cj[2] / 1000,
                       "insertionPoint": "center", "localRotation": 0.0, "displacementY": 0.0,
                       "displacementZ": 0.0, "materialId": nm, "sectionId": b["seccion"]})
        for gn in (gi, gj):
            en_nudo.setdefault(gn, []).append(g)
        resumen["barras_etabs"][b["id"]] = {"guid": g, "nudos": [gi, gj]}
        resumen["barras"] += 1
        resumen["por_tipo"][tipo] = resumen["por_tipo"].get(tipo, 0) + 1
    modelo = {"modelVersion": 1, "model": {
        "materials": list(mats.values()), "sections": list(secs.values()),
        "nodes": list(nudos.values()), "members": barras,
        "nodeMembersConnections": [{"nodeGuid": n, "membersGuids": gs} for n, gs in en_nudo.items()]}}
    resumen["nudos"] = len(nudos)
    resumen["informe_de_traduccion"] = {
        "igual": ["coordenadas de nudos (al milimetro)", "material de acero: E, Poisson, dilatacion, peso, fy, fu",
                  "medidas de perfiles I y tubos"],
        "equivalente": [
            "identificadores: guid de 22 caracteres derivado del id neutro (estable; no es el del programa de origen)",
            "ejes locales: los de CYPE (z en el plano vertical) en lugar de eje_2; solo barras sin giro",
            "tubo rectangular: radio interior = espesor, por no venir en el modelo",
            "perfil I: sin pendiente de ala ni radio de acuerdo (0)"],
        "sin_equivalente": {"barras omitidas": dict(resumen["omitidas"]),
                            "barras articuladas que pasan sin su articulacion": sum(
                                1 for b in n["barras"] if b["articulaciones"] is None
                                or any(v for e in b["articulaciones"].values() for v in e.values())),
                            "no pasan": ["apoyos", "articulaciones de extremo", "punto de insercion y desfases",
                                         "cargas", "espectro", "barras que no son de acero"]}}
    return modelo, resumen


def a_ejes_cype(f: dict, s: int, vertical: int) -> list[float]:
    """Esfuerzos internos de ETABS en una estacion -> [Fx, Fy, Fz, Mx, My, Mz] de CYPE."""
    if vertical:
        d = vertical
        v = [f["P"], d * f["V2"], d * f["V3"], f["T"], -d * f["M2"], d * f["M3"]]
    else:
        v = [f["P"], -f["V3"], f["V2"], f["T"], -f["M3"], -f["M2"]]
    return [round(s * x, 6) + 0.0 for x in v]


def ejes_cype(b: dict) -> tuple[tuple, tuple, tuple]:
    """Ejes locales x, y, z de CYPE (anexo 1 de la guia) de una barra sin giro, en globales."""
    d = (b["x2"] - b["x1"], b["y2"] - b["y1"], b["z2"] - b["z1"])
    n = math.sqrt(sum(c * c for c in d))
    x = tuple(c / n for c in d)
    if math.hypot(x[0], x[1]) < 1e-6:
        z = (0.0, 1.0, 0.0)
    else:
        h = math.hypot(x[0], x[1])                       # Z global menos su parte segun x
        z = (-x[0] * x[2] / h, -x[1] * x[2] / h, h)
    y = (z[1] * x[2] - z[2] * x[1], z[2] * x[0] - z[0] * x[2], z[0] * x[1] - z[1] * x[0])
    return x, y, z


def a_globales(b: dict, v: list[float]) -> list[float]:
    """[Fx, Fy, Fz, Mx, My, Mz] locales de CYPE -> mismos seis valores en ejes globales."""
    x, y, z = ejes_cype(b)
    return [v[k] * x[i] + v[k + 1] * y[i] + v[k + 2] * z[i] for k in (0, 3) for i in range(3)]


def equilibrio(modelo: dict, fuerzas: dict, omitir: tuple[str, ...] = ()) -> dict:
    """Suma, en cada nudo y combinacion, las fuerzas de todas sus barras en ejes globales.

    En un nudo sin carga ni apoyo la suma debe ser cero: es la prueba del convenio de signos.
    Solo cuenta nudos con esfuerzos en todas sus barras. `omitir`: combinaciones espectrales
    (maximos sin signo y no simultaneos: no cierran). Devuelve el peor residuo en kN.
    """
    por_guid = {b["guid"]: b for b in modelo["model"]["members"]}
    ids = [c["combinationId"] for g in fuerzas["loadCombinationGroups"] for c in g["combinationsList"]]
    cuales = [i for i, c in enumerate(ids) if c.split("|")[0] not in omitir]
    suma: dict[str, list] = {}
    cuenta: dict[str, int] = {}
    for mf in fuerzas["membersForces"]:
        b, seg = por_guid[mf["guid"]], mf["segments"]
        for nudo, lado, s in ((mf["nodeGuids"][0], "forcesAtI", seg[0]), (mf["nodeGuids"][-1], "forcesAtJ", seg[-1])):
            cuenta[nudo] = cuenta.get(nudo, 0) + 1
            acum = suma.setdefault(nudo, [[0.0] * 3 for _ in ids])
            for i in cuales:
                g = a_globales(b, s[lado][0]["forces"][i])
                for k in range(3):
                    acum[i][k] += g[k]
    completos = {c["nodeGuid"] for c in modelo["model"]["nodeMembersConnections"]
                 if cuenta.get(c["nodeGuid"]) == len(c["membersGuids"])}
    residuos = {n: max((math.sqrt(sum(c * c for c in suma[n][i])) for i in cuales), default=0.0) for n in completos}
    peor = max(residuos, key=residuos.get, default=None)
    return {"nudos_comprobados": len(residuos), "combinaciones": len(cuales),
            "residuo_max_kN": round(residuos[peor], 4) if peor else 0.0, "nudo_peor": peor,
            "nudos_que_cierran": sum(1 for r in residuos.values() if r < 0.01)}


def esfuerzos(modelo: dict, resumen: dict, tabla_csv, tipo_comb: str = "rolledSteel",
              sismicas: tuple[str, ...] = ()) -> dict:
    """Esfuerzos del modelo neutro (dict con `resultados.esfuerzos_barras`) -> JSON de esfuerzos.
    Tambien acepta la ruta de una tabla 'Element Forces' de ETABS en CSV, EN kN y m.

    Columnas: Story, Label (o Beam/Column/Brace), Output Case, Station, P, V2, V3, T, M2, M3
    y, si existe, Step Type (envolventes Max/Min: se guardan como combinaciones separadas,
    sin concomitancia, y se cuentan en el aviso).
    """
    por_guid = {b["guid"]: b for b in modelo["model"]["members"]}
    filas: dict[str, dict[str, list]] = {}
    combos: list[str] = []
    sin_barra = envolventes = 0
    if not isinstance(tabla_csv, dict):                  # por comodidad: tabla de ETABS -> neutro
        n = {"barras": [{"id": k} for k in resumen["barras_etabs"]], "casos": [], "resultados": {}}
        sin_barra = neutro.leer_esfuerzos_etabs(n, tabla_csv)["filas_de_barras_fuera_del_modelo"]
        tabla_csv = n
    for r in tabla_csv["resultados"]["esfuerzos_barras"]["filas"]:
        ref = resumen["barras_etabs"].get(r["barra"])
        if not ref:
            sin_barra += 1
            continue
        combo = r["caso"]
        if r["paso"]:
            combo += "|" + r["paso"]
            envolventes += 1
        if combo not in combos:
            combos.append(combo)
        filas.setdefault(ref["guid"], {}).setdefault(combo, []).append((r["posicion_m"], {c: r[c] for c in COLUMNAS}))
    miembros = []
    for nombre, ref in resumen["barras_etabs"].items():
        g = ref["guid"]
        if g not in filas:
            continue
        falta = [c for c in combos if c not in filas[g]]
        if falta:
            raise ValueError(f"la barra {nombre} no tiene esfuerzos para {falta}")
        b = por_guid[g]
        dx, dy, dz = b["x2"] - b["x1"], b["y2"] - b["y1"], b["z2"] - b["z1"]
        largo = math.sqrt(dx * dx + dy * dy + dz * dz)
        vertical = (1 if dz > 0 else -1) if math.hypot(dx, dy) < 1e-6 else 0
        en_i, en_j = [], []
        for c in combos:
            est = sorted(filas[g][c], key=lambda e: e[0])
            en_i.append(a_ejes_cype(est[0][1], +1, vertical))
            en_j.append(a_ejes_cype(est[-1][1], -1, vertical))
        miembros.append({"guid": g, "nodeGuids": ref["nudos"], "segments": [{
            "localPosI": 0.0, "rigidOffsetI": 0.0, "localPosJ": round(largo, 6), "rigidOffsetJ": 0.0,
            "isRigidSegment": "False",
            "forcesAtI": [{"combinationType": tipo_comb, "forces": en_i}],
            "forcesAtJ": [{"combinationType": tipo_comb, "forces": en_j}]}]})
    resumen["esfuerzos"] = {"combinaciones": len(combos), "barras_con_esfuerzos": len(miembros),
                            "filas_de_barras_fuera_del_modelo": sin_barra, "filas_de_envolvente": envolventes}
    return {"loadCombinationGroups": [{"combinationType": tipo_comb, "combinationsList": [
        {"combinationId": c, "loadSituation": "seismic" if c.split("|")[0] in sismicas else "persistent",
         "loadDuration": "permanent"} for c in combos]}], "membersForces": miembros}


def validar(modelo: dict, fuerzas: dict | None = None) -> list[str]:
    """Comprueba el JSON contra la guia. Lista vacia = sin faltas."""
    e: list[str] = []
    if modelo.get("modelVersion") != 1:
        e.append("modelVersion debe ser 1")
    mo = modelo.get("model", {})
    mats = {x.get("id") for x in mo.get("materials", [])}
    secs = {x.get("id") for x in mo.get("sections", [])}
    nudos = {x.get("guid") for x in mo.get("nodes", [])}
    barras = {x.get("guid") for x in mo.get("members", [])}
    for x in mo.get("materials", []):
        if x.get("type") not in ("steel", "timber") or x.get("type") not in x:
            e.append(f"material {x.get('id')}: tipo o propiedades")
        for c in ("E", "fy", "fu", "unitWeight"):
            if x.get("type") == "steel" and not x["steel"].get(c, 0) > 0:
                e.append(f"material {x.get('id')}: {c} no positivo")
    for x in mo.get("sections", []):
        if x.get("type") not in x or any(not isinstance(v, (int, float, str, bool)) or
                                         (isinstance(v, float) and not v > 0 and c not in ("flangeSlope", "filletRadius"))
                                         for c, v in x.get(x.get("type"), {}).items()):
            e.append(f"seccion {x.get('id')}: medidas")
    if len(nudos) != len(mo.get("nodes", [])) or len(barras) != len(mo.get("members", [])):
        e.append("identificadores repetidos")
    for b in mo.get("members", []):
        if b.get("materialId") not in mats or b.get("sectionId") not in secs:
            e.append(f"barra {b.get('guid')}: material o seccion sin definir")
        if (b["x1"], b["y1"], b["z1"]) == (b["x2"], b["y2"], b["z2"]):
            e.append(f"barra {b.get('guid')}: largo nulo")
    for c in mo.get("nodeMembersConnections", []):
        if c.get("nodeGuid") not in nudos or not set(c.get("membersGuids", [])) <= barras:
            e.append(f"conexion del nudo {c.get('nodeGuid')}: referencia suelta")
    if fuerzas is not None:
        n = {g["combinationType"]: len(g["combinationsList"]) for g in fuerzas.get("loadCombinationGroups", [])}
        for mf in fuerzas.get("membersForces", []):
            if mf.get("guid") not in barras or not set(mf.get("nodeGuids", [])) <= nudos:
                e.append(f"esfuerzos {mf.get('guid')}: barra o nudo sin definir")
            for s in mf.get("segments", []):
                for lado in ("forcesAtI", "forcesAtJ"):
                    for bloque in s.get(lado, []):
                        fs = bloque.get("forces", [])
                        if len(fs) != n.get(bloque.get("combinationType")) or any(len(f) != 6 for f in fs):
                            e.append(f"esfuerzos {mf.get('guid')}: {lado} no cuadra con las combinaciones")
    return e


def escribir(entrada, carpeta: str, nombre: str, tabla_csv: str | None = None,
             tipos: set[str] | None = None, zmin: float | None = None, sismicas: tuple[str, ...] = ()) -> dict:
    modelo, resumen = geometria(entrada, tipos, zmin)
    fuerzas = esfuerzos(modelo, resumen, tabla_csv, sismicas=sismicas) if tabla_csv else None
    resumen["faltas"] = validar(modelo, fuerzas)
    resumen["herramienta"] = HERRAMIENTA
    resumen["convenio_de_signos"] = "N, Vz y My comprobados en CYPE Connect 2027.b con un portico inventado; Vy, Mx y Mz sin comprobar en CYPE (Mz corregido por equilibrio de momentos con ETABS 24)"
    if fuerzas:
        resumen["equilibrio_de_nudos"] = equilibrio(modelo, fuerzas, sismicas)
        resumen["espectrales_aparte"] = list(sismicas) and "sin signo y no simultaneas: no entran en el equilibrio"
    destino = Path(carpeta)
    destino.mkdir(parents=True, exist_ok=True)
    pares = [(".mgun", "_geometria.json", modelo)] + ([(".mar3du", "_esfuerzos.json", fuerzas)] if fuerzas else [])
    resumen["archivos"] = []
    for ext, copia, datos in pares:                      # la copia .json es la que acepta el Uploader
        for final in (ext, copia):
            (destino / f"{nombre}{final}").write_text(json.dumps(datos, indent=1), encoding="utf-8")
            resumen["archivos"].append(str(destino / f"{nombre}{final}"))
    with open(destino / f"{nombre}.identificadores.csv", "w", newline="", encoding="utf-8") as fh:
        w = csv.writer(fh)                                # para volver: CYPE Connect no guarda el origen
        w.writerow(["id", "guid_cype", "nudo_i_cype", "nudo_j_cype"])
        w.writerows([k, v["guid"], *v["nudos"]] for k, v in resumen["barras_etabs"].items())
    (destino / f"{nombre}.resumen.json").write_text(json.dumps(resumen, ensure_ascii=False, indent=1), encoding="utf-8")
    return resumen


if __name__ == "__main__":
    a = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    a.add_argument("entrada")
    a.add_argument("carpeta")
    a.add_argument("nombre")
    a.add_argument("--esfuerzos", help="CSV de 'Element Forces' de ETABS en kN y m")
    a.add_argument("--tipos", default="COLUMN,BEAM,BRACE")
    a.add_argument("--zmin", type=float)
    a.add_argument("--sismicas", default="", help="combinaciones sismicas, separadas por coma")
    o = a.parse_args()
    r = escribir(o.entrada, o.carpeta, o.nombre, o.esfuerzos, set(o.tipos.upper().split(",")), o.zmin,
                 tuple(c for c in o.sismicas.split(",") if c))
    print(json.dumps({c: v for c, v in r.items() if c != "barras_etabs"}, ensure_ascii=False, indent=1))
