# Prueba viva de las herramientas sueltas, en un dibujo nuevo que NO se guarda.
#   python pruebas/prueba_herramientas.py
import json
import os
import sys

AQUI = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(AQUI, "..", "src"))
from autorebar import AutoRebar          # noqa: E402

sys.stdout.reconfigure(encoding="utf-8")
ar = AutoRebar()
fallos = []


def paso(nombre, r, ok=lambda r: not r.get("error")):
    bien = ok(r)
    print(("OK   " if bien else "FALLO"), nombre, json.dumps(r, ensure_ascii=False)[:330])
    if not bien:
        fallos.append(nombre)
    return r


paso("estado+licencia", ar.ar_estado(leer_licencia=True), lambda r: "licencia" in r)
paso("nuevo_dibujo", ar.ar_nuevo_dibujo())
b = paso("crear_barra", ar.ar_crear_barra(16, [[0, 0], [3000, 0], [3000, 400]]),
         lambda r: abs(r.get("longitud_corte_a_mano_mm", 0) - 3382.8) < 0.2)
paso("crear_barra_recubrimiento", ar.ar_crear_barra('1/2"', [[0, 1000], [2000, 1000]], recubrimiento=40))
e = paso("crear_estribo", ar.ar_crear_estribo(10, 40, [5000, 500], [5300, 0]),
         lambda r: abs(r.get("longitud_corte_a_mano_mm", 0) - 1425.7) < 0.5)
paso("barra_en_seccion", ar.ar_crear_barra_en_seccion(16, [5060, 60]))
d = ar.cad.doc()
pl = ar._polilinea(d, [[7000, 0], [9000, 0], [9000, 300]], "0")
paso("barra_desde_polilinea", ar.ar_barra_desde_polilinea(pl.Handle, 12))
m = paso("crear_marca", ar.ar_crear_marca(b["handle"], [1500, 0], [1800, -300], etiqueta="P", cantidad=4,
                                          nota="prueba"), lambda r: r.get("cantidad_estimada") == 4)
paso("crear_marca_rango", ar.ar_crear_marca(e["handle"], [5255, 250], [5700, 250], etiqueta="E", cantidad=1,
                                            separacion=200, rango_m=5), lambda r: r.get("cantidad_estimada") == 26)
paso("editar_marca", ar.ar_editar_marca(m["handle"], cantidad=6, nota="editada"),
     lambda r: r.get("cantidad_estimada") == 6 and r.get("nota") == "editada")
paso("editar_barra", ar.ar_editar_barra(b["handle"], diametro=20, acero="G60"),
     lambda r: r.get("diametro_mm") == 20.0 and r.get("acero") == "G60")
paso("ajustes_leer", ar.ar_ajustes(leer=True), lambda r: r.get("estado") == "ok")
paso("planilla", ar.ar_planilla([0, -2000]), lambda r: r.get("total_kg_rotulado"))
paso("planilla_actualizar", ar.ar_planilla(), lambda r: r.get("total_kg_rotulado"))
csv = os.path.join(os.environ.get("TEMP", "."), "cdcrd_autorebar_prueba.csv")
paso("exportar_csv", ar.ar_exportar_csv(csv), lambda r: len(r.get("filas", [])) == 2)
paso("verificar_pesos", ar.ar_verificar_pesos(csv), lambda r: r.get("cuadra"))
paso("comando_sin_confirmar", ar.ar_comando(["_TraceConflicts"]), lambda r: "error" in r)
paso("comando", ar.ar_comando(["_TraceConflicts"], confirmar=True), lambda r: r.get("estado") == "ok")
paso("comando_de_pago", ar.ar_comando(["_ExplodeAll"], confirmar=True),
     lambda r: r.get("estado") in ("dialogo_inesperado", "ok"))
paso("cerrar_dialogos", ar.ar_cerrar_dialogos(), lambda r: r.get("libre"))
paso("borrar", ar.ar_borrar([m["handle"]]))
paso("listar", ar.ar_listar(), lambda r: len(r["marcas"]) == 1)
d = ar.cad.doc()
d.Close(False)
print("FALLOS:", fallos or "ninguno")
sys.exit(1 if fallos else 0)
