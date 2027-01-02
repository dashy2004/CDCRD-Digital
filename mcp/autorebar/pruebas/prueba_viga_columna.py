# Prueba viva contra AutoCAD 2027 + AutoRebar: una viga y una columna inventadas.
# Requiere AutoCAD abierto. Crea un dibujo nuevo, dibuja, saca planilla y CSV,
# compara el peso con el calculo a mano y guarda todo en ../ejemplos.
#
#   python pruebas/prueba_viga_columna.py
import json
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(AQUI, "..", "src"))
from autorebar import AutoRebar          # noqa: E402

EJEMPLOS = os.path.abspath(os.path.join(AQUI, "..", "ejemplos"))
ARMADO = json.load(open(os.path.join(EJEMPLOS, "armado_viga_columna.json"), encoding="utf-8"))

sys.stdout.reconfigure(encoding="utf-8")
ar = AutoRebar()
res = {}


def paso(nombre, r):
    res[nombre] = r
    print("==", nombre, "->", json.dumps(r, ensure_ascii=False)[:700])
    if isinstance(r, dict) and r.get("error"):
        json.dump(res, open(os.path.join(EJEMPLOS, "resultado_prueba.json"), "w", encoding="utf-8"),
                  indent=1, ensure_ascii=False)
        sys.exit("FALLO en " + nombre)
    return r


paso("estado", ar.ar_estado())
paso("nuevo_dibujo", ar.ar_nuevo_dibujo())
paso("ajustes", ar.ar_ajustes(acero="G60"))
paso("armado", ar.ar_dibujar_armado(ARMADO["elementos"]))
if res["armado"]["errores"]:
    sys.exit("hubo errores al dibujar")
paso("planilla", ar.ar_planilla([0, -1500]))
paso("csv", ar.ar_exportar_csv(os.path.join(EJEMPLOS, "viga_columna_barlist.csv")))
paso("verificacion", ar.ar_verificar_pesos(os.path.join(EJEMPLOS, "viga_columna_barlist.csv")))
paso("listar", ar.ar_listar())
paso("guardar", ar.ar_guardar(os.path.join(EJEMPLOS, "viga_columna_autorebar.dwg")))
json.dump(res, open(os.path.join(EJEMPLOS, "resultado_prueba.json"), "w", encoding="utf-8"),
          indent=1, ensure_ascii=False)
print("CUADRA:", res["verificacion"]["cuadra"], res["verificacion"]["total_mano_kg"],
      res["verificacion"]["total_autorebar_kg"])
