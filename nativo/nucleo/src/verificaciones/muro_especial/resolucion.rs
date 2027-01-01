//! Puntos del diagrama de interacción de un sentido: el nominal y el de diseño con cada
//! lectura de phi (ACI 318-25 SI 18.10.6.2, 21.2.2 y 22.4).

use super::calculo::potencia;
use super::seccion::{biseccion, phi_en, Barra, Lectura, Pieza, Sentido};

/// Valores de c con que se acota cada raíz de phi Pn = Pu.
const PUNTOS_BARRIDO: usize = 72;

/// Punto nominal con un axial dado.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Nominal {
    pub c: f64,
    pub mn: f64,
}

/// Punto del diagrama de diseño con phi Pn = Pu.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Diseno {
    pub c: f64,
    pub phi: f64,
    pub phi_mn: f64,
    pub et: f64,
}

/// Lo resuelto para un axial en un sentido.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Punto {
    pub pu: f64,
    pub nominal: Option<Nominal>,
    pub aci: Option<Diseno>,
    pub codigo: Option<Diseno>,
}

impl Punto {
    pub fn de_diseno(&self, lectura: Lectura) -> Option<Diseno> {
        match lectura {
            Lectura::Aci => self.aci,
            Lectura::Codigo => self.codigo,
        }
    }
}

/// Punto nominal con axial `pn`, o `None` si `pn` no cabe en la sección. Es el c de
/// 18.10.6.2: el del axial mayorado con la resistencia nominal a momento.
pub(super) fn nominal(pn: f64, sentido: &Sentido) -> Option<Nominal> {
    let (bajo, alto) = (sentido.lw * 1e-6, sentido.lw * 1e3);
    if sentido.evaluar(bajo).0 > pn || sentido.evaluar(alto).0 < pn {
        return None;
    }
    let c = biseccion(|x| sentido.evaluar(x).0 - pn, bajo, alto, 90);
    Some(Nominal {
        c,
        mn: sentido.evaluar(c).1,
    })
}

/// Punto de diseño con phi Pn = `pu`, o `None` si `pu` no cabe. phi Pn no siempre crece con
/// c en la transición (R21.2.2): se buscan todas las raíces y se devuelve la de menor phi Mn.
pub(super) fn de_diseno(pu: f64, sentido: &Sentido, lectura: Lectura) -> Option<Diseno> {
    let residuo = |c: f64| {
        let pn = sentido.evaluar(c).0;
        phi_en(c, pn, sentido, lectura) * pn - pu
    };
    let (bajo, alto) = (sentido.lw * 1e-4, sentido.lw * 50.0);
    let razon = potencia(alto / bajo, 1.0 / (PUNTOS_BARRIDO as f64 - 1.0));
    let puntos: Vec<f64> = (0..PUNTOS_BARRIDO)
        .map(|i| bajo * potencia(razon, i as f64))
        .collect();
    let valores: Vec<f64> = puntos.iter().map(|c| residuo(*c)).collect();
    let mut mejor: Option<Diseno> = None;
    for i in 1..PUNTOS_BARRIDO {
        let (c0, r0, c1, r1) = (puntos[i - 1], valores[i - 1], puntos[i], valores[i]);
        if (r0 < 0.0) == (r1 < 0.0) {
            continue;
        }
        let c = if r0 < 0.0 {
            biseccion(residuo, c0, c1, 60)
        } else {
            biseccion(|x| -residuo(x), c0, c1, 60)
        };
        let (pn, mn) = sentido.evaluar(c);
        let phi = phi_en(c, pn, sentido, lectura);
        if mejor.is_none_or(|m| phi * mn < m.phi_mn) {
            mejor = Some(Diseno {
                c,
                phi,
                phi_mn: phi * mn,
                et: sentido.deformacion_traccion(c),
            });
        }
    }
    mejor
}

/// Resuelve un sentido para cada axial de `axiales` (N): el punto nominal y el de diseño en
/// las dos lecturas de phi.
pub(super) fn resolver(
    piezas: &[Pieza],
    barras: &[Barra],
    materiales: (f64, f64),
    lw: f64,
    dt: f64,
    axiales: &[f64],
) -> Vec<Punto> {
    let sentido = Sentido::de(piezas, barras, materiales, lw, dt);
    let de = |pu: f64| Punto {
        pu,
        nominal: nominal(pu, &sentido),
        aci: de_diseno(pu, &sentido, Lectura::Aci),
        codigo: de_diseno(pu, &sentido, Lectura::Codigo),
    };
    axiales.iter().map(|pu| de(*pu)).collect()
}

// --- 21.2.4.1: factor del sismo con que la sección llega a Mn ---

/// Valores de c con que se busca el primer cruce con la curva nominal.
const LAMBDA_PUNTOS: usize = 96;

/// Recta del sismo con el axial creciente: P = p_g + lambda p_e y M = m_g + lambda m_e, en N
/// y N mm, en el sentido del sismo.
#[derive(Clone, Copy)]
pub(super) struct Recta {
    pub p_g: f64,
    pub p_e: f64,
    pub m_g: f64,
    pub m_e: f64,
}

/// Contraste, no de norma: el axial crece con el sismo. Devuelve la primera lambda >= 1 en
/// que el punto de la recta toca la curva nominal del sentido, recorriendo la curva desde el
/// eje neutro de la combinación (`c_inicial`, donde lambda = 1) hacia donde lambda crece;
/// `None` si la combinación ya está fuera de la curva o si no hay cruce. Con p_e = 0 no se usa.
pub(super) fn lambda_axial_creciente(sentido: &Sentido, c_inicial: f64, r: Recta) -> Option<f64> {
    // >= 0 mientras el punto de la recta queda dentro de la curva.
    let exceso = |c: f64| {
        let (axial, momento) = sentido.evaluar(c);
        momento - (r.m_g + (axial - r.p_g) / r.p_e * r.m_e)
    };
    if exceso(c_inicial) < -1e-9 * r.m_e.abs() {
        return None;
    }
    // El axial crece con c.
    let limite = if r.p_e > 0.0 {
        sentido.lw * 1e3
    } else {
        sentido.lw * 1e-6
    };
    let razon = potencia(limite / c_inicial, 1.0 / (LAMBDA_PUNTOS as f64 - 1.0));
    let mut anterior = c_inicial;
    for i in 1..LAMBDA_PUNTOS {
        let c = c_inicial * potencia(razon, i as f64);
        if exceso(c) < 0.0 {
            let raiz = biseccion(|x| -exceso(x), anterior, c, 60);
            return Some((sentido.evaluar(raiz).0 - r.p_g) / r.p_e);
        }
        anterior = c;
    }
    None
}
