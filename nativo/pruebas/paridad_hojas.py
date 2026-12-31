# -*- coding: utf-8 -*-
"""Paridad de los lectores de hojas de cálculo entre el motor en Python y el de Rust.

Con semilla fija genera libros .xlsx y .xls sintéticos, intactos y dañados (celdas vacías,
texto donde va un número, errores #REF!, fórmulas sin calcular, fechas, tablas movidas,
filas y rótulos cambiados), los lee con calculo/memoria-diseno/fuentes_excel.py y
fuentes_cargas.py y con el ejemplo de cargo `leer_hojas`, y compara celda por celda y
función por función: mismas claves en el mismo orden, mismos tipos (un entero no es un
decimal), mismos textos y números idénticos.

Si el Python lanza `ErrorDeHoja`, el Rust debe dar el mismo mensaje. Si el Python se cae
con otra excepción o devuelve algo que no cabe en JSON, el Rust debe dar un error. Las
demás diferencias admitidas son las de `MAS_ESTRICTO`, los niveles del Art. 38 sin una
relación (`ILEGIBLE`) y los lógicos y fechas de un .xls (`TIPOS_XLS`), y se cuentan aparte.
Los archivos con bytes alterados al azar solo comprueban que el Rust no se cae.

Uso: py nativo/pruebas/paridad_hojas.py [--casos 1800] [--semilla 2026] [--exe leer_hojas.exe]
     [--excel] [--ver-rotos]
Sin --exe compila y corre el ejemplo con cargo (respeta CARGO_TARGET_DIR).
Sale con código distinto de cero si hay alguna diferencia.
"""

import argparse
import contextlib
import copy
import datetime
import io
import json
import os
import random
import subprocess
import sys
import tempfile
import warnings
from collections import Counter
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ / "calculo" / "memoria-diseno"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import fuentes_cargas as fc  # noqa: E402
import fuentes_excel as fx  # noqa: E402
import paridad_hojas_excel  # noqa: E402
import paridad_hojas_libros as lib  # noqa: E402

# (parte del mensaje del Rust, por qué es más estricto que el Python)
MAS_ESTRICTO = (
    ("número no finito", "el Python deja pasar infinito"),
    ("formato de hoja no admitido", "Strict Open XML: openpyxl no encuentra las hojas"),
)

RELLENOS = (None, "", "   ", "texto", "N.A.", "4.5", "#REF!", "#N/A", 0, -1, 3, 2.5, 5.0, 0.125, 1e16,
            True, False, lib.Error(), lib.Error("#DIV/0!"), lib.Formula(), lib.Formula(7.5),
            lib.Formula("LOSA"), lib.Formula(True), lib.Formula(""), lib.Vacia(), lib.Fecha(45904),
            lib.Fecha(45904.75, "propio"), lib.Fecha(0.5, "hora"), lib.Fecha(1.5, "duracion"),
            lib.Fecha(30, "incorporado"), "Story", "Point", "Ratio X-X", "Ratio Y-Y", "Proyecto", "Fecha",
            "LOSA", "Lx", "Período", "Aceleración", "SDS", "Usar h =", "Cant. de Losas",
            "Cuantificación de Sobre Carga", "Carga Muerta", "carga viva", "Pesos  Propios:", "Descripción")
# Solo tienen forma en .xlsx.
CRUDOS = (lib.Crudo('t="str"', "<v>#REF!</v>"), lib.Crudo("", "<v>5.0</v>"), lib.Crudo("", "<v>5</v>"),
          lib.Crudo("", "<v>2E3</v>"), lib.Crudo("", "<v> 7 </v>"), lib.Crudo('t="n"', "<v>abc</v>"),
          lib.Crudo('t="s"', "<v>99999</v>"), lib.Crudo('t="d"', "<v>2025-09-04T10:30:00</v>"),
          lib.Crudo('t="d"', "<v>2025-09-04</v>"), lib.Crudo('t="x"', "<v>raro</v>"),
          lib.Crudo('s="1"', "<v>1e12</v>"), lib.Crudo('t="inlineStr"', "<is/>"),
          lib.Crudo('t="str"', "<v>_x000D_ a&#10;b &amp; &lt;c&gt;</v>"), lib.Crudo("", "<v>1e999</v>"))


# ------------------------------------------------------------------ daños
def mutar(libro, rng, ext):
    libro = copy.deepcopy(libro)
    for _ in range(rng.choice((1, 1, 2, 3, 5, 8))):
        nombre = rng.choice(list(libro))
        hoja = libro[nombre]
        llenas = [(r, c) for r, fila in enumerate(hoja) for c, v in enumerate(fila) if v is not None]
        que = rng.random()
        if que < 0.45 and llenas:
            r, c = rng.choice(llenas)
            rellenos = RELLENOS + (CRUDOS if ext == ".xlsx" else ())
            hoja[r][c] = rng.choice(rellenos)
        elif que < 0.55 and hoja:                    # una celda donde no había
            r = rng.randrange(len(hoja))
            c = rng.randrange(14)
            hoja[r] += [None] * (c + 1 - len(hoja[r]))
            hoja[r][c] = rng.choice(RELLENOS)
        elif que < 0.63:                             # tabla movida
            df, dc = rng.randrange(4), rng.randrange(4)
            libro[nombre] = [[] for _ in range(df)] + [([None] * dc + f) if f else f for f in hoja]
        elif que < 0.70 and hoja:
            del hoja[rng.randrange(len(hoja))]
        elif que < 0.74 and hoja:
            r = rng.randrange(len(hoja))
            hoja.insert(r, list(rng.choice(hoja)))
        elif que < 0.80 and hoja:                    # fila recortada
            r = rng.randrange(len(hoja))
            hoja[r] = hoja[r][:rng.randrange(len(hoja[r]) + 1)]
        elif que < 0.86 and hoja:                    # columnas cambiadas de sitio
            ancho = max(len(f) for f in hoja)
            a, b = rng.randrange(ancho + 1), rng.randrange(ancho + 1)
            for f in hoja:
                f += [None] * (max(a, b) + 1 - len(f))
                f[a], f[b] = f[b], f[a]
        elif que < 0.93 and llenas:                  # rótulo escrito de otra forma
            textos = [(r, c) for r, c in llenas if isinstance(hoja[r][c], str)]
            if textos:
                r, c = rng.choice(textos)
                s = hoja[r][c]
                hoja[r][c] = rng.choice((s.upper(), "  %s :" % s, s.replace(" ", "\u00a0 "), s + "x",
                                         s.replace("a", "á"), s + "::"))
        else:                                        # hoja renombrada o quitada
            nuevo = rng.choice((None, nombre.upper(), nombre + " bis", "Art.38(3)", "Espesor N2", "carga n1"))
            if nuevo is None and len(libro) > 1:
                del libro[nombre]
            elif nuevo and nuevo.lower() not in (n.lower() for n in libro):
                libro = {nuevo if n == nombre else n: h for n, h in libro.items()}
    return libro


# ------------------------------------------------------------------ motor en Python
def _volcado(v):
    if v is fx.ERROR_DE_CELDA:          # sin valor en los dos motores
        return None
    if isinstance(v, (datetime.datetime, datetime.date, datetime.time)):
        return {"fecha": str(v), "corta": v.strftime("%d/%m/%Y")}
    if isinstance(v, datetime.timedelta):
        return {"fecha": str(v), "corta": str(v)}
    return v


def correr(funcion):
    """("ok", valor en JSON) | ("hoja", mensaje) | ("caida", nombre de la excepción)."""
    try:
        with warnings.catch_warnings():
            warnings.simplefilter("ignore")
            return "ok", json.loads(json.dumps(funcion(), allow_nan=False))
    except fx.ErrorDeHoja as e:
        return "hoja", str(e)
    except Exception as e:  # noqa: BLE001 - justo lo que se quiere contar
        return "caida", "%s: %s" % (type(e).__name__, e)


def funcion_de(libro, trabajo, ruta):
    f = trabajo["funcion"]
    nivel = lambda: fc.hoja_del_nivel(libro, trabajo["prefijo"], trabajo["nivel"], trabajo.get("indicada"))  # noqa: E731
    return {
        "sobrecarga": lambda: fc.sobrecarga_de(libro),
        "encabezado": lambda: fc.encabezado_de(libro),
        "hoja_del_nivel": lambda: nivel()[0],
        "espesores": lambda: fc.espesores_de(*reversed(nivel())),
        "cargas": lambda: fc.cargas_de(*reversed(nivel())),
        "espectro": lambda: fx.espectro_de(libro),
        "tabla_espectro": lambda: fx.tabla_espectro_de(libro),
        "cuasi": lambda: fx.cuasi_de(libro),
        "art38": lambda: fx.art38_de(libro),
        "bloque": lambda: fx.hojas_de_bloque(str(ruta), trabajo.get("art38")),
    }[f]


def trabajos_de(tipo, rng, art38):
    if tipo == "cargas":
        nivel = lambda p: {"prefijo": p, "nivel": rng.choice(("N1", "n1", "N1", "N2"))}  # noqa: E731
        lista = [{"funcion": "sobrecarga"}, {"funcion": "encabezado"},
                 dict(nivel("Espesor"), funcion="espesores"), dict(nivel("Carga"), funcion="cargas"),
                 {"funcion": "hoja_del_nivel", "prefijo": "Carga", "nivel": "E9",
                  "indicada": rng.choice(("carga n1", "Cargas", "", "no está"))}]
    elif tipo == "espectro":
        lista = [{"funcion": "espectro"}, {"funcion": "tabla_espectro"}, {"funcion": "cuasi"},
                 {"funcion": "bloque", "art38": rng.choice((str(art38), None, ""))}]
    else:
        lista = [{"funcion": "art38"}]
    # En los daños cruzados, cualquier función sobre cualquier libro.
    if rng.random() < 0.1:
        lista.append({"funcion": rng.choice(("sobrecarga", "espectro", "cuasi", "art38", "encabezado"))})
    return lista


# ------------------------------------------------------------------ casos
BASES = {"cargas": lib.libro_de_cargas, "espectro": lib.libro_de_espectro, "art38": lib.libro_de_art38}


def escribir(ruta, libro, rng):
    if ruta.suffix == ".xls":
        lib.escribir_xls(ruta, libro)
    else:
        lib.escribir_xlsx(ruta, libro, rng)


def con_openpyxl(ruta, libro):
    """El mismo libro, escrito por openpyxl: otra forma de archivo, sin trucos."""
    import openpyxl

    wb = openpyxl.Workbook()
    wb.remove(wb.active)
    for nombre, filas in libro.items():
        ws = wb.create_sheet(nombre)
        for r, fila in enumerate(filas, 1):
            for c, v in enumerate(fila, 1):
                if isinstance(v, lib.Fecha):
                    v = datetime.datetime(1899, 12, 30) + datetime.timedelta(days=v.serie)
                elif isinstance(v, lib.Error):
                    v = v.codigo
                elif isinstance(v, (lib.Formula, lib.Vacia, lib.Crudo)):
                    v = "=1+1" if isinstance(v, lib.Formula) else None
                if v is not None:
                    ws.cell(r, c, v)
    wb.save(ruta)


def generar(carpeta, casos, rng, excel=False):
    art38 = carpeta / "art38.xlsx"
    lib.escribir_xlsx(art38, lib.libro_de_art38(), rng)
    lote = []
    for tipo, base in BASES.items():
        for ext in (".xlsx", ".xlsm", ".xls"):
            ruta = carpeta / ("intacto-%s%s" % (tipo, ext))
            escribir(ruta, base(), rng)
            lote.append((ruta, tipo, "intacto"))
        ruta = carpeta / ("openpyxl-%s.xlsx" % tipo)
        con_openpyxl(ruta, base())
        lote.append((ruta, tipo, "intacto"))
    for i in range(casos):
        tipo = list(BASES)[i % 3]
        ext = ".xls" if rng.random() < 0.3 else ".xlsx"
        ruta = carpeta / ("caso-%05d%s" % (i, ext))
        escribir(ruta, mutar(BASES[tipo](), rng, ext), rng)
        lote.append((ruta, tipo, "mutado"))
    for i in range(casos // 6):
        tipo = list(BASES)[i % 3]
        ext = (".xlsx", ".xls")[i % 2]
        ruta = carpeta / ("roto-%05d%s" % (i, ext))
        escribir(ruta, BASES[tipo](), rng)
        datos = bytearray(ruta.read_bytes())
        if i % 4 < 2:
            datos = datos[:rng.randrange(len(datos))]
        else:
            for _ in range(rng.choice((1, 4, 16))):
                datos[rng.randrange(len(datos))] = rng.randrange(256)
        ruta.write_bytes(bytes(datos))
        lote.append((ruta, tipo, "roto"))
    if excel:
        lote += [(r, t, "intacto") for r, t in paridad_hojas_excel.generar(carpeta, BASES)]
    pedidos = [{"ruta": str(r), "trabajos": trabajos_de(t, rng, art38)} for r, t, _ in lote]
    return lote, pedidos


def luces(rng):
    def losa():
        v = {k: rng.choice(("2.00", "2.01", "2.011", "2.0111", "5.20", " 3 ", "—", "x", "inf", "nan", 2, 2.005))
             for k in ("Lx", "Ly")}
        if rng.random() < 0.1:
            del v[rng.choice(("Lx", "Ly"))]
        return v

    def lado():
        claves = rng.sample(["1", "2", "3", "10", "-1", "07", "21"] + (["a"] if rng.random() < 0.1 else []),
                            rng.randrange(6))
        return {k: losa() for k in claves}

    return {"hoja": lado(), "listado": lado()}


# ------------------------------------------------------------------ comparación
def igual(a, b):
    """Igualdad estricta: mismo tipo, mismas claves en el mismo orden."""
    if type(a) is not type(b):
        return False
    if isinstance(a, dict):
        return list(a) == list(b) and all(igual(a[k], b[k]) for k in a)
    if isinstance(a, list):
        return len(a) == len(b) and all(map(igual, a, b))
    return a == b


ILEGIBLE = ("nivel del Art. 38 con una relación que no es un número o que falta al final de la fila: "
            "Rust lo conserva sin valor y el Python lo salta")
TIPOS_XLS = ("libro .xls con lógicos o fechas: Rust los entrega con su tipo y el Python (xlrd), "
             "como 1 o 0 y como número de serie; no se comparan sus funciones")
RELACIONES = ("rx1", "rx2", "ry1", "ry2")


def sin_ilegibles(v):
    """`v` sin los niveles del Art. 38 a los que les falta una relación, y cuántos eran."""
    if isinstance(v, list):
        partes = [sin_ilegibles(x) for x in v]
        return [p for p, _ in partes], sum(n for _, n in partes)
    if not isinstance(v, dict):
        return v, 0
    quitados, salida = 0, {}
    for clave, x in v.items():
        if clave == "filas" and isinstance(x, list) and all(isinstance(f, dict) for f in x):
            legibles = [f for f in x if not any(k in f and f[k] is None for k in RELACIONES)]
            quitados += len(x) - len(legibles)
            salida[clave] = legibles
        else:
            salida[clave], n = sin_ilegibles(x)
            quitados += n
    return salida, quitados


def solo_tipos_de_xls(python, rust):
    """Si los dos volcados de un .xls solo difieren en lógicos y fechas, y hay alguno."""
    vistos = [0]

    def igual_salvo_tipos(a, b):
        if isinstance(b, bool) and type(a) in (int, float) and a == int(b):
            vistos[0] += 1
            return True
        if isinstance(b, dict) and "fecha" in b and type(a) is float:
            vistos[0] += 1
            return True
        if isinstance(a, list) and isinstance(b, list):
            return len(a) == len(b) and all(map(igual_salvo_tipos, a, b))
        return igual(a, b)

    return igual_salvo_tipos(python, rust) and vistos[0] > 0


def diferencia(python, rust, admitidas):
    estado, valor = python
    if "ok" in rust:
        legible, quitados = sin_ilegibles(rust["ok"])
        if quitados:
            admitidas[ILEGIBLE] += 1
            rust = {"ok": legible}
    if "error" in rust:
        if estado == "hoja" and rust["error"] == valor or estado == "caida":
            return None
        for parte, motivo in MAS_ESTRICTO:
            if parte in rust["error"]:
                admitidas[motivo] += 1
                return None
    elif estado == "ok" and igual(valor, rust["ok"]):
        return None
    return "\n  Python %s: %s\n  Rust: %s" % (estado, json.dumps(valor, ensure_ascii=False)[:600],
                                              json.dumps(rust, ensure_ascii=False)[:600])


def correr_rust(exe, pedidos):
    orden = [exe] if exe else ["cargo", "run", "--quiet", "-p", "cdcrd-nucleo", "--example", "leer_hojas"]
    p = subprocess.run(orden, input=json.dumps(pedidos).encode("utf-8"), capture_output=True,
                       cwd=RAIZ / "nativo", timeout=600, check=False)
    if p.returncode:
        sys.exit("el ejemplo leer_hojas falló (%d):\n%s" % (p.returncode, p.stderr.decode("utf-8", "replace")[-3000:]))
    return json.loads(p.stdout)


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--casos", type=int, default=1800)
    args.add_argument("--semilla", type=int, default=2026)
    args.add_argument("--exe", default=os.environ.get("LEER_HOJAS"))
    args.add_argument("--ver-rotos", action="store_true", help="muestra los archivos rotos en que difieren")
    args.add_argument("--excel", action="store_true", help="añade libros guardados por el propio Excel")
    a = args.parse_args()
    rng = random.Random(a.semilla)

    fallos, admitidas, cuenta = [], Counter(), Counter()
    with tempfile.TemporaryDirectory(prefix="paridad-hojas-", ignore_cleanup_errors=True) as tmp:
        lote, pedidos = generar(Path(tmp), a.casos, rng, a.excel)
        sueltos = [luces(rng) for _ in range(a.casos)]
        salidas = correr_rust(a.exe, pedidos + [{"diferencias": d} for d in sueltos])

        for (ruta, _, clase), pedido, rust in zip(lote, pedidos, salidas):
            cuenta["libros " + clase] += 1
            estado, libro = correr(lambda: None)
            try:
                with warnings.catch_warnings(), contextlib.redirect_stdout(io.StringIO()):  # avisos de xlrd
                    warnings.simplefilter("ignore")
                    libro = fx.abrir(str(ruta))
                estado = "ok"
                celdas = json.loads(json.dumps([[n, [[_volcado(v) for v in f] for f in h]]
                                                for n, h in libro.items()], allow_nan=False))
            except Exception as e:  # noqa: BLE001
                estado, celdas = "caida", "%s: %s" % (type(e).__name__, e)
            if clase == "roto":             # bytes al azar: se informa, no se exige igualdad
                abre = (estado == "ok", "ok" in rust["celdas"])
                que = {(False, False): "ninguno abre", (True, False): "solo Python abre",
                       (False, True): "solo Rust abre"}.get(abre)
                if que is None:
                    que = "ambos abren, iguales" if igual(celdas, rust["celdas"]["ok"]) else "ambos abren, distintos"
                cuenta["rotos %s: %s" % (ruta.suffix, que)] += 1
                if a.ver_rotos and que not in ("ninguno abre", "ambos abren, iguales"):
                    print(ruta.name, que, str(celdas)[:200], str(rust["celdas"])[:200], sep="\n  ")
                continue
            cuenta["comparaciones"] += 1
            if (ruta.suffix == ".xls" and estado == "ok" and "ok" in rust["celdas"]
                    and solo_tipos_de_xls(celdas, rust["celdas"]["ok"])):
                admitidas[TIPOS_XLS] += 1
                continue
            d = diferencia((estado, celdas), rust["celdas"], admitidas)
            if d:
                fallos.append("%s celdas:%s" % (ruta.name, d))
            if estado != "ok" or "ok" not in rust["celdas"]:
                continue
            for trabajo, r in zip(pedido["trabajos"], rust["resultados"]):
                python = correr(funcion_de(libro, trabajo, ruta))
                cuenta["comparaciones"] += 1
                cuenta["%s %s" % (trabajo["funcion"], python[0])] += 1
                d = diferencia(python, r, admitidas)
                if d:
                    fallos.append("%s %s:%s" % (ruta.name, trabajo, d))

        for d_, r in zip(sueltos, salidas[len(lote):]):
            python = correr(lambda: fc.diferencias_de_luces(d_["hoja"], d_["listado"]))
            cuenta["comparaciones"] += 1
            d = diferencia(python, r, admitidas)
            if d:
                fallos.append("diferencias %s:%s" % (d_, d))

    for clave in sorted(cuenta):
        print("%7d  %s" % (cuenta[clave], clave))
    for motivo, n in admitidas.items():
        print("%7d  admitidas: %s" % (n, motivo))
    print("\n%d diferencias" % len(fallos))
    for f in fallos[:25]:
        print("- " + f)
    return 1 if fallos else 0


if __name__ == "__main__":
    sys.exit(main())
