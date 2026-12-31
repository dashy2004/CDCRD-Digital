# -*- coding: utf-8 -*-
"""verificacion_zapata: chequeo de zapata aislada segun CDCRD 2026-07 (T4) y ACI 318-19.

Existe porque la OAPI de SAFE 23.3.0 NO puede cerrar esta verificacion sola:
  - cDesignStrip no tiene metodo de creacion (solo ChangeName/Delete/Get) y no
    hay tabla importable de franjas -> sin franjas no hay diseno de flexion.
  - cDesignConcreteSlab no expone punzonamiento (8 metodos, ninguno Punch).
Verificado contra el typelib de SAFE 23.3.0 / OAPI 2.016 el 2026-09-27.
SAFE si entrega la presion de contacto; esta herramienta toma esa presion (o la
calcula) y cierra los chequeos que faltan, con la clausula de origen en cada uno.

Unidades de entrada y salida: kN, m, MPa.

Uso:
    python3 verificacion_zapata.py entrada.json [-o salida.json]
    python3 verificacion_zapata.py --test

Entrada (JSON):
{
  "id": "Z-1",
  "zapata":    {"B": 2.20, "L": 2.20, "h": 0.45, "recubrimiento": 0.075, "db": 0.016,
                 "As_provisto_X_mm2": null, "As_provisto_Y_mm2": null},
  "columna":   {"cx": 0.30, "cy": 0.30, "posicion": "interior"},
  "materiales":{"fc": 20.594, "fy": 411.9, "gamma_hormigon": 23.536, "db_columna": 0.01905},
  "suelo":     {"sigma_adm": 200.0, "sigma_adm_control": null},
  "cargas":    {"P_serv": 884.2, "Mx_serv": 2.7, "My_serv": 9.92,
                "P_serv_sismo": null, "Mx_serv_sismo": null, "My_serv_sismo": null,
                "sismo_aplica": null,
                "Pu": 1081.9, "Mux": 4.1, "Muy": 14.0}
}

La direccion X es la de B, cx y My; la direccion Y, la de L, cy y Mx. Las cargas
se dan en el centro de la zapata.

zapata.capa_inferior: "X" o "Y", la direccion de las barras que van debajo. Cada
direccion usa el peralte de su capa y el punzonamiento, el promedio.

columna.posicion: "interior", "borde" o "esquina". En borde y esquina se supone la
cara de la columna al ras del borde de la zapata. "borde" exige ademas
columna.borde_perpendicular_a: "X" o "Y", la direccion que choca con el borde.

Un numero fuera de RANGOS se rechaza: casi siempre viene en otra unidad.

Presion de servicio: P/A + M/S mientras toda la base este en compresion. Con
levantamiento y excentricidad en una sola direccion se usa el contacto parcial,
2P / (3 b (lado/2 - e)); si la resultante cae fuera (e >= lado/2) no hay
equilibrio y es NO CUMPLE. Con levantamiento y excentricidad en las dos
direcciones el modelo no alcanza: INCOMPLETO, o NO CUMPLE si la presion lineal,
que es menor que la real, ya supera la admisible.

Flexion: el acero sale de phi Mn = phi As fy (d - a/2) con a = As fy / (0.85 f'c b).
phi = 0.90 exige seccion controlada por traccion (ACI 318-19 21.2.2); si no lo
esta con el mayor entre el acero requerido y el provisto, queda INCOMPLETO.

Limites: la carga ultima se reparte uniforme (Pu/A).
  - Con momentos, un chequeo de resistencia que cumpliria queda INCOMPLETO; uno
    que no cumple se mantiene.
  - En borde o esquina, el punzonamiento que cumpliria queda INCOMPLETO y el
    sentido que choca con el borde no se calcula. El otro sentido si: el total en
    todo el ancho no cambia con esa excentricidad.
  - En borde o esquina hay que declarar el momento de servicio en el centro de la
    zapata, aunque sea cero por una viga de amarre. Sin el, la excentricidad y la
    presion que cumplirian quedan INCOMPLETO.
"""

import json
import math
import sys
from copy import deepcopy
from pathlib import Path

PHI_CORTE = 0.75      # ACI 318-19 Tabla 21.2.1
PHI_FLEXION = 0.90    # ACI 318-19 Tabla 21.2.1, solo con seccion controlada por traccion
BLOQUE = 0.85         # tension del bloque de compresion sobre f'c, ACI 318-19 22.2.2.4.1
EPSILON_CU = 0.003    # deformacion ultima del hormigon, ACI 318-19 22.2.2.1
ES_MPA = 200000.0     # modulo del acero, ACI 318-19 20.2.2.2
RAIZ_FC_MAX = 8.3     # MPa, tope de raiz(f'c) en cortante: CDCRD T5 5.6.9.12, p. 351, y 5.6.10.10, p. 358
LAMBDA = 1.0          # hormigon de peso normal, ACI 318-19 19.2.4.3
ALFA_S = {"interior": 40, "borde": 30, "esquina": 20}   # ACI 318-19 22.6.5.3
# Limites de cordura en kN, m y MPa, no de norma: detectan mm, kg/cm2 o kg/m3, pero no cargas en toneladas.
RANGOS = {"B": (0.1, 100.0), "L": (0.1, 100.0), "h": (0.05, 10.0), "recubrimiento": (0.0, 0.5),
          "db": (0.005, 0.06), "db_columna": (0.005, 0.06), "cx": (0.05, 10.0), "cy": (0.05, 10.0),
          "fc": (10.0, 100.0), "fy": (200.0, 1000.0), "gamma_hormigon": (10.0, 40.0),
          "sigma_adm": (10.0, 20000.0)}
RANGO_CARGA = (-1e7, 1e7)     # cargas en kN, momentos en kN m y acero en mm2
MOTIVO_EXCENTRICA = ("Columna en borde o esquina: el volado y la presion no son los de una columna "
                     "centrada, que es lo unico que este modelo calcula.")
MOTIVO_TRANSFERENCIA = ("Columna en borde o esquina: falta el momento transferido por excentricidad "
                        "del cortante (ACI 318-19 8.4.4.2).")
MOTIVO_NO_ALCANZA = ("La seccion no alcanza a flexion: Mu supera lo que el bloque de compresion puede "
                     "equilibrar con cualquier acero; aumente el peralte.")
MOTIVO_NO_CONTROLADA = ("Con el mayor entre el acero requerido y el provisto la seccion no queda controlada "
                        "por traccion (et < ety + 0.003): phi = 0.90 no vale (ACI 318-19 21.2.2).")
MOTIVO_SIN_EQUILIBRIO = ("La resultante cae en el borde o fuera de la zapata (e >= lado/2): no hay "
                         "equilibrio con el suelo en compresion.")
MOTIVO_BIAXIAL = ("Hay levantamiento con excentricidad en las dos direcciones: la presion lineal no vale "
                  "y este modelo no calcula el contacto parcial biaxial; la real es mayor.")
RUTA_FS = Path(__file__).resolve().parents[2] / "datos" / "machine" / "seguridad_cimentaciones.json"


def _factores_seguridad(ruta=RUTA_FS):
    """FS de T4 4.3.2.7 desde la capa maquina; fallback solo si falta el archivo."""
    try:
        with open(ruta, encoding="utf-8") as fh:
            valores = json.load(fh)["valores"]
    except FileNotFoundError:
        # Fallback explicito de T4 4.3.2.7, p. 222.
        return 3.0, 2.5, "FALLBACK: falta " + str(ruta)
    return (float(valores["cargas_estaticas"]),
            float(valores["solicitacion_maxima_sismo_o_viento"]), str(ruta))


def _incompleto(nombre, demanda, capacidad, unidad, clausula, motivo):
    return {"chequeo": nombre, "demanda": demanda, "capacidad": capacidad,
            "ratio": None, "estado": "INCOMPLETO", "unidad": unidad,
            "clausula": clausula, "motivo": motivo}


def _chk(nombre, demanda, capacidad, unidad, clausula, mayor_es_peor=True):
    if not capacidad or capacidad < 0:
        return _incompleto(nombre, round(demanda, 6), round(capacidad, 6), unidad,
                           clausula, "Capacidad nula o negativa: ratio indefinido.")
    ratio = demanda / capacidad
    return {
        "chequeo": nombre,
        "demanda": round(demanda, 6),
        "capacidad": round(capacidad, 6),
        "unidad": unidad,
        "ratio": round(ratio, 6),
        "estado": "CUMPLE" if ratio <= 1.0 else "NO CUMPLE",
        "clausula": clausula,
    }


def _beta_1(fc):
    """Relacion a/c del bloque de compresion, ACI 318-19 Tabla 22.2.2.4.3."""
    if fc <= 28.0:
        return 0.85
    if fc >= 55.0:
        return 0.65
    return 0.85 - 0.05 * (fc - 28.0) / 7.0


def _acero_por_resistencia(Mu, b, d, fc, fy):
    """As (mm2) que da phi As fy (d - a/2) = Mu con a = As fy / (0.85 f'c b); b y d en mm.

    Forma cerrada de la cuadratica. None si no tiene solucion: la seccion no alcanza.
    """
    Rn = Mu * 1e6 / (PHI_FLEXION * b * d * d)
    discriminante = 1.0 - 2.0 * Rn / (BLOQUE * fc)
    if discriminante < 0:
        return None
    return BLOQUE * fc * b * d / fy * (1.0 - math.sqrt(discriminante))


def _controlada_por_traccion(As, b, d, fc, fy):
    """ACI 318-19 21.2.2: et >= ety + 0.003, con c = a / beta_1; b y d en mm."""
    c = As * fy / (BLOQUE * fc * b) / _beta_1(fc)
    return c <= d * EPSILON_CU / (2.0 * EPSILON_CU + fy / ES_MPA)


def _acero(eje, z, qu, voladizo, ancho, d, h, fc, fy):
    """Acero a flexion en la cara de la columna: calculado, minimo, requerido y provisto (mm2).

    As y As_req son None si la seccion no alcanza con ningun acero.
    """
    Mu = qu * ancho * voladizo * voladizo / 2.0
    b, d_mm = ancho * 1000.0, d * 1000.0
    As = _acero_por_resistencia(Mu, b, d_mm, fc, fy)
    As_min = 0.0018 * ancho * 1000.0 * h * 1000.0
    As_req = None if As is None else max(As, As_min)
    provisto = z.get("As_provisto_" + eje + "_mm2")
    controlada = As_req is not None and _controlada_por_traccion(max(As_req, provisto or 0.0), b, d_mm, fc, fy)
    return {"eje": eje, "voladizo": voladizo, "ancho": ancho, "Mu": Mu, "As": As, "As_min": As_min,
            "As_req": As_req, "As_provisto": provisto, "controlada": controlada}


def _cortante_una_direccion(a, qu, d, raiz):
    """phi Vc sin refuerzo de cortante. El factor de tamano se ignora en cimientos (T5 5.14.8, p. 450)."""
    nombre = "Cortante en una direccion " + a["eje"]
    clausula = "CDCRD T5 5.6.9.15, Tabla 25 (c), p. 352-353; 5.14.8, p. 450 / phi ACI 318-19 21.2.1"
    xv = a["voladizo"] - d
    if xv <= 0:
        return _incompleto(nombre, None, None, "kN", clausula, "La seccion critica, a d de la cara de "
                           "la columna, cae fuera de la zapata; este modelo no puede verificarla.")
    declarado = a["As_provisto"] is not None
    area = a["As_provisto"] if declarado else a["As_req"]
    if area is None:
        return _incompleto(nombre, None, None, "kN", clausula, "La seccion no alcanza a flexion y no se "
                           "declaro As_provisto_%s_mm2: no hay acero con que estimar la cuantia." % a["eje"])
    rho = area / (a["ancho"] * d * 1e6)
    vc = min(0.66 * rho ** (1.0 / 3.0), 0.42) * LAMBDA * raiz     # MPa
    ch = _chk(nombre, qu * a["ancho"] * xv, PHI_CORTE * vc * a["ancho"] * d * 1000.0, "kN", clausula)
    ch["cuantia"] = round(rho, 6)
    if not declarado:
        ch["supuesto_acero"] = "Sin As_provisto_%s_mm2: se usa el acero requerido por flexion." % a["eje"]
    return ch


class EntradaInvalida(ValueError):
    """Dato ausente, no numerico o fuera del rango que el modelo puede calcular."""


def _numero(seccion, clave, omision=None, signo="positivo"):
    """Numero finito de la entrada. `signo`: positivo, no_negativo o libre."""
    valor = seccion.get(clave, omision)
    if valor is None:
        raise EntradaInvalida("falta " + clave)
    try:
        numero = math.nan if isinstance(valor, bool) else float(valor)
    except (TypeError, ValueError, OverflowError):
        numero = math.nan
    if not math.isfinite(numero):
        raise EntradaInvalida(clave + " no es un numero finito")
    if signo == "positivo" and numero <= 0:
        raise EntradaInvalida(clave + " debe ser mayor que cero")
    if signo == "no_negativo" and numero < 0:
        raise EntradaInvalida(clave + " no puede ser negativo")
    menor, mayor = RANGOS.get(clave, RANGO_CARGA)
    if not menor <= numero <= mayor:
        raise EntradaInvalida("%s = %g esta fuera de %g a %g: revise las unidades (kN, m, MPa)"
                              % (clave, numero, menor, mayor))
    return numero


def _momento(cargas, clave):
    """Momento con su signo; ausente o nulo cuenta como cero."""
    return 0.0 if cargas.get(clave) is None else _numero(cargas, clave, signo="libre")


def _leer(e):
    """Valida la entrada y devuelve los datos que comparten los chequeos."""
    if not isinstance(e, dict):
        raise EntradaInvalida("la entrada debe ser un objeto JSON")
    for clave in ("zapata", "columna", "materiales", "suelo", "cargas"):
        if not isinstance(e.get(clave), dict):
            raise EntradaInvalida("falta " + clave + " o no es un objeto JSON")
    z, col, mat, car = e["zapata"], e["columna"], e["materiales"], e["cargas"]
    v = {clave: _numero(z, clave) for clave in ("B", "L", "h")}
    v.update({clave: _numero(col, clave) for clave in ("cx", "cy")})
    v.update({clave: _numero(mat, clave) for clave in ("fc", "fy")})
    v["gc"] = _numero(mat, "gamma_hormigon", 23.536)
    v["db_columna"] = _numero(mat, "db_columna", 0.01905)
    v["sadm"] = _numero(e["suelo"], "sigma_adm")
    v["P_serv"], v["Pu"] = _numero(car, "P_serv"), _numero(car, "Pu")
    if car.get("P_serv_sismo") is not None:
        v["P_serv_sismo"] = _numero(car, "P_serv_sismo", signo="libre")   # puede ser traccion
    for clave in ("Mx_serv", "My_serv", "Mx_serv_sismo", "My_serv_sismo", "Mux", "Muy"):
        v[clave] = _momento(car, clave)
    for eje in ("X", "Y"):
        clave = "As_provisto_" + eje + "_mm2"
        v[clave] = None if z.get(clave) is None else _numero(z, clave, signo="no_negativo")
    db = _numero(z, "db", 0.016)
    abajo = v["h"] - _numero(z, "recubrimiento", 0.075, "no_negativo") - db / 2.0
    arriba = abajo - db
    if arriba <= 0:
        raise EntradaInvalida("el peralte efectivo de la capa de arriba, h - recubrimiento - 1.5 db, "
                              "no es positivo")
    v["capa"] = z.get("capa_inferior")
    if v["capa"] not in (None, "X", "Y"):
        raise EntradaInvalida("capa_inferior debe ser \"X\" o \"Y\"")
    # Sin declarar la capa, las dos direcciones usan el peralte menor.
    v["d_X"], v["d_Y"] = (abajo if v["capa"] == eje else arriba for eje in ("X", "Y"))
    # Punzonamiento: promedio de las dos direcciones, CDCRD T5 5.6.10.8 y ACI 318-19 22.6.2.1.
    v["d"] = (abajo + arriba) / 2.0
    v["raiz"] = min(math.sqrt(v["fc"]), RAIZ_FC_MAX)
    if v["cx"] > v["B"] or v["cy"] > v["L"]:
        raise EntradaInvalida("la columna (cx, cy) es mayor que la zapata (B, L)")
    v["posicion"] = col.get("posicion", "interior")
    v["borde"] = col.get("borde_perpendicular_a")
    if v["borde"] not in (None, "X", "Y"):
        raise EntradaInvalida("borde_perpendicular_a debe ser \"X\" o \"Y\"")
    return v


def _ubicacion(v):
    """Direcciones en las que la columna choca con un borde, y motivo si no se saben."""
    if not isinstance(v["posicion"], str) or v["posicion"] not in ALFA_S:
        return ("X", "Y"), "columna.posicion debe ser interior, borde o esquina."
    if v["posicion"] == "borde" and v["borde"] is None:
        return ("X", "Y"), "Declare columna.borde_perpendicular_a: \"X\" o \"Y\"."
    return {"interior": (), "borde": (v["borde"],), "esquina": ("X", "Y")}[v["posicion"]], None


def _motivo_momentos(v):
    """Por que la presion ultima uniforme no basta; None si no hay momentos."""
    if v["Mux"] or v["Muy"]:
        return ("Mux o Muy no son cero y este modelo reparte Pu uniforme: faltan la presion "
                "trapezoidal (CDCRD T4 4.4.5.9) y el momento transferido (ACI 318-19 8.4.4.2).")
    for ultimo, servicio in (("Mux", "Mx_serv"), ("Muy", "My_serv"),
                             ("Mux", "Mx_serv_sismo"), ("Muy", "My_serv_sismo")):
        if v[servicio]:
            return "Hay " + servicio + " y " + ultimo + " es cero o no se declaro."
    return None


def _motivo_centro(v, ejes, cargas, sufijo=""):
    """Por que la carga de servicio no puede tomarse como centrada en `ejes`; None si puede."""
    bordes, sin_ubicar = _ubicacion(v)
    if sin_ubicar:
        return sin_ubicar
    for eje, clave in (("X", "My_serv" + sufijo), ("Y", "Mx_serv" + sufijo)):
        if eje in ejes and eje in bordes and cargas.get(clave) is None:
            return ("La columna no esta centrada en " + eje + ": declare " + clave + " en el centro "
                    "de la zapata, o cero si una viga de amarre lo resiste.")
    return None


def _sin_conformidad(ch, motivo):
    """Un CUMPLE obtenido con un modelo favorable pasa a INCOMPLETO; lo demas no cambia."""
    if motivo and ch["estado"] == "CUMPLE":
        return {**ch, "estado": "INCOMPLETO", "motivo": motivo}
    return ch


def _punzonamiento(v, bordes, motivo):
    """Seccion a d/2 de la columna: ACI 318-19 22.6.4.1, 22.6.5.2 y 22.6.5.3.

    Hacia un borde el perimetro no pasa de el: el lado mide c + d/2 en vez de
    c + d, y falta el lado paralelo al borde. El factor de tamano se omite en
    cimientos aislados: CDCRD T5 5.14.8 y ACI 318-19 13.2.6.2.
    """
    nombre, clausula = "Punzonamiento", "CDCRD T5 5.6.10.15, Tabla 27, p. 359; ACI 318-19 22.6.5.2 / phi 21.2.1"
    if motivo:
        return _incompleto(nombre, None, None, "kN", clausula, motivo)
    d = v["d"]
    bx = v["cx"] + (d / 2.0 if "X" in bordes else d)
    by = v["cy"] + (d / 2.0 if "Y" in bordes else d)
    if bx >= v["B"] or by >= v["L"]:
        return _incompleto(nombre, None, None, "kN", clausula,
                           "El perimetro critico, a d/2 de la columna, no cabe en la zapata.")
    b0 = (1.0 if "Y" in bordes else 2.0) * bx + (1.0 if "X" in bordes else 2.0) * by
    Vu = v["Pu"] - v["Pu"] / (v["B"] * v["L"]) * bx * by
    raiz = v["raiz"]
    beta = max(v["cx"], v["cy"]) / min(v["cx"], v["cy"])
    a_s = ALFA_S[v["posicion"]]
    vc_a = 0.33 * LAMBDA * raiz
    vc_b = 0.17 * (1.0 + 2.0 / beta) * LAMBDA * raiz
    # La Tabla 27 (c) del CDCRD imprime 0.83; ACI 318-19 da 0.083, el menor. Posible errata.
    vc_c = 0.083 * (2.0 + a_s * d / b0) * LAMBDA * raiz
    vc = min(vc_a, vc_b, vc_c)
    phiVc = PHI_CORTE * vc * (b0 * 1000.0) * (d * 1000.0) / 1000.0
    ch = _chk(nombre, Vu, phiVc, "kN", clausula)
    ch["detalle"] = {"b0_m": round(b0, 3), "beta": round(beta, 2), "alfa_s": a_s,
                     "vc_MPa": round(vc, 3),
                     "vc_expresiones_MPa": [round(vc_a, 3), round(vc_b, 3), round(vc_c, 3)]}
    return _sin_conformidad(ch, MOTIVO_TRANSFERENCIA if bordes else None)


def _flexion(a, ancho):
    """As requerido contra provisto en la cara de la columna."""
    nombre = "Flexion direccion " + a["eje"] + " (As requerido vs provisto)"
    clausula = "ACI 318-19 22.2 / As_min CDCRD T5 5.8.15.1, p. 384; ACI 318-19 8.6.1.1"
    if a["As_req"] is None:
        return _flexion_que_no_alcanza(a, nombre, clausula)
    if a["As_provisto"] is None:
        ch = _incompleto(nombre, round(a["As_req"], 1), None, "mm2", clausula,
                         "No se declaro As_provisto_" + a["eje"] + "_mm2; no se puede verificar flexion.")
    else:
        ch = _chk(nombre, a["As_req"], a["As_provisto"], "mm2", clausula)
    ch["Mu_kNm"] = round(a["Mu"], 1)
    ch["As_calculado_mm2"] = round(a["As"], 0)
    ch["As_minimo_mm2"] = round(a["As_min"], 0)
    ch["As_requerido_mm2"] = round(a["As_req"], 0)
    ch["gobierna"] = "As_min" if a["As_min"] >= a["As"] else "flexion"
    ch["opciones_armado"] = _armados(a["As_req"], ancho)
    if a["controlada"]:
        return ch
    # Lo que ya no cumple sigue sin cumplir; lo demas no se da por bueno con phi = 0.90.
    if ch["estado"] == "INCOMPLETO":
        ch["motivo"] = ch["motivo"] + " " + MOTIVO_NO_CONTROLADA
        return ch
    return _sin_conformidad(ch, MOTIVO_NO_CONTROLADA)


def _flexion_que_no_alcanza(a, nombre, clausula):
    """Renglon NO CUMPLE de una seccion que ningun acero hace alcanzar."""
    provisto = None if a["As_provisto"] is None else round(a["As_provisto"], 6)
    ch = _incompleto(nombre, None, provisto, "mm2", clausula, MOTIVO_NO_ALCANZA)
    ch["estado"] = "NO CUMPLE"
    ch["Mu_kNm"] = round(a["Mu"], 1)
    ch["As_calculado_mm2"] = None
    ch["As_minimo_mm2"] = round(a["As_min"], 0)
    ch["As_requerido_mm2"] = None
    ch["gobierna"] = "flexion"
    ch["opciones_armado"] = []
    return ch


def _resistencia(v):
    """Cortante, punzonamiento y flexion con la carga ultima neta.

    Sin peso propio: lo resiste el suelo directamente.
    """
    bordes, sin_ubicar = _ubicacion(v)
    qu = v["Pu"] / (v["B"] * v["L"])
    cortes, flexiones = [], []
    for eje, lado, c, ancho in (("X", v["B"], v["cx"], v["L"]), ("Y", v["L"], v["cy"], v["B"])):
        motivo = sin_ubicar or (MOTIVO_EXCENTRICA if eje in bordes else None)
        if motivo:
            cortes.append(_incompleto("Cortante en una direccion " + eje, None, None, "kN",
                                      "CDCRD T5 5.6.9.15; 5.14.10.2", motivo))
            flexiones.append(_incompleto("Flexion direccion " + eje + " (As requerido vs provisto)",
                                         None, None, "mm2", "CDCRD T5 5.14.10.1", motivo))
            continue
        d = v["d_" + eje]
        a = _acero(eje, v, qu, (lado - c) / 2.0, ancho, d, v["h"], v["fc"], v["fy"])
        cortes.append(_cortante_una_direccion(a, qu, d, v["raiz"]))
        flexiones.append(_flexion(a, ancho))
    momentos = _motivo_momentos(v)
    return [_sin_conformidad(ch, momentos)
            for ch in cortes + [_punzonamiento(v, bordes, sin_ubicar)] + flexiones]


def _contacto(P, Mx, My, B, L):
    """Presion maxima de contacto con P > 0 y los momentos de servicio: (clase, presion).

    "total": toda la base en compresion, P/A + M/S.
    "parcial": levantamiento con excentricidad en una sola direccion, 2P / (3 b (lado/2 - e)).
    "sin_equilibrio": la resultante cae en el borde o fuera (e >= lado/2); sin presion.
    "biaxial": levantamiento con excentricidad en las dos; la presion es la lineal, menor que la real.
    """
    A = B * L
    Sx = L * B * B / 6.0      # flexion alrededor de Y (momento My) -> modulo con B
    Sy = B * L * L / 6.0
    lineal = P / A + abs(My) / Sx + abs(Mx) / Sy
    if P / A - abs(My) / Sx - abs(Mx) / Sy >= 0:
        return "total", lineal
    if Mx and My:
        return "biaxial", lineal
    momento, lado, ancho = (abs(My), B, L) if My else (abs(Mx), L, B)
    e = momento / P
    if e >= lado / 2.0:
        return "sin_equilibrio", None
    return "parcial", 2.0 * P / (3.0 * ancho * (lado / 2.0 - e))


def _presion(nombre, clausula, contacto, admisible):
    """Renglon de presion de contacto contra la admisible, segun la clase de contacto."""
    clase, presion = contacto
    if clase == "sin_equilibrio":
        ch = _incompleto(nombre, None, round(admisible, 6), "kN/m2", clausula, MOTIVO_SIN_EQUILIBRIO)
        ch["estado"] = "NO CUMPLE"
        return ch
    ch = _chk(nombre, presion, admisible, "kN/m2", clausula)
    # Si la lineal ya no cumple, la real tampoco: ese NO CUMPLE se mantiene.
    return _sin_conformidad(ch, MOTIVO_BIAXIAL if clase == "biaxial" else None)


def _entrada_invalida(e, motivo):
    ident = e.get("id", "zapata") if isinstance(e, dict) else "zapata"
    return {"id": ident,
            "chequeos": [_incompleto("Entrada", None, None, "", "CDCRD T4 4.4.1.5; ACI 318-19",
                                     "Entrada malformada: " + motivo)],
            "avisos": [], "fuente_fs": str(RUTA_FS),
            "resumen": {"estado": "INCOMPLETO", "cumple_todo": False, "ratio_maximo": None}}


def verificar(e):
    try:
        v = _leer(e)
    except EntradaInvalida as exc:
        return _entrada_invalida(e, str(exc))
    fs_estatico, fs_sismo, fuente_fs = _factores_seguridad()
    suelo, car = e["suelo"], e["cargas"]
    B, L, h, sadm = v["B"], v["L"], v["h"], v["sadm"]
    A = B * L
    Sx = L * B * B / 6.0      # flexion alrededor de Y (momento My) -> modulo con B
    Sy = B * L * L / 6.0
    W = A * h * v["gc"]       # peso propio de la zapata

    r = {"id": e.get("id", "zapata"),
         "geometria": {"B": B, "L": L, "h": h, "d": round(v["d"], 4), "d_X": round(v["d_X"], 4),
                       "d_Y": round(v["d_Y"], 4), "A": round(A, 3),
                       "peso_propio_kN": round(W, 1)},
         "chequeos": [], "avisos": [], "fuente_fs": fuente_fs}

    # --- 1. Excentricidad dentro del nucleo central: CDCRD 4.4.1.5 (c)
    P = v["P_serv"] + W
    Mx, My = v["Mx_serv"], v["My_serv"]
    ex, ey = My / P, Mx / P
    for eje, excentricidad, lado in (("X", ex, B), ("Y", ey, L)):
        ch = _chk("Excentricidad e" + eje.lower() + " (nucleo central)", abs(excentricidad), lado / 6.0,
                  "m", "CDCRD T4 4.4.1.5 (c)")
        r["chequeos"].append(_sin_conformidad(ch, _motivo_centro(v, eje, car)))

    # --- 2. Presion de contacto en servicio: CDCRD 4.4.1.5 / 4.4.5.6
    # La maxima es la de contacto (None si no hay equilibrio); la minima, la lineal: negativa
    # si hay levantamiento.
    contacto = _contacto(P, Mx, My, B, L)
    s_med = P / A
    s_min = P / A - abs(My) / Sx - abs(Mx) / Sy
    r["presion"] = {"media": round(s_med, 1),
                    "maxima": None if contacto[1] is None else round(contacto[1], 1),
                    "minima": round(s_min, 1), "unidad": "kN/m2"}
    if s_min < 0:
        r["avisos"].append("Presion minima negativa: hay levantamiento, redistribuir (CDCRD 4.4.1.5 c).")
    ch = _presion("Presion de contacto, servicio gravitatorio", "CDCRD T4 4.4.1.5", contacto, sadm)
    r["chequeos"].append(_sin_conformidad(ch, _motivo_centro(v, "XY", car)))

    # --- 2b. Presion con sismo: admisible elevada por la relacion de FS (CDCRD 4.3.2.7)
    if "P_serv_sismo" in v and v["P_serv_sismo"] + W <= 0:
        r["chequeos"].append(_incompleto("Presion de contacto, servicio con sismo", None, None, "kN/m2",
            "CDCRD T4 4.3.2.7; 4.4.1.5", "La traccion sismica supera el peso propio de la zapata: hay "
            "levantamiento y este modelo no cuenta otro peso que lo resista."))
    elif "P_serv_sismo" in v:
        Ps = v["P_serv_sismo"] + W
        contacto_s = _contacto(Ps, v["Mx_serv_sismo"], v["My_serv_sismo"], B, L)
        if contacto_s[0] != "total":
            r["avisos"].append("Presion minima negativa con sismo: hay levantamiento, redistribuir "
                               "(CDCRD 4.4.1.5 c).")
        sadm_s = sadm * (fs_estatico / fs_sismo)
        ch_s = _presion("Presion de contacto, servicio con sismo", "CDCRD T4 4.3.2.7; 4.4.1.5",
                        contacto_s, sadm_s)
        ch_s["fs_estatico"] = fs_estatico
        ch_s["fs_sismo_o_viento"] = fs_sismo
        # Lo que falla con la admisible elevada falla tambien sin elevarla: ese NO CUMPLE se mantiene.
        if suelo.get("sigma_adm_control") != "corte" and ch_s["estado"] == "CUMPLE":
            ch_s["estado"] = "INCOMPLETO"
            ch_s["motivo"] = ("No se ha confirmado que sigma_adm este controlado por falla por corte; "
                              "4.4.1.5 tambien exige revisar asentamientos. Interpretacion pendiente del ingeniero responsable.")
        r["chequeos"].append(_sin_conformidad(ch_s, _motivo_centro(v, "XY", car, "_sismo")))
    elif car.get("sismo_aplica") is False:
        r["avisos"].append("Sismo declarado no aplicable por el usuario; documentar fundamento de proyecto.")
    else:
        r["chequeos"].append(_incompleto("Presion de contacto, servicio con sismo", None, None,
            "kN/m2", "CDCRD T4 4.3.2.7; 4.4.1.5", "No se declararon cargas de servicio con sismo ni sismo_aplica=false."))

    bordes, sin_ubicar = _ubicacion(v)
    for eje, lado, c, momento in (("X", B, v["cx"], "My_serv"), ("Y", L, v["cy"], "Mx_serv")):
        if eje in bordes and not sin_ubicar:
            r["avisos"].append("La columna esta a %.2f m en %s del centro de la zapata: confirme que %s "
                               "incluye esa excentricidad." % ((lado - c) / 2.0, eje, momento))
    if v["capa"] is None:
        r["avisos"].append("No se declaro zapata.capa_inferior: cortante y flexion usan en las dos "
                           "direcciones el peralte de la capa de arriba, el menor.")
    if v["Mux"] or v["Muy"]:
        r["avisos"].append("Mux y Muy no se usan: cortante, punzonamiento y flexion se revisan solo con Pu centrada.")
    # --- 3 a 5. Resistencia con la carga ultima
    r["chequeos"] += _resistencia(v)

    # --- 6. Espesor minimo por longitud de desarrollo del arranque (regla SOP: 25 db)
    h_min = 25.0 * v["db_columna"]
    r["chequeos"].append(_incompleto("Espesor por longitud de desarrollo del arranque",
        round(h_min, 6), round(h, 6), "m", "SOP firma 3.4; ACI 318-19 25.4.3",
        "25 db es una regla preliminar del SOP; falta verificar ldh y detalles reales segun ACI."))

    estados = [c["estado"] for c in r["chequeos"]]
    ratios = [c["ratio"] for c in r["chequeos"] if c["ratio"] is not None]
    estado = "NO CUMPLE" if "NO CUMPLE" in estados else ("INCOMPLETO" if "INCOMPLETO" in estados else "CUMPLE")
    r["resumen"] = {"estado": estado, "cumple_todo": estado == "CUMPLE",
                    "ratio_maximo": max(ratios) if ratios else None}
    return r


_BARRAS = [("#4 (1/2\")", 129.0), ("#5 (5/8\")", 198.0), ("#6 (3/4\")", 285.0)]


def _armados(As_req_mm2, ancho_m):
    out = []
    for nom, a in _BARRAS:
        for sep in (0.10, 0.125, 0.15, 0.20, 0.25):
            prov = a * (ancho_m / sep)
            if prov >= As_req_mm2:
                out.append({"barra": nom, "separacion_m": sep,
                            "As_provisto_mm2": round(prov, 0)})
                break
    return out


def _test():
    e = {"id": "TEST", "zapata": {"B": 2.0, "L": 2.0, "h": 0.40, "recubrimiento": 0.075, "db": 0.016},
         "columna": {"cx": 0.40, "cy": 0.40, "posicion": "interior"},
         "materiales": {"fc": 21.0, "fy": 420.0},
         "suelo": {"sigma_adm": 200.0},
         "cargas": {"P_serv": 600.0, "Mx_serv": 0.0, "My_serv": 0.0, "Pu": 800.0}}
    r = verificar(e)
    d = r["geometria"]["d"]
    assert abs(d - 0.309) < 1e-3, d     # promedio de las dos capas
    b0 = 4 * (0.40 + d)
    ch = [c for c in r["chequeos"] if c["chequeo"] == "Punzonamiento"][0]
    assert abs(ch["detalle"]["b0_m"] - b0) < 1e-3
    vu = 800.0 - (800.0 / 4.0) * (0.40 + d) ** 2
    assert abs(ch["demanda"] - vu) < 0.05, (ch["demanda"], vu)
    s = [c for c in r["chequeos"] if c["chequeo"].startswith("Presion")][0]
    esperado = (600.0 + 4.0 * 0.40 * 23.536) / 4.0
    assert abs(s["demanda"] - esperado) < 0.05, (s["demanda"], esperado)

    # T4 4.4.1.5(c): justo fuera de B/6 hay excentricidad inadmisible.
    e_ex = deepcopy(e)
    peso = 4.0 * 0.40 * 23.536
    e_ex["cargas"]["My_serv"] = (600.0 + peso) * (2.0 / 6.0 + 0.0001)
    rx = verificar(e_ex)
    ex = next(c for c in rx["chequeos"] if c["chequeo"].startswith("Excentricidad ex"))
    assert ex["estado"] == "NO CUMPLE" and ex["ratio"] > 1.0, ex

    # ACI 318-19 22.6.5.3: alfa_s es 40 interior y 20 esquina.
    e_es = deepcopy(e)
    e_es["columna"]["posicion"] = "esquina"
    esquina = next(c for c in verificar(e_es)["chequeos"] if c["chequeo"] == "Punzonamiento")
    assert ch["detalle"]["alfa_s"] == 40 and esquina["detalle"]["alfa_s"] == 20
    # Con dos lados en vez de cuatro la capacidad en kN baja (ACI 318-19 22.6.4.1).
    assert esquina["capacidad"] < ch["capacidad"]

    # T4 4.3.2.7: sin sismo declarado no se da conformidad por omision.
    assert r["resumen"]["estado"] != "CUMPLE"
    assert any(c["estado"] == "INCOMPLETO" and "sismo" in c["chequeo"].lower()
               for c in r["chequeos"])
    # T4 4.3.2.7: el fallback conserva FS y anuncia ausencia de la capa maquina.
    fse, fss, origen = _factores_seguridad(Path(__file__).parent / "__fs_ausente__.json")
    assert (fse, fss) == (3.0, 2.5) and origen.startswith("FALLBACK")
    print("autotest OK: geometria, presion, nucleo, alfa_s y sismo no declarado")
    return 0


def main(argv):
    if "--test" in argv:
        return _test()
    if not argv:
        print(__doc__)
        return 1
    try:
        with open(argv[0], encoding="utf-8-sig") as fh:
            data = json.load(fh)
    except UnicodeDecodeError:
        print("El archivo no esta en UTF-8: guardelo con esa codificacion.")
        return 1
    casos = data if isinstance(data, list) else [data]
    res = [verificar(c) for c in casos]
    salida = None
    if "-o" in argv:
        salida = argv[argv.index("-o") + 1]
    txt = json.dumps(res[0] if len(res) == 1 else res, indent=1, ensure_ascii=False)
    if salida:
        with open(salida, "w", encoding="utf-8") as fh:
            fh.write(txt)
        print("escrito " + salida)
    else:
        print(txt)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
