"""Carpeta `cype-<disciplina>` para la memoria de la app CDCRD Digital (capitulos propios, contrato v1).

  cype-uniones/
    capitulo.json          texto y tablas; ningun numero escrito a mano
    datos/resultado.json   datos sueltos, citados con {{uniones_res.…}}
    datos/uniones.csv      una fila por union           (fuente "uniones_tabla")
    datos/barras.csv       una fila por barra y extremo (fuente "uniones_barras")
    img/                   capturas de CYPE (200 ppp o mas)
    origen.json            tipo "cype", version 1, disciplina, programa, norma, sha256 de listados, avisos

Unidades en el nombre de la columna; punto decimal; UTF-8. Lo que no se leyo de CYPE queda
vacio y va a `avisos`. CUMPLE / NO CUMPLE no se escribe aqui: lo decide la memoria.
Funcion pura de archivos a resultado: no abre ventanas ni CYPE.
"""
from __future__ import annotations

import csv
import hashlib
import json
import math
from pathlib import Path

import json_cype_connect as jcc

BARRAS = ["union", "barra", "seccion", "extremo", "largo_m", "N_max_kN", "comb_N_max", "N_min_kN", "comb_N_min",
          "V_max_kN", "comb_V_max", "M_max_kNm", "comb_M_max", "articulada_en_el_modelo"]
UNIONES = ["union", "x_m", "y_m", "z_m", "barras", "barra_que_manda", "seccion_que_manda", "N_mayor_kN",
           "V_mayor_kN", "M_mayor_kNm", "barras_articuladas", "residuo_equilibrio_kN", "carga_directa_kN",
           "residuo_con_carga_directa_kN", "residuo_relativo", "elemento_que_manda_cype", "demanda_cype", "capacidad_cype",
           "unidad_cype", "uso_cype", "veredicto_cype", "listado_cype"]


def nudo_en(modelo: dict, x: float, y: float, z: float, tol: float = 0.005) -> dict:
    cerca = [n for n in modelo["model"]["nodes"] if math.dist((n["x"], n["y"], n["z"]), (x, y, z)) <= tol]
    if len(cerca) != 1:
        raise ValueError(f"en ({x}, {y}, {z}) hay {len(cerca)} nudos; se esperaba uno")
    return cerca[0]


def union(nombre: str, modelo: dict, fuerzas: dict, nudo: dict, nombres: dict[str, str] | None = None, neutro: dict | None = None) -> tuple[list[dict], dict]:
    """Filas de barras del nudo y la fila de la union. N = axil interno, traccion positiva.
    Con el modelo `neutro`, cada barra dice si llega articulada a ese extremo (si, parcial, no);
    CYPE Connect no recibe ese dato: quien modele la union la elige con esta lista."""
    sueltas = {jcc.guid(f"barra {b['id']}"): b["articulaciones"] for b in (neutro or {}).get("barras", [])}

    def articulada(g: str, extremo: str) -> str:
        a = (sueltas.get(g) or {}).get(extremo.lower())
        return "" if a is None else {2: "si", 1: "parcial", 0: "no"}[a["m2"] + a["m3"]]

    por_guid = {b["guid"]: b for b in modelo["model"]["members"]}
    ids = [c["combinationId"] for g in fuerzas["loadCombinationGroups"] for c in g["combinationsList"]]
    con_signo = [i for i, c in enumerate(ids) if "|" not in c]           # sin envolventes +E/-E ni Max/Min
    nombres = nombres or {}
    filas, suma, directa = [], [[0.0] * 3 for _ in ids], [[0.0] * 3 for _ in ids]
    for mf in fuerzas["membersForces"]:
        for k, extremo, lado, s in ((0, "I", "forcesAtI", +1), (-1, "J", "forcesAtJ", -1)):
            if mf["nodeGuids"][k] != nudo["guid"]:
                continue
            b = por_guid[mf["guid"]]
            f = mf["segments"][k][lado][0]["forces"]
            seg = mf["segments"][0]
            libre = seg["localPosJ"] - seg["rigidOffsetI"] - seg["rigidOffsetJ"]
            tramo = seg["rigidOffsetI" if extremo == "I" else "rigidOffsetJ"]
            for i in con_signo:
                suma[i] = [a + c for a, c in zip(suma[i], jcc.a_globales(b, f[i])[:3])]
                if tramo and libre > 0:      # carga de la barra por metro (su propio equilibrio) x tramo rigido
                    gi = jcc.a_globales(b, seg["forcesAtI"][0]["forces"][i])
                    gj = jcc.a_globales(b, seg["forcesAtJ"][0]["forces"][i])
                    directa[i] = [a + (p + q) / libre * tramo for a, p, q in zip(directa[i], gi, gj)]
            n = [s * v[0] for v in f]
            v = [math.hypot(x[1], x[2]) for x in f]
            m = [math.hypot(x[4], x[5]) for x in f]
            mayor = lambda lista: max(range(len(lista)), key=lista.__getitem__)  # noqa: E731
            i_max, i_min, i_v, i_m = mayor(n), mayor([-x for x in n]), mayor(v), mayor(m)
            largo = math.dist((b["x1"], b["y1"], b["z1"]), (b["x2"], b["y2"], b["z2"]))
            filas.append(dict(zip(BARRAS, [
                nombre, nombres.get(b["guid"], b["guid"]), b["sectionId"], extremo, round(largo, 3),
                round(n[i_max], 1), ids[i_max], round(n[i_min], 1), ids[i_min],
                round(v[i_v], 1), ids[i_v], round(m[i_m], 1), ids[i_m], articulada(b["guid"], extremo)])))
    if not filas:
        raise ValueError(f"union {nombre}: ninguna barra con esfuerzos llega a ese nudo")
    manda = max(filas, key=lambda r: max(abs(r["N_max_kN"]), abs(r["N_min_kN"])))
    mayor_esfuerzo = max(abs(manda["N_max_kN"]), abs(manda["N_min_kN"]))
    norma = lambda v: math.sqrt(sum(c * c for c in v))  # noqa: E731
    residuo = max((norma(suma[i]) for i in con_signo), default=0.0)
    con_carga = max((norma([a + c for a, c in zip(suma[i], directa[i])]) for i in con_signo), default=0.0)
    cargas = [{"union": nombre, "combinacion": ids[i], "Fx_kN": round(directa[i][0], 3), "Fy_kN": round(directa[i][1], 3),
               "Fz_kN": round(directa[i][2], 3), "residuo_de_barras_kN": round(norma(suma[i]), 3),
               "residuo_con_carga_kN": round(norma([a + c for a, c in zip(suma[i], directa[i])]), 3)} for i in con_signo]
    return filas, dict(zip(UNIONES, [
        nombre, nudo["x"], nudo["y"], nudo["z"], len(filas), manda["barra"], manda["seccion"],
        max(abs(manda["N_max_kN"]), abs(manda["N_min_kN"])), max(r["V_max_kN"] for r in filas),
        max(r["M_max_kNm"] for r in filas), sum(1 for r in filas if r["articulada_en_el_modelo"] == "si") if neutro else "",
        round(residuo, 3), round(max((norma(directa[i]) for i in con_signo), default=0.0), 3), round(con_carga, 3),
        round(con_carga / mayor_esfuerzo, 5) if mayor_esfuerzo else "", "", "", "", "", "", "", ""])) | {"_cargas": cargas}


def _csv(ruta: Path, cabecera: list[str], filas: list[dict]) -> None:
    with open(ruta, "w", newline="", encoding="utf-8") as fh:
        w = csv.DictWriter(fh, fieldnames=cabecera)
        w.writeheader()
        w.writerows(filas)


def sha256(ruta: str) -> str:
    return hashlib.sha256(Path(ruta).read_bytes()).hexdigest()


def carpeta_uniones(destino: str, obra: str, uniones: list[tuple[list[dict], dict]], norma: str, fecha: str,
                    programa: str = "CYPE Connect", version: str = "2027.b", listados: list[str] | None = None,
                    avisos: list[str] | None = None, limite_residuo_kN: float = 0.5, licencia: str = "educativa",
                    tolerancia_relativa: float = 0.001) -> dict:
    """Escribe la carpeta `cype-uniones` y devuelve `origen.json`. `uniones`: salidas de `union()`."""
    raiz = Path(destino) / "cype-uniones"
    (raiz / "datos").mkdir(parents=True, exist_ok=True)
    (raiz / "img").mkdir(exist_ok=True)
    avisos = list(avisos or [])
    cargas = [c for _, u in uniones for c in u.get("_cargas", [])]
    filas_u = [{k: v for k, v in u.items() if k != "_cargas"} for _, u in uniones]
    for u in filas_u:
        relativo = u.get("residuo_relativo")
        if relativo != "" and relativo is not None and relativo > tolerancia_relativa:
            avisos.append(f"Union {u['union']}: barras + carga directa dejan {u['residuo_con_carga_directa_kN']} kN "
                          f"({relativo:.2%} del mayor axil); pasa de la tolerancia {tolerancia_relativa:.2%}.")
        if u.get("carga_directa_kN"):
            avisos.append(f"Union {u['union']}: hasta {u['carga_directa_kN']} kN de carga repartida caen en los tramos "
                          "rigidos de las barras y llegan directos al nudo (datos/carga_directa.csv). En CYPE hay que "
                          "aplicarla a mano; por omision, a la barra que sigue continua. Con peso propio se sobrestima "
                          "algo: ETABS no pesa el tramo rigido.")
        if u["residuo_equilibrio_kN"] >= limite_residuo_kN and (relativo in ("", None) or relativo > tolerancia_relativa):
            avisos.append(f"Union {u['union']}: el nudo no cierra el equilibrio ({u['residuo_equilibrio_kN']} kN); "
                          f"pasa del limite de {limite_residuo_kN} kN: falta alguna pieza o carga en el modelo de acero. "
                          "Sus esfuerzos no se usan para dimensionar hasta anadir lo que falta.")
        if u["uso_cype"] == "":
            avisos.append(f"Union {u['union']}: sin resultado de CYPE (no calculada o listado sin leer).")
    avisos.append("Convenio de signos del JSON: N, Vz y My comprobados en CYPE Connect 2027.b con un portico inventado; Vy, Mx y Mz sin comprobar en CYPE (Mz corregido por equilibrio de momentos con ETABS 24).")
    avisos.append("Combinaciones sismicas (+E / -E): envolventes de casos espectrales; el maximo de cada esfuerzo "
                  "no es simultaneo con los demas. Revisar aparte las que cambian el signo del axil.")
    _csv(raiz / "datos" / "uniones.csv", UNIONES, filas_u)
    _csv(raiz / "datos" / "carga_directa.csv", ["union", "combinacion", "Fx_kN", "Fy_kN", "Fz_kN", "residuo_de_barras_kN",
                                                 "residuo_con_carga_kN"], cargas)
    _csv(raiz / "datos" / "barras.csv", BARRAS, [f for fs, _ in uniones for f in fs])
    resultado = {"programa": programa, "version": version, "obra": obra, "norma": norma, "uniones": len(filas_u),
                 "licencia": licencia, "limite_residuo_kN": limite_residuo_kN,
                 "uniones_con_resultado": sum(1 for u in filas_u if u["uso_cype"] != ""),
                 "axil_mayor_kN": max(u["N_mayor_kN"] for u in filas_u),
                 "union_del_axil_mayor": max(filas_u, key=lambda u: u["N_mayor_kN"])["union"]}
    (raiz / "datos" / "resultado.json").write_text(json.dumps(resultado, ensure_ascii=False, indent=1), encoding="utf-8")
    capitulo = {"titulo": "Uniones de acero: contraste con {{uniones_res.programa}}", "lugar": "al_final", "estado": "provisional",
                "contenido": [
        {"parrafo": "Las uniones se comprobaron además con {{uniones_res.programa}} {{uniones_res.version}}, con la norma {{uniones_res.norma}}. "
                    "Es un **contraste** de la comprobación principal: no sustituye a esta ni verifica el Código. "
                    "Los listados del programa son de una versión {{uniones_res.licencia}} y llevan esa marca en cada página."},
        {"parrafo": "Los esfuerzos de cada barra salen del modelo de análisis, combinados con los factores de la memoria. "
                    "Se comprobaron {{uniones_res.uniones|0}} uniones; {{uniones_res.uniones_con_resultado|0}} tienen resultado del programa. "
                    "El mayor axil es {{uniones_res.axil_mayor_kN|1}} kN, en la unión {{uniones_res.union_del_axil_mayor}}."},
        {"parrafo": "En las combinaciones con sismo, los casos espectrales se suman y se restan como envolventes: el máximo "
                    "de cada esfuerzo no ocurre a la vez que los demás. Un nudo se da por bueno si la suma de las fuerzas "
                    "de sus barras, en las combinaciones con signo, no pasa de {{uniones_res.limite_residuo_kN|1}} kN; "
                    "si pasa, falta una pieza o una carga en el modelo de acero y sus esfuerzos no se usan para dimensionar."},
        {"seccion": "Esfuerzos de cálculo por unión"},
        {"tabla": {"titulo": "Uniones y esfuerzos mayores", "clave": "cype-uniones", "datos": "uniones_tabla", "columnas": [
            ["union", "Unión"], ["seccion_que_manda", "Perfil"], ["N_mayor_kN", "N (kN)", 1], ["V_mayor_kN", "V (kN)", 1],
            ["M_mayor_kNm", "M (kN·m)", 1], ["residuo_equilibrio_kN", "Residuo de barras (kN)", 2],
            ["carga_directa_kN", "Carga directa (kN)", 2], ["residuo_con_carga_directa_kN", "Residuo con carga (kN)", 2],
            ["demanda_cype", "Demanda", 1], ["capacidad_cype", "Capacidad", 1],
            {"titulo": "Estado", "comprobacion": {"valor": "demanda_cype", "operador": "<=", "limite": "capacidad_cype"}},
            ["uso_cype", "Uso según el programa", 2],
            {"campo": "elemento_que_manda_cype", "titulo": "Elemento que manda", "vacio": "sin calcular", "alineacion": "l"},
            {"campo": "veredicto_cype", "titulo": "Programa", "vacio": "sin calcular"}],
            "letra": 7,
            "nota": "Demanda y capacidad son las del elemento que manda según el programa, en su unidad. "
                    "«—» o «sin calcular»: sin resultado del programa."}},
        {"seccion": "Esfuerzos por barra"},
        {"tabla": {"titulo": "Envolvente de esfuerzos de las barras de cada unión", "clave": "cype-barras", "datos": "uniones_barras",
                   "letra": 7, "columnas": [
            ["union", "Unión"], ["barra", "Barra"], ["seccion", "Perfil"], ["extremo", "Extremo"],
            ["N_max_kN", "N máx (kN)", 1], ["N_min_kN", "N mín (kN)", 1], ["V_max_kN", "V (kN)", 1],
            ["M_max_kNm", "M (kN·m)", 1],
            {"campo": "articulada_en_el_modelo", "titulo": "Articulada", "vacio": "sin dato"}, {"campo": "comb_N_max", "titulo": "Combinación de N máx", "alineacion": "l"}]}}]}
    (raiz / "capitulo.json").write_text(json.dumps(capitulo, ensure_ascii=False, indent=1), encoding="utf-8")
    origen = {"tipo": "cype", "version": 1, "disciplina": "uniones", "programa": programa, "version_programa": version,
              "obra": obra, "fecha": fecha, "norma": norma, "licencia": licencia,
              "capitulos": ["capitulo.json"],
              "datos_capitulos": {"uniones_res": "datos/resultado.json", "uniones_tabla": "datos/uniones.csv", "uniones_barras": "datos/barras.csv",
                                  "uniones_carga_directa": "datos/carga_directa.csv"},
              "listados": [{"archivo": Path(r).name, "sha256": sha256(r)} for r in (listados or [])],
              "avisos": avisos}
    (raiz / "origen.json").write_text(json.dumps(origen, ensure_ascii=False, indent=1), encoding="utf-8")
    return origen
