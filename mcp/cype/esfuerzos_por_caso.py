"""Esfuerzos de ETABS por caso (CSV o CSV.GZ) + tabla de factores -> JSON de esfuerzos de CYPE Connect.

Entradas, en kN y m:
  esfuerzos: UniqueName, OutputCase, Station, P, V2, V3, T, M2, M3   (una fila por estacion)
  barras   : UniqueName, x1, y1, z1, x2, y2, z2                      (para casar con el modelo)
  factores : estado, combinacion, y una columna por caso; "(±)" en el nombre = caso espectral

Los casos espectrales son maximos sin signo y no simultaneos. De cada combinacion que los usa
salen dos: "+E" y "-E", con la suma de valores absolutos de los espectrales sumada o restada
componente a componente. Son envolventes: no cierran el equilibrio de nudos y se marcan "seismic".
Se toma la primera y la ultima estacion de cada barra como extremos I y J; si ETABS no da la
estacion 0 (brazo rigido), la distancia queda en rigidOffset y se cuenta en el resumen.
"""
from __future__ import annotations

import csv
import gzip
import math

import json_cype_connect as jcc


def _abrir(ruta: str):
    return gzip.open(ruta, "rt", encoding="utf-8-sig", newline="") if ruta.endswith(".gz") \
        else open(ruta, encoding="utf-8-sig", newline="")


def leer_casos(ruta: str) -> dict[str, dict[str, list]]:
    """{barra: {caso: [(estacion, esfuerzos) primera, (estacion, esfuerzos) ultima]}}"""
    res: dict[str, dict[str, list]] = {}
    with _abrir(ruta) as fh:
        for r in csv.DictReader(fh):
            est = float(r["Station"])
            f = {c: float(r[c]) for c in jcc.COLUMNAS}
            par = res.setdefault(r["UniqueName"], {}).setdefault(r["OutputCase"], [(est, f), (est, f)])
            if est < par[0][0]:
                par[0] = (est, f)
            if est > par[1][0]:
                par[1] = (est, f)
    return res


def casar(modelo: dict, barras_csv: str) -> tuple[dict[str, dict], dict]:
    """UniqueName -> barra del modelo, por coordenadas de los extremos al milimetro."""
    clave = lambda b, a, c, d: tuple(round(float(b[k]) * 1000) for k in (a, c, d))  # noqa: E731
    por_extremos = {(clave(b, "x1", "y1", "z1"), clave(b, "x2", "y2", "z2")): b for b in modelo["model"]["members"]}
    casadas, cuenta = {}, {"casadas": 0, "al_reves": 0, "sin_barra": 0}
    with _abrir(barras_csv) as fh:
        for r in csv.DictReader(fh):
            i, j = clave(r, "x1", "y1", "z1"), clave(r, "x2", "y2", "z2")
            if (i, j) in por_extremos:
                casadas[r["UniqueName"]] = por_extremos[(i, j)]
                cuenta["casadas"] += 1
            else:
                cuenta["al_reves" if (j, i) in por_extremos else "sin_barra"] += 1
    return casadas, cuenta


def leer_factores(ruta: str, solo: str | None = None) -> tuple[list[tuple[str, dict, dict]], list[str]]:
    """[(nombre, {caso: factor}, {espectral: factor})], [espectrales]. La primera columna agrupa
    (estado o variante); `solo` deja unicamente las filas de ese grupo."""
    combos, espectrales = [], []
    with _abrir(ruta) as fh:
        lector = csv.DictReader(fh)
        grupo = lector.fieldnames[0]
        casos = [c for c in lector.fieldnames if c not in (grupo, "combinacion")]
        espectrales = [c.split("(")[0].strip() for c in casos if "±" in c]
        for r in lector:
            if solo and r[grupo] != solo:
                continue
            fijos = {c: float(r[c]) for c in casos if "±" not in c and float(r[c])}
            esp = {c.split("(")[0].strip(): float(r[c]) for c in casos if "±" in c and float(r[c])}
            combos.append((f"{r[grupo]}: {r['combinacion']}", fijos, esp))
    return combos, espectrales


def cambiar_secciones(modelo: dict, casadas: dict[str, dict], barras_csv: str) -> dict:
    """Pone a cada barra la seccion de la columna `seccion` de la tabla (otra variante del mismo modelo)."""
    k_sec = {s["id"]: s for s in modelo["model"]["sections"]}
    cambios = {}
    with _abrir(barras_csv) as fh:
        for r in csv.DictReader(fh):
            b, nueva = casadas.get(r["UniqueName"]), r["seccion"]
            if not b or b["sectionId"] == nueva:
                continue
            if nueva not in k_sec:
                neutra = jcc.neutro.seccion_de_catalogo(nueva)
                s = jcc._seccion(neutra) if neutra else None
                if s is None:
                    raise ValueError(f"seccion sin medidas: {nueva}")
                k_sec[nueva] = s
                modelo["model"]["sections"].append(s)
            cambios[f"{b['sectionId']} -> {nueva}"] = cambios.get(f"{b['sectionId']} -> {nueva}", 0) + 1
            b["sectionId"] = nueva
    return cambios


def _nudos(modelo: dict) -> dict:
    return {(round(n["x"] * 1000), round(n["y"] * 1000), round(n["z"] * 1000)): n["guid"] for n in modelo["model"]["nodes"]}


def _lista(par: list, lado: int, vertical: int) -> list[float]:
    return jcc.a_ejes_cype(par[lado][1], +1 if lado == 0 else -1, vertical)


def construir(modelo: dict, casadas: dict[str, dict], casos: dict, combos: list, tipo: str = "rolledSteel") -> tuple[dict, dict]:
    """combos: [(nombre, {caso: factor}, {espectral: factor})]. Devuelve (JSON de esfuerzos, resumen)."""
    nudo_en = _nudos(modelo)
    ids, situacion = [], []
    for nombre, _, esp in combos:
        for sufijo in (("|+E", "|-E") if esp else ("",)):
            ids.append(nombre + sufijo)
            situacion.append("seismic" if esp else "persistent")
    miembros, sin_esf, brazo_max = [], 0, 0.0
    for unico, b in casadas.items():
        if unico not in casos:
            sin_esf += 1
            continue
        c = casos[unico]
        dx, dy, dz = b["x2"] - b["x1"], b["y2"] - b["y1"], b["z2"] - b["z1"]
        largo = math.sqrt(dx * dx + dy * dy + dz * dz)
        vertical = (1 if dz > 0 else -1) if math.hypot(dx, dy) < 1e-6 else 0
        ref = next(iter(c.values()))
        ri, rj = ref[0][0], max(0.0, largo - ref[1][0])
        brazo_max = max(brazo_max, ri, rj)
        lados = []
        for lado in (0, 1):
            filas = []
            for _, fijos, esp in combos:
                base = [0.0] * 6
                for caso, k in fijos.items():
                    base = [a + k * v for a, v in zip(base, _lista(c[caso], lado, vertical))]
                if not esp:
                    filas.append([round(v, 4) for v in base])
                    continue
                amp = [sum(k * abs(v) for k, v in ((esp[e], _lista(c[e], lado, vertical)[i]) for e in esp)) for i in range(6)]
                filas.append([round(a + v, 4) for a, v in zip(base, amp)])
                filas.append([round(a - v, 4) for a, v in zip(base, amp)])
            lados.append(filas)
        ni = nudo_en[(round(b["x1"] * 1000), round(b["y1"] * 1000), round(b["z1"] * 1000))]
        nj = nudo_en[(round(b["x2"] * 1000), round(b["y2"] * 1000), round(b["z2"] * 1000))]
        miembros.append({"guid": b["guid"], "nodeGuids": [ni, nj], "segments": [{
            "localPosI": 0.0, "rigidOffsetI": round(ri, 4), "localPosJ": round(largo, 6), "rigidOffsetJ": round(rj, 4),
            "isRigidSegment": "False",
            "forcesAtI": [{"combinationType": tipo, "forces": lados[0]}],
            "forcesAtJ": [{"combinationType": tipo, "forces": lados[1]}]}]})
    fuerzas = {"loadCombinationGroups": [{"combinationType": tipo, "combinationsList": [
        {"combinationId": i, "loadSituation": s, "loadDuration": "permanent"} for i, s in zip(ids, situacion)]}],
        "membersForces": miembros}
    return fuerzas, {"combinaciones": len(ids), "barras_con_esfuerzos": len(miembros), "barras_sin_esfuerzos": sin_esf,
                     "brazo_rigido_max_m": round(brazo_max, 4), "herramienta": jcc.HERRAMIENTA,
                     "sismicas": "envolventes +E/-E sin concomitancia; no cierran el equilibrio",
                     "convenio_de_signos": "N, Vz y My comprobados en CYPE Connect 2027.b con un portico inventado; Vy, Mx y Mz sin comprobar en CYPE (Mz corregido por equilibrio de momentos con ETABS 24)"}


def equilibrio_por_caso(modelo: dict, casadas: dict, casos: dict, caso: str) -> dict:
    """Equilibrio de fuerzas en los nudos con un solo caso con signo (por ejemplo, Dead)."""
    fuerzas, _ = construir(modelo, casadas, casos, [(caso, {caso: 1.0}, {})])
    return jcc.equilibrio(modelo, fuerzas)
