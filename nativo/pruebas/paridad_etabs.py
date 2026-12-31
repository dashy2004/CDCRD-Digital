# -*- coding: utf-8 -*-
"""Paridad del lector de resultados de ETABS entre el motor en Python y el de Rust.

Con semilla fija inventa las tablas de un edificio, las resume con `etabs_de`, de
calculo/memoria-diseno/fuentes_etabs.py, y las escribe en un libro de Excel como los que
exporta ETABS, cada columna en unidades al azar. El ejemplo de cargo `leer_etabs` lee el
libro y debe dar lo mismo: mismas claves en el mismo orden, mismos textos y números con una
tolerancia relativa de 1e-9. Uno de cada cuatro libros va dañado, y ahí Rust debe dar un
error que nombre la tabla y la causa. También se pide a Rust que lea y devuelva el contrato
que escribe el Python. No hace falta tener ETABS.

Lo que Rust hace distinto a propósito: un número exigido que viene vacío es un error y no un
cero; sin la tabla de patrones no dice si hay viento, y el Python dice que no; y lleva la
cuenta de los elementos a los que ETABS no da un dato y el caso de cada modo.

Uso: py nativo/pruebas/paridad_etabs.py [--casos 1200] [--semilla 2026] [--exe leer_etabs.exe]
     [--tablas tablas.json …]
`--tablas` añade lecturas reales guardadas por fuentes_etabs.py; no se copian ni se muestran.
Sin --exe compila y corre el ejemplo con cargo (respeta CARGO_TARGET_DIR).
Sale con código distinto de cero si hay alguna diferencia.
"""

import argparse
import copy
import json
import os
import random
import subprocess
import sys
import tempfile
from collections import Counter
from pathlib import Path

RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(RAIZ / "calculo" / "memoria-diseno"))
sys.path.insert(0, str(Path(__file__).resolve().parent))
import fuentes_etabs as fe  # noqa: E402
import paridad_etabs_libros as lib  # noqa: E402
import paridad_hojas_libros as hojas  # noqa: E402

TOLERANCIA = 1e-9
SIN_TABLA = "el libro exportado de ETABS no trae la tabla «%s»" % lib.MUROS


def esperado(tablas, archivo, codigo):
    """Lo que da el Python, con lo que en un libro exportado es distinto por fuerza."""
    t = copy.deepcopy(tablas)
    t["_meta"] = [{"modelo": archivo, "diseno": "exportado de ETABS", "version": ""}]
    t["_muros"] = [{"codigo": codigo} if t.get(lib.MUROS) else {"motivo": SIN_TABLA}]
    e = fe.etabs_de(t)
    # Ahí el Python pone cada clave según la va encontrando; la memoria las busca por nombre.
    e["auto_seis"] = {n: {k: s[k] for k in "CWV" if k in s} for n, s in e["auto_seis"].items()}
    if t.get(lib.MODAL) and all(f["Case"] for f in t[lib.MODAL]):
        i = list(e).index("modal") + 1
        e = dict([*list(e.items())[:i], ("casos_modales", [f["Case"] for f in t[lib.MODAL]]), *list(e.items())[i:]])
    if not t.get("Load Pattern Definitions"):   # sin patrones no se sabe
        del e["tiene_viento"]
    else:                                       # con patrones «Other» y ninguno «Wind», tampoco
        tipos = {str(f.get("Type", "")).lower() for f in t["Load Pattern Definitions"]}
        if "other" in tipos and "wind" not in tipos:
            del e["tiene_viento"]
    if e["modelo"] == archivo:                  # sin nombre de modelo vale el del libro, sin extensión
        e["modelo"] = Path(archivo).stem
    return json.loads(json.dumps(e, allow_nan=False))


def sin_ausentes(e):
    """Lo leído sin la cuenta de elementos a los que ETABS no da un dato, que el Python no lleva."""
    e = copy.deepcopy(e)
    e.pop("estado_diseno", None)
    pilas = (e.get("muros") or {}).get("pilas") or {}
    for grupo in [*e["col"].values(), *e["beam"].values(), *pilas.values()]:
        grupo.pop("sin_valor", None)
        grupo.pop("sin_av", None)
        grupo.pop("rho_insuficiente", None)
    return e


def primera_diferencia(a, b, sitio=""):
    if isinstance(a, dict) and isinstance(b, dict):
        if list(a) != list(b):
            return "%s: claves %s y %s" % (sitio, list(a)[:40], list(b)[:40])
        pares = [(a[k], b[k], "%s.%s" % (sitio, k)) for k in a]
    elif isinstance(a, list) and isinstance(b, list):
        if len(a) != len(b):
            return "%s: %d y %d elementos" % (sitio, len(a), len(b))
        pares = [(x, y, "%s[%d]" % (sitio, i)) for i, (x, y) in enumerate(zip(a, b))]
    elif lib.finito(a) and lib.finito(b) and not isinstance(a, bool) and not isinstance(b, bool):
        return None if abs(a - b) <= TOLERANCIA * max(abs(a), abs(b)) else "%s: %r y %r" % (sitio, a, b)
    else:
        return None if type(a) is type(b) and a == b else "%s: %r y %r" % (sitio, a, b)
    return next((d for d in (primera_diferencia(*p) for p in pares) if d), None)


def caso(ruta, rng, danado):
    """(pedido, resultado del Python, partes que debe decir el error, clase)."""
    tablas = lib.tablas_al_azar(rng)
    libro, sitios, codigo = lib.libro_de(tablas, rng)
    clase, partes = lib.danar(libro, sitios, tablas, rng) if danado else ("intacto", None)
    hojas.escribir_xlsx(ruta, libro, rng)
    return {"ruta": str(ruta)}, None if partes or danado else esperado(tablas, ruta.name, codigo), partes, clase


def caso_real(origen, ruta, rng):
    tablas = json.loads(Path(origen).read_text(encoding="utf-8"))
    codigo = (tablas.get("_muros") or [{}])[0].get("codigo") or "ACI 318-19"
    usadas = {t: [{k: f.get(k) for k in lib.CAMPOS[t]} for f in tablas.get(t) or []] for t in lib.CAMPOS}
    libro = {}
    for i, (t, filas) in enumerate(usadas.items()):
        libro["Hoja %d" % i], _ = lib.hoja_de(t, filas, codigo, rng)
    hojas.escribir_xlsx(ruta, libro, rng)
    return {"ruta": str(ruta)}, esperado(usadas, ruta.name, codigo), None, "real"


def correr_rust(exe, pedidos):
    orden = [exe] if exe else ["cargo", "run", "--quiet", "--offline", "-p", "cdcrd-nucleo", "--example", "leer_etabs"]
    p = subprocess.run(orden, input=json.dumps(pedidos).encode("utf-8"), capture_output=True,
                       cwd=RAIZ / "nativo", timeout=900, check=False)
    if p.returncode:
        sys.exit("el ejemplo leer_etabs falló (%d):\n%s" % (p.returncode, p.stderr.decode("utf-8", "replace")[-3000:]))
    return [json.loads(linea) for linea in p.stdout.decode("utf-8").splitlines()]


def diferencia(python, partes, rust):
    if partes:
        mensaje = rust.get("error", "")
        faltan = [x for x in partes if x not in mensaje]
        return "se esperaba un error con %s: %s" % (faltan, mensaje or "lo leyó") if faltan else None
    if "error" in rust:
        return "Rust da un error: " + rust["error"]
    return primera_diferencia(python, sin_ausentes(rust["ok"]))


def main():
    sys.stdout.reconfigure(encoding="utf-8", errors="replace")
    args = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    args.add_argument("--casos", type=int, default=1200)
    args.add_argument("--semilla", type=int, default=2026)
    args.add_argument("--exe", default=os.environ.get("LEER_ETABS"))
    args.add_argument("--tablas", nargs="*", default=[])
    a = args.parse_args()
    if "comtypes" in sys.modules:
        sys.exit("fuentes_etabs cargó comtypes al importarse")
    rng = random.Random(a.semilla)

    fallos, cuenta, avisos = [], Counter(), 0
    with tempfile.TemporaryDirectory(prefix="paridad-etabs-", ignore_cleanup_errors=True) as tmp:
        casos = [caso(Path(tmp) / ("torre %05d.xlsx" % i), rng, i % 4 == 3) for i in range(a.casos)]
        casos += [caso_real(t, Path(tmp) / ("real %d.xlsx" % i), rng) for i, t in enumerate(a.tablas)]
        # El contrato que escribe el Python se lee y se devuelve igual.
        casos += [({"etabs": e}, e, None, "contrato") for _, e, _, _ in casos if e]
        salidas = correr_rust(a.exe, [c[0] for c in casos])
    if len(salidas) != len(casos):
        sys.exit("leer_etabs devolvió %d resultados de %d" % (len(salidas), len(casos)))
    for i, ((pedido, python, partes, clase), rust) in enumerate(zip(casos, salidas)):
        cuenta[clase if clase in ("intacto", "real", "contrato") else "dañado: " + clase] += 1
        avisos += len(rust.get("avisos", []))
        if python is None and partes is None:   # daño que no llega a serlo
            continue
        d = diferencia(python, partes, rust)
        if d:
            fallos.append("%d %s: %s" % (i, clase, d))

    for clave in sorted(cuenta):
        print("%7d  %s" % (cuenta[clave], clave))
    print("%7d  avisos de Rust" % avisos)
    print("\n%d diferencias" % len(fallos))
    for f in fallos[:25]:
        print("- " + f[:700])
    return 1 if fallos else 0


if __name__ == "__main__":
    sys.exit(main())
