"""Modelo neutro de estructura: el archivo intermedio entre programas (contrato v0).

Cada programa tiene un LECTOR (programa -> neutro) y un ESCRITOR (neutro -> programa); ningun
escritor sabe de que programa vino el modelo. Campos y reglas: `modelo-neutro/README.md` y
`modelo-neutro/esquema.json`. Lo que un lector no lee queda en None y en `avisos`; no se inventa.
Una clave desconocida es un error, no se ignora.

Ejes locales de una barra: 1 del nudo i al j; 2 el vector `eje_2` (globales); 3 = 1 x 2.
Esfuerzos: internos, en esos ejes (P traccion +, V2, V3, T, M2, M3), como los da CSI. La accion de
la barra sobre su nudo i es la fuerza P e1 + V2 e2 + V3 e3 y el momento T e1 - M2 e2 + M3 e3 (el M2
de CSI va al reves que la componente del vector); sobre el nudo j, lo mismo con signo contrario.
Comprobado por equilibrio de nudos con un portico 3D calculado en ETABS 24.0.0.
"""
from __future__ import annotations

import csv
import json
import math
from pathlib import Path

CONTRATO, VERSION = "cdcrd-modelo-neutro", 0
UNIDADES = {"longitud": "m", "fuerza": "kN", "momento": "kN.m", "tension": "MPa", "peso_especifico": "kN/m3",
            "angulo": "grados"}
TIPOS = {"COLUMN": "columna", "BEAM": "viga", "BRACE": "diagonal"}
GDL = ("ux", "uy", "uz", "rx", "ry", "rz")
ESFUERZOS = ("P", "V2", "V3", "T", "M2", "M3")
_FUERZA_A_KN = {"N": 0.001, "KN": 1.0, "KGF": 0.00980665, "TONF": 9.80665, "LB": 0.0044482216, "KIP": 4.4482216}
CLAVES = {
    "": {"contrato", "version", "representacion", "unidades", "origen", "materiales", "secciones",
         "listas_autoseleccion", "nudos", "barras",
         "casos", "combinaciones", "espectro", "resultados", "avisos"},
    "materiales": {"id", "origen", "tipo", "E_MPa", "poisson", "alfa", "peso_kN_m3", "fy_MPa", "fu_MPa"},
    "secciones": {"id", "origen", "material", "forma", "catalogo", "serie", "medidas_m", "propiedades"},
    "nudos": {"id", "origen", "x", "y", "z", "apoyo"},
    "barras": {"id", "origen", "tipo", "nudo_i", "nudo_j", "seccion", "eje_2", "eje_2_origen", "giro_origen_grados",
               "punto_insercion", "desfases_m", "articulaciones"},
    "casos": {"id", "origen", "tipo"},
    "combinaciones": {"id", "origen", "tipo", "terminos"},
}


def _clave(xyz) -> tuple[int, int, int]:
    return tuple(round(c * 1000) for c in xyz)          # nudos iguales al milimetro


def _num(d: dict, campo: str, factor: float = 1.0):
    return float(d[campo]) * factor if campo in d else None


def _origen(programa: str, tipo: str, nombre: str, guid: str | None = None) -> dict:
    return {"programa": programa, "tipo": tipo, "nombre": nombre, "guid": guid}


def eje_2_csi(pi, pj, giro_grados: float = 0.0) -> list[float]:
    """Eje local 2 de CSI (ETABS, SAP2000) en globales: en el plano vertical de la barra y hacia
    arriba; en una barra vertical, +X global. Luego se gira `giro_grados` alrededor del eje 1."""
    d = [pj[k] - pi[k] for k in range(3)]
    n = math.sqrt(sum(c * c for c in d))
    x = [c / n for c in d]
    h = math.hypot(x[0], x[1])
    e2 = [1.0, 0.0, 0.0] if h < 1e-6 else [-x[0] * x[2] / h, -x[1] * x[2] / h, h]
    if giro_grados:
        a = math.radians(giro_grados)
        e3 = [x[1] * e2[2] - x[2] * e2[1], x[2] * e2[0] - x[0] * e2[2], x[0] * e2[1] - x[1] * e2[0]]
        e2 = [math.cos(a) * e2[k] + math.sin(a) * e3[k] for k in range(3)]
    return [round(c, 9) + 0.0 for c in e2]


_SUELTOS = {"P": "p", "V2": "v2", "V3": "v3", "T": "t", "M2": "m2", "M3": "m3"}


def articulaciones_csi(texto: str | None) -> dict | None:
    """RELEASE de ETABS -> {"i": {p, v2, v3, t, m2, m3}, "j": {...}} (True = suelto). Sin RELEASE: todo
    unido. "PINNED": M2 y M3 sueltos en los dos extremos. Un texto que no se entiende: None."""
    r = {e: dict.fromkeys(_SUELTOS.values(), False) for e in ("i", "j")}
    if not texto:
        return r
    if texto == "PINNED":
        for e in r:
            r[e]["m2"] = r[e]["m3"] = True
        return r
    for t in texto.split():
        if t[-1:] not in "IJ" or t[:-1] not in _SUELTOS:
            return None
        r[t[-1].lower()][_SUELTOS[t[:-1]]] = True
    return r


def seccion_de_catalogo(nombre: str, biblioteca: dict | None = None, material: str | None = None) -> dict | None:
    """Seccion neutra de un perfil del catalogo AISC (p. ej. "W12X53"); None si no esta o no se sabe su forma."""
    from ifc_analitico import _fraccion, cargar_perfiles
    p = (biblioteca or cargar_perfiles()).get(_fraccion(nombre).upper())
    if not p:
        return None
    s = {"id": nombre, "origen": _origen("AISC", "perfil", nombre), "material": material, "catalogo": nombre,
         "serie": nombre.split("X")[0].rstrip("0123456789.") or "AISC", "propiedades": None}
    if p["tipo"] == "STEEL_I_SECTION":
        return s | {"forma": "I", "medidas_m": {"ancho_ala": p["BF"], "espesor_ala": p["TF"], "canto": p["D"],
                                                "espesor_alma": p["TW"]}}
    if p["tipo"] == "STEEL_PIPE" or "OD" in p:
        return s | {"forma": "tubo_circular", "medidas_m": {"diametro": p["OD"], "espesor": p.get("TW", p.get("T"))}}
    if p["tipo"] == "STEEL_BOX" or "HT" in p:
        return s | {"forma": "tubo_rectangular", "medidas_m": {
            "ancho": p.get("B", p.get("BF")), "canto": p.get("HT", p.get("D")),
            "espesor": p.get("TW", p.get("TF", p.get("T")))}}
    return None


def desde_etabs(ruta: str) -> dict:
    """Lector de ETABS (archivo de texto). Barras, nudos, apoyos, secciones y materiales."""
    import e2k
    from ifc_analitico import cargar_perfiles
    m = e2k.leer(ruta)
    k, kn = m.a_metros, _FUERZA_A_KN[m.unidades[0]]
    tension = kn * 1000.0 / (k * 1000.0) ** 2           # fuerza/long2 del archivo -> MPa
    biblioteca, avisos = cargar_perfiles(), []
    mats = [{"id": n, "origen": _origen("ETABS", "material", n),
             "tipo": {"steel": "acero", "concrete": "hormigon"}.get(d.get("TYPE", "").lower(), "otro"),
             "E_MPa": _num(d, "E", tension), "poisson": _num(d, "U"), "alfa": _num(d, "A"),
             "peso_kN_m3": _num(d, "WEIGHTPERVOLUME", kn / k ** 3), "fy_MPa": _num(d, "FY", tension),
             "fu_MPa": _num(d, "FU", tension)} for n, d in m.materiales.items()]
    secs, listas = [], []
    for n, d in m.secciones.items():
        forma = d.get("SHAPE", "")
        if forma == "Auto Select":                       # una lista de perfiles no es una seccion
            listas.append(n)
            continue
        s = {"id": n, "origen": _origen("ETABS", forma or "seccion", n), "material": d.get("MATERIAL"),
             "forma": "otra", "catalogo": None, "serie": None, "medidas_m": {}, "propiedades": None}
        de_catalogo = seccion_de_catalogo(forma, biblioteca)
        if forma == "Steel Pipe":
            s.update(forma="tubo_circular", serie="ETABS", catalogo=n,
                     medidas_m={"diametro": float(d["D"]) * k, "espesor": float(d["T"]) * k})
        elif de_catalogo:
            s.update(de_catalogo, id=n, origen=s["origen"], material=d.get("MATERIAL"))
        else:
            s["medidas_m"] = {c.lower(): float(d[c]) * k for c in ("D", "B", "T") if c in d}
        secs.append(s)
    nudos, barras, muelles, raras = {}, [], 0, 0
    apoyo_en = {_clave(tuple(c * k for c in m.cota(p, piso))): (p, gdl) for (p, piso), gdl in m.apoyos.items()
                if p in m.puntos and piso in m.pisos}

    def nudo(xyz) -> str:
        nonlocal muelles
        c = _clave(xyz)
        if c not in nudos:
            punto, gdl = apoyo_en.get(c, (None, None))
            apoyo = None
            if gdl == "RESORTE":
                apoyo, muelles = {"impedidos": None, "muelles": None}, muelles + 1
            elif gdl:
                apoyo = {"impedidos": {g: g.upper() in gdl.upper().split() for g in GDL}, "muelles": None}
            nudos[c] = {"id": f"N{len(nudos) + 1}", "origen": _origen("ETABS", "punto", punto) if punto else None,
                        "x": c[0] / 1000, "y": c[1] / 1000, "z": c[2] / 1000, "apoyo": apoyo}
        return nudos[c]["id"]

    for b in m.barras():
        xi, xj = tuple(c * k for c in b.xyz_i), tuple(c * k for c in b.xyz_j)
        giro = float(m.giros.get((b.nombre, b.piso), 0.0))
        sueltas = articulaciones_csi(m.sueltas.get((b.nombre, b.piso)))
        raras += sueltas is None
        barras.append({"id": f"{b.nombre}@{b.piso}", "origen": _origen("ETABS", b.tipo, f"{b.nombre}@{b.piso}"),
                       "tipo": TIPOS.get(b.tipo, b.tipo.lower()), "nudo_i": nudo(xi), "nudo_j": nudo(xj),
                       "seccion": b.seccion, "eje_2": eje_2_csi(xi, xj, giro) if _clave(xi) != _clave(xj) else None,
                       "eje_2_origen": "calculado", "giro_origen_grados": giro, "punto_insercion": None,
                       "desfases_m": None, "articulaciones": sueltas})
    en_lista = sum(1 for b in barras if b["seccion"] in listas)
    if en_lista:
        avisos.append(f"{en_lista} barras tienen asignada una lista de autoseleccion, no una seccion: el archivo de "
                      "texto no dice cual eligio ETABS; el validador las da por falta.")
    if raras:
        avisos.append(f"{raras} barras con un RELEASE que no se entendio: articulaciones en null.")
    avisos.append("eje_2 calculado con la regla por defecto de CSI, no leido del programa.")
    if m.areas:
        avisos.append(f"{len(m.areas)} areas (losas y muros) sin leer: el lector de ETABS solo trae barras.")
    if muelles:
        avisos.append(f"{muelles} apoyos con muelle: el valor del muelle no se leyo.")
    avisos += ["Punto de insercion y desfases de las barras: sin leer (null). Muelles parciales de extremo: sin leer.",
               "Area e inercias de las secciones segun ETABS: sin leer (null).",
               "Cargas y combinaciones no se leen del archivo de texto de ETABS."]
    return {"contrato": CONTRATO, "version": VERSION, "representacion": "analitica", "unidades": dict(UNIDADES),
            "origen": {"programa": "ETABS", "archivo": Path(ruta).name}, "materiales": mats, "secciones": secs,
            "listas_autoseleccion": listas, "nudos": list(nudos.values()), "barras": barras, "casos": [], "combinaciones": [], "espectro": None,
            "resultados": {}, "avisos": avisos}


def leer_esfuerzos_etabs(n: dict, tabla_csv: str) -> dict:
    """Anade al modelo los esfuerzos de una tabla «Element Forces» de ETABS en CSV, EN kN y m.

    Columnas: Story, Label (o Beam/Column/Brace), Output Case, Station, P, V2, V3, T, M2, M3 y,
    si existe, Step Type. Devuelve cuantas filas entraron y cuantas eran de barras que no estan.
    """
    ids = {b["id"] for b in n["barras"]}
    casos, filas, fuera = [c["id"] for c in n["casos"]], [], 0
    with open(tabla_csv, newline="", encoding="utf-8-sig") as fh:
        for r in csv.DictReader(fh):
            r = {c.strip(): (v or "").strip() for c, v in r.items() if c}
            etiqueta = next((r[c] for c in ("Label", "Beam", "Column", "Brace") if r.get(c)), "")
            barra = f"{etiqueta}@{r.get('Story', '')}"
            if barra not in ids:
                fuera += 1
                continue
            if r["Output Case"] not in casos:
                casos.append(r["Output Case"])
                n["casos"].append({"id": r["Output Case"], "origen": _origen("ETABS", "Output Case", r["Output Case"]),
                                   "tipo": None})
            filas.append({"barra": barra, "caso": r["Output Case"], "paso": r.get("Step Type") or None,
                          "posicion_m": float(r["Station"])} | {c: float(r[c]) for c in ESFUERZOS})
    n["resultados"]["esfuerzos_barras"] = {"convenio": "internos en ejes locales 1-2-3 (CSI); posicion desde el nudo i",
                                            "filas": filas}
    return {"filas": len(filas), "filas_de_barras_fuera_del_modelo": fuera}


def _cruz(a, b):
    return [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]


def residuos_de_nudos(n: dict, con_momentos: bool = False) -> dict:
    """Mayor resultante de las acciones de las barras sobre cada nudo, por caso, con `eje_2`.
    Devuelve kN por nudo; con `con_momentos`, {"fuerza_kN", "momento_kNm"} (momento respecto al nudo,
    con el brazo de la estacion, que no siempre esta en el nudo: desfases rigidos).
    Solo nudos sin apoyo donde todas las barras tienen esfuerzos. En un nudo sin carga debe dar 0:
    es la prueba de que convenio, ejes y signos casan."""
    xyz = {p["id"]: (p["x"], p["y"], p["z"]) for p in n["nudos"]}
    por_barra: dict[str, dict] = {}
    for r in n["resultados"].get("esfuerzos_barras", {}).get("filas", []):
        por_barra.setdefault(r["barra"], {}).setdefault((r["caso"], r["paso"]), []).append(r)
    suma: dict[str, dict] = {}
    incompleto = {p["id"] for p in n["nudos"] if p["apoyo"]}
    for b in n["barras"]:
        if b["id"] not in por_barra or not b["eje_2"]:
            incompleto |= {b["nudo_i"], b["nudo_j"]}
            continue
        d = [xyz[b["nudo_j"]][k] - xyz[b["nudo_i"]][k] for k in range(3)]
        largo = math.sqrt(sum(c * c for c in d))
        e1, e2 = [c / largo for c in d], b["eje_2"]
        e3 = _cruz(e1, e2)
        for caso, filas in por_barra[b["id"]].items():
            filas = sorted(filas, key=lambda r: r["posicion_m"])
            for nudo, r, s, brazo in ((b["nudo_i"], filas[0], 1.0, filas[0]["posicion_m"]),
                                      (b["nudo_j"], filas[-1], -1.0, filas[-1]["posicion_m"] - largo)):
                v = suma.setdefault(nudo, {}).setdefault(caso, [0.0] * 6)
                f = [s * (r["P"] * e1[k] + r["V2"] * e2[k] + r["V3"] * e3[k]) for k in range(3)]
                m = _cruz([brazo * c for c in e1], f)
                for k in range(3):
                    v[k] += f[k]
                    v[3 + k] += s * (r["T"] * e1[k] - r["M2"] * e2[k] + r["M3"] * e3[k]) + m[k]
    norma = lambda v: math.sqrt(sum(c * c for c in v))   # noqa: E731
    res = {}
    for nudo, casos in suma.items():
        if nudo in incompleto:
            continue
        fuerza = round(max(norma(v[:3]) for v in casos.values()), 6)
        res[nudo] = {"fuerza_kN": fuerza, "momento_kNm": round(max(norma(v[3:]) for v in casos.values()), 6)} \
            if con_momentos else fuerza
    return res


def validar(n: dict) -> list[str]:
    """Faltas de forma y de coherencia interna; lista vacia si no hay."""
    f = []
    if n.get("contrato") != CONTRATO or n.get("version") != VERSION:
        return [f"no es un modelo neutro version {VERSION}"]
    f += [f"clave desconocida: {c}" for c in sorted(set(n) - CLAVES[""])]
    f += [f"falta la clave: {c}" for c in sorted(CLAVES[""] - set(n))]
    if n.get("unidades") != UNIDADES:
        f.append("unidades distintas de las del contrato")
    ids = {}
    for x in ("materiales", "secciones", "nudos", "barras", "casos", "combinaciones"):
        lista = n.get(x) or []
        ids[x] = {e.get("id") for e in lista}
        if len(ids[x]) != len(lista):
            f.append(f"{x}: identificadores repetidos")
        for e in lista:
            f += [f"{x} {e.get('id')}: clave desconocida {c}" for c in sorted(set(e) - CLAVES[x])]
            f += [f"{x} {e.get('id')}: falta {c}" for c in sorted(CLAVES[x] - set(e))]
    for s in n.get("secciones") or []:
        if s.get("material") is not None and s["material"] not in ids["materiales"]:
            f.append(f"seccion {s.get('id')}: material {s.get('material')!r} no definido")
    for b in n.get("barras") or []:
        if b.get("seccion") not in ids["secciones"]:
            f.append(f"barra {b.get('id')}: seccion {b.get('seccion')!r} no definida")
        if b.get("nudo_i") not in ids["nudos"] or b.get("nudo_j") not in ids["nudos"]:
            f.append(f"barra {b.get('id')}: nudo no definido")
    for r in ((n.get("resultados") or {}).get("esfuerzos_barras") or {}).get("filas", []):
        if r["barra"] not in ids["barras"] or r["caso"] not in ids["casos"]:
            f.append(f"esfuerzo de {r['barra']} / {r['caso']}: barra o caso no definido")
            break
    return f


def guardar(n: dict, ruta: str) -> None:
    Path(ruta).write_text(json.dumps(n, ensure_ascii=False, indent=1), encoding="utf-8")


def cargar(ruta: str) -> dict:
    n = json.loads(Path(ruta).read_text(encoding="utf-8"))
    faltas = validar(n)
    if faltas:
        raise ValueError("; ".join(faltas[:5]))
    return n


if __name__ == "__main__":
    import sys
    modelo = desde_etabs(sys.argv[1])
    if len(sys.argv) > 3:
        print(json.dumps(leer_esfuerzos_etabs(modelo, sys.argv[3])))
    guardar(modelo, sys.argv[2])
    print(json.dumps({x: len(modelo[x]) for x in ("materiales", "secciones", "nudos", "barras")} | {"faltas": validar(modelo)}))
