"""Perdidas diferidas de una viga postensada con losa, en el centro de la luz: metodos aproximado y refinado.

Formulas del borrador 2023 de la Unidad II del MOPC: Art. 233 (fluencia y retraccion, ec. 98 a 103) y
326 a 329 (perdidas, ec. 215 a 228). Fuerzas en kN, longitudes en m, tensiones en MPa; V/S en mm.
No cubre: otras secciones, tesado por orden, cuna, ni temperatura.
"""
from __future__ import annotations

import math

import cables
from nucleo import num

RELAJACION_MPA = 8.0            # por periodo, baja relajacion (Art. 329 b) 3)
FCI_LOSA = 0.80                 # f'ci de la losa sobre su f'c cuando no se conoce la edad (Art. 233 b)
CURADO_LOSA_DIAS = 7.0
RETRACCION_BASE = 0.48e-3       # ec. 103


def ktd(t: float, fci: float) -> float:
    return t / (61 - 0.58 * fci + t)


def ks(vs: float) -> float:
    return max(1.0, 1.45 - 0.0051 * vs)


def psi(t: float, ti: float, fci: float, h: float, vs: float) -> float:
    """Coeficiente de fluencia, ec. 98 a 102; t = dias desde que se carga en ti."""
    return 1.9 * ks(vs) * (1.56 - 0.008 * h) * 35 / (7 + fci) * ktd(t, fci) * ti ** -0.118


def retraccion(t: float, fci: float, h: float, vs: float) -> float:
    """Deformacion de retraccion, ec. 103; t = dias desde el fin del curado."""
    return ks(vs) * (2.0 - 0.014 * h) * 35 / (7 + fci) * ktd(t, fci) * RETRACCION_BASE


def perimetro_viga(v: dict) -> float:
    """Contorno expuesto de la viga I sola."""
    canto, ala, alma, bulbo = v["canto"], v["ancho_ala"], v["alma"], v["ancho_bulbo"]
    tf, tb, cs, ci = v["espesor_ala"], v["espesor_bulbo"], v["cartela_superior"], v["cartela_inferior"]
    return (ala + bulbo + 2 * (tf + tb + canto - tf - tb - cs - ci)
            + 2 * math.hypot((ala - alma) / 2, cs) + 2 * math.hypot((bulbo - alma) / 2, ci))


def aproximado(fpi: float, aps: float, area: float, fci: float, h: float) -> float:
    """Ec. 215 a 217. Esta escrita para miembros pretensados estandar: aqui da el orden de magnitud."""
    gh, gst = 1.7 - 0.01 * h, 35 / (7 + fci)
    return 10 * fpi * aps / area * gh * gst + 83 * gh * gst + 16


class Viga:
    """Una viga (interior o exterior) lista para perder pretensado. `res` es una Resistencia ya preparada."""

    def __init__(self, res, tipo: str):
        self.tipo, ts_ = tipo, res.tendones[tipo]
        self.luz, self.h_viga, self.ts = res.luz, res.h_viga, res.ts
        self.area, self.inercia, self.yb = res.props["area"], res.props["inercia"], res.props["yb"]
        self.ancho = res.ancho_tributario(tipo)
        self.yk, self.ik = res.inercia_compuesta(self.ancho)
        self.area_k = self.area + res.ec_losa / res.ec_viga * self.ancho * self.ts
        self.ec, self.ecd = res.ec_viga / 1000, res.ec_losa / 1000                    # MPa
        self.ep = res.ep
        self.aps = sum(t["area"] for t in ts_)
        k = cables.acortamiento(ts_, self.luz / 2, self.luz, res.props, res.ep * 1000 / res.ec_viga)
        self.p_friccion = sum(cables.friccion(t, self.luz / 2, self.luz) for t in ts_)
        self.p = self.p_friccion / (1 + k)
        self.yc = cables.centro(ts_, self.luz / 2, self.luz)
        self.e = self.yb - self.yc
        self.w = res.permanentes(tipo)
        self.vs = 1000 * self.area / perimetro_viga(res.viga)
        self.vs_losa = 1000 * self.ts                                       # seca solo por arriba

    def momento(self, *partes: str) -> float:
        return sum(self.w[x] for x in partes) * self.luz ** 2 / 8

    def retraccion_losa(self, n: float, y: float) -> float:
        """Tension (MPa, traccion +) a la altura y por la fuerza n (MN) que la losa, al retraer, pasa a la compuesta.

        Es una compresion aplicada en el centro de la losa: comprime arriba y tracciona el fondo.
        """
        ed = self.h_viga + self.ts / 2 - self.yk
        return -n / self.area_k - n * ed * (y - self.yk) / self.ik

    def cambio(self, id_: float, df: float, y: float) -> float:
        """Cambio de tension (MPa, traccion +) a la altura y al perder id_ en la viga sola y df en la compuesta."""
        return (id_ * self.aps * (1 / self.area + self.e * (self.yb - y) / self.inercia)
                + df * self.aps * (1 / self.area_k + (self.yk - self.yc) * (self.yk - y) / self.ik))


def refinado(v: Viga, fci: float, fc_losa: float, k_e: float, h: float, ti: float, td: float, tf: float) -> dict:
    """Ec. 218 a 228. Sumandos en MPa; `literal` es el total leyendo el Art. 329 e) al pie de la letra."""
    eci = k_e * math.sqrt(fci)
    p_fi, p_di, p_fd = (psi(tf - ti, ti, fci, h, v.vs), psi(td - ti, ti, fci, h, v.vs),
                        psi(tf - td, td, fci, h, v.vs))
    n, a, i, e, aps = v.ep / eci, v.area, v.inercia, v.e, v.aps
    epc, ed = v.yk - v.yc, v.h_viga + v.ts / 2 - v.yk
    kid = 1 / (1 + n * aps / a * (1 + a * e * e / i) * (1 + 0.7 * p_fi))
    kdf = 1 / (1 + n * aps / v.area_k * (1 + v.area_k * epc ** 2 / v.ik) * (1 + 0.7 * p_fi))
    fcgp = (v.p * (1 / a + e * e / i) - v.momento("viga") * e / i) / 1000
    e_total, e_id = retraccion(tf - ti, fci, h, v.vs), retraccion(td - ti, fci, h, v.vs)
    sr, cr = e_id * v.ep * kid, n * fcgp * p_di * kid
    perdida_id = sr + cr + RELAJACION_MPA
    dfcd = -(v.momento("losa") * e / i + v.momento("resto", "dw") * epc / v.ik) / 1000
    dfcd_id = -perdida_id * aps * (1 / a + e * e / i)
    sd = (e_total - e_id) * v.ep * kdf
    cd1 = n * fcgp * (p_fi - p_di) * kdf
    fcli = FCI_LOSA * fc_losa
    pd = psi(tf - td, CURADO_LOSA_DIAS, fcli, h, v.vs_losa)
    n_losa = retraccion(tf - td, fcli, h, v.vs_losa) * v.ancho * v.ts * v.ecd / (1 + 0.7 * pd)   # MN
    dfcdf = n_losa * (1 / v.area_k - epc * ed / v.ik)
    ss = v.ep / v.ec * dfcdf * kdf * (1 + 0.7 * p_fd)
    cd2 = v.ep / v.ec * (dfcd + dfcd_id) * p_fd * kdf
    cd2_sin = v.ep / v.ec * dfcd * p_fd * kdf
    df = sd + cd1 + cd2 + RELAJACION_MPA + ss                                    # ss negativa: ganancia
    df_sin = sd + cd1 + cd2_sin + RELAJACION_MPA + ss
    return dict(kid=kid, kdf=kdf, fcgp=fcgp, psi_fi=p_fi, psi_di=p_di, psi_fd=p_fd, sr=sr, cr=cr, r1=RELAJACION_MPA,
                id=perdida_id, sd=sd, cd=cd1 + cd2, r2=RELAJACION_MPA, ss=ss, df=df, total=perdida_id + df,
                n_losa=n_losa, literal=df_sin)


def texto_supuestos(s: dict) -> str:
    return ("humedad %s %%; tesado a los %s días, losa a los %s y final a los %s; E = %s·√f'c"
            % (num(s["humedad_pct"], 0), num(s["t_tesado_dias"], 0), num(s["t_losa_dias"], 0),
               num(s["t_final_dias"], 0), num(s["k_e"], 0)))
