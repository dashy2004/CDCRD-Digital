"""Arma mcp/bridge/docs/oapi-catalog.json con la forma del catalogo de ETABS (cdcrd-oapi-catalog/1).

Entrada: la salida de exportar_firmas.ps1 y la carpeta src del servidor. No copia textos del manual de
CSI ni binarios: solo nombres, tipos y huellas. Que un metodo figure no implica que funcione.
"""
from __future__ import annotations

import argparse
import ast
import hashlib
import json
from pathlib import Path

LIMITACIONES = [
    "La DLL es comun a los productos CSI: que un metodo figure no implica que CSiBridge lo implemente.",
    "Los parametros terminados en & son de entrada y salida; el sentido real se comprueba en vivo.",
    "No incluye textos del manual de CSI, codigo, modelos ni datos de clientes.",
]


def herramientas_registradas(fuente: str) -> list[str]:
    """Nombres que devuelve la funcion herramientas() de server.py (atributos b.xxx)."""
    for nodo in ast.walk(ast.parse(fuente)):
        if isinstance(nodo, ast.FunctionDef) and nodo.name == "herramientas":
            for hijo in ast.walk(nodo):
                if isinstance(hijo, ast.Return) and isinstance(hijo.value, ast.Tuple):
                    return sorted(e.attr for e in hijo.value.elts if isinstance(e, ast.Attribute))
    raise ValueError("server.py no define la funcion herramientas() con su tupla")


def armar(firmas: dict, fuente_servidor: str) -> dict:
    metodos = sorted(firmas["methods"], key=lambda m: (m["interface"], m["name"], m["token"]))
    if not metodos:
        raise ValueError("La extraccion no trae metodos")
    return {
        "schema": "cdcrd-oapi-catalog/1",
        "generator": "mcp/bridge/tools/exportar_firmas.ps1 + build_bridge_catalog.py",
        "artifact": firmas["artifact"],
        "product": {"name": "CSiBridge", "version": firmas["producto"]},
        "scope": "Interfaces publicas de la API instalada con CSiBridge 27; solo metadatos estaticos.",
        "runtime_verified": False,
        "limitations": LIMITACIONES,
        "server_source_sha256": hashlib.sha256(fuente_servidor.encode()).hexdigest(),
        "mcp_tools": herramientas_registradas(fuente_servidor),
        "interface_count": firmas["interface_count"],
        "method_count": len(metodos),
        "methods": metodos,
        "enums": sorted(firmas["enums"], key=lambda e: e["name"]),
    }


def escribir(catalogo: dict, salida: Path) -> None:
    """Un metodo por linea: mismo contenido que con sangria y un tercio del tamano."""
    cabeza = {k: v for k, v in catalogo.items() if k not in ("methods", "enums")}
    texto = json.dumps(cabeza, ensure_ascii=False, indent=2)[:-2]
    for clave in ("methods", "enums"):
        filas = ",\n".join("    " + json.dumps(x, ensure_ascii=False) for x in catalogo[clave])
        texto += f',\n  "{clave}": [\n{filas}\n  ]'
    texto += "\n}\n"
    json.loads(texto)
    salida.parent.mkdir(parents=True, exist_ok=True)
    salida.write_text(texto, encoding="utf-8")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("firmas", type=Path)
    parser.add_argument("servidor", type=Path)
    parser.add_argument("salida", type=Path)
    args = parser.parse_args()
    catalogo = armar(json.loads(args.firmas.read_text(encoding="utf-8-sig")),
                     args.servidor.read_text(encoding="utf-8"))
    escribir(catalogo, args.salida)
    print(json.dumps({k: catalogo[k] for k in ("interface_count", "method_count", "mcp_tools")}))


if __name__ == "__main__":
    main()
