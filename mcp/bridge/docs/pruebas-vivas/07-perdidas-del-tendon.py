"""07: hundimiento de cuna y perdidas diferidas del tendon, contra formulas. Datos inventados. Reemplaza el modelo abierto por uno NUEVO en blanco; solo corre si el
modelo abierto es una copia de la carpeta segura.

Modelo de ENSAYO: hormigon mil veces mas rigido, para que el acortamiento elastico no se mezcle. No es de diseno.
Una luz de 30 m, 5 vigas I, un cable por viga. La fuerza total de los cables es el axil del corte del tablero.
"""
import math
import os
import sys
import time
from pathlib import Path

AQUI = Path(__file__).resolve().parent
sys.path.insert(0, str(AQUI.parents[1] / "src"))
from Bridge import Bridge  # noqa: E402
from comthread import run_in_com  # noqa: E402
from comun import llamar  # noqa: E402

COPIAS = r"C:\Documentos\AIQ-CSiBridge\copias"


class Registro:
    def __init__(self, ruta):
        self.ruta, self.lineas, self.fallas = ruta, [], 0

    def anota(self, texto):
        print(texto)
        self.lineas.append(str(texto))

    def paso(self, nombre, fn):
        try:
            x = fn()
            self.anota("%s PASA  %s" % (nombre, x))
            return x
        except Exception as e:
            self.fallas += 1
            self.anota("%s FALLA %s: %s" % (nombre, type(e).__name__, str(e)[:300]))
            return None

    def cierra(self):
        self.anota("== FIN fallas=%d" % self.fallas)
        Path(self.ruta).write_text("\n".join(self.lineas) + "\n", encoding="utf-8")


def nueva(nombre):
    ruta, i = os.path.join(COPIAS, nombre + ".bdb"), 1
    while os.path.exists(ruta):
        i += 1
        ruta = os.path.join(COPIAS, "%s-%d.bdb" % (nombre, i))
    return ruta


LUZ, NV, YV, YP, AREA, GATO, MU, K, E_T = 30.0, 5, 0.15, 0.90, 0.0014, 1.30e6, 0.20, 0.0007, 196.5e6
T0, k = GATO * AREA, K + MU * 8 * (YP - YV) / LUZ**2
b = Bridge()
r = Registro(AQUI / "07-perdidas-del-tendon.log")
if not (b.get_model_info().get("archivo") or "").lower().startswith(os.path.dirname(COPIAS).lower() + os.sep):
    raise SystemExit("El modelo abierto no esta en la carpeta segura: no se reemplaza.")
def bien(x):
    if not x["ok"]: raise RuntimeError(x["error"])
    return x
def exigir(nombre, fn):
    x = r.paso(nombre, fn)
    if x is None: r.cierra(); raise SystemExit("detenido en: " + nombre)
    return x
def friccion(x): return T0 * math.exp(-k * x)
def con_cuna(x, d):
    raiz = math.sqrt(d * E_T * AREA * k / T0)
    ls = -math.log(1 - raiz) / k
    if ls >= LUZ: raise RuntimeError("la cuna afecta a todo el cable; la formula no vale")
    return (T0 * math.exp(-k * (2 * ls - x)) if x < ls else friccion(x)), ls
VARIANTES = {"A-friccion": dict(cuna=0.0, dif=(0.0, 0.0, 0.0, 0.0)),
             "B-cuna-6mm": dict(cuna=0.006, dif=(0.0, 0.0, 0.0, 0.0)),
             "C-diferidas": dict(cuna=0.0, dif=(0.0, 60e3, 40e3, 20e3)),
             "D-acortamiento-declarado": dict(cuna=0.0, dif=(50e3, 0.0, 0.0, 0.0))}
for nombre, v in VARIANTES.items():
    def materiales():
        m = b._modelo()
        llamar("InitializeNewModel", m.InitializeNewModel, 6); llamar("NewBlank", m.File.NewBlank)
        pm = m.PropMaterial
        for mat, tipo, e in (("H-VIGA", 2, 30e9), ("H-LOSA", 2, 25e9), ("TORON", 7, E_T)):
            llamar("SetMaterial", pm.SetMaterial, mat, tipo, -1, "", ""); llamar("SetMPIsotropic", pm.SetMPIsotropic, mat, e, 0.2, 1.0e-5, 0.0)
            llamar("SetWeightAndMass", pm.SetWeightAndMass, mat, 1, 24.0 if tipo == 2 else 0.0, 0.0)
        return "modelo nuevo"
    exigir("%s modelo en blanco" % nombre, lambda: run_in_com(materiales))
    exigir("%s guardar" % nombre, lambda: bien(b.guardar_copia(nueva("perdidas-%s-%s" % (nombre, time.strftime("%m%d-%H%M")))))["archivo"])
    pasos = [lambda: b.crear_seccion_viga_i("VIGA-I", "H-VIGA", 1.50, 1.0, 0.12, 0.08, 0.20, 0.60, 0.20, 0.20),
             lambda: b.crear_tablero_vigas_i("TAB-I", "H-LOSA", "VIGA-I", NV, 2.0, 1.0, 0.20), lambda: b.crear_eje("EJE", LUZ),
             lambda: b.crear_apoyo("FIJO", ["fijo"] * 3 + ["libre"] * 3), lambda: b.crear_apoyo("MOVIL", ["fijo"] * 2 + ["libre"] * 4),
             lambda: b.crear_estribo("EST"), lambda: b.crear_puente("P", "EJE", "TAB-I", [LUZ], "EST", "FIJO", "MOVIL", -1.7, -1.8),
             lambda: b.crear_patron_pretensado("PRE"),
             lambda: b.crear_tendon_parabolico("P", "CABLE", 1, "TORON", AREA, YV, YP, GATO, "PRE", "inicio", MU, K, v["cuna"], *v["dif"]),
             lambda: b.copiar_tendon_a_las_demas_vigas("P", "CABLE"), lambda: b.actualizar_puente("P", 1.0, 2.5)]
    for i, p in enumerate(pasos): exigir("%s paso %d" % (nombre, i), lambda p=p: "ok" if bien(p()) else None)
    exigir("%s analizar" % nombre, lambda: bien(b.analizar(nueva("perdidas-%s-analisis-%s" % (nombre, time.strftime("%m%d-%H%M"))), ["PRE"]))["archivo"])
    def leer():
        cortes = {}
        for x in (0.0, 5.0, 10.0, 15.0, 20.0, 25.0, 30.0):
            f = b.leer_fuerzas_por_viga("P", "PRE", x)
            if f["ok"]: cortes[x] = -f["total"]["N_min"] / NV
        return cortes
    leido = r.paso("%s fuerza por cable a lo largo (kN)" % nombre, leer)
    for x, n in (leido or {}).items():
        if v["cuna"]: esp, ls = con_cuna(x, v["cuna"])
        else: esp, ls = friccion(x) - sum(v["dif"]) * AREA, None
        r.anota("   x=%4.1f  CSiBridge=%8.1f  formula=%8.1f  (%+.2f %%)%s" % (x, n, esp, 100 * (n / esp - 1), "  longitud afectada por la cuna=%.1f m" % ls if ls else ""))
r.cierra()
