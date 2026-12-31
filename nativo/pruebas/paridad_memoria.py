"""Contrasta la aplicación en Rust con el motor en Python sobre los mismos listados de losas.

1. Datos: el data.json de ambos, con listados sanos y con otros dañados con semilla fija.
2. Documento: tablas celda por celda, títulos y párrafos del Word.

Uso: python paridad_memoria.py <ruta de cdcrd.exe>
Necesita las dependencias de calculo/memoria-diseno. Sale con 1 si hay diferencias.
"""
import difflib
import json
import os
import random
import subprocess
import sys
import tempfile
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
MOTOR = RAIZ / "calculo" / "memoria-diseno"
EJEMPLO = MOTOR / "ejemplo"
sys.path.insert(0, str(MOTOR))
import armar_datos  # noqa: E402

CASOS_DANADOS = 60


def correr(*orden):
    r = subprocess.run([str(x) for x in orden], capture_output=True, stdin=subprocess.DEVNULL, timeout=60,
                       env=dict(os.environ, PYTHONIOENCODING="utf-8"))
    if r.returncode:
        raise SystemExit("falló %s:\n%s" % (orden[0], (r.stdout + r.stderr).decode("utf-8", "replace")))


# Comprobaciones que el motor en Python no hace.
AVISOS_NUEVOS = ("bordes que no coinciden", "bordes entre losas", "bordes repetidos", "valores distintos en el listado",
                 "pero sin fila de momentos legible", "no trae la armadura sobre los apoyos", "f'c (kg/cm²)", "fy (ton/cm²)",
                 "a.DL no se pudieron leer")


def comparables(rust, python):
    """Quita de ambos lo que el Python no comprueba. Devuelve None si el Python atribuyó mal una sección."""
    rust, python = json.loads(json.dumps(rust)), json.loads(json.dumps(python))
    nr, np = rust["niveles"][0], python["niveles"][0]
    if any(x.startswith("encabezado no reconocido") for x in nr["sin_leer"]):
        return None
    desbordadas = [x for x in nr["sin_leer"] if x not in np["sin_leer"] and "**" in x]
    nr["sin_leer"] = [x for x in nr["sin_leer"] if x not in desbordadas]
    ocultar = AVISOS_NUEVOS + (("del listado no se pudieron leer",) if desbordadas else ())
    for d in (rust, python, nr, np):
        d["avisos"] = [a for a in d["avisos"] if not any(x in a for x in ocultar)]
    return rust, python


def danar(lineas, azar):
    """Borra, repite o altera unas pocas líneas."""
    lineas = list(lineas)
    for _ in range(azar.randint(1, 6)):
        i = azar.randrange(len(lineas))
        accion = azar.choice(("borrar", "repetir", "asteriscos", "cortar"))
        if accion == "borrar":
            del lineas[i]
        elif accion == "repetir":
            lineas.insert(i, lineas[i])
        elif accion == "asteriscos":
            partes = lineas[i].split(b" ")
            partes[azar.randrange(len(partes))] = b"****"
            lineas[i] = b" ".join(partes)
        else:
            lineas[i] = lineas[i][:len(lineas[i]) // 2]
    return lineas


def comparar_datos(cdcrd, carpeta):
    fallos, encabezados, azar = 0, 0, random.Random(2026)
    originales = {ext: (EJEMPLO / ("sistema_demo_27_losas." + ext)).read_bytes().split(b"\n") for ext in ("TXT", "DL")}
    man = carpeta / "fuentes.json"
    man.write_text(json.dumps({"niveles": [{"nombre": "Demo", "txt": "a.TXT", "dl": "a.DL"}]}), encoding="utf-8")
    for caso in range(CASOS_DANADOS + 1):
        for ext, lineas in originales.items():
            (carpeta / ("a." + ext)).write_bytes(b"\n".join(danar(lineas, azar) if caso else lineas))
        correr(cdcrd, "datos", man, carpeta / "rust.json")
        rust = json.loads((carpeta / "rust.json").read_text(encoding="utf-8"))
        par = comparables(rust, armar_datos.armar(str(man)))
        if par is None:
            encabezados += 1
            continue
        rust, python = par
        if rust != python:
            fallos += 1
            print("DATOS, caso %d:" % caso)
            for a, b in zip(rust["niveles"], python["niveles"]):
                for k in b:
                    if a.get(k) != b[k]:
                        print("   %s\n     rust   %.300s\n     python %.300s" % (k, a.get(k), b[k]))
    print("Datos: %d casos, %d con diferencias; %d sin comparar por traer cortado un encabezado"
          % (CASOS_DANADOS + 1, fallos, encabezados))
    return fallos


def contenido(ruta):
    from docx import Document
    d = Document(str(ruta))
    # El Python separa las líneas de la firma con espacios sueltos; no cuentan.
    tablas = [[["\n".join(x.strip() for x in c.text.strip().split("\n")) for c in f.cells] for f in t.rows] for t in d.tables]
    titulos = [(p.style.name, p.text) for p in d.paragraphs if p.style.name.lower().startswith("heading")]
    # El índice no se compara: el Python lo deja vacío hasta que Word lo actualiza.
    parrafos = [p.text.strip() for p in d.paragraphs
                if p.text.strip() and not p.style.name.lower().startswith("toc") and "Actualizar campo" not in p.text]
    return tablas, titulos, parrafos


def misma_celda(rust, python):
    """La aplicación transcribe los tres decimales del listado; el Python redondea a dos."""
    if rust == python or (rust, python) == ("DAs (cm²/m)", "As (cm²/m)"):
        return True
    try:
        return abs(float(rust) - float(python)) <= 0.00501 and len(rust) == len(python) + 1
    except ValueError:
        return False


def misma_tabla(rust, python):
    return [len(f) for f in rust] == [len(f) for f in python] and all(
        misma_celda(x, y) for a, b in zip(rust, python) for x, y in zip(a, b))


def comparar_documento(cdcrd, carpeta):
    data, cfg = carpeta / "data.json", carpeta / "memoria.json"
    correr(cdcrd, "datos", EJEMPLO / "fuentes.json", data)
    cfg.write_text((EJEMPLO / "memoria.plantilla.json").read_text(encoding="utf-8"), encoding="utf-8")
    correr(cdcrd, "memoria", data, carpeta / "rust.docx", "--memoria", cfg)
    correr(sys.executable, MOTOR / "generar.py", data, "", carpeta / "python.docx", carpeta / "tmp", carpeta, cfg)
    (tr, hr, pr), (tp, hp, pp) = contenido(carpeta / "rust.docx"), contenido(carpeta / "python.docx")
    fallos = 0
    if hr != hp:
        fallos += 1
        print("TÍTULOS\n   rust   %s\n   python %s" % (hr, hp))
    pr = [p.split(" DAs: acero sobre el apoyo")[0] for p in pr]
    for linea in difflib.ndiff(pp, pr):
        if linea[0] in "+-":
            fallos += 1
            print("PÁRRAFO %s %s" % ("solo en rust  " if linea[0] == "+" else "solo en python", linea[2:]))
    if len(tr) != len(tp):
        fallos += 1
        print("TABLAS: rust %d, python %d" % (len(tr), len(tp)))
    celdas = 0
    for i, (a, b) in enumerate(zip(tr, tp)):
        celdas += sum(len(f) for f in b)
        if not misma_tabla(a, b):
            fallos += 1
            print("TABLA %d\n   rust   %.400s\n   python %.400s" % (i, a, b))
    print("Documento: %d tablas, %d celdas, %d títulos, %d párrafos, %d diferencias" % (len(tp), celdas, len(hp), len(pp), fallos))
    return fallos


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit(__doc__)
    ejecutable = Path(sys.argv[1]).resolve()
    with tempfile.TemporaryDirectory() as tmp:
        total = comparar_datos(ejecutable, Path(tmp)) + comparar_documento(ejecutable, Path(tmp))
    sys.exit(1 if total else 0)
