"""Linea de comandos del contrato.

    python -m puente_json validar  foto.json            sale con 1 si no es valido
    python -m puente_json computos foto.json [salida.csv]
    python -m puente_json al-dia   foto.json [modelo.bdb]  sale con 1 si el modelo cambio
    python -m puente_json huella   modelo.bdb
    python -m puente_json comparar antes.json despues.json  sale con 1 si hay diferencias
"""
from __future__ import annotations

import json
import sys

from . import a_csv, cargar, comparar, computar, foto_al_dia, huella_de, validar


def _escribir(texto: str) -> None:
    sys.stdout.write(texto if texto.endswith("\n") else texto + "\n")


def main(argv: list[str]) -> int:
    if len(argv) < 2 or argv[0] not in ("validar", "computos", "al-dia", "huella", "comparar"):
        sys.stderr.write(__doc__)
        return 2
    orden, ruta = argv[0], argv[1]
    if orden == "huella":
        _escribir(json.dumps(huella_de(ruta), indent=1))
        return 0
    puente = cargar(ruta)
    if orden == "validar":
        r = validar(puente)
        for e in r.errores:
            _escribir("ERROR  " + e)
        for a in r.avisos:
            _escribir("AVISO  " + a)
        _escribir("%s: %s (%d errores, %d avisos)" % (ruta, "VALIDO" if r.valido else "NO VALIDO", len(r.errores), len(r.avisos)))
        return 0 if r.valido else 1
    if orden == "comparar":
        if len(argv) < 3:
            sys.stderr.write(__doc__)
            return 2
        cambios = comparar(puente, cargar(argv[2]))
        for c in cambios:
            _escribir("%-8s %s: %s -> %s" % (c["cambio"], c["ruta"], json.dumps(c["antes"], ensure_ascii=False)[:80],
                                             json.dumps(c["despues"], ensure_ascii=False)[:80]))
        _escribir("%d diferencias" % len(cambios))
        return 1 if cambios else 0
    if orden == "al-dia":
        bien, motivo = foto_al_dia(puente, argv[2] if len(argv) > 2 else None)
        _escribir(("AL DIA: " if bien else "VIEJA: ") + motivo)
        return 0 if bien else 1
    computo = computar(puente)
    if len(argv) > 2:
        with open(argv[2], "x", encoding="utf-8-sig", newline="") as f:      # no sobrescribe
            f.write(a_csv(computo))
    _escribir(json.dumps(computo, ensure_ascii=False, indent=1))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
