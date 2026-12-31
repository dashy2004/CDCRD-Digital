# -*- coding: utf-8 -*-
"""Contrasta los capítulos de edificio del documento en Rust con los del motor en Python.

Con semilla fija inventa bloques: tablas de ETABS al azar, que resume `etabs_de` del Python, y
hojas de espectro, cuasiestático, torsión y Art. 38 con datos que a veces faltan. Los dos
motores escriben la memoria desde el mismo data.json y se comparan títulos, tablas celda por
celda, párrafos en su orden y observaciones. Entran bloques en milímetros, sin muros, con muros
sin diseñar, con refuerzo uniforme, sin torsión, sin nudos y con nudos que exceden sin valor.

Lo que Rust hace distinto a propósito está en SOLO_RUST, SOLO_PYTHON y en las funciones de
comparación, con su motivo; cualquier otra diferencia es un fallo.

Uso: python paridad_bloques.py <ruta de cdcrd.exe> [--semilla 2026] [--documentos 3] [--bloques 12]
Sale con 1 si hay diferencias.
"""
import argparse
import copy
import difflib
import json
import random
import re
import sys
import tempfile
from collections import Counter
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import paridad_etabs_libros as lib  # noqa: E402
from paridad_memoria import MOTOR, contenido, correr  # noqa: E402
import fuentes_etabs as fe  # noqa: E402

# (motivo, expresión del párrafo que solo escribe Rust)
SOLO_RUST = [
    ("espectro sin tabla T–Sa: el Python lo calla",
     r"La hoja de espectro no trae la tabla de período|.*[Ff]alta la tabla de período y aceleración"),
    ("Art. 38 con solo casos que la tabla no muestra: el Python pone una tabla vacía con «Máximo 0.0000»",
     r"Las fuentes leídas para este bloque no incluyen la relación entre desp|.*[Ff]altan las hojas del Art\. 38"),
    ("niveles en «Revisar» del Art. 38: el Python no los lleva a las observaciones", r"Irregularidad torsional por revisar en"),
    ("casos 3 y siguientes del Art. 38: el Python los mezcla en el máximo sin mostrarlos",
     r"Las hojas del Art\. 38 traen además los casos"),
    ("papeles de los casos: tipo, factor declarado, totales de gravedad y lo que queda sin papel",
     r"Factor de escala declarado en el proyecto|Casos espectrales sin escalar|V base y derivas: con el factor|"
     r"Total: suma con signo|No se suma la |Total carga |.*no tienen papel asignado|.*reacción nula en la base|"
     r".*es de tipo «.*no se toma como|El libro de ETABS no trae el tipo de|No comprobado en este documento|"
     r"Cortante en la base del nivel y deriva máxima"),
    ("estado del diseño y contraste del sismo estático con el espectral: el Python no los mira",
     r".*terminan con error de diseño|.*no es utilizable y no se imprime|No se imprime la tabla de|"
     r".*están en modo «Design»|Columnas en modo de diseño|En [XY], el sismo estático da|"
     r"En [XY], la reacción en la base del sismo estático"),
    ("revisión de 0cec682: veredictos calculados con los números y elementos sin dato, que el Python no mira",
     r"El comentario de la hoja del Art\. 38 no coincide|La hoja del Art\. 38 trae en|"
     r"En E[xy] \([XY]-[XY]\), la hoja de cortante basal (no )?comenta|(Columnas|Vigas) sin .* en ETABS, por nivel y sección|"
     r"Δmáx y Δprom son desplazamientos"),
    ("Art. 38 con un solo caso o con un nivel que falta en uno: Rust no da veredicto y lo dice; el Python copia «Ok»",
     r"Al Art\. 38 le falta el caso"),
    ("P-M-M > 1: la nota del resumen promete que se detalla en las observaciones",
     r"Columnas con relación P-M-M por encima de 1\.00"),
    ("combinaciones propias: el Python dice que todas las que no son DCon son de muros",
     r"El modelo incluye además \d+ combinaci"),
    ("casos y patrones que no llevan el nombre que busca la memoria",
     r"No se encontró ningún caso con el nombre de costumbre|No se encontró el peso sísmico del patrón|"
     r"El reporte trae además las reacciones|El reporte no trae las reacciones en la base de|W = «—»: los datos del modelo"),
    ("mensajes de diseño de columnas y nudos: el Python solo lleva los de vigas",
     r"\d+ estación\(es\) de (columna|nudo) con el mensaje"),
    ("las hojas de espectro y cuasiestático no declaran lo mismo: el Python dice que sí", r"La hoja de cortante cuasiestático declara"),
    ("máximos de nudos sin valor: el Python pone 0.000", r"ETABS reporta \d+ nudo.*—"),
    ("cortantes y derivas solo en Y: Rust los muestra y el Python deja la tabla vacía",
     r"Tabla  Cortante de piso y deriva de entrepiso"),
    ("tabla que saldría vacía: se dice con una frase",
     r"Los datos del modelo no traen|El modelo no trae las combinaciones|El reporte no trae cortantes ni derivas|"
     r"Ninguno de los casos con reacciones|La hoja no trae el escalado"),
]
SOLO_PYTHON = [
    ("combinaciones propias", r"El modelo incluye además \d+ combinaciones"),
    ("las hojas de espectro y cuasiestático no declaran lo mismo", r"Las hojas de espectro y cuasiestático declaran"),
    ("máximos de nudos sin valor", r"ETABS reporta \d+ nudo.* 0\.000"),
    ("Art. 38 ausente", r"Δmáx y Δprom son.*Máximo del bloque: 0\.0000\."),
    ("criterio del Art. 38: Rust dice que lo calcula con la mayor relación", r"Δmáx y Δprom son desplazamientos"),
    ("sección de una hoja que falta: Rust no la abre",
     r"(Reducción de la constante de torsión en vigas|Irregularidad torsional \(Art\. 38\))$"),
    ("sección de torsión sin datos: Rust no la escribe", r"Las fuentes leídas para este bloque no incluyen la hoja de reducción"),
    ("casos de carga vacíos: Rust lo dice con una frase", r"Casos de carga: \.$"),
    ("fuente de masa vacía: Rust lo dice con una frase", r"Fuente de masa: \. Peso"),
    ("nota de una tabla que Rust no escribe por no tener filas",
     r"Cortante en la base del nivel y deriva máxima|Relaciones reportadas por ETABS|Columnas en modo de verificación|"
     r"Envolvente del acero requerido|b × h se deduce|«—»: el reporte no incluye"),
]


# ------------------------------------------------------------------ bloques inventados
# Rust halla «Qy» donde el Python busca «QY»: ese nombre va siempre como lo espera el Python.
SIN_RENOMBRAR = {"Qy": "QY", "Qy(1/2)": "QY(1/2)"}
NOMBRES = {"Sismo X": "Ex", "Sismo Y": "Ey", "Qy": "QY", "Qy(1/2)": "QY(1/2)", "U1": "DConS1", "U2": "DConS2",
           "ENV": "DWal1", "V25x50": "V2550"}


def renombrar(x, nombres):
    if isinstance(x, dict):
        return {k: renombrar(v, nombres) for k, v in x.items()}
    if isinstance(x, list):
        return [renombrar(v, nombres) for v in x]
    return nombres.get(x, x) if isinstance(x, str) else x


def en_milimetros(e):
    """Los mismos resultados como los daba el lector más antiguo."""
    e = copy.deepcopy(e)
    e["unidad_long"] = "mm"
    e["stories"] = [[n, h * 1e3] for n, h in e["stories"]]
    e["mass_story"] = [[n, x / 1e3, y / 1e3] for n, x, y in e["mass_story"]]
    e["loadsets"] = [[n, p, v / 1e6] for n, p, v in e["loadsets"]]
    for s in e["frame"].values():
        s["A"], s["I33"], s["I22"] = s["A"] * 1e6, s["I33"] * 1e12, s["I22"] * 1e12
    for a in e["area"]:
        a["t"] *= 1e3
    for c in e["col"].values():
        c["As"], c["AsMin"] = c["As"] * 1e6, c["AsMin"] * 1e6
    for v in e["beam"].values():
        v["AsTop"], v["AsBot"], v["Av"] = v["AsTop"] * 1e6, v["AsBot"] * 1e6, v["Av"] * 1e3
    for p in ((e.get("muros") or {}).get("pilas") or {}).values():
        p["t"], p["av"] = p["t"] * 1e3, p["av"] * 1e3
    return e


def modelo(azar):
    t = renombrar(lib.tablas_al_azar(azar), NOMBRES if azar.random() < 0.85 else SIN_RENOMBRAR)
    t["_meta"] = [{"modelo": "torre.EDB", "diseno": azar.choice(("recalculado", "guardado")), "version": "23.3.0"}]
    if lib.PILAS in t or lib.MUROS in t:
        t["_muros"] = [{"codigo": "ACI 318-19"} if t.get(lib.MUROS) else {"motivo": "la corrida no diseñó muros"}]
    if azar.random() < 0.15:
        t[lib.NUDOS] = []
    e = fe.etabs_de(t)
    for s in e["auto_seis"].values():            # con W y sin V el Python se detiene; Rust pone «—»
        if "W" in s:
            s.setdefault("V", 0.1 * s["W"])
    return en_milimetros(e) if azar.random() < 0.25 else e


def quizas(azar, v, p=0.9):
    return v if azar.random() < p else None


def espectro(azar, geometria):
    x = lambda a, b: quizas(azar, round(azar.uniform(a, b), 3))  # noqa: E731
    return {"proyecto": "Torre inventada", "uso": "Oficinas", "ubicacion": quizas(azar, "Ciudad X") or "—", **geometria,
            "h1": 3.7, "hotros": 3.1, "I": "II", "Z": "1", "U": "1.2", "S": "D", "sistema": "Pórticos y muros",
            "Rd": x(2, 6), "Rd_final": x(2, 6), "Rd_nota": quizas(azar, "sin reducción", 0.5), "Ss": x(0.5, 2), "S1": x(0.2, 1),
            "Fa": x(1, 2), "Fv": x(1, 2), "SDS": x(3, 12), "SD1": x(2, 9), "To": x(0.1, 0.2), "Ts": x(0.4, 0.9)}


def cuasiestatico(azar, geometria, e):
    x = lambda a, b, p=0.95: quizas(azar, round(azar.uniform(a, b), 3), p)  # noqa: E731
    base = max((abs(r["FX"]) for r in e["base"].get("Ex", [])), default=0)
    w = (e["auto_seis"].get("Qx") or {}).get("W") or 4000.0
    detalle = azar.random() < 0.7
    c = {**geometria, "muerta": x(900, 5000), "viva_part": x(50, 400), "total": azar.choice((w, w * 1.01, w * 1.3)),
         "Ct": 0.0466, "X": 0.9, "Ta": azar.choice(([0.57], [0.57, 0.6], [])), "Tx": x(0.1, 2), "Ty": x(0.1, 2),
         "CBX": x(0.05, 0.3), "CBY": x(0.05, 0.3), "Vx": x(100, 2000), "Vy": x(100, 2000), "Vx65": x(60, 1300), "Vy65": x(60, 1300),
         "phi_entrepiso": x(0, 1), "phi_comun": x(0, 1), "phi_techo": x(0, 1)}
    if detalle:
        c.update({"viva_entrepiso": x(50, 900), "viva_comun": x(50, 900, 0.5), "viva_techo": x(50, 900)})
    if azar.random() < 0.9:
        c["Ex"] = [azar.choice((base, base * 1.004, base * 1.2)), azar.choice(("OK", "Escalar")), round(azar.uniform(0.5, 2), 5)]
    if azar.random() < 0.9:
        c["Ey"] = [round(azar.uniform(100, 900), 3), "OK", 1.0]
    return c


def art38(azar):
    fila = lambda n: {"story": n, **{k: round(azar.uniform(1, 1.5), 5) for k in ("rx1", "rx2", "ry1", "ry2")},  # noqa: E731
                      "ok": [azar.choice(("Ok", "OK", "Ok", "Reducir Rd")) for _ in range(azar.randint(0, 4))]}
    pisos = azar.randint(1, 6)
    return [{"caso": str(c), "hoja": "Art.38(%d)" % c, "filas": [fila(n) for n in range(1, pisos + 1) if azar.random() < 0.9]}
            for c in range(1, azar.choice((0, 1, 2, 2, 2, 3)) + 1)]


def torsion(azar):
    if azar.random() < 0.8:
        return []
    return [{"tipo": "V%d" % i, "Bw": 30, "H": 60, "hf": 12, "Bf": 90, "fc": 280, "Acp": 2520, "Pcp": 300, "Tmin": 1234567.8,
             "Tu": quizas(azar, 7654321.1, 0.7), "factor": 0.1613} for i in range(azar.randint(1, 3))]


def bloque(i, azar):
    e = modelo(azar)
    con_masa = sum(1 for n, x, _ in e["mass_story"] if n != "Base" and x > 0)
    geometria = {"pisos": azar.choice((con_masa, con_masa, con_masa + 2)), "htotal": round(azar.uniform(3, 40), 2), "dx": 40.0, "dy": 18.5}
    otra = geometria if azar.random() < 0.8 else {**geometria, "htotal": 99.0}
    tabla = [[round(0.02 * n, 2), round(8 / (1 + 0.1 * n), 4)] for n in range(azar.choice((0, 5, 150, 150)))]
    return {"nombre": "Bloque %s" % "ABCDEFGHIJKLMNOPQRSTUVWXYZ"[i], "paginas": {}, "etabs": e, "espectro": espectro(azar, otra),
            "tabla_espectro": tabla, "cuasi": cuasiestatico(azar, geometria, e), "art38": art38(azar), "torsion": torsion(azar)}


# ------------------------------------------------------------------ comparación
OPCIONALES = ("Reducción de la constante de torsión en vigas", "Irregularidad torsional (Art. 38)")


def comparar_titulos(rust, python, cuenta):
    """Rust no abre la sección de una hoja que falta: los títulos se comparan sin su número, y que
    los números sean correlativos se mira aparte."""
    partir = lambda t: re.match(r"([\d.]*)\s*(.*)", t).groups()  # noqa: E731
    r, p = ([(nivel, *partir(t)) for nivel, t in x] for x in (rust, python))
    fallos, anterior = [], []
    for _, numero, titulo in r:
        actual = [int(n) for n in numero.split(".") if n]
        if not actual:
            continue
        previo = (anterior + [0] * len(actual))[:len(actual)]
        if actual != previo[:-1] + [previo[-1] + 1]:
            fallos.append("TÍTULO fuera de orden: %s %s" % (numero, titulo))
        anterior = actual
    sin_numero = lambda x: ["%s %s" % (nivel, titulo) for nivel, _, titulo in x]  # noqa: E731
    for x in difflib.ndiff(sin_numero(p), sin_numero(r)):
        if x[0] == "-" and x.endswith(OPCIONALES):
            cuenta["título de esa sección"] += 1
        elif x[0] in "+-":
            fallos.append("TÍTULO " + x)
    return fallos


def motivo(texto, reglas):
    return next((m for m, patron in reglas if re.match(patron, texto)), None)


def sin_niveles_en_blanco(python):
    """El Python pone una fila de rayas por cada nivel que solo está en el caso 3 del Art. 38."""
    if not (python[0][1:] and python[0][1].startswith("X, caso 1")):
        return python
    return [f for f in python if set(f[1:5]) != {"—"}]


HOJAS = "espectro, torsión, Art. 38, cuasiestático"


def misma_celda(rust, python, cabecera):
    """Raya donde el Python pone cero: nivel sin masa en el reporte, modelo sin nudos y sección sin área
    o sin espesor. Además Rust no escribe «None» y nombra solo las hojas de cálculo que hay."""
    sin_medida = python in ("0", "0.0") and {"Área (cm²)", "Espesor (cm)"} & set(cabecera)
    sin_masa = python in ("0.00", "0.0") and "Masa (ton·s²/m)" in cabecera
    sin_nudos = python == "0" and "Niveles con masa" in cabecera
    # El Python pone 0.000 donde no hay relación P-M-M y copia el comentario de la hoja en el
    # escalado y en el Art. 38; Rust pone raya y calcula el veredicto con los números.
    sin_pmm = python == "0.000" and bool({"Relación P-M-M máx.", "P-M-M máx."} & set(cabecera))
    calculada = "Comprobación" in cabecera and rust in ("OK", "Escalar", "Ok", "Reducir Rd", "Rediseñar", "—")
    if rust == python or calculada or (rust == "—" and (sin_masa or sin_nudos or sin_medida or sin_pmm)):
        return True
    return rust == python.replace(" (None)", "") or (python.endswith(HOJAS) and rust.startswith(python[:-len(HOJAS)]))


def sin_combinacion_de_nada(rust, python, cabecera):
    """Sin relación P-M-M, el Python nombra la combinación de un 0.000 y Rust pone raya en las dos."""
    if "Relación P-M-M máx." not in cabecera or not len(rust) == len(python) == len(cabecera):
        return python
    i, j = cabecera.index("Relación P-M-M máx."), cabecera.index("Combinación")
    vacia = python[i] == "0.000" and rust[i] == rust[j] == "—"
    return [("—" if vacia and k == j else c) for k, c in enumerate(python)]


def sin_niveles_de_mas(rust, python):
    """El Python salta un nivel con derivas si le falta un cortante; Rust lo muestra con rayas."""
    if len(rust) <= len(python) or not rust[0][1].startswith("Vx por"):
        return rust
    return [f for f in rust if f in python or "—" not in f[1:3]]


def solo_en_y(tabla):
    """Tabla de cortantes sin nada en X: el Python salta esos niveles y se queda en el encabezado."""
    return tabla[0][1:2] == ["Vx por Ex (ton)"] and all(f[1] == f[3] == "—" for f in tabla[1:])


def sin_vacias(ruta):
    """Contenido del documento sin las tablas de solo encabezado, y sus rótulos sin número."""
    from docx import Document
    from docx.table import Table
    tablas, titulos, parrafos = contenido(ruta)
    d = Document(str(ruta))
    vacias, rotulo = [], None
    for e in d.element.body:
        if e.tag.endswith("}tbl"):
            if len(Table(e, d).rows) == 1 and rotulo:
                vacias.append(rotulo)
            rotulo = None
        else:
            texto = "".join(t.text or "" for t in e.iter() if t.tag.endswith("}t")).strip()
            rotulo = texto if texto.startswith("Tabla ") else None
    numeros = [tuple(map(int, m.groups())) for m in (re.match(r"Tabla (\d+)\.(\d+) ", p) for p in parrafos) if m]
    # Los títulos salen también como párrafos; su número lo mira comparar_titulos.
    parrafos = [re.sub(r"^\d+\.\d+(\.\d+)?  ", "", re.sub(r"^Tabla \d+\.\d+", "Tabla", p)) for p in parrafos if p not in vacias]
    return [t for t in tablas if not (len(t) == 1 and (len(t[0]) > 2 or t[0][0].startswith("Conjunto")))], titulos, parrafos, numeros


def correlativos(numeros):
    return all(b == (a[0], a[1] + 1) or (b[0] > a[0] and b[1] == 1) for a, b in zip(numeros, numeros[1:]))


def comparar_parrafos(rust, python, cuenta):
    fallos = []
    distintas = [x for x in difflib.ndiff(python, rust) if x[0] in "+-"]
    for x in distintas:
        texto, reglas = x[2:], SOLO_RUST if x[0] == "+" else SOLO_PYTHON
        m = motivo(texto, reglas)
        if m:
            cuenta[m] += 1
        else:
            fallos.append("%s %s" % ("solo en rust  " if x[0] == "+" else "solo en python", texto))
    return fallos


def comparar(cdcrd, carpeta, bloques, cuenta):
    from PIL import Image
    data, cfg = carpeta / "data.json", carpeta / "memoria.json"
    Image.new("RGB", (400, 300), (200, 210, 220)).save(carpeta / "vista.png")
    data.write_text(json.dumps({"sobrecarga": [], "resumen_losas": [], "niveles": [], "bloques": bloques, "avisos": []}), encoding="utf-8")
    cfg.write_text(json.dumps({"portada": {"titulo": "Torre", "subtitulo": "inventada"},
                               "vistas_bloque": {"Bloque A": "vista.png"}}), encoding="utf-8")
    correr(cdcrd, "memoria", data, carpeta / "rust.docx", "--memoria", cfg)
    correr(sys.executable, MOTOR / "generar.py", data, "", carpeta / "python.docx", carpeta / "tmp", carpeta, cfg)
    (tr, hr, pr, numeros), (tp, hp, pp, _) = sin_vacias(carpeta / "rust.docx"), sin_vacias(carpeta / "python.docx")
    fallos = comparar_parrafos(pr, pp, cuenta)
    if not correlativos(numeros):
        fallos.append("la numeración de las tablas de Rust no es correlativa: %s" % numeros)
    fallos += comparar_titulos(hr, hp, cuenta)
    tr = [t for t in tr if not solo_en_y(t)]
    if len(tr) != len(tp):
        fallos.append("TABLAS: rust %d, python %d" % (len(tr), len(tp)))
    for i, (a, b) in enumerate(zip(tr, tp)):
        b = sin_niveles_en_blanco(b)
        a = sin_niveles_de_mas(a, b)
        for f, (x, y) in enumerate(zip(a, b)):
            y = sin_combinacion_de_nada(x, y, b[0])
            if len(a) != len(b) or len(x) != len(y) or not all(misma_celda(*c, b[0]) for c in zip(x, y)):
                fallos.append("TABLA %d fila %d\n     rust   %.300s\n     python %.300s" % (i, f, x, y))
                break
    return fallos, len(tp), sum(len(f) for t in tp for f in t), len(pp)


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("cdcrd", type=Path)
    args.add_argument("--semilla", type=int, default=2026)
    args.add_argument("--documentos", type=int, default=3)
    args.add_argument("--bloques", type=int, default=12)
    a = args.parse_args()
    azar, cuenta, total = random.Random(a.semilla), Counter(), 0
    with tempfile.TemporaryDirectory(prefix="paridad-bloques-", ignore_cleanup_errors=True) as tmp:
        for n in range(a.documentos):
            fallos, tablas, celdas, parrafos = comparar(a.cdcrd.resolve(), Path(tmp), [bloque(i, azar) for i in range(a.bloques)], cuenta)
            total += len(fallos)
            print("Documento %d: %d bloques, %d tablas, %d celdas, %d párrafos, %d diferencias"
                  % (n + 1, a.bloques, tablas, celdas, parrafos, len(fallos)))
            for f in fallos[:20]:
                print("   " + f[:900])
    print("\nDiferencias a propósito:")
    for m, veces in cuenta.most_common():
        print("%6d  %s" % (veces, m))
    return 1 if total else 0


if __name__ == "__main__":
    sys.exit(main())
