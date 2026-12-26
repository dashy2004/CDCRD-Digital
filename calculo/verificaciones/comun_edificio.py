# -*- coding: utf-8 -*-
"""Piezas comunes de las verificaciones de edificio: evacuacion, rociadores y pluvial.

Lee los limites (limites/*.json), valida la entrada, arma las filas de resultado
y atiende la linea de comandos. Solo usa la biblioteca estandar.
"""

import csv
import io
import json
import re
import sys
import unittest
from pathlib import Path

CARPETA = Path(__file__).resolve().parent
CUMPLE, NO_CUMPLE, INCOMPLETO, AVISO = "CUMPLE", "NO CUMPLE", "INCOMPLETO", "AVISO"
SIN_FALLOS = "SIN INCUMPLIMIENTOS EN LO REVISADO"
TOLERANCIA = 1e-9
MAX_FILAS = 20000


class ErrorEntrada(ValueError):
    """La entrada no se puede evaluar: falta un dato, sobra o no es valido."""


def cargar_limites(nombre):
    with open(CARPETA / "limites" / (nombre + ".json"), encoding="utf-8") as fh:
        return json.load(fh)


# ---------------------------------------------------------------- validacion

def objeto(dato, donde, permitidas, obligatorias=()):
    """Exige un objeto JSON sin claves desconocidas (una errata no pasa callada)."""
    if not isinstance(dato, dict):
        raise ErrorEntrada("%s debe ser un objeto JSON." % donde)
    sobran = sorted(set(dato) - set(permitidas))
    if sobran:
        raise ErrorEntrada("%s: clave desconocida: %s. Claves admitidas: %s."
                           % (donde, ", ".join(sobran), ", ".join(sorted(permitidas))))
    faltan = [clave for clave in obligatorias if dato.get(clave) is None]
    if faltan:
        raise ErrorEntrada("%s: falta %s." % (donde, ", ".join(faltan)))
    return dato


def lista(entrada, clave, obligatoria=False):
    valor = entrada.get(clave)
    if valor is None and not obligatoria:
        return []
    if not isinstance(valor, list) or (obligatoria and not valor):
        raise ErrorEntrada("'%s' debe ser una lista%s." % (clave, " con al menos un elemento"
                                                         if obligatoria else ""))
    if len(valor) > MAX_FILAS:
        raise ErrorEntrada("'%s' tiene %d filas; el maximo es %d." % (clave, len(valor), MAX_FILAS))
    return valor


def numero(dato, clave, donde, minimo=None, maximo=None, estricto=False, entero=False,
           obligatorio=False):
    """Devuelve el numero o None si falta. Rechaza texto, booleanos, NaN e infinitos."""
    valor = dato.get(clave)
    if valor is None:
        if obligatorio:
            raise ErrorEntrada("%s: falta '%s'." % (donde, clave))
        return None
    if isinstance(valor, bool) or not isinstance(valor, (int, float)) or not abs(valor) < 1e15:
        raise ErrorEntrada("%s: '%s' debe ser un numero finito; llego %r." % (donde, clave, valor))
    if entero and valor != int(valor):
        raise ErrorEntrada("%s: '%s' debe ser entero; llego %r." % (donde, clave, valor))
    if minimo is not None and (valor < minimo or (estricto and valor == minimo)):
        raise ErrorEntrada("%s: '%s' debe ser %s que %g; llego %g."
                           % (donde, clave, "mayor" if estricto else "igual o mayor", minimo, valor))
    if maximo is not None and valor > maximo:
        raise ErrorEntrada("%s: '%s' no puede pasar de %g; llego %g (revise las unidades)."
                           % (donde, clave, maximo, valor))
    return int(valor) if entero else valor


def booleano(dato, clave, donde, obligatorio=False):
    valor = dato.get(clave)
    if valor is None and not obligatorio:
        return None
    if not isinstance(valor, bool):
        raise ErrorEntrada("%s: '%s' debe ser true o false." % (donde, clave))
    return valor


def opcion(dato, clave, donde, admitidas, defecto=None):
    valor = dato.get(clave)
    if valor is None:
        valor = defecto
    if valor is None or not isinstance(valor, str) or valor not in admitidas:
        raise ErrorEntrada("%s: '%s' debe ser uno de: %s; llego %r."
                           % (donde, clave, ", ".join(admitidas), valor))
    return valor


def nombre(dato, donde, clave="nombre"):
    valor = dato.get(clave) if isinstance(dato, dict) else None
    if not isinstance(valor, str) or not valor.strip():
        raise ErrorEntrada("%s: '%s' debe ser un texto no vacio." % (donde, clave))
    return valor.strip()


def nombres_unicos(filas, donde):
    vistos = set()
    for indice, fila_ in enumerate(filas, 1):
        actual = nombre(fila_, "%s %d" % (donde, indice))
        if actual in vistos:
            raise ErrorEntrada("%s: el nombre '%s' esta repetido." % (donde, actual))
        vistos.add(actual)
    return vistos


# ---------------------------------------------------------------- resultados

def cita(limite):
    """Clausula y pagina de un limite; la pagina es la del PDF oficial."""
    paginas = limite["pagina_pdf"]
    datos = {"clausula": limite["clausula"], "pagina_pdf": paginas}
    return dict(datos, tabla=limite["tabla"]) if "tabla" in limite else datos


def redondear(valor, decimales=3):
    return round(valor, decimales) if isinstance(valor, float) else valor


def fila(chequeo, elemento, estado, limite=None, demanda=None, capacidad=None, unidad=None,
         motivo=None, **extra):
    """Fila de resultado. ratio = demanda/capacidad; mayor que 1 no cumple."""
    ratio = None
    if demanda is not None and capacidad:
        ratio = round(demanda / capacidad, 4)
    base = {"chequeo": chequeo, "elemento": elemento, "estado": estado,
            "demanda": redondear(demanda), "capacidad": redondear(capacidad),
            "unidad": unidad, "ratio": ratio}
    procedencia = cita(limite) if limite else {"clausula": None, "criterio": "calculo, no articulo"}
    return dict(base, **procedencia, **({"motivo": motivo} if motivo else {}), **extra)


def comparar(chequeo, elemento, demanda, capacidad, limite, unidad, motivo=None, **extra):
    estado = CUMPLE if demanda <= capacidad + TOLERANCIA else NO_CUMPLE
    return fila(chequeo, elemento, estado, limite, demanda, capacidad, unidad, motivo, **extra)


def veredicto(chequeos):
    estados = {chequeo["estado"] for chequeo in chequeos}
    if NO_CUMPLE in estados:
        return NO_CUMPLE
    if INCOMPLETO in estados or not estados - {AVISO}:
        return INCOMPLETO
    return SIN_FALLOS


def salida(entrada, limites, chequeos, no_comprueba, **secciones):
    conteo = {estado: sum(c["estado"] == estado for c in chequeos)
              for estado in (CUMPLE, NO_CUMPLE, INCOMPLETO, AVISO)}
    if not isinstance(entrada.get("id"), (str, type(None))):
        raise ErrorEntrada("'id' debe ser un texto.")
    return dict({"id": entrada.get("id"), "veredicto": veredicto(chequeos), "resumen": conteo},
                **secciones, chequeos=chequeos, no_comprueba=list(no_comprueba),
                fuente_limites={"volumen": limites["volumen"], "pdf": limites["pdf"],
                                "cotejo": limites["cotejo"]},
                alcance="Revisa solo los chequeos listados. No declara que el proyecto "
                        "cumple el Codigo ni sustituye al profesional responsable.")


def a_texto(resultado):
    """Resumen legible: primero lo que falla o falta, al final el conteo."""
    orden = {NO_CUMPLE: 0, INCOMPLETO: 1, AVISO: 2, CUMPLE: 3}
    lineas = ["%s: %s" % (resultado.get("id") or "Sin id", resultado["veredicto"]), ""]
    for c in sorted(resultado["chequeos"], key=lambda x: orden[x["estado"]]):
        cifras = ""
        if c["demanda"] is not None and c["capacidad"] is not None:
            cifras = " | %s / %s %s" % (c["demanda"], c["capacidad"], c["unidad"] or "")
        fuente = c["clausula"] or c.get("criterio", "")
        if c.get("pagina_pdf"):
            fuente += ", p. %s del PDF" % "-".join(str(p) for p in c["pagina_pdf"])
        lineas.append("[%s] %s | %s%s | %s" % (c["estado"], c["elemento"], c["chequeo"],
                                               cifras.rstrip(), fuente))
        if c.get("motivo"):
            lineas.append("    " + c["motivo"])
    resumen = ", ".join("%s %d" % par for par in resultado["resumen"].items())
    lineas += ["", "Resumen: " + resumen, "No comprueba: " + "; ".join(resultado["no_comprueba"]) + ".",
               resultado["alcance"]]
    return "\n".join(lineas)


# ---------------------------------------------------------------- CSV y linea de comandos

def leer_csv(ruta, numericas, logicas=()):
    """CSV con encabezado. Con ';' como separador admite coma decimal."""
    with open(ruta, encoding="utf-8-sig", newline="") as fh:
        texto = fh.read()
    primera = texto.splitlines()[0] if texto.strip() else ""
    if not primera:
        raise ErrorEntrada("%s: el CSV esta vacio." % ruta)
    separador = ";" if primera.count(";") > primera.count(",") else ","
    lector, filas = csv.DictReader(io.StringIO(texto), delimiter=separador), []
    columnas = [c.strip() for c in lector.fieldnames]
    if len(set(columnas)) != len(columnas):
        raise ErrorEntrada("%s: el encabezado repite una columna." % ruta)
    for linea, cruda in enumerate(lector, 2):
        if None in cruda or None in cruda.values():
            raise ErrorEntrada("%s, linea %d: numero de columnas distinto al del encabezado."
                               % (ruta, linea))
        limpia = {k.strip(): v.strip() for k, v in cruda.items() if v.strip()}
        if limpia:
            filas.append({k: _convertir(k, v, separador, numericas, logicas, ruta, linea)
                          for k, v in limpia.items()})
    return filas


def _convertir(clave, valor, separador, numericas, logicas, ruta, linea):
    if clave in numericas:
        if separador == ";" and clave.startswith("area") and re.fullmatch(r"\d{1,3},\d{3}", valor):
            raise ErrorEntrada("%s, linea %d: '%s' es ambiguo (%s): escriba %s si son miles o quite "
                               "un decimal." % (ruta, linea, clave, valor, valor.replace(",", "")))
        try:
            return float(valor.replace(",", ".") if separador == ";" else valor)
        except ValueError:
            raise ErrorEntrada("%s, linea %d: '%s' no es un numero: %r."
                               % (ruta, linea, clave, valor)) from None
    if clave in logicas:
        opciones = {"si": True, "sí": True, "true": True, "no": False, "false": False}
        if valor.lower() not in opciones:
            raise ErrorEntrada("%s, linea %d: '%s' debe ser si o no." % (ruta, linea, clave))
        return opciones[valor.lower()]
    return valor


def _argumentos(argv, tablas):
    opciones = {"csv": [], "salida": None, "texto": False, "entrada": None}
    pendientes = list(argv)
    while pendientes:
        actual = pendientes.pop(0)
        if actual == "--texto":
            opciones["texto"] = True
        elif actual in ("-o", "--csv"):
            if not pendientes:
                raise ErrorEntrada("Falta el valor de %s." % actual)
            valor = pendientes.pop(0)
            if actual == "-o":
                opciones["salida"] = valor
                continue
            tabla, igual, ruta = valor.partition("=")
            if not igual or tabla not in tablas:
                raise ErrorEntrada("Use --csv TABLA=archivo.csv; tablas: %s." % ", ".join(tablas))
            opciones["csv"].append((tabla, ruta))
        elif actual.startswith("-") or opciones["entrada"]:
            raise ErrorEntrada("Argumento no reconocido: %s." % actual)
        else:
            opciones["entrada"] = actual
    if not opciones["entrada"]:
        raise ErrorEntrada("Falta el archivo JSON de entrada.")
    return opciones


def _leer_entrada(opciones, numericas, logicas):
    with open(opciones["entrada"], encoding="utf-8-sig") as fh:
        entrada = json.load(fh)
    if not isinstance(entrada, dict):
        raise ErrorEntrada("La entrada debe ser un objeto JSON.")
    for tabla, ruta in opciones["csv"]:
        entrada = dict(entrada, **{tabla: lista(entrada, tabla) + leer_csv(ruta, numericas, logicas)})
    return entrada


def correr_pruebas(modulo):
    """--test: corre tests/<modulo>.py con unittest."""
    sys.path.insert(0, str(CARPETA / "tests"))
    suite = unittest.defaultTestLoader.loadTestsFromName(modulo)
    return 0 if unittest.TextTestRunner(stream=sys.stdout, verbosity=0).run(suite).wasSuccessful() else 1


def ejecutar(argv, verificar, ayuda, modulo_pruebas, tablas=(), numericas=(), logicas=()):
    """Codigos de salida: 0 sin incumplimientos, 1 fallo o dato pendiente, 2 entrada invalida."""
    for flujo in (sys.stdout, sys.stderr):
        if hasattr(flujo, "reconfigure"):
            flujo.reconfigure(encoding="utf-8")
    if "--test" in argv:
        return correr_pruebas(modulo_pruebas)
    if not argv or argv[0] in ("-h", "--help"):
        print(ayuda)
        return 0 if argv else 2
    try:
        opciones = _argumentos(argv, tablas)
        resultado = verificar(_leer_entrada(opciones, numericas, logicas))
        contenido = (a_texto(resultado) if opciones["texto"]
                     else json.dumps(resultado, ensure_ascii=False, indent=2, allow_nan=False))
        octetos = (contenido + "\n").encode("utf-8")  # falla antes de abrir el archivo
        if opciones["salida"]:
            Path(opciones["salida"]).write_bytes(octetos)
            print("escrito: " + opciones["salida"])
        else:
            print(contenido)
    except (ValueError, OSError, RecursionError, csv.Error) as exc:  # ErrorEntrada es ValueError
        print(("ERROR DE ENTRADA: %s" % exc).encode("utf-8", "replace").decode("utf-8"), file=sys.stderr)
        return 2
    return 0 if resultado["veredicto"] == SIN_FALLOS else 1
