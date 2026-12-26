"""Cantidades de tablas de planificación de Revit (CSV o TSV) a las partidas de un libro
de Excel. Suma por código, convierte a la unidad de la partida y escribe en una copia:
el libro de entrada no se modifica y las celdas con fórmula no se pisan."""
from __future__ import annotations

import argparse
import csv
import json
import math
import os
import re
import sys
from typing import Any

from openpyxl import load_workbook
from openpyxl.cell.cell import MergedCell
from openpyxl.utils import column_index_from_string

from comun import ErrorEntrada, a_numero, cargar_json, normalizar, normalizar_unidad

# alias normalizado -> (familia, factor a la unidad base de la familia)
_GRUPOS = (
    ("area", 1.0, "m2 mt2 mts2"),
    ("area", 0.09290304, "p2 pie2 pies2 ft2 sf"),
    ("volumen", 1.0, "m3 mt3 mts3"),
    ("volumen", 0.028316846592, "p3 pie3 pies3 ft3"),
    ("longitud", 1.0, "m ml mt mts metro metros"),
    ("longitud", 0.3048, "pie pies ft pl"),
    ("conteo", 1.0, "und ud uds u un unidad unidades pza pieza piezas ea"),
)
UNIDADES = {alias: (familia, factor) for familia, factor, lista in _GRUPOS for alias in lista.split()}
PREFIJOS_TOTAL = ("total general", "grand total")
DELIMITADORES = ("\t", ";", ",")
_CANTIDAD = re.compile(r"([-+]?[\d.,\s]*\d)\s*(.*)", re.S)
LISTAS = ("escritas", "sumas_parciales_no_escritas", "formulas_no_pisadas", "celdas_combinadas",
          "codigos_sin_partida", "partidas_sin_cantidad", "unidades_incompatibles",
          "filas_sin_codigo", "cantidades_no_numericas", "unidades_asumidas")


class ErrorCantidades(ErrorEntrada):
    """Tabla, libro o configuración que no se puede usar."""


def tabla_unidades(extra: dict | None = None) -> dict[str, tuple[str, float]]:
    """Unidades conocidas más las de la configuración: {"alias": ["familia", factor]}."""
    unidades = dict(UNIDADES)
    for alias, definicion in (extra or {}).items():
        try:
            familia, factor = definicion
            factor = float(factor)
        except (TypeError, ValueError) as error:
            raise ErrorCantidades(f"unidad mal definida en la configuración: '{alias}'") from error
        if not math.isfinite(factor) or factor <= 0:
            raise ErrorCantidades(f"el factor de la unidad '{alias}' debe ser mayor que cero: {factor!r}")
        unidades[normalizar_unidad(alias)] = (str(familia), factor)
    return unidades


def convertir(cantidad: float, origen: Any, destino: Any, unidades: dict | None = None) -> float | None:
    """Cantidad en la unidad de destino, o None si las unidades no son compatibles."""
    unidades = UNIDADES if unidades is None else unidades
    desde, hacia = normalizar_unidad(origen), normalizar_unidad(destino)
    if desde == hacia:
        return float(cantidad)
    if desde not in unidades or hacia not in unidades or unidades[desde][0] != unidades[hacia][0]:
        return None
    return cantidad * unidades[desde][1] / unidades[hacia][1]


def separar_cantidad(valor: Any, separador_decimal: str = ".") -> tuple[float | None, str]:
    """Separa '12.50 m²' en (12.5, 'm²'). Sin número devuelve (None, '')."""
    if isinstance(valor, (int, float)) and not isinstance(valor, bool):
        return float(valor), ""
    coincidencia = _CANTIDAD.fullmatch(str(valor if valor is not None else "").strip())
    numero = a_numero(coincidencia.group(1), separador_decimal) if coincidencia else None
    return (numero, coincidencia.group(2).strip()) if numero is not None else (None, "")


def _leer_texto(ruta: str) -> str:
    try:
        with open(ruta, "rb") as archivo:
            datos = archivo.read()
    except OSError as error:
        raise ErrorCantidades(f"no se pudo leer la tabla {ruta}: {error}") from error
    try:
        if datos[:2] in (b"\xff\xfe", b"\xfe\xff"):
            return datos.decode("utf-16")
        if b"\x00" in datos[:200]:
            return datos.decode("utf-16-le")
        try:
            return datos.decode("utf-8-sig")
        except UnicodeDecodeError:
            return datos.decode("cp1252")
    except UnicodeDecodeError as error:
        raise ErrorCantidades(
            f"la tabla {ruta} no es texto legible (¿es un archivo binario o está truncado?): {error}"
        ) from error


def _celdas(linea: str, delimitador: str) -> list[str]:
    return [celda.strip() for celda in next(csv.reader([linea], delimiter=delimitador), [])]


def _encabezado(lineas: list[str], nombres: dict) -> tuple[int, str, dict]:
    """Busca la fila de encabezados: la primera que trae las columnas de código y cantidad."""
    for indice, linea in enumerate(lineas):
        for delimitador in DELIMITADORES:
            titulos = [normalizar(celda) for celda in _celdas(linea, delimitador)]
            if nombres["codigo"] in titulos and nombres["cantidad"] in titulos:
                posiciones = {k: titulos.index(v) for k, v in nombres.items() if v in titulos}
                return indice, delimitador, posiciones
    raise ErrorCantidades("no aparecen las columnas de código y cantidad configuradas")


def leer_tabla(ruta: str, config: dict) -> dict:
    """Lee una tabla exportada. Las líneas se numeran desde 1, como en el archivo."""
    nombres = {clave: normalizar(config.get(f"columna_{clave}"))
               for clave in ("codigo", "cantidad", "unidad") if config.get(f"columna_{clave}")}
    if "codigo" not in nombres or "cantidad" not in nombres:
        raise ErrorCantidades("la configuración de 'tablas' necesita columna_codigo y columna_cantidad")
    decimal = config.get("separador_decimal", ".")
    prefijos = tuple(normalizar(p) for p in config.get("prefijos_total", PREFIJOS_TOTAL))
    lineas = _leer_texto(ruta).splitlines()
    try:
        inicio, delimitador, pos = _encabezado(lineas, nombres)
    except ErrorCantidades as error:
        raise ErrorCantidades(f"{ruta}: {error}") from error
    nombre = os.path.basename(ruta)
    lectura = {"tabla": nombre, "filas": [], "filas_sin_codigo": [], "cantidades_no_numericas": [],
               "filas_de_total": 0}
    for linea, texto in enumerate(lineas[inicio + 1:], inicio + 2):
        celdas = _celdas(texto, delimitador)
        if not any(celdas):
            continue
        if any(normalizar(celda).startswith(prefijos) for celda in celdas):
            lectura["filas_de_total"] += 1
            continue
        valor = {clave: celdas[i] if i < len(celdas) else "" for clave, i in pos.items()}
        cantidad, sufijo = separar_cantidad(valor["cantidad"], decimal)
        fila = {"tabla": nombre, "linea": linea, "codigo": valor["codigo"]}
        if not valor["codigo"]:
            lectura["filas_sin_codigo"].append({**fila, "contenido": " | ".join(c for c in celdas if c)})
        elif cantidad is None:
            lectura["cantidades_no_numericas"].append({**fila, "valor": valor["cantidad"]})
        else:
            unidad = sufijo or valor.get("unidad") or config.get("unidad_por_defecto") or ""
            lectura["filas"].append({**fila, "cantidad": cantidad, "unidad": unidad})
    return lectura


def _codigo(valor: Any) -> str:
    if isinstance(valor, float) and valor.is_integer():
        valor = int(valor)
    return "" if valor is None else str(valor).strip()


def _partidas(hoja, config: dict) -> dict[str, dict]:
    """Partidas de la hoja por código. Un código repetido es un error."""
    try:
        columna = {clave: column_index_from_string(str(config[f"columna_{clave}"]).strip())
                   for clave in ("codigo", "unidad", "cantidad")}
    except (KeyError, ValueError) as error:
        raise ErrorCantidades(f"en 'libro' falta o no es válida la columna: {error}") from error
    try:
        inicio = int(config.get("fila_inicial", 2))
    except (TypeError, ValueError) as error:
        raise ErrorCantidades(f"'fila_inicial' no es un número: {config.get('fila_inicial')!r}") from error
    partidas: dict[str, dict] = {}
    repetidos: dict[str, list[int]] = {}
    for fila in range(inicio, hoja.max_row + 1):
        codigo = _codigo(hoja.cell(fila, columna["codigo"]).value)
        if not codigo:
            continue
        if codigo in partidas:
            repetidos.setdefault(codigo, [partidas[codigo]["fila"]]).append(fila)
            continue
        unidad = hoja.cell(fila, columna["unidad"]).value
        partidas[codigo] = {"fila": fila, "unidad": "" if unidad is None else str(unidad).strip(),
                            "celda": hoja.cell(fila, columna["cantidad"])}
    if repetidos:
        detalle = "; ".join(f"{codigo} en las filas {filas}" for codigo, filas in repetidos.items())
        raise ErrorCantidades(f"códigos repetidos en el libro: {detalle}")
    return partidas


def _sumar(filas: list[dict], partidas: dict, unidades: dict, informe: dict) -> dict[str, float]:
    """Suma por código en la unidad de cada partida y anota lo que no se pudo sumar."""
    sumas: dict[str, float] = {}
    sin_partida: dict[str, dict[str, float]] = {}
    for fila in filas:
        partida = partidas.get(fila["codigo"])
        if partida is None:
            unidad = normalizar_unidad(fila["unidad"]) or "sin unidad"
            por_unidad = sin_partida.setdefault(fila["codigo"], {})
            por_unidad[unidad] = round(por_unidad.get(unidad, 0.0) + fila["cantidad"], 6)
            continue
        if not fila["unidad"]:
            informe["unidades_asumidas"].append({**fila, "unidad_partida": partida["unidad"]})
        convertida = convertir(fila["cantidad"], fila["unidad"] or partida["unidad"], partida["unidad"], unidades)
        if convertida is None:
            informe["unidades_incompatibles"].append({**fila, "unidad_partida": partida["unidad"]})
        else:
            sumas[fila["codigo"]] = sumas.get(fila["codigo"], 0.0) + convertida
    informe["codigos_sin_partida"] = [{"codigo": c, "cantidades": u} for c, u in sin_partida.items()]
    return sumas


def _escribir(
    sumas: dict[str, float], partidas: dict, decimales: int, informe: dict, parciales: set[str]
) -> None:
    for codigo, partida in partidas.items():
        celda = partida["celda"]
        dato = {"codigo": codigo, "fila": partida["fila"], "celda": celda.coordinate, "unidad": partida["unidad"]}
        if codigo not in sumas:
            informe["partidas_sin_cantidad"].append(dato)
            continue
        dato["cantidad"] = round(sumas[codigo], decimales)
        if codigo in parciales:
            informe["sumas_parciales_no_escritas"].append(dato)
        elif isinstance(celda, MergedCell):
            informe["celdas_combinadas"].append(dato)
        elif celda.data_type == "f":
            informe["formulas_no_pisadas"].append({**dato, "formula": str(celda.value)})
        else:
            informe["escritas"].append({**dato, "anterior": celda.value})
            celda.value = dato["cantidad"]


def _comprobar_rutas(libro: str, salida: str, sobrescribir: bool) -> None:
    if not os.path.isfile(libro):
        raise ErrorCantidades(f"no existe el libro de entrada: {libro}")
    misma = os.path.normcase(os.path.abspath(libro)) == os.path.normcase(os.path.abspath(salida))
    if misma or (os.path.exists(salida) and os.path.samefile(libro, salida)):
        raise ErrorCantidades("la salida no puede ser el libro de entrada: se escribe en una copia")
    if os.path.exists(salida) and not sobrescribir:
        raise ErrorCantidades(f"la salida ya existe: {salida} (use --sobrescribir si es intencional)")
    extension = os.path.splitext(libro)[1].lower()
    if os.path.splitext(salida)[1].lower() != extension:
        raise ErrorCantidades(f"la salida debe conservar la extensión del libro ({extension}): {salida}")


def volcar(config: dict, tablas: list[str], libro: str, salida: str, sobrescribir: bool = False) -> dict:
    """Lee las tablas, escribe las cantidades en `salida` (copia de `libro`) y devuelve el informe."""
    en_tablas, en_libro = config.get("tablas"), config.get("libro")
    if not isinstance(en_tablas, dict) or not isinstance(en_libro, dict) or not en_libro.get("hoja"):
        raise ErrorCantidades("la configuración necesita 'tablas' y 'libro' (con su 'hoja')")
    _comprobar_rutas(libro, salida, sobrescribir)
    unidades = tabla_unidades(config.get("unidades"))
    informe: dict = {"libro": os.path.basename(libro), "salida": os.path.basename(salida),
                     "hoja": en_libro["hoja"], "tablas": [], **{clave: [] for clave in LISTAS}}
    filas: list[dict] = []
    for ruta in tablas:
        lectura = leer_tabla(ruta, en_tablas)
        filas.extend(lectura["filas"])
        informe["filas_sin_codigo"].extend(lectura["filas_sin_codigo"])
        informe["cantidades_no_numericas"].extend(lectura["cantidades_no_numericas"])
        informe["tablas"].append({"tabla": lectura["tabla"], "filas": len(lectura["filas"]),
                                  "filas_de_total": lectura["filas_de_total"]})
    try:
        excel = load_workbook(libro, keep_vba=libro.lower().endswith(".xlsm"))
    except Exception as error:  # openpyxl lanza tipos distintos según el daño del archivo
        raise ErrorCantidades(f"no se pudo abrir el libro {libro}: {error}") from error
    try:
        if en_libro["hoja"] not in excel.sheetnames:
            raise ErrorCantidades(f"no existe la hoja '{en_libro['hoja']}' en el libro")
        try:
            decimales = int(en_libro.get("decimales", 6))
        except (TypeError, ValueError) as error:
            raise ErrorCantidades(f"'decimales' no es un número: {en_libro.get('decimales')!r}") from error
        partidas = _partidas(excel[en_libro["hoja"]], en_libro)
        sumas = _sumar(filas, partidas, unidades, informe)
        parciales = {f["codigo"] for f in informe["unidades_incompatibles"]} | {
            f["codigo"] for f in informe["cantidades_no_numericas"]}
        _escribir(sumas, partidas, decimales, informe, parciales)
        excel.save(salida)
    finally:
        excel.close()
    return informe


def texto_informe(informe: dict) -> str:
    """Informe legible: un bloque por cada lista del informe que tenga algo."""
    lineas = [f"Libro: {informe['libro']} -> {informe['salida']} (hoja {informe['hoja']})"]
    lineas += [f"Tabla {t['tabla']}: {t['filas']} filas con cantidad, {t['filas_de_total']} de total"
               for t in informe["tablas"]]
    for clave in LISTAS:
        lineas.append(f"{clave.replace('_', ' ').capitalize()}: {len(informe[clave])}")
        for dato in informe[clave]:
            lineas.append("  " + ", ".join(f"{k}={v}" for k, v in dato.items()))
    return "\n".join(lineas)


def main(argumentos: list[str] | None = None) -> int:
    analizador = argparse.ArgumentParser(description="Cantidades de tablas de Revit a partidas de Excel.")
    analizador.add_argument("tablas", nargs="+", help="tablas CSV o TSV exportadas")
    analizador.add_argument("--config", required=True, help="configuración JSON")
    analizador.add_argument("--libro", required=True, help="libro de entrada (no se modifica)")
    analizador.add_argument("--salida", required=True, help="libro de salida (copia con cantidades)")
    analizador.add_argument("--informe", help="guarda además el informe en JSON")
    analizador.add_argument("--sobrescribir", action="store_true", help="permite reemplazar la salida")
    args = analizador.parse_args(argumentos)
    if args.informe:
        objetivo = os.path.normcase(os.path.abspath(args.informe))
        for ruta in (args.config, args.libro, args.salida, *args.tablas):
            misma = objetivo == os.path.normcase(os.path.abspath(ruta))
            if misma or (os.path.exists(args.informe) and os.path.exists(ruta)
                         and os.path.samefile(args.informe, ruta)):
                print(f"Error: el informe no puede escribirse sobre {ruta}", file=sys.stderr)
                return 2
    try:
        informe = volcar(cargar_json(args.config), args.tablas, args.libro, args.salida, args.sobrescribir)
        if args.informe:
            with open(args.informe, "w", encoding="utf-8") as archivo:
                json.dump(informe, archivo, ensure_ascii=False, indent=2, default=str)
    except (ErrorEntrada, OSError) as error:
        print(f"Error: {error}", file=sys.stderr)
        return 2
    print(texto_informe(informe))
    return 0


if __name__ == "__main__":
    sys.exit(main())
