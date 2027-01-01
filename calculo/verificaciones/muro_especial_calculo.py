# -*- coding: utf-8 -*-
"""Formulas de muros estructurales especiales: ACI 318-25 (SI) 18.10, por remision de CDCRD T5 5.15.7.1.

Solo numeros: sin lectura de archivos, sin textos y sin veredictos, para portarlo
a Rust con paridad. Unidades internas: N, mm, MPa; las razones son adimensionales.
Cada funcion cita articulo y pagina impresa de la edicion SI.

Dos coeficientes de la edicion SI no estan en unidades SI y aqui se corrigen:
  - Tabla 18.10.3.3.3 (p. 352): hn va en pies (capitulo 2, p. 21), tambien en la SI.
  - Ec. 11.5.4.4 (p. 184): la SI imprime 2(1 + Nu/(3.5 Ag)); el 2 es el coeficiente
    en psi. En MPa es 0.17, como en CDCRD T5 5.11.12.6.4 (p. 421).
La Ec. 18.10.6.2b (p. 356) sale impresa en las dos ediciones con un signo menos
entre 1/50 y (lw/b)(c/b). Aqui se usa el producto, como en ACI 318-19 y como lo
exige la deduccion de R18.10.6.2 (p. 356); ver `capacidad_deriva`.

La flexocompresion por franjas, las alas y phi de 21.2.2 estan en muro_especial_seccion.py.
`eje_neutro_por_equilibrio`, al final de este archivo, es la formula cerrada del muro
rectangular: el verificador ya no la usa y queda como contraste independiente de las franjas.
"""

import math

METROS_POR_PIE = 0.3048          # exacto
FC_MAX_CORTANTE = 85.0           # MPa, 18.10.4.1, p. 354
EPSILON_CU = 0.003               # 22.2.2.1, p. 438
ES_MPA = 200000.0                # 20.2.2.2, p. 411
BLOQUE = 0.85                    # 22.2.2.4.1, p. 438
TOLERANCIA = 1e-9                # relativa: solo absorbe el error de punto flotante
# Tabla 18.10.6.5(b), p. 363: (multiplo de db, tope en mm) en zona critica y fuera de ella.
TABLA_SEPARACION_BORDE = {420: ((6.0, 150.0), (8.0, 200.0)),
                          550: ((5.0, 150.0), (6.0, 150.0)),
                          690: ((4.0, 150.0), (6.0, 150.0))}


def no_mayor(a, b):
    """a <= b sin que el error de punto flotante de 0.45 m x 1000 cambie el resultado."""
    return a <= b + TOLERANCIA * max(abs(a), abs(b))


def raiz_fc(fc):
    """Raiz de f'c con el tope de 85 MPa de 18.10.4.1 (p. 354)."""
    return math.sqrt(min(fc, FC_MAX_CORTANTE))


def beta_1(fc):
    """Tabla 22.2.2.4.3, p. 439."""
    if fc <= 28.0:
        return 0.85
    if fc >= 55.0:
        return 0.65
    return 0.85 - 0.05 * (fc - 28.0) / 7.0


def grado(fy):
    """Fila de la Tabla 18.10.6.5(b) que corresponde a fy: la del grado igual o superior."""
    return 420 if no_mayor(fy, 420.0) else 550 if no_mayor(fy, 550.0) else 690


# --- 18.10.3: cortante de diseno -------------------------------------------------

def omega_v(hwcs_lw):
    """Sobrerresistencia a flexion, Tabla 18.10.3.3.3, p. 352. Interpola entre 1.0 y 1.5."""
    if hwcs_lw <= 1.0:
        return 1.0
    if hwcs_lw >= 2.0:
        return 1.5
    return 1.0 + 0.5 * (hwcs_lw - 1.0)


def hn_en_pies(hn_m):
    return hn_m / METROS_POR_PIE


def omega_dinamico(hwcs_lw, hn_m):
    """Amplificacion dinamica, Tabla 18.10.3.3.3, p. 352: 0.8 + 0.09 hn^(1/3) >= 1.0, hn en pies."""
    if hwcs_lw < 2.0:
        return 1.0
    return max(1.0, 0.8 + 0.09 * hn_en_pies(hn_m) ** (1.0 / 3.0))


def cortante_diseno(vu_no_sismico, vu_eh, factor):
    """18.10.3.3.2, p. 352: solo se amplifica la parte sismica horizontal. El sismo es reversible."""
    return abs(vu_no_sismico) + factor * abs(vu_eh)


# --- 18.10.4: resistencia al cortante ---------------------------------------------

def alfa_c(hw_lw):
    """18.10.4.1, p. 354: 0.25 hasta hw/lw = 1.5, 0.17 desde 2.0, lineal entre ambos."""
    if hw_lw <= 1.5:
        return 0.25
    if hw_lw >= 2.0:
        return 0.17
    return 0.25 - 0.08 * (hw_lw - 1.5) / 0.5


def alfa_c_traccion(nu, ag):
    """Ec. 11.5.4.4, p. 184, con el coeficiente en MPa (0.17). nu en N, negativo en traccion."""
    return max(0.0, 0.17 * (1.0 + nu / (3.5 * ag)))


def resistencia_nominal(alfa, lam, fc, rho_t, fyt, acv):
    """Ec. 18.10.4.1, p. 354, en N."""
    return (alfa * lam * raiz_fc(fc) + rho_t * fyt) * acv


def tope_resistencia(coeficiente, fc, area, alfa_sh=1.0):
    """18.10.4.4, p. 354: 0.66 para el conjunto y 0.83 para un segmento. alfa_sh = 1.0 se permite."""
    return alfa_sh * coeficiente * raiz_fc(fc) * area


def esfuerzo_cortante(coeficiente, lam, fc, acv):
    """Umbrales de la forma coeficiente x lambda x raiz(f'c) x Acv, en N."""
    return coeficiente * lam * raiz_fc(fc) * acv


def phis_cortante(omega_v_usado, usa_omega_0, vn_menor_que_v_de_mn):
    """(phi exigente, phi favorable) para cortante.

    ACI 318-25 21.2.4.1 (p. 435): 0.60 si Vn es menor que el cortante asociado a Mn, salvo en
    muros con omega_v >= 1.5 o con omega_v x omega_din = omega_0. CDCRD T5 5.5.5.1 (p. 345) da el
    mismo 0.60 sin esa salvedad. Si el dato no se conoce (None) no se supone a favor.
    """
    if vn_menor_que_v_de_mn is False:
        return 0.75, 0.75
    excepcion = usa_omega_0 or (omega_v_usado is not None and omega_v_usado >= 1.5)
    favorable = 0.75 if (excepcion or vn_menor_que_v_de_mn is None) else 0.60
    return 0.60, favorable


# --- 18.10.2: refuerzo distribuido ------------------------------------------------

def rho_t_minima(ve, lam, fc, acv, alfa, phi, coeficiente_11_6, db_mm, fy):
    """18.10.2.1, p. 347: 0.0025, reducible a la Tabla 11.6.1 (p. 185) con cortante bajo.

    coeficiente_11_6 es 0.5 en ACI 318-25 11.6.1 y 0.042 en CDCRD T5 5.11.13.1 (p. 422).
    """
    bajo = no_mayor(ve, esfuerzo_cortante(0.083, lam, fc, acv)) and \
        no_mayor(ve, esfuerzo_cortante(coeficiente_11_6 * phi * alfa, lam, fc, acv))
    if bajo and no_mayor(db_mm, 16.0) and fy >= 420.0:
        return 0.0020
    return 0.0025


def rho_extremo_minima(fc, fy):
    """18.10.2.4(a), p. 350: cuantia longitudinal en 0.15 lw desde cada extremo."""
    return 0.5 * math.sqrt(fc) / fy


# --- 18.10.6: elementos de borde --------------------------------------------------

def deriva_de_diseno(delta_u, hwcs):
    """delta_u / hwcs con el piso de 0.005 de 18.10.6.2(a), p. 356."""
    return max(delta_u / hwcs, 0.005)


def limite_por_desplazamiento(lw, c):
    """Lado derecho de la Ec. 18.10.6.2a, p. 356."""
    return lw / (600.0 * c)


def ancho_minimo_por_estabilidad(c, lw):
    """18.10.6.2(b)(ii), p. 356: b >= raiz(c lw / 40)."""
    return math.sqrt(c * lw / 40.0)


def capacidad_deriva(lw, b, c, ve, fc, acv):
    """Ec. 18.10.6.2b, p. 356, con el piso de 0.015.

    Forma usada: (1/100)(4 - (1/50)(lw/b)(c/b) - Ve/(0.66 raiz(f'c) Acv)).
    """
    valor = (4.0 - (lw / b) * (c / b) / 50.0 - ve / (0.66 * raiz_fc(fc) * acv)) / 100.0
    return max(valor, 0.015)


def esfuerzo_fibra_extrema(pu, mu, lw, bw):
    """18.10.6.3, p. 357: seccion bruta y respuesta lineal. pu en N (compresion +), mu en N mm."""
    return pu / (lw * bw) + 6.0 * abs(mu) / (bw * lw * lw)


def longitud_borde_minima(c, lw):
    """18.10.6.4(a), p. 357: el mayor de c - 0.1 lw y c/2."""
    return max(c - 0.1 * lw, c / 2.0)


def altura_confinada_minima(lw, mu, vu):
    """18.10.6.2(b)(i), p. 356: el mayor de lw y Mu/(4 Vu). mu en N mm, vu en N."""
    return max(lw, abs(mu) / (4.0 * abs(vu)))


def separacion_so(hx):
    """Ec. 18.7.5.3, p. 338: 100 + (350 - hx)/3, entre 100 y 150 mm."""
    return min(150.0, max(100.0, 100.0 + (350.0 - hx) / 3.0))


def separacion_tabla_borde(fy, db, zona_critica):
    """Tabla 18.10.6.5(b), p. 363. db es la barra longitudinal principal mas delgada, en mm."""
    multiplo, tope = TABLA_SEPARACION_BORDE[grado(fy)][0 if zona_critica else 1]
    return min(multiplo * db, tope)


def separacion_maxima_borde_especial(dimension_menor, db, fy, hx):
    """18.10.6.4(e), p. 357: 18.7.5.3 con un tercio de la dimension menor, y la Tabla 18.10.6.5(b)."""
    limites = [dimension_menor / 3.0, separacion_so(hx), separacion_tabla_borde(fy, db, True)]
    if grado(fy) == 420:
        limites.append(6.0 * db)       # 18.7.5.3(b), p. 338
    elif grado(fy) == 550:
        limites.append(5.0 * db)       # 18.7.5.3(c), p. 338
    return min(limites)


def hx_maximo_borde_especial(b):
    """18.10.6.4(f), p. 357: el menor de 350 mm y (2/3) b."""
    return min(350.0, 2.0 * b / 3.0)


def confinamiento_requerido(ag, ach, fc, fyt):
    """Tabla 18.10.6.4(g), p. 358: Ash/(s bc) para estribos rectilineos, el mayor de (a) y (b)."""
    return max(0.3 * (ag / ach - 1.0), 0.09) * fc / fyt


def rho_borde_limite(fy):
    """18.10.6.5(b), p. 363: cuantia de borde sobre la que hacen falta estribos."""
    return 2.8 / fy


# --- Eje neutro por equilibrio (22.2, p. 438) --------------------------------------

def _acero(x, c, fy, a, fc):
    """Tension de una barra a x de la fibra comprimida, con compresion positiva.

    Dentro del bloque se descuenta el hormigon que la barra desplaza.
    """
    tension = max(-fy, min(fy, ES_MPA * EPSILON_CU * (c - x) / c))
    return tension - (BLOQUE * fc if x < a else 0.0)


def _alma(c, lw, fy, a, fc):
    """Integral de la tension del acero distribuido en todo lw, por unidad de area por longitud."""
    k = ES_MPA * EPSILON_CU / c
    x1 = min(lw, max(0.0, c - fy / k))        # hasta aqui fluye en compresion
    x2 = min(lw, max(0.0, c + fy / k))        # desde aqui fluye en traccion
    elastico = k * (c * (x2 - x1) - (x2 * x2 - x1 * x1) / 2.0)
    return fy * x1 + elastico - fy * (lw - x2) - BLOQUE * fc * min(a, lw)


def axial_para_c(c, lw, bw, fc, fy, rho_l, as_extremo, d_extremo):
    """Axial (N, compresion +) en equilibrio con eje neutro c y deformacion ultima 0.003."""
    a = min(beta_1(fc) * c, lw)
    hormigon = BLOQUE * fc * bw * a
    extremos = as_extremo * (_acero(d_extremo, c, fy, a, fc) + _acero(lw - d_extremo, c, fy, a, fc))
    return hormigon + extremos + rho_l * bw * _alma(c, lw, fy, a, fc)


def eje_neutro_por_equilibrio(pu, lw, bw, fc, fy, rho_l, as_extremo, d_extremo):
    """c (mm) con que la seccion rectangular equilibra pu a resistencia nominal; None si no cabe.

    Acero distribuido rho_l en todo lw mas as_extremo (mm2) concentrado a d_extremo de cada
    extremo. Acero elastoplastico con fy; hormigon con el bloque de 22.2.2.4.
    """
    def residuo(c):
        return axial_para_c(c, lw, bw, fc, fy, rho_l, as_extremo, d_extremo) - pu

    bajo, alto = lw * 1e-6, lw
    if residuo(bajo) > 0.0 or residuo(alto) < 0.0:
        return None
    for _ in range(200):
        medio = (bajo + alto) / 2.0
        if residuo(medio) < 0.0:
            bajo = medio
        else:
            alto = medio
    return (bajo + alto) / 2.0
