"""Precios con rastro hasta su celda: busca en libros xlsx de precios descritos en una
configuración JSON y audita que una celda contenga el precio esperado. Solo lee."""
from __future__ import annotations

import argparse
import csv
import json
import os
import sys
from contextlib import closing
from typing import Any, Iterable

from openpyxl import load_workbook
from openpyxl.utils import column_index_from_string, get_column_letter
from openpyxl.utils.cell import coordinate_from_string

from comun import ErrorEntrada, a_numero, cargar_json, normalizar, normalizar_unidad

TOLERANCIA = 0.005
COLUMNAS_AUDITORIA = ("archivo", "hoja", "celda", "precio")


class ErrorPrecios(ErrorEntrada):
    """Fuente de precios o auditoría que no se puede usar."""


def _ruta(archivo: str, base: str | None) -> str:
    return archivo if os.path.isabs(archivo) or not base else os.path.join(base, archivo)


def _abrir(ruta: str):
    if not os.path.isfile(ruta):
        raise ErrorPrecios(f"no existe el archivo: {ruta}")
    try:
        return load_workbook(ruta, read_only=True, data_only=True)
    except Exception as error:  # openpyxl lanza tipos distintos según el daño del archivo
        raise ErrorPrecios(f"no se pudo abrir el archivo {ruta}: {error}") from error


def _hoja(libro, nombre: str, ruta: str):
    if nombre not in libro.sheetnames:
        raise ErrorPrecios(f"no existe la hoja '{nombre}' en el archivo {ruta}")
    hoja = libro[nombre]
    hoja.reset_dimensions()  # hay libros que declaran mal su tamaño
    return hoja


def _columnas(fuente: dict) -> dict[str, int]:
    faltan = [clave for clave in ("archivo", "hoja", "columnas") if not fuente.get(clave)]
    if faltan:
        raise ErrorPrecios(f"a la fuente le falta: {', '.join(faltan)}")
    letras = fuente["columnas"]
    if not isinstance(letras, dict):
        raise ErrorPrecios("'columnas' debe ser un objeto JSON con una letra por campo")
    if "descripcion" not in letras or not {"precio_sin_itbis", "precio_con_itbis"} & set(letras):
        raise ErrorPrecios("la fuente necesita 'descripcion' y 'precio_sin_itbis' o 'precio_con_itbis'")
    try:
        return {clave: column_index_from_string(str(letra).strip()) for clave, letra in letras.items()}
    except ValueError as error:
        raise ErrorPrecios(f"letra de columna no válida en la fuente: {error}") from error


def _montos(sin: float | None, itbis: float | None, con: float | None, tasa: float | None) -> tuple:
    """Completa los tres montos con lo que haya: dos columnas, o una columna y la tasa."""
    if sin is not None and con is not None:
        itbis = con - sin
    elif sin is not None and itbis is not None:
        con = sin + itbis
    elif con is not None and itbis is not None:
        sin = con - itbis
    elif sin is not None and tasa is not None:
        itbis, con = sin * tasa, sin * (1 + tasa)
    elif con is not None and tasa is not None:
        sin, itbis = con / (1 + tasa), con - con / (1 + tasa)
    return tuple(None if v is None else round(v, 4) for v in (sin, itbis, con))


def _texto(valor: Any) -> str | None:
    return None if valor is None else str(valor).strip()


def _leer_fuente(fuente: dict, base: str | None) -> list[dict]:
    columnas = _columnas(fuente)
    decimal = fuente.get("separador_decimal", ".")
    try:
        inicio = int(fuente.get("fila_inicial", 2))
    except (TypeError, ValueError) as error:
        raise ErrorPrecios(
            f"'fila_inicial' no es un número en la fuente: {fuente.get('fila_inicial')!r}") from error
    tasa = fuente.get("tasa_itbis")
    if tasa is not None and (isinstance(tasa, bool) or not isinstance(tasa, (int, float))
                             or not 0 <= tasa < 1):
        raise ErrorPrecios(f"'tasa_itbis' debe ser un número entre 0 y 1 (0.18 = 18 %): {tasa!r}")
    ruta = _ruta(fuente["archivo"], base)
    registros = []

    def celda(fila: tuple, clave: str) -> Any:
        indice = columnas.get(clave)
        return fila[indice - 1] if indice and indice <= len(fila) else None

    with closing(_abrir(ruta)) as libro:
        hoja = _hoja(libro, fuente["hoja"], ruta)
        try:
            filas = list(hoja.iter_rows(min_row=inicio, values_only=True))
        except ErrorEntrada:
            raise
        except Exception as error:  # la lectura diferida puede fallar con el archivo dañado
            raise ErrorPrecios(f"no se pudo leer el archivo {ruta}: {error}") from error
        for numero, fila in enumerate(filas, inicio):
            sin = a_numero(celda(fila, "precio_sin_itbis"), decimal)
            con = a_numero(celda(fila, "precio_con_itbis"), decimal)
            descripcion = celda(fila, "descripcion")
            if (sin is None and con is None) or descripcion in (None, ""):
                continue
            columna = columnas["precio_sin_itbis" if sin is not None else "precio_con_itbis"]
            itbis = a_numero(celda(fila, "itbis"), decimal)
            sin, itbis, con = _montos(sin, itbis, con, tasa)
            registros.append({
                "fuente": fuente.get("nombre", fuente["archivo"]),
                "archivo": fuente["archivo"], "hoja": fuente["hoja"], "fila": numero,
                "celda": f"{get_column_letter(columna)}{numero}", "fecha": fuente.get("fecha"),
                "codigo": _texto(celda(fila, "codigo")), "descripcion": _texto(descripcion),
                "unidad": _texto(celda(fila, "unidad")),
                "precio_sin_itbis": sin, "itbis": itbis, "precio_con_itbis": con,
            })
    return registros


def cargar_indice(config: dict, base: str | None = None) -> list[dict]:
    """Lee todas las fuentes de la configuración. Las rutas relativas parten de `base`."""
    fuentes = config.get("fuentes") if isinstance(config, dict) else None
    if not fuentes:
        raise ErrorPrecios("la configuración no trae ninguna fuente en 'fuentes'")
    return [registro for fuente in fuentes for registro in _leer_fuente(fuente, base)]


def buscar(indice: Iterable[dict], texto: str = "", unidad: str | None = None) -> list[dict]:
    """Registros cuya descripción o código contiene todas las palabras y cuya unidad coincide."""
    palabras = normalizar(texto).split()
    unidad_buscada = normalizar_unidad(unidad) if unidad else None
    resultados = []
    for registro in indice:
        if unidad_buscada and normalizar_unidad(registro["unidad"]) != unidad_buscada:
            continue
        donde = normalizar(f"{registro['descripcion']} {registro['codigo'] or ''}")
        if all(palabra in donde for palabra in palabras):
            resultados.append(registro)
    return resultados


def _coordenada(celda: str) -> tuple[int, int] | None:
    try:
        letra, fila = coordinate_from_string(celda.replace("$", "").upper())
        return fila, column_index_from_string(letra)
    except Exception:  # cualquier texto que no sea una celda
        return None


def _comparar(valor: Any, esperado: float, tolerancia: float, separador_decimal: str = ".") -> dict:
    if valor is None or valor == "":
        return {"motivo": "la celda está vacía"}
    numero = a_numero(valor, separador_decimal)
    if numero is None:
        return {"encontrado": valor, "motivo": f"la celda no es numérica: '{valor}'"}
    diferencia = round(numero - esperado, 6)
    coincide = abs(diferencia) <= tolerancia + 1e-9
    motivo = "" if coincide else f"difiere en {diferencia:+.2f}"
    return {"encontrado": numero, "diferencia": diferencia, "coincide": coincide, "motivo": motivo}


def _auditar_archivo(
    ruta: str, por_hoja: dict[str, list[dict]], tolerancia: float, separador_decimal: str = "."
) -> None:
    """Completa los resultados de un archivo leyendo cada hoja en una sola pasada."""
    with closing(_abrir(ruta)) as libro:
        for nombre, grupo in por_hoja.items():
            try:
                hoja = _hoja(libro, nombre, ruta)
                pedidas = {_coordenada(resultado["celda"]) for resultado in grupo}
                primera, ultima = min(f for f, _ in pedidas), max(f for f, _ in pedidas)
                filas = hoja.iter_rows(min_row=primera, max_row=ultima, values_only=True)
                valores = {}
                for numero, fila in enumerate(filas, primera):
                    for pedida, columna in pedidas:
                        if pedida == numero and columna <= len(fila):
                            valores[(numero, columna)] = fila[columna - 1]
            except ErrorPrecios as error:
                for resultado in grupo:
                    resultado["motivo"] = str(error)
                continue
            except Exception as error:  # la lectura diferida puede fallar con el archivo dañado
                for resultado in grupo:
                    resultado["motivo"] = f"no se pudo leer la hoja '{nombre}' de {ruta}: {error}"
                continue
            for resultado in grupo:
                valor = valores.get(_coordenada(resultado["celda"]))
                resultado.update(_comparar(valor, resultado["esperado"], tolerancia, separador_decimal))


def auditar(
    filas: Iterable[dict], base: str | None = None, tolerancia: float = TOLERANCIA, separador_decimal: str = "."
) -> list[dict]:
    """Comprueba filas con archivo, hoja, celda y precio. Un resultado por fila, en orden."""
    resultados, por_archivo = [], {}
    for fila in filas:
        resultado = {clave: str(fila.get(clave) or "").strip() for clave in COLUMNAS_AUDITORIA[:3]}
        resultado.update(esperado=a_numero(fila.get("precio"), separador_decimal),
                         encontrado=None, diferencia=None, coincide=False, motivo="")
        resultados.append(resultado)
        if resultado["esperado"] is None:
            resultado["motivo"] = f"el precio esperado no es numérico: '{fila.get('precio')}'"
        elif _coordenada(resultado["celda"]) is None:
            resultado["motivo"] = f"celda no válida: '{resultado['celda']}'"
        else:
            hojas = por_archivo.setdefault(resultado["archivo"], {})
            hojas.setdefault(resultado["hoja"], []).append(resultado)
    for archivo, por_hoja in por_archivo.items():
        try:
            _auditar_archivo(_ruta(archivo, base), por_hoja, tolerancia, separador_decimal)
        except ErrorPrecios as error:
            for grupo in por_hoja.values():
                for resultado in grupo:
                    resultado["motivo"] = str(error)
    return resultados


def verificar_celda(
    archivo: str, hoja: str, celda: str, esperado: float, tolerancia: float = TOLERANCIA, base: str | None = None
) -> dict:
    """Dice si la celda contiene el precio esperado, con lo encontrado y la diferencia."""
    fila = {"archivo": archivo, "hoja": hoja, "celda": celda, "precio": esperado}
    return auditar([fila], base, tolerancia)[0]


def leer_csv_auditoria(ruta: str) -> list[dict]:
    """Lee un CSV con columnas archivo, hoja, celda y precio (coma o punto y coma)."""
    try:
        with open(ruta, encoding="utf-8-sig", newline="") as archivo:
            lineas = archivo.read().splitlines()
    except (OSError, UnicodeError) as error:
        raise ErrorPrecios(f"no se pudo leer {ruta}: {error}") from error
    primera = lineas[0] if lineas else ""
    delimitador = ";" if primera.count(";") > primera.count(",") else ","
    lector = csv.DictReader(lineas, delimiter=delimitador)
    encabezados = {normalizar(nombre): nombre for nombre in (lector.fieldnames or [])}
    faltan = [columna for columna in COLUMNAS_AUDITORIA if columna not in encabezados]
    if faltan:
        raise ErrorPrecios(f"al CSV le faltan las columnas: {', '.join(faltan)}")
    return [{c: fila.get(encabezados[c]) for c in COLUMNAS_AUDITORIA} for fila in lector]


def _monto(valor: float | None) -> str:
    return "-" if valor is None else f"{valor:,.2f}"


def _linea(registro: dict) -> str:
    codigo = f" [{registro['codigo']}]" if registro["codigo"] else ""
    return " | ".join([
        registro["archivo"], registro["hoja"], registro["celda"],
        str(registro["fecha"] or "sin fecha"), registro["unidad"] or "-",
        f"sin ITBIS {_monto(registro['precio_sin_itbis'])}", f"ITBIS {_monto(registro['itbis'])}",
        f"con ITBIS {_monto(registro['precio_con_itbis'])}", registro["descripcion"] + codigo,
    ])


def _cli_buscar(args: argparse.Namespace) -> int:
    base = os.path.dirname(os.path.abspath(args.config))
    indice = cargar_indice(cargar_json(args.config), base)
    resultados = buscar(indice, " ".join(args.texto), args.unidad)
    mostrados = resultados[: args.max] if args.max > 0 else resultados
    if args.json:
        print(json.dumps(mostrados, ensure_ascii=False, indent=2, default=str))
        return 0
    for registro in mostrados:
        print(_linea(registro))
    print(f"{len(resultados)} resultados; se muestran {len(mostrados)}; indexados {len(indice)}.")
    return 0


def _cli_auditar(args: argparse.Namespace) -> int:
    base = args.base or os.path.dirname(os.path.abspath(args.csv))
    filas = leer_csv_auditoria(args.csv)
    resultados = auditar(filas, base, args.tolerancia, args.separador_decimal)
    malos = [r for r in resultados if not r["coincide"]]
    lineas = [
        f"NO COINCIDE | {r['archivo']} | {r['hoja']} | {r['celda']} | esperado "
        f"{_monto(r['esperado'])} | encontrado {r['encontrado']} | {r['motivo']}" for r in malos
    ] + [f"Coinciden {len(resultados) - len(malos)} de {len(resultados)}."]
    print(json.dumps(resultados, ensure_ascii=False, indent=2, default=str)
          if args.json else "\n".join(lineas))
    return 1 if malos else 0


def main(argumentos: list[str] | None = None) -> int:
    analizador = argparse.ArgumentParser(description="Precios con rastro hasta su celda.")
    ordenes = analizador.add_subparsers(dest="orden", required=True)
    b = ordenes.add_parser("buscar", help="busca precios por texto y unidad")
    b.add_argument("texto", nargs="*", help="palabras que debe contener la descripción")
    b.add_argument("--config", required=True, help="configuración JSON con las fuentes")
    b.add_argument("--unidad", help="unidad exacta (m2 y m² se consideran iguales)")
    b.add_argument("--max", type=int, default=50, help="máximo de resultados (0 = todos)")
    b.add_argument("--json", action="store_true", help="salida en JSON")
    b.set_defaults(funcion=_cli_buscar)
    a = ordenes.add_parser("auditar", help="comprueba un CSV con archivo,hoja,celda,precio")
    a.add_argument("csv")
    a.add_argument("--base", help="carpeta de los libros (por defecto, la del CSV)")
    a.add_argument("--tolerancia", type=float, default=TOLERANCIA)
    a.add_argument("--separador-decimal", choices=[".", ","], default=".")
    a.add_argument("--json", action="store_true", help="salida en JSON")
    a.set_defaults(funcion=_cli_auditar)
    args = analizador.parse_args(argumentos)
    try:
        return args.funcion(args)
    except ErrorEntrada as error:
        print(f"Error: {error}", file=sys.stderr)
        return 2


if __name__ == "__main__":
    sys.exit(main())
