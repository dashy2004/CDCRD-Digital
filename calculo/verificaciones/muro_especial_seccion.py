# -*- coding: utf-8 -*-
"""Flexocompresion por franjas de un muro hecho de rectangulos: alma y alas (ACI 318-25 SI 22.2, 22.4 y 18.10.5).

Solo numeros, como muro_especial_calculo: sin lectura, sin textos y sin veredictos, para portarlo
a Rust con paridad. Unidades: N, mm, MPa. Compresion positiva.

La seccion se describe a lo largo de lw, con x = 0 en el extremo 1 y x = lw en el extremo 2:
  piezas  tupla de (x0, x1, ancho, rho): el alma de 0 a lw y el vuelo efectivo de cada ala en su
          espesor. rho es la cuantia vertical repartida en la pieza.
  barras  tupla de (x, As): acero concentrado, ademas del repartido.
El sentido 1 comprime el extremo 1; el sentido 2 se resuelve sobre la seccion espejada.

Cada pieza se corta en franjas. En cada franja la fuerza del hormigon (bloque de 0.85 f'c hasta
a = beta1 c, 22.2.2.4.1, p. 438) y la del acero repartido (elastoplastico, 20.2.2.1, p. 411) se
integran exactas; el brazo del acero es el centro de la franja. Por eso el axial no depende del
numero de franjas y el momento converge al refinarlas.

El momento se toma respecto al centroide de la seccion bruta con los anchos efectivos.
"""

import math
from functools import lru_cache

import muro_especial_calculo as mc

FRANJAS = 240                    # franjas en lw; las alas llevan las que les tocan por su espesor
PHI_TRACCION = 0.90              # Tabla 21.2.2 (e) y (f), p. 432
PHI_COMPRESION = 0.65            # Tabla 21.2.2 (b), p. 432: refuerzo transversal que no es espiral
FY_MAX_PO = 550.0                # 22.4.2.1, p. 440
FRACCION_PN_MAX = 0.80           # Tabla 22.4.2.1 (a), p. 440
PUNTOS_BARRIDO = 72              # valores de c con que se acota cada raiz de phi Pn = Pu


# --- 18.10.5.2 y 18.10.4.4: alas ---------------------------------------------------

def vuelo_efectivo(vuelo, media_distancia_al_alma_vecina, altura_sobre_la_seccion):
    """18.10.5.2, p. 355: desde la cara del alma, el menor de media distancia al alma vecina y 25 % de la
    altura del muro sobre la seccion; nunca mas que el vuelo que existe. Sin alma vecina, pase None."""
    limites = [vuelo, 0.25 * altura_sobre_la_seccion]
    if media_distancia_al_alma_vecina is not None:
        limites.append(media_distancia_al_alma_vecina)
    return max(0.0, min(limites))


def alfa_sh(bw, bcf, tcf, acx):
    """Ec. 18.10.4.4, p. 354: 0.7 (1 + (bw + bcf) tcf / Acx)^2, entre 1.0 y 1.2.

    bcf es el vuelo efectivo total del ala comprimida y tcf su espesor (capitulo 2, p. 17 y 26).
    """
    return max(1.0, min(1.2, 0.7 * (1.0 + (bw + bcf) * tcf / acx) ** 2))


# --- Geometria ---------------------------------------------------------------------

def piezas(lw, bw, rho_alma, ala_1=None, ala_2=None):
    """Piezas de la seccion. Cada ala es (espesor, vuelo efectivo total, rho) o None."""
    lista = [(0.0, lw, bw, rho_alma)]
    if ala_1 is not None and ala_1[0] > 0.0 and ala_1[1] > 0.0:
        lista.append((0.0, ala_1[0], ala_1[1], ala_1[2]))
    if ala_2 is not None and ala_2[0] > 0.0 and ala_2[1] > 0.0:
        lista.append((lw - ala_2[0], lw, ala_2[1], ala_2[2]))
    return tuple(lista)


def espejo(lw, lista_piezas, barras):
    """La misma seccion vista desde el extremo 2."""
    return (tuple((lw - x1, lw - x0, ancho, rho) for x0, x1, ancho, rho in lista_piezas),
            tuple((lw - x, area) for x, area in barras))


def propiedades(lista_piezas):
    """(area, centroide desde x = 0, inercia centroidal) de la seccion bruta."""
    area = sum((x1 - x0) * ancho for x0, x1, ancho, _ in lista_piezas)
    xg = sum((x1 - x0) * ancho * (x0 + x1) / 2.0 for x0, x1, ancho, _ in lista_piezas) / area
    inercia = sum(ancho * (x1 - x0) ** 3 / 12.0 + (x1 - x0) * ancho * ((x0 + x1) / 2.0 - xg) ** 2
                  for x0, x1, ancho, _ in lista_piezas)
    return area, xg, inercia


def acero_total(lista_piezas, barras):
    return sum((x1 - x0) * ancho * rho for x0, x1, ancho, rho in lista_piezas) + sum(a for _, a in barras)


def ancho_medio(lista_piezas, profundidad):
    """Ancho medio de la seccion entre x = 0 y `profundidad`: el b representativo de R18.10.6.2, p. 356-357."""
    area = sum(max(0.0, min(x1, profundidad) - x0) * ancho for x0, x1, ancho, _ in lista_piezas)
    return area / profundidad


def ancho_minimo(lista_piezas, profundidad):
    """Menor ancho total de la seccion entre x = 0 y `profundidad`."""
    cortes = sorted({0.0, profundidad} | {x for p in lista_piezas for x in p[:2] if 0.0 < x < profundidad})
    return min(sum(ancho for x0, x1, ancho, _ in lista_piezas if x0 <= (a + b) / 2.0 < x1)
               for a, b in zip(cortes, cortes[1:]))


def esfuerzos_extremos(pu, mu, lista_piezas, lw):
    """18.10.6.3, p. 357: (extremo 1, extremo 2) con la seccion bruta de anchos efectivos y respuesta lineal.

    mu comprime el extremo 1 si es positivo. pu en N, mu en N mm.
    """
    area, xg, inercia = propiedades(lista_piezas)
    return pu / area + mu * xg / inercia, pu / area - mu * (lw - xg) / inercia


def cortar(lista_piezas, lw, franjas=FRANJAS):
    """Franjas (x0, x1, ancho, rho) de todas las piezas, de ancho lw/franjas o menos."""
    paso = lw / franjas
    lista = []
    for x0, x1, ancho, rho in lista_piezas:
        n = max(1, int(math.ceil((x1 - x0) / paso - 1e-9)))
        dx = (x1 - x0) / n
        lista.extend((x0 + i * dx, x0 + (i + 1) * dx, ancho, rho) for i in range(n))
    return tuple(lista)


# --- 22.2: fuerzas de la seccion para un eje neutro dado --------------------------------

def _primitiva_acero(x, c, fy):
    """Integral de la tension del acero repartido (compresion +) desde el punto en que deja de fluir en compresion."""
    k = mc.ES_MPA * mc.EPSILON_CU / c
    xa, xb = c - fy / k, c + fy / k
    if x <= xa:
        return fy * (x - xa)
    if x <= xb:
        return k * (c * (x - xa) - (x * x - xa * xa) / 2.0)
    return -fy * (x - xb)


def fuerzas(c, franjas, barras, fc, fy, xg, largo):
    """(axial, momento respecto a xg) con la fibra x = 0 a 0.003 y el eje neutro en c. N y N mm."""
    a = min(mc.beta_1(fc) * c, largo)
    axial = momento = 0.0
    for x0, x1, ancho, rho in franjas:
        cubierto = min(x1, a) - x0
        if cubierto > 0.0:
            hormigon = mc.BLOQUE * fc * ancho * (1.0 - rho) * cubierto      # sin el que desplaza el acero
            axial += hormigon
            momento += hormigon * (xg - x0 - cubierto / 2.0)
        if rho > 0.0:
            acero = rho * ancho * (_primitiva_acero(x1, c, fy) - _primitiva_acero(x0, c, fy))
            axial += acero
            momento += acero * (xg - (x0 + x1) / 2.0)
    for x, area in barras:
        barra = area * mc._acero(x, c, fy, a, fc)
        axial += barra
        momento += barra * (xg - x)
    return axial, momento


def deformacion_traccion(c, dt):
    """Deformacion neta del acero extremo en traccion, a dt de la fibra comprimida (Fig. R21.2.2a, p. 432)."""
    return mc.EPSILON_CU * (dt - c) / c


# --- 21.2.2: phi -------------------------------------------------------------------

def phi_aci(et, ety):
    """Tabla 21.2.2, p. 432, columna de refuerzo transversal que no es espiral: 0.65 + 0.25 (et - ety)/0.003."""
    return max(PHI_COMPRESION, min(PHI_TRACCION, PHI_COMPRESION + 0.25 * (et - ety) / 0.003))


def phi_codigo(et, ety):
    """CDCRD T5, Tabla 21 (p. 343), tal como esta impresa: en la transicion 0.75 + 0.15 (et - ety)/0.003."""
    if et <= ety:
        return PHI_COMPRESION
    return min(PHI_TRACCION, 0.75 + 0.15 * (et - ety) / 0.003)


def tope_phi_por_axial(pn, pn_bal, fc, ag):
    """21.2.2.3, p. 433: entre 0.1 f'c Ag y Pn,bal, phi no pasa de la recta de 0.90 a 0.65. Fuera, 0.90."""
    inicio = 0.1 * fc * ag
    if pn_bal <= inicio or not inicio <= pn <= pn_bal:
        return PHI_TRACCION
    return PHI_TRACCION - (PHI_TRACCION - PHI_COMPRESION) * (pn - inicio) / (pn_bal - inicio)


def phi_en(c, pn, seccion, lectura):
    """phi de la lectura `aci` (Tabla 21.2.2 y 21.2.2.3) o `codigo` (Tabla 21 del CDCRD T5)."""
    et = deformacion_traccion(c, seccion["dt"])
    ety = seccion["fy"] / mc.ES_MPA                                     # 21.2.2.1, p. 433
    if lectura == "codigo":
        return phi_codigo(et, ety)
    return min(phi_aci(et, ety), tope_phi_por_axial(pn, seccion["pn_bal"], seccion["fc"], seccion["ag"]))


# --- Seccion lista para resolver ------------------------------------------------------

def seccion(lista_piezas, barras, fc, fy, lw, dt, franjas=FRANJAS):
    """Datos de un sentido: la fibra comprimida es x = 0. dt es la distancia al acero extremo en traccion."""
    ag, xg, _ = propiedades(lista_piezas)
    sec = {"franjas": cortar(lista_piezas, lw, franjas), "barras": tuple(barras), "fc": fc, "fy": fy, "lw": lw,
           "dt": dt, "ag": ag, "xg": xg}
    c_bal = mc.EPSILON_CU * dt / (mc.EPSILON_CU + fy / mc.ES_MPA)
    sec["pn_bal"] = evaluar(c_bal, sec)[0]
    return sec


def evaluar(c, sec):
    return fuerzas(c, sec["franjas"], sec["barras"], sec["fc"], sec["fy"], sec["xg"], sec["lw"])


def axial_maximo(lista_piezas, barras, fc, fy):
    """(Po, Pn,max) de 22.4.2.1 y Ec. 22.4.2.2, p. 440-441, con estribos: 0.80 Po y fy hasta 550 MPa."""
    ag, ast = propiedades(lista_piezas)[0], acero_total(lista_piezas, barras)
    po = mc.BLOQUE * fc * (ag - ast) + min(fy, FY_MAX_PO) * ast
    return po, FRACCION_PN_MAX * po


def traccion_maxima(lista_piezas, barras, fy):
    """Ec. 22.4.3.1, p. 441: Pnt,max = fy Ast, en N y positivo."""
    return fy * acero_total(lista_piezas, barras)


def _biseccion(residuo, bajo, alto, pasos=80):
    for _ in range(pasos):
        medio = (bajo + alto) / 2.0
        if residuo(medio) < 0.0:
            bajo = medio
        else:
            alto = medio
    return (bajo + alto) / 2.0


def nominal(pn, sec):
    """Punto nominal con axial pn: {c, Mn, et} o None si pn no cabe en la seccion.

    Es el c de 18.10.6.2 (p. 356): el del axial mayorado con la resistencia nominal a momento.
    """
    bajo, alto = sec["lw"] * 1e-6, sec["lw"] * 1e3
    if evaluar(bajo, sec)[0] > pn or evaluar(alto, sec)[0] < pn:
        return None
    c = _biseccion(lambda x: evaluar(x, sec)[0] - pn, bajo, alto, 90)     # a los 70 pasos ya no cambia el ultimo bit
    return {"c": c, "Mn": evaluar(c, sec)[1], "et": deformacion_traccion(c, sec["dt"])}


def de_diseno(pu, sec, lectura):
    """Punto del diagrama de diseno con phi Pn = pu: {c, Pn, Mn, phi, phiMn, et}, o None si pu no cabe.

    phi Pn no siempre crece con c en la transicion (R21.2.2, p. 432): se buscan todas las raices
    y se devuelve la de menor phi Mn.
    """
    def residuo(c):
        pn = evaluar(c, sec)[0]
        return phi_en(c, pn, sec, lectura) * pn - pu

    bajo, alto = sec["lw"] * 1e-4, sec["lw"] * 50.0
    razon = (alto / bajo) ** (1.0 / (PUNTOS_BARRIDO - 1))
    puntos = [bajo * razon ** i for i in range(PUNTOS_BARRIDO)]
    valores = [residuo(c) for c in puntos]
    mejor = None
    for (c0, r0), (c1, r1) in zip(zip(puntos, valores), zip(puntos[1:], valores[1:])):
        if (r0 < 0.0) == (r1 < 0.0):
            continue
        c = _biseccion(residuo if r0 < 0.0 else (lambda x: -residuo(x)), c0, c1, 60)
        pn, mn = evaluar(c, sec)
        phi = phi_en(c, pn, sec, lectura)
        if mejor is None or phi * mn < mejor["phiMn"]:
            mejor = {"c": c, "Pn": pn, "Mn": mn, "phi": phi, "phiMn": phi * mn,
                     "et": deformacion_traccion(c, sec["dt"])}
    return mejor


@lru_cache(maxsize=256)
def _seccion_en_cache(lista_piezas, barras, fc, fy, lw, dt, franjas):
    return seccion(lista_piezas, barras, fc, fy, lw, dt, franjas)


@lru_cache(maxsize=8192)
def _resolver_axial(lista_piezas, barras, fc, fy, lw, dt, pu, franjas):
    sec = _seccion_en_cache(lista_piezas, barras, fc, fy, lw, dt, franjas)
    return {"pu": pu, "nominal": nominal(pu, sec), "aci": de_diseno(pu, sec, "aci"),
            "codigo": de_diseno(pu, sec, "codigo")}


def resolver(lista_piezas, barras, fc, fy, lw, dt, axiales, franjas=FRANJAS):
    """Resuelve un sentido para cada axial de `axiales` (N). Devuelve una tupla de diccionarios con
    el punto nominal y el de diseno en las dos lecturas de phi. Pura: cada axial se guarda en cache."""
    return tuple(_resolver_axial(lista_piezas, barras, fc, fy, lw, dt, pu, franjas) for pu in axiales)


# --- 21.2.4.1: factor del sismo con que la seccion llega a Mn -------------------------

LAMBDA_PUNTOS = 96               # valores de c con que se busca el primer cruce con la curva nominal


def lambda_axial_fijo(mn, m_g, m_e):
    """Factor del momento sismico con que M_g + lambda M_E llega a Mn, con el axial de la combinacion fijo.

    Todo en el sentido del sismo: m_e > 0 y mn y m_g con ese signo. Es la lectura de 21.2.4.1 (p. 435):
    Mn se calcula con el axial mayorado de la combinacion.
    """
    return (mn - m_g) / m_e


@lru_cache(maxsize=4096)
def lambda_axial_creciente(lista_piezas, barras, fc, fy, lw, dt, c_inicial, p_g, p_e, m_g, m_e, franjas=FRANJAS):
    """Contraste, no de norma: el axial crece con el sismo, P = p_g + lambda p_e y M = m_g + lambda m_e.

    Devuelve la primera lambda >= 1 en que ese punto toca la curva nominal del sentido, recorriendo la curva
    desde el eje neutro de la combinacion (c_inicial, donde lambda = 1) hacia donde lambda crece; None si la
    combinacion ya esta fuera de la curva o si no hay cruce. Con p_e = 0 no se usa: vale lambda_axial_fijo.
    """
    sec = _seccion_en_cache(lista_piezas, barras, fc, fy, lw, dt, franjas)

    def exceso(c):                                  # >= 0 mientras el punto de la recta queda dentro de la curva
        axial, momento = evaluar(c, sec)
        return momento - (m_g + (axial - p_g) / p_e * m_e)

    if exceso(c_inicial) < -1e-9 * abs(m_e):
        return None
    limite = lw * 1e3 if p_e > 0.0 else lw * 1e-6   # el axial crece con c
    razon = (limite / c_inicial) ** (1.0 / (LAMBDA_PUNTOS - 1))
    anterior = c_inicial
    for i in range(1, LAMBDA_PUNTOS):
        c = c_inicial * razon ** i
        if exceso(c) < 0.0:
            raiz = _biseccion(lambda x: -exceso(x), anterior, c, 60)
            return (evaluar(raiz, sec)[0] - p_g) / p_e
        anterior = c
    return None
