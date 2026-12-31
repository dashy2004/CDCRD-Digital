# -*- coding: utf-8 -*-
"""Corre los autotests --test de todas las verificaciones y las pruebas de tests/.

Solo usa la biblioteca estandar. Se ejecuta con el mismo Python que invoca
este corredor y devuelve codigo distinto de cero ante cualquier falla.
"""

import os
import subprocess
import sys
from pathlib import Path


def main():
    carpeta = Path(__file__).resolve().parent
    scripts = sorted(carpeta.glob("verificacion_*.py"))
    if not scripts:
        print("ERROR: no se encontraron herramientas verificacion_*.py")
        return 1
    ordenes = [(script.name, [str(script), "--test"]) for script in scripts]
    ordenes.append(("tests/", ["-m", "unittest", "discover", "-s", str(carpeta / "tests")]))
    fallos = []
    for nombre, orden in ordenes:
        try:
            proceso = subprocess.run([sys.executable] + orden,
                                     capture_output=True, text=True, timeout=60,
                                     encoding="utf-8", errors="replace",
                                     env=dict(os.environ, PYTHONIOENCODING="utf-8"),
                                     cwd=str(carpeta), check=False)
            ok = proceso.returncode == 0
            detalle = (proceso.stdout + proceso.stderr).strip()
        except subprocess.TimeoutExpired:
            ok, detalle = False, "timeout de 60 s"
        print(("OK" if ok else "FALLO") + "  " + nombre)
        if detalle:
            print(detalle)
        if not ok:
            fallos.append(nombre)
    print("Resumen: %d/%d grupos aprobados" % (len(ordenes) - len(fallos), len(ordenes)))
    return 1 if fallos else 0


if __name__ == "__main__":
    sys.exit(main())
