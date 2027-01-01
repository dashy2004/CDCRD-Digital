# -*- coding: utf-8 -*-
"""Paridad de las siete verificaciones entre el motor en Python y el de Rust.

Con semilla fija genera cientos de entradas por verificacion (validas, en el
borde de cada limite, con nulos y con tipos equivocados), las corre en
calculo/verificaciones/verificacion_*.py y en el ejemplo de cargo
`verificar_lote` (un solo proceso para todo el lote) y compara el JSON
completo: mismas claves en el mismo orden, mismos tipos, mismos textos y
numeros con tolerancia 1e-9. Las rutas `fuente_*` no se comparan.

La referencia es el Python con los endurecimientos que el Rust aplica a
proposito (ver nativo/nucleo/src/verificaciones/mod.rs): un booleano no es un
numero; en la irregularidad torsional no se convierte a texto una lista o un
objeto, ni se toma por su veracidad algo que no sea true/false. El muro
especial no lleva ninguno. Donde esa
referencia lanza una excepcion o escribe NaN/Infinity, el Rust debe devolver
INCOMPLETO con motivo "Entrada malformada: ...".

Uso: py nativo/pruebas/paridad_verificaciones.py [--casos 1000] [--semilla 2026]
     [--exe ruta/verificar_lote.exe]
Sin --exe compila y corre el ejemplo con cargo (respeta CARGO_TARGET_DIR).
Sale con codigo distinto de cero si hay alguna diferencia, o si los casos al
azar del muro especial no llegan a los tres veredictos y a todos los tipos de
fila: imprime cuantos de cada uno.
"""

import argparse
import copy
import importlib.util
import json
import math
import os
import random
import shutil
import subprocess
import sys
from collections import Counter
from pathlib import Path
from types import ModuleType
from typing import Any

RAIZ = Path(__file__).resolve().parents[2]
sys.path.insert(0, str(Path(__file__).resolve().parent))
# Los modulos muro_especial_*.py se importan por su nombre desde el guion principal.
sys.path.insert(0, str(RAIZ / "calculo" / "verificaciones"))
import paridad_muro_casos as muros  # noqa: E402
import paridad_verificaciones_casos as casos  # noqa: E402

MODULOS = {
    "deriva": "verificacion_deriva",
    "masa-modal": "verificacion_masa_modal",
    "cortante-dinamico": "verificacion_escalado_cortante_dinamico",
    "zapata": "verificacion_zapata",
    "irregularidad-torsional": "verificacion_irregularidad_torsional",
    "irregularidades-verticales": "verificacion_irregularidades_verticales",
    "muro-especial": "verificacion_muro_especial",
}
FUENTES = ("fuente_limites", "fuente_fs", "fuente_umbrales")
PREFIJO = "Entrada malformada: "
TOLERANCIA = 1e-9
# Resultado de correr un motor en Python: ("ok", salida) o ("error", excepcion).
Corrida = tuple[str, Any]


class Rechazo(Exception):
    """Entrada que el Rust declara malformada a proposito."""


def _float_estricto(valor: Any = 0.0) -> float:
    if isinstance(valor, bool):
        raise TypeError("un booleano no es un numero")
    return float(valor)


def _str_estricto(valor: Any = "") -> str:
    if isinstance(valor, (list, dict)):
        raise Rechazo("texto esperado y llego una lista o un objeto")
    return str(valor)


def _bool_estricto(valor: Any = False) -> bool:
    if valor is None or isinstance(valor, bool):
        return bool(valor)
    raise Rechazo("se esperaba true o false")


# Las otras cuatro verificaciones ya rechazan booleanos y no convierten a texto.
ENDURECIMIENTOS = {
    "deriva": {"float": _float_estricto},
    "irregularidad-torsional": {"float": _float_estricto, "str": _str_estricto,
                                "bool": _bool_estricto},
}


def cargar(nombre: str, estricto: bool) -> ModuleType:
    """Importa el motor en Python; `estricto` le pone los endurecimientos."""
    archivo = RAIZ / "calculo" / "verificaciones" / (MODULOS[nombre] + ".py")
    alias = MODULOS[nombre] + ("_estricto" if estricto else "_original")
    spec = importlib.util.spec_from_file_location(alias, archivo)
    modulo = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(modulo)
    if estricto:
        # Un nombre global del modulo tapa al builtin sin tocar el archivo.
        for builtin, reemplazo in ENDURECIMIENTOS.get(nombre, {}).items():
            setattr(modulo, builtin, reemplazo)
    return modulo


def correr_python(modulo: ModuleType, texto: str) -> Corrida:
    try:
        return "ok", modulo.verificar(json.loads(texto))
    except Exception as exc:  # cualquier excepcion equivale a entrada malformada
        return "error", type(exc).__name__


def alcance_del_muro(veredictos: Counter, tipos: Counter) -> list[str]:
    """Imprime cuantos casos del muro especial dan cada veredicto y cuantas filas hay de cada
    tipo; devuelve los veredictos y tipos de fila a los que los casos no llegaron."""
    print("    veredictos del muro especial: " + ", ".join(
        "%s %d" % (v, veredictos[v]) for v in muros.VEREDICTOS))
    print("    filas por tipo:")
    for tipo in muros.TIPOS_DE_FILA:
        print("      %-62s %5d" % (tipo, tipos[tipo]))
    ajenos = sorted(t for t in tipos if t not in muros.TIPOS_DE_FILA)
    faltan = [v for v in muros.VEREDICTOS if not veredictos[v]]
    faltan += [t for t in muros.TIPOS_DE_FILA if not tipos[t]]
    return faltan + ["fila fuera de la lista: " + t for t in ajenos]


def no_finito(valor: Any) -> bool:
    if isinstance(valor, float):
        return not math.isfinite(valor)
    if isinstance(valor, dict):
        return any(no_finito(v) for v in valor.values())
    if isinstance(valor, list):
        return any(no_finito(v) for v in valor)
    return False


def veredicto(resultado: Any) -> Any:
    if not isinstance(resultado, dict):
        return None
    return resultado.get("veredicto", (resultado.get("resumen") or {}).get("estado"))


def es_malformada(resultado: Any) -> bool:
    if veredicto(resultado) != "INCOMPLETO":
        return False
    motivos = [c.get("motivo") for c in resultado.get("chequeos", []) if isinstance(c, dict)]
    return any(isinstance(m, str) and m.startswith(PREFIJO) for m in motivos)


def diferencias(py: Any, rs: Any, ruta: str, exactitud: Counter) -> list[str]:
    """Lista de diferencias entre la salida de Python y la de Rust."""
    if isinstance(py, dict) and isinstance(rs, dict):
        claves_py = [k for k in py if k not in FUENTES]
        claves_rs = [k for k in rs if k not in FUENTES]
        if claves_py != claves_rs:
            return ["%s: claves %r != %r" % (ruta, claves_py, claves_rs)]
        return [d for k in claves_py for d in diferencias(py[k], rs[k], ruta + "/" + k, exactitud)]
    if isinstance(py, list) and isinstance(rs, list):
        if len(py) != len(rs):
            return ["%s: largo %d != %d" % (ruta, len(py), len(rs))]
        return [d for i, (a, b) in enumerate(zip(py, rs))
                for d in diferencias(a, b, "%s/%d" % (ruta, i), exactitud)]
    if type(py) is not type(rs):
        return ["%s: tipo %s %r != %s %r" % (ruta, type(py).__name__, py, type(rs).__name__, rs)]
    if isinstance(py, float):
        exactitud["exactos" if py == rs else "con_tolerancia"] += 1
        if not math.isclose(py, rs, rel_tol=TOLERANCIA, abs_tol=TOLERANCIA):
            return ["%s: %r != %r" % (ruta, py, rs)]
        return []
    return [] if py == rs else ["%s: %r != %r" % (ruta, py, rs)]


def correr_rust(lote: list, exe: str | None) -> list:
    """Corre todo el lote en un solo proceso y devuelve la lista de resultados."""
    if exe:
        orden = [exe]
    else:
        cargo = os.environ.get("CARGO") or shutil.which("cargo") or str(
            Path.home() / ".cargo" / "bin" / "cargo")
        orden = [cargo, "run", "--quiet", "-j", "2", "-p", "cdcrd-nucleo",
                 "--example", "verificar_lote"]
    entrada = json.dumps(lote, allow_nan=False).encode("utf-8")
    proceso = subprocess.run(orden, input=entrada, capture_output=True,
                             cwd=str(RAIZ / "nativo"), check=False)
    if proceso.returncode != 0:
        sys.exit("ERROR: el motor de Rust fallo (%d): %s"
                 % (proceso.returncode, proceso.stderr.decode("utf-8", "replace")[-2000:]))
    return json.loads(proceso.stdout.decode("utf-8"))


def clasificar(original: Corrida, referencia: Corrida, rust: Any,
               exactitud: Counter) -> tuple[str, list[str]]:
    """Devuelve (categoria, diferencias) de un caso."""
    estado_ref, salida_ref = referencia
    estado_ori, salida_ori = original
    if estado_ref == "error" or no_finito(salida_ref):
        if estado_ori == "error":
            categoria = "excepcion en Python -> INCOMPLETO"
        elif no_finito(salida_ori):
            categoria = "NaN/Infinity en Python -> INCOMPLETO"
        else:
            categoria = "endurecimiento -> INCOMPLETO"
        fallas = [] if es_malformada(rust) else ["se esperaba entrada malformada: %r" % (rust,)]
        return categoria, fallas
    categoria = "identico" if original == referencia else "endurecimiento con salida"
    return categoria, diferencias(salida_ref, rust, "", exactitud)


def comparar_redondeo(rng: random.Random, cantidad: int, exe: str | None) -> list[tuple]:
    """`redondear` de Rust contra `round` de Python, empates incluidos."""
    pares = []
    for _ in range(cantidad):
        decimales = rng.choice([0, 0, 1, 2, 3, 4, 6, 6, 9, 12])
        modo = rng.random()
        if modo < 0.4:  # empates y casi empates en la ultima cifra
            x = (rng.randrange(-10**6, 10**6) + 0.5) / 10**decimales
        elif modo < 0.7:
            x = rng.uniform(-1e4, 1e4)
        else:
            x = rng.uniform(-1, 1) * 10.0 ** rng.randint(-12, 15)
        pares.append({"x": casos.corto(x, 15), "decimales": decimales})
    salida = correr_rust([{"verificacion": "_redondeo", "entrada": p} for p in pares], exe)
    return [(p, round(p["x"], p["decimales"]), r) for p, r in zip(pares, salida)
            if not (isinstance(r, float) and r == round(p["x"], p["decimales"])
                    and math.copysign(1, r) == math.copysign(1, round(p["x"], p["decimales"])))]


def informar(nombre: str, categorias: Counter, cambios: Counter, fallas: list) -> None:
    total = sum(categorias.values())
    print("%-28s %5d casos, %d diferencias" % (nombre, total, len(fallas)))
    for categoria, n in sorted(categorias.items()):
        print("    %-40s %5d" % (categoria, n))
    for (antes, despues), n in sorted(cambios.items()):
        print("    veredicto Python %s -> Rust %s: %d" % (antes, despues, n))
    for texto, detalle in fallas[:5]:
        print("    DIFERENCIA en %s\n      %s" % (texto[:300], "\n      ".join(detalle[:4])))


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    ap.add_argument("--casos", type=int, default=1000, help="casos por verificacion")
    ap.add_argument("--semilla", type=int, default=2026)
    ap.add_argument("--exe", help="ejecutable verificar_lote ya compilado")
    args = ap.parse_args()
    sys.stdout.reconfigure(errors="backslashreplace")

    lote, textos = [], []
    for nombre in MODULOS:
        rng = random.Random("%d-%s" % (args.semilla, nombre))
        for caso in casos.generar(nombre, rng, args.casos):
            lote.append({"verificacion": nombre, "entrada": caso})
            textos.append(json.dumps(caso, allow_nan=False))
    salida_rust = correr_rust(lote, args.exe)
    if len(salida_rust) != len(lote):
        sys.exit("ERROR: Rust devolvio %d resultados para %d casos" % (len(salida_rust), len(lote)))

    exactitud = Counter()
    total_fallas = 0
    for nombre in MODULOS:
        original, estricto = cargar(nombre, False), cargar(nombre, True)
        categorias, cambios, fallas = Counter(), Counter(), []
        veredictos, tipos = Counter(), Counter()
        for item, texto, rust in zip(lote, textos, salida_rust):
            if item["verificacion"] != nombre:
                continue
            ori, ref = correr_python(original, texto), correr_python(estricto, texto)
            if nombre == "muro-especial" and ori[0] == "ok":
                veredictos[veredicto(ori[1])] += 1
                tipos.update(muros.tipo_de_fila(c["chequeo"]) for c in ori[1]["chequeos"])
            categoria, detalle = clasificar(ori, ref, rust, exactitud)
            categorias[categoria] += 1
            if detalle:
                fallas.append((texto, detalle))
            if ori[0] == "ok" and not no_finito(ori[1]) and veredicto(ori[1]) != veredicto(rust):
                cambios[(veredicto(ori[1]), veredicto(rust))] += 1
        informar(nombre, categorias, cambios, fallas)
        total_fallas += len(fallas)
        if nombre == "muro-especial":
            sin_alcanzar = alcance_del_muro(veredictos, tipos)
            for falta in sin_alcanzar:
                print("    SIN ALCANZAR: " + falta)
            total_fallas += len(sin_alcanzar)

    redondeos = comparar_redondeo(random.Random(args.semilla), 20000, args.exe)
    print("redondear vs round de Python   20000 casos, %d diferencias" % len(redondeos))
    for par, esperado, obtenido in redondeos[:5]:
        print("    DIFERENCIA %r: Python %r, Rust %r" % (par, esperado, obtenido))
    print("numeros comparados: %d identicos bit a bit, %d dentro de la tolerancia %g"
          % (exactitud["exactos"], exactitud["con_tolerancia"], TOLERANCIA))
    total_fallas += len(redondeos)
    print("RESULTADO: %d casos, %d diferencias" % (len(lote) + 20000, total_fallas))
    return 1 if total_fallas else 0


if __name__ == "__main__":
    sys.exit(main())
