"""Capitulos de criterios: datos de diseno, limites de tension y resistencia ultima."""
from __future__ import annotations

from entradas import OBLIGATORIOS, OPCIONALES
from limites import PUNTOS
import servicio
from nucleo import CUMPLE, NO_APLICA, NO_CUMPLE, NO_EVALUADO, REVISAR, num

NOMBRES = {**OBLIGATORIOS, **OPCIONALES}
TIPOS = {"int": "interior", "ext": "exterior"}
METODOS = {"formula": "fórmulas del borrador", "modelo": "reparto del modelo"}


def texto_dato(x) -> str:
    if x is None:
        return "sin decidir"
    if isinstance(x, bool):
        return "sí" if x else "no"
    if x == "formula":
        return "fórmulas de reparto"
    if x == "modelo":
        return "análisis del modelo"
    return str(x)


def datos_de_diseno(d, mem) -> None:
    d.h2("Datos de diseño que no decide el modelo")
    d.tabla("Datos de diseño usados y su fuente", ["Dato", "Valor usado", "Fuente"],
            [[NOMBRES[k], texto_dato(v["valor"]), v["fuente"]] for k, v in mem.entradas.items()], [5, 3, 9],
            izq=(0, 2), warn=tuple(i for i, v in enumerate(mem.entradas.values()) if v["valor"] is None))


# ---------------------------------------------------------------- limites
def _sigma(x) -> str:
    return "—" if x is None else num(x, 0)


def _detalle(f: dict) -> str:
    partes = [f["motivo"]] if f["motivo"] else []
    if f["falla"]:
        partes.append("no cumplen las vigas " + ", ".join(str(v) for v in f["falla"]))
    return "; ".join(partes)


def resumen_limites(mem) -> str:
    if not mem.limites:
        return "no evaluados"
    n = {v: sum(1 for f in mem.limites if f["veredicto"] == v) for v in (CUMPLE, NO_CUMPLE, NO_EVALUADO)}
    return "%d cumplen; %d NO CUMPLEN; %d sin evaluar" % (n[CUMPLE], n[NO_CUMPLE], n[NO_EVALUADO])


def cumple_no_cumple(d, mem) -> None:
    d.h1("Cumple / no cumple")
    if not mem.limites:
        d.par("No se evaluó ningún límite.", italic=True)
        return
    d.par("Los límites se leen de un archivo aparte (%s, versión %s). %s Cada fila da la viga más desfavorable "
          "entre las leídas; σ negativa es compresión." % (mem.cfg.get("_limites_nombre", "archivo de límites"),
                                                           mem.archivo.get("version", "—"),
                                                           mem.archivo.get("aviso", "")))
    filas = [f for f in mem.limites if f["veredicto"] != NO_APLICA]
    d.tabla("Límites de tensión", ["Id", "Punto y etapa", "Viga", "σ (kPa)", "Límite (kPa)", "Uso", "Veredicto",
                                   "Detalle"],
            [[f["id"], PUNTOS.get(f["punto"], f["punto"]) + (", " + f["etapa"] if f["etapa"] else ""),
              "—" if f["viga"] is None else str(f["viga"]), _sigma(f["valor"]), _sigma(f["limite"]),
              "—" if f["uso"] is None or f["uso"] < 0 else num(100 * f["uso"], 0) + " %", f["veredicto"],
              _detalle(f)] for f in filas],
            [1, 3.2, 1.1, 1.7, 1.7, 1.2, 2.1, 4.3], pt=7.5, izq=(1, 7),
            warn=tuple(i for i, f in enumerate(filas) if f["veredicto"] != CUMPLE))
    d.nota("Las etapas intermedias (entre el tesado y la final) se comparan con el límite de pretensado más "
           "permanentes (S-C1): el borrador no les da fila propia y esa lectura es del generador.")
    d.nota("Fatiga (F-C): el caso de fatiga del modelo (casos.fatiga) tiene que venir ya multiplicado por 1.50 "
           "(Fatiga I) y con su impacto. El generador no lo mayora: con un caso sin mayorar, F-C saldría CUMPLE "
           "sin serlo.")
    origen = {}
    for f in mem.limites:
        origen.setdefault(f["id"], f)
    d.h2("De dónde sale cada límite")
    d.tabla("Origen y expresión", ["Id", "Qué limita", "Expresión (MPa)", "Combinación", "Fuente"],
            [[i, f["nombre"], f["criterio"], f["combinacion"], f["fuente"]] for i, f in origen.items()],
            [1, 5.5, 3.5, 4, 3], pt=7.5, izq=(1, 2, 3, 4))
    fuera = [f for f in mem.limites if f["veredicto"] == NO_APLICA]
    if fuera:
        d.tabla("Límites del archivo que no tocan en este caso", ["Id", "Motivo"],
                [[f["id"], f["motivo"]] for f in fuera], [2, 15], izq=(1,))
    if mem.minimos:
        d.h2("Resistencia mínima del hormigón")
        d.tabla("f'c usado contra el mínimo", ["Dato", "Usado (MPa)", "Mínimo (MPa)", "Fuente", "Veredicto"],
                [[m["que"], num(m["valor"], 1), _minimo(m), m["fuente"] or "el archivo no lo trae", m["veredicto"]]
                 for m in mem.minimos],
                [4, 2, 2, 6, 2.5], izq=(0, 3), warn=tuple(i for i, m in enumerate(mem.minimos)
                                                          if m["veredicto"] != CUMPLE))
    alternativas(d, mem)


def _minimo(m: dict) -> str:
    return "—" if m["minimo"] is None else num(m["minimo"], 1)


def _flexion_con(r: dict, t: str) -> str:
    if not r or r.get("motivo"):
        return "no calculada"
    x = r["flexion"][t]["metodos"][r["metodo"]]
    return "%s (%s)" % (num(x["uso"], 2), veredicto_flexion(r, r["metodo"], x["uso"]))


def alternativas(d, mem) -> None:
    if not mem.alternativas:
        return
    d.h2("Qué cambia con otros datos de diseño")
    for alt in mem.alternativas:
        otra = alt["memoria"]
        d.par("Alternativa: %s. Límites: %s." % (alt["nombre"], resumen_limites(otra)), 10, True,
              after=3, keep=True)
        d.par("Resistencia mínima del hormigón: %s." % resumen_minimos(otra), 9.5, after=3, keep=True)
        for apartado, texto, _ in servicio.resumen(otra.servicio):
            d.par("%s: %s." % (apartado, texto), 9.5, after=3, keep=True)
        d.tabla("Flexión con la alternativa (Mu/φMn)", ["Viga", "Con los datos usados", "Con la alternativa"],
                [[TIPOS[t], _flexion_con(mem.resistencia, t), _flexion_con(otra.resistencia, t)]
                 for t in ("int", "ext")], [3, 5, 5])
        if not alt["cambios"]:
            d.par("Ningún veredicto de tensión cambia.", italic=True)
            continue
        d.tabla("Veredictos que cambian", ["Id", "Punto y etapa", "Con los datos usados", "Con la alternativa",
                                           "Límite alternativo (kPa)", "Detalle"],
                [[a["id"], PUNTOS.get(a["punto"], a["punto"]) + (", " + a["etapa"] if a["etapa"] else ""),
                  a["veredicto"], b["veredicto"], _sigma(b["limite"]), _detalle(b) if b.get("motivo") or b.get("falla")
                  else ""] for a, b in alt["cambios"]], [1.1, 3.5, 2.6, 2.6, 2.2, 4.5], pt=7.5, izq=(1, 5))


# ---------------------------------------------------------------- resistencia
def veredicto_flexion(r: dict, metodo: str, uso: float) -> str:
    if uso > 1:
        return NO_CUMPLE
    return REVISAR if metodo == "formula" and r["viva"]["fuera_de_rango"] else CUMPLE


def resumen_minimos(mem) -> str:
    if not mem.minimos:
        return "no evaluada"
    return "; ".join("%s %s (%s MPa; mínimo %s)" % (m["que"], m["veredicto"], num(m["valor"], 1), _minimo(m))
                     for m in mem.minimos)


def resumen_resistencia(mem) -> str:
    r = mem.resistencia
    if not r or r.get("motivo"):
        return "no calculada"
    partes = []
    for t, flex in r["flexion"].items():
        uso = flex["metodos"][r["metodo"]]["uso"]
        partes.append("flexión %s %s (Mu/φMn = %s)"
                      % (TIPOS[t], veredicto_flexion(r, r["metodo"], uso), num(uso, 2)))
    alma = all(s["alma_basta"] for filas in r["cortante"].values() for s in filas)
    partes.append("alma a cortante " + ("suficiente" if alma else "INSUFICIENTE"))
    if r["viva"]["fuera_de_rango"]:
        partes.append("REVISAR: fórmulas de reparto fuera de su rango")
    if r["cargas_fuera"]:
        partes.append("sin contar %d cargas del modelo (último capítulo)" % len(r["cargas_fuera"]))
    return "; ".join(partes)


def origen_vehiculos(mem) -> str:
    fuente = str(mem.cfg.get("vehiculos_fuente") or "").strip()
    return "Origen de esos factores: %s." % fuente.rstrip(".") if fuente else \
        "El origen de esos factores no se declaró (vehiculos_fuente)."


def resistencia(d, mem) -> None:
    d.h1("Resistencia última: carga viva por viga, flexión y cortante")
    r = mem.resistencia
    if not r or r.get("motivo"):
        d.par("No se calculó: %s." % (r.get("motivo") if r else "sin datos"), italic=True)
        return
    viva, flex = r["viva"], r["flexion"]
    d.par("Calculado a mano desde la geometría, los tendones, las cargas y los vehículos leídos del modelo, con las "
          "fórmulas del borrador 2023 de la Unidad II del MOPC. Datos propios de este capítulo: ancho hasta el "
          "bordillo de = %s m, estribos fy = %s MPa, ducto Ø%s mm, fpu = %s MPa, fpy = %s MPa. Fuente: %s." %
          (num(r["de"], 2), num(r["fy"], 0), num(1000 * r["ducto"], 0), num(r["fpu"], 0), num(r["fpy"], 0),
           r["fuente"]))

    d.h2("Carga viva por viga")
    d.par("Un carril en el centro de la luz: M = %s kN·m (peor vehículo más carga de carril). En la sección de "
          "cortante crítica: V = %s kN. Los pesos de los vehículos del modelo ya llevan impacto y factores propios; "
          "aquí no se vuelven a aplicar. %s" % (num(viva["m_carril"], 1), num(r["v_dv"], 1), origen_vehiculos(mem)))
    f = viva["formulas"]
    d.tabla("Carriles por viga según las fórmulas (tablas 32, 36, 39 y 40)",
            ["Viga", "Momento, un carril", "Momento, dos o más", "Cortante, un carril", "Cortante, dos o más"],
            [[TIPOS[t], num(f[t]["m"][0], 3), num(f[t]["m"][1], 3), num(f[t]["v"][0], 3), num(f[t]["v"][1], 3)]
             for t in ("int", "ext")], [3, 3.5, 3.5, 3.5, 3.5])
    d.nota("Gobierna el mayor de cada par. En la exterior, un carril sale de la regla de la palanca con presencia "
           "múltiple 1.20. No se aplica el mínimo por giro de sección rígida (puentes con diafragmas)."
           + (" FUERA DEL RANGO de las fórmulas: " + ", ".join(viva["fuera_de_rango"]) + "."
              if viva["fuera_de_rango"] else ""))
    if viva["modelo"]:
        d.tabla("Momento de carga viva por viga en el modelo, en carriles (caso %s)" % viva["caso_modelo"],
                ["Viga", "Carriles (solo hormigón)"], [[str(g), num(x, 3)] for g, x in viva["modelo"]], [4, 6], izq=())
        d.nota("El momento que exporta el modelo es el del hormigón. Para la resistencia con el reparto del modelo "
               "se le suma la parte de los cables (sección transformada): " + "; ".join(
                   "%s %s → %s" % (TIPOS[t], num(x["crudo"], 3), num(x["g"], 3))
                   for t, x in viva["por_modelo"].items()) + ".")

    d.h2("Flexión en el centro de la luz (Resistencia I)")
    d.par("Mu = 1.25·DC + 1.50·DW + 1.75·(carga viva con impacto). Las cargas posteriores se reparten a partes "
          "iguales entre las vigas.", after=4)
    d.tabla("Momentos sin mayorar (kN·m)", ["Parte", "Interior", "Exterior"],
            [[n, num(flex["int"]["m"][k], 0), num(flex["ext"]["m"][k], 0)] for n, k in
             (("Viga", "viga"), ("Losa (ancho tributario)", "losa"), ("Resto de DC", "resto"), ("DW", "dw"))],
            [7, 5, 5])
    d.nota("Ancho tributario: interior %s m, exterior %s m." % (num(r["tributario"]["int"], 2),
                                                                num(r["tributario"]["ext"], 2))
           + (" Cargas del modelo fuera de DC y DW: " + ", ".join(r["cargas_fuera"]) + "."
              if r["cargas_fuera"] else ""))
    d.par("fps = fpu·(1 − k·c/dp) con k = %s, c del equilibrio del bloque 0.85·f'c·β1·c y el menor f'c de viga y "
          "losa; Mn respecto al centro del bloque." % num(r["k_fps"], 3), 9.5, after=2, keep=True)
    d.tabla("Resistencia a flexión", ["Magnitud", "Interior", "Exterior"],
            [[n, num(flex["int"]["cap"][k] * e, nd), num(flex["ext"]["cap"][k] * e, nd)] for n, k, e, nd in
             (("Aps (mm²)", "aps", 1e6, 0), ("dp (m)", "dp", 1, 3), ("c (m)", "c", 1, 3), ("a (m)", "a", 1, 3),
              ("fps (MPa)", "fps", 1, 0), ("Mn (kN·m)", "mn", 1, 0), ("Deformación del acero", "et", 1, 4),
              ("φ", "fi", 1, 2), ("φMn (kN·m)", "fimn", 1, 0))], [7, 5, 5])
    filas, malas = [], []
    for t in ("int", "ext"):
        for metodo, x in flex[t]["metodos"].items():
            if x["uso"] > 1:
                malas.append(len(filas))
            filas.append([TIPOS[t], METODOS[metodo] + (" (usado)" if metodo == r["metodo"] else ""), num(x["g"], 3),
                          num(x["ll"], 0), num(x["mu"], 0), num(flex[t]["cap"]["fimn"], 0), num(x["uso"], 2),
                          veredicto_flexion(r, metodo, x["uso"])])
    d.tabla("Mu contra φMn", ["Viga", "Reparto", "Carriles", "M viva (kN·m)", "Mu (kN·m)", "φMn (kN·m)", "Mu/φMn",
                              "Veredicto"], filas, [2, 4.2, 1.6, 2, 1.8, 1.8, 2, 2.2], izq=(1,), warn=tuple(malas))
    d.nota("Resistencia IV (solo permanentes): Mu = %s kN·m interior y %s kN·m exterior. La armadura mínima tiene "
           "su capítulo; no se cuenta armadura pasiva." % (num(flex["int"]["mu_iv"], 0), num(flex["ext"]["mu_iv"], 0)))

    d.h2("Cortante (Resistencia I, método general)")
    d.par("Primera sección a dv del eje del apoyo. Vn = Vc + Vs + Vp ≤ 0.25·f'c·bv·dv + Vp; φ = 0.90. Las fuerzas "
          "de los cables se toman del extremo más alejado del gato. El reparto de cortante es siempre el de las "
          "fórmulas: el modelo leído no trae el cortante por viga cerca del apoyo.", after=4)
    for t in ("int", "ext"):
        cs = r["cortante"][t]
        d.tabla("Cortante, viga %s (bv = %s m)" % (TIPOS[t], num(cs[0]["bv"], 3)),
                ["x (m)", "dv (m)", "Vu (kN)", "Vp (kN)", "Vc (kN)", "θ (°)", "Tope φVn (kN)", "Av/s (mm²/m)",
                 "s máx. (mm)"],
                [[num(s["x"], 2), num(s["dv"], 3), num(s["vu"], 0), num(s["vp"], 0), num(s["vc"], 0),
                  num(s["theta"], 1), num(s["tope"], 0), num(s["av"], 0), num(1000 * s["s_max"], 0)] for s in cs],
                [1.5, 1.5, 1.8, 1.8, 1.8, 1.4, 2.2, 2.2, 1.8], izq=(),
                warn=tuple(i for i, s in enumerate(cs) if not s["alma_basta"]))
    d.nota("Av/s es la armadura de estribos necesaria, con el mínimo de la ecuación 161 ya aplicado (%s mm²/m en la "
           "primera sección interior). El modelo no tiene estribos: no hay cumple / no cumple de armadura. Sin "
           "comprobar: cortante horizontal viga-losa, armadura longitudinal, torsión y anclajes."
           % num(r["cortante"]["int"][0]["av_min"], 0))
