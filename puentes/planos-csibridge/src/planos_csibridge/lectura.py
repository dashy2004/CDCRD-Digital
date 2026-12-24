"""Lee de CSiBridge, por su API y sin modificar nada, las tablas que necesita el dibujo.

Se conecta a la instancia que ya esta abierta: no arranca, guarda, cierra ni cambia de modelo.
"""
from __future__ import annotations

import datetime
from pathlib import PureWindowsPath

KN_M_C = 6  # eUnits.kN_m_C

TABLAS = (
    "Bridge Layout Line 2 - Horizontal Layout Data",
    "Bridge Layout Line 3 - Vertical Layout Data",
    "Bridge Object Definitions 01 - General",
    "Bridge Object Definitions 02 - Reference Line",
    "Bridge Object Definitions 03 - Spans 1 - General",
    "Bridge Object Definitions 06 - Abutments",
    "Bridge Object Definitions 09 - Super Elevation 1 - General",
    "Bridge Section Cuts 01 - General",
    "Bridge Bearing Definitions",
    "Frame Section Properties 01 - General",
    "Frame Section Properties 06 - Polygon Data",
    "Frame Section Properties 08 - PCC I Girder",
    "Bridge Section Definitions 09 - PCC I Girders 1 - General",
    "Area Section Properties",
    "Frame Section Assignments",
    "Connectivity - Frame",
    "Connectivity - Link",
    "Joint Coordinates",
    "Material Properties 02 - Basic Mechanical Properties",
    "Material Properties 03b - Concrete Data",
)
# CSiBridge no ofrece estas si el modelo no tiene cables: entonces quedan vacias
TABLAS_DE_CABLES = (
    "Bridge Object Definitions 11 - Prestress 1 - General",
    "Bridge Object Definitions 12 - Prestress 2 - Vertical Layout",
    "Material Properties 03f - Tendon Data",
    "Tendon Layout Data 02 - Segments",
)


class ErrorLectura(RuntimeError):
    """CSiBridge no esta abierto, usa otras unidades o no entrego una tabla."""


def conectar():
    """Modelo abierto en CSiBridge (SapModel)."""
    try:
        import comtypes.client
    except ImportError as e:
        raise ErrorLectura("leer el modelo necesita Windows y el paquete comtypes") from e
    try:
        ayudante = comtypes.client.CreateObject("CSiBridge1.Helper")
        return ayudante.GetObject("CSI.CSiBridge.API.SapObject").SapModel
    except Exception as e:
        raise ErrorLectura(f"no hay un CSiBridge abierto al que conectarse: {e}") from e


def leer_tabla(modelo, nombre: str) -> list[dict]:
    """Filas de una tabla como diccionarios campo -> texto."""
    r = modelo.DatabaseTables.GetTableForDisplayArray(nombre, [], "All")
    # orden de retorno: (campos_clave, version, campos, n_registros, datos, codigo)
    campos, n, datos, codigo = list(r[2] or []), r[3], list(r[4] or []), r[-1]
    if codigo != 0:
        raise ErrorLectura(f"la tabla «{nombre}» devolvio el codigo {codigo}")
    k = len(campos)
    if len(datos) != n * k:
        raise ErrorLectura(f"la tabla «{nombre}» llego incompleta: {len(datos)} datos para {n}x{k}")
    return [dict(zip(campos, datos[i * k:(i + 1) * k])) for i in range(n)]


def _nombre(modelo) -> str:
    """Archivo del modelo abierto, sin su carpeta."""
    return PureWindowsPath(modelo.GetModelFilename(True) or "").name


def leer_modelo(modelo=None) -> dict:
    """Todas las tablas del dibujo en un diccionario que se puede guardar como JSON."""
    modelo = modelo or conectar()
    nombre = _nombre(modelo)
    unidades = modelo.GetPresentUnits()
    if unidades != KN_M_C:
        raise ErrorLectura("ponga las unidades del modelo en kN, m, C (no las cambio yo)")
    disponibles = set(modelo.DatabaseTables.GetAvailableTables()[2])
    faltan = [t for t in TABLAS if t not in disponibles]
    if faltan:
        raise ErrorLectura("el modelo no tiene estas tablas: " + "; ".join(faltan))
    tablas = {t: leer_tabla(modelo, t) if t in disponibles else [] for t in TABLAS + TABLAS_DE_CABLES}
    if _nombre(modelo) != nombre:
        raise ErrorLectura(f"el modelo abierto cambio durante la lectura: empezo en «{nombre}» y termino en «{_nombre(modelo)}»")
    return {"modelo": nombre, "leido": datetime.datetime.now().isoformat(timespec="seconds"),
            "programa": "CSiBridge " + str(modelo.GetVersion()[0]), "unidades": "kN, m, C",
            "tablas": tablas}
