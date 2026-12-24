"""Capitulos de perdidas diferidas, armadura minima, flecha de sobrecarga y fatiga."""
from __future__ import annotations

from diferidas import texto_supuestos
from nucleo import CUMPLE, NO_CUMPLE, num
from servicio import MARGEN_MU

TIPOS = {"int": "interior", "ext": "exterior"}
METODOS = (("sin", "Sin pérdidas (modelo)"), ("literal", "Art. 329 e) al pie de la letra"),
           ("refinado", "Refinado (usado)"), ("aproximado", "Aproximado"))
PUNTOS = ("S-T", "S-C1 fondo", "S-C1 arriba", "S-C2 arriba")


def _sin_calcular(d, bloque) -> bool:
    if bloque and not bloque.get("motivo"):
        return False
    d.par("No se calculó: %s." % (bloque.get("motivo") if bloque else "sin datos"), italic=True)
    return True


def perdidas(d, mem) -> None:
    d.h1("Pérdidas diferidas y tensiones de servicio con ellas")
    p = mem.servicio.get("diferidas")
    if _sin_calcular(d, p):
        return
    s = p["supuestos"]
    d.par("El modelo leído no las tiene: se calculan a mano en el centro de la luz (Art. 233 y 326 a 329) y se "
          "suman a las tensiones del modelo, con su mismo reparto transversal. Supuestos: %s; f'ci = %s MPa."
          % (texto_supuestos(s), num(s["fci"], 1)))
    nombres = {"humedad_pct": "Humedad relativa (%)", "t_tesado_dias": "Edad al tesar (días)",
               "t_losa_dias": "Edad al colocar la losa (días)", "t_final_dias": "Edad final (días)",
               "k_e": "E = k·√f'c, k (MPa)"}
    d.tabla("Datos declarados para las pérdidas", ["Dato", "Valor", "Fuente"],
            [[nombres[k], num(s[k], 0), s["fuentes"][k]] for k in nombres]
            + [["f'ci (MPa)", num(s["fci"], 1), s["fci_de"]]], [6, 2.5, 8.5], izq=(0, 2))
    t = p["tipos"]
    d.tabla("Método refinado, ec. 218 a 228 (MPa; negativo = ganancia)", ["Sumando", "Interior", "Exterior"],
            [[n, num(t["int"]["r"][k], nd), num(t["ext"]["r"][k], nd)] for n, k, nd in
             (("Tensión del hormigón en los cables, fcgp", "fcgp", 2), ("Fluencia ψ, tesado a final", "psi_fi", 2),
              ("Fluencia ψ, tesado a losa", "psi_di", 2), ("Fluencia ψ, losa a final", "psi_fd", 2),
              ("Retracción antes de la losa", "sr", 1), ("Fluencia antes de la losa", "cr", 1),
              ("Relajación antes de la losa", "r1", 1), ("Subtotal antes de la losa", "id", 1),
              ("Retracción después", "sd", 1), ("Fluencia después", "cd", 1), ("Relajación después", "r2", 1),
              ("Retracción de la losa", "ss", 1), ("Subtotal después de la losa", "df", 1), ("Total", "total", 0))],
            [8, 4.5, 4.5])
    d.tabla("Comparación de métodos (MPa)", ["Magnitud", "Interior", "Exterior"],
            [["Tensión del cordón antes de diferidas, fpe", num(t["int"]["fpe"], 0), num(t["ext"]["fpe"], 0)],
             ["Refinado, total", num(t["int"]["r"]["total"], 0), num(t["ext"]["r"]["total"], 0)],
             ["Aproximado, total (ec. 215 a 217)", num(t["int"]["aprox"], 0), num(t["ext"]["aprox"], 0)],
             ["Art. 329 e) al pie de la letra", num(t["int"]["r"]["literal"], 0), num(t["ext"]["r"]["literal"], 0)]],
            [8, 4.5, 4.5])
    d.nota("El método aproximado está escrito para miembros pretensados estándar (Art. 328 a): aquí es un orden de "
           "magnitud. El borrador imprime γst = 35/(1 + f'ci); se usa 35/(7 + f'ci), como en AASHTO (de memoria) y "
           "en la ec. 101 del propio borrador: se lee como errata. El Art. 329 e) manda anular el primer paréntesis "
           "de la ec. 218 en vigas postensadas; solo es razonable si se tesa e inyecta poco antes de la losa, por eso "
           "se muestra y no se usa. No se descuentan cuña ni tesado por orden.")
    _tensiones(d, p)


def _tensiones(d, p: dict) -> None:
    d.h2("Tensiones finales con las pérdidas (MPa; negativo = compresión)")
    st = p["vigas"][0]["st"]
    cabeza = {"S-T": "%s, fondo, Servicio III" % (st or "Tracción"), "S-C1 fondo": "S-C1, fondo",
              "S-C1 arriba": "S-C1, arriba", "S-C2 arriba": "S-C2, arriba"}
    for punto in PUNTOS:
        limites = [x["metodos"]["refinado"][punto]["limite"] for x in p["vigas"]]
        limite = next((x for x in limites if x is not None), None)
        filas, malas = [], []
        for fila in p["vigas"]:
            m = fila["metodos"]
            if m["refinado"][punto]["veredicto"] != CUMPLE:
                malas.append(len(filas))
            filas.append([str(fila["viga"]), TIPOS[fila["tipo"]]]
                         + ["—" if m[k][punto]["mpa"] is None else num(m[k][punto]["mpa"], 2) for k, _ in METODOS]
                         + ["—" if m["refinado"][punto]["con_losa"] is None else
                            num(m["refinado"][punto]["con_losa"], 2), m["refinado"][punto]["veredicto"]])
        d.tabla("%s (límite %s MPa)" % (cabeza[punto], "—" if limite is None else num(limite, 2)),
                ["Viga", "Tipo"] + [n for _, n in METODOS] + ["Refinado + retracción de losa", "Veredicto"], filas,
                [1.1, 1.8, 2.2, 2.4, 2, 2.2, 2.6, 2.7], pt=8, izq=(), warn=tuple(malas))
    d.nota("El veredicto es el del método refinado. «Refinado + retracción de losa» suma además la tensión que la "
           "losa, al retraer, mete en la sección compuesta (comprime arriba, tracciona el fondo); el refinado solo "
           "cuenta su efecto en el cordón. Si el límite se pasa solo al sumarla, el veredicto es REVISAR. La "
           "compresión de la losa y las etapas de transferencia no se recalculan aquí: las segundas son anteriores "
           "a las pérdidas diferidas.")
    if p["faltan"]:
        d.par("Sin datos de las vigas %s: estas tablas no las cubren." % ", ".join(map(str, p["faltan"])),
              italic=True)


def armadura(d, mem) -> None:
    d.h1("Armadura mínima a flexión")
    a = mem.servicio.get("armadura")
    if _sin_calcular(d, a):
        return
    d.par("Art. 271: φMn tiene que llegar al menor de Mcr y %s·Mu. Mcr = γ3·[(γ1·fr + γ2·fcpe)·Sc − "
          "Mdnc·(Sc/Snc − 1)], con γ1 = 1.6, γ2 = 1.1, γ3 = 1.0 y fr = 0.62·√f'c = %s MPa. fcpe %s."
          % (num(MARGEN_MU, 2), num(a["fr"], 2), "con las pérdidas diferidas del método refinado" if
             a["con_perdidas"] else "SIN pérdidas diferidas (no se calcularon), que es el caso más exigente"))
    d.tabla("Armadura mínima (kN·m)", ["Viga", "fcpe (MPa)", "Mcr", "%s·Mu" % num(MARGEN_MU, 2), "φMn", "Veredicto"],
            [[TIPOS[t], num(x["fcpe"], 2), num(x["mcr"], 0), "—" if x["mu133"] is None else num(x["mu133"], 0),
              num(x["fimn"], 0), x["veredicto"]] for t, x in a["tipos"].items()], [3, 2.5, 2.8, 2.8, 2.8, 3],
            izq=(), warn=tuple(i for i, x in enumerate(a["tipos"].values()) if x["veredicto"] != CUMPLE))
    d.nota("El factor %s no está impreso en el borrador; es el de AASHTO, citado de memoria. La ec. 129 tal como "
           "está impresa repite γ1 y pediría mucho más: se lee como errata." % num(MARGEN_MU, 2))


def flecha(d, mem) -> None:
    d.h1("Flecha de sobrecarga")
    f = mem.servicio.get("flecha")
    if _sin_calcular(d, f):
        return
    d.par("Comprobación optativa (Art. 31 b) y 69 b). Carriles por viga = %s (vigas iguales); EI de la viga "
          "compuesta media = %s kN·m². Vehículos del modelo, con sus factores." % (num(f["g"], 3), num(f["ei"], 0)))
    d.tabla("Flecha en el centro (mm)", ["Caso", "Flecha", "Límite", "Veredicto"],
            [[n, num(1000 * f[k], 1), num(1000 * f["limite"], 0), CUMPLE if f[k] <= f["limite"] else NO_CUMPLE]
             for n, k in (("63 % del camión", "a"), ("16 % del camión + 63 % del carril", "b"))], [8, 3, 3, 3],
            warn=tuple(i for i, k in enumerate(("a", "b")) if f[k] > f["limite"]))
    d.nota("Límite luz/%s. Fuentes: carriles, %s; presencia múltiple, %s; límite, %s. No se miran las flechas "
           "permanentes ni la contraflecha." % (num(f["divisor"], 0), f["fuentes"]["carriles"],
                                                f["fuentes"]["presencia_multiple"], f["fuentes"]["divisor"]))


def fatiga(d, mem) -> None:
    d.h1("Fatiga")
    t = mem.servicio.get("fatiga")
    if _sin_calcular(d, t):
        return
    d.par("Fatiga I: 1.50·camión con impacto %s %%, un carril sin presencia múltiple, sobre el estado permanente "
          "con las pérdidas del método refinado. Calculado a mano, aparte de la fila F-C de la tabla de límites."
          % num(t["impacto"], 0))
    d.tabla("Camiones de fatiga declarados", ["Camión", "Ejes (kN)", "Separaciones (m)", "Fuente"],
            [[c["nombre"], "; ".join(num(x, 0) for x in c["ejes_kN"]),
              "; ".join(num(x, 1) for x in c["separaciones_m"]), c["fuente"]] for c in t["camiones"]],
            [3, 2.8, 2.8, 8.4], izq=(0, 3))
    if len(t["camiones"]) > 1:
        d.par("Hay más de un camión porque el dato está sin decidir: el veredicto puede depender de él.", italic=True)
    filas = t["filas"]
    d.tabla("Compresión (MPa; negativo = compresión)", ["Viga", "Camión", "M (kN·m)", "Viga arriba", "Límite", "Losa",
                                                        "Límite", "F-C"],
            [["%d (%s)" % (x["viga"], TIPOS[x["tipo"]]), x["camion"], num(x["m"], 0), num(x["arriba"], 1),
              num(x["lim_viga"], 1), num(x["losa"], 1), num(x["lim_losa"], 1), x["compresion"]] for x in filas],
            [2.6, 3, 2, 2, 1.7, 1.7, 1.7, 2.3], pt=8, izq=(1,),
            warn=tuple(i for i, x in enumerate(filas) if x["compresion"] != CUMPLE))
    d.tabla("Rango de tensión del cordón más bajo (MPa)",
            ["Viga", "Camión", "Fondo con fatiga", "Se fisura desde", "Sección", "Rango", "Umbral", "Veredicto"],
            [["%d (%s)" % (x["viga"], TIPOS[x["tipo"]]), x["camion"], num(x["fondo"], 2), num(x["fisura"], 2),
              "fisurada" if x["agrietada"] else "sin fisurar", num(x["rango"], 0), num(t["umbral"], 0), x["acero"]]
             for x in filas], [2.6, 3, 2, 2, 2.1, 1.4, 1.4, 2.3], pt=8, izq=(1,),
            warn=tuple(i for i, x in enumerate(filas) if x["acero"] != CUMPLE))
    d.nota("De cada tipo se toma, en cada comprobación, la viga leída que peor queda, con y sin la tensión de la "
           "retracción de la losa (si solo falla con ella, REVISAR); las cifras de la viga y el rango del cordón son los "
           "mayores de los dos cálculos. Sección fisurada si la tracción "
           "pasa del valor declarado (%s), calculada por fibras; reparto por las fórmulas (palanca en la exterior). "
           "El Art. 250 c) libra de comprobar los cordones si se cumple Servicio III. Fuentes: impacto, %s; umbral, "
           "%s." % (t["fuentes"]["coef_fisura"], t["fuentes"]["impacto_pct"], t["fuentes"]["umbral_acero_MPa"]))


def todos(d, mem) -> None:
    for capitulo in (perdidas, armadura, flecha, fatiga):
        capitulo(d, mem)
