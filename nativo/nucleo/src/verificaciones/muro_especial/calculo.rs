//! Fórmulas de muros estructurales especiales: ACI 318-25 (SI) 18.10, por remisión de
//! CDCRD T5 5.15.7.1. Solo números. Unidades internas: N, mm y MPa.
//!
//! Cada expresión conserva el orden de operaciones del motor en Python, para que el
//! resultado coincida bit a bit. Dos coeficientes de la edición SI no están en unidades SI
//! y aquí van corregidos, como allá: `hn` en pies en la Tabla 18.10.3.3.3 y 0.17 en la
//! Ec. 11.5.4.4.

use super::super::numeros::{mayor, menor};
use std::hint::black_box;

pub(super) const METROS_POR_PIE: f64 = 0.3048;
/// MPa, 18.10.4.1.
pub(super) const FC_MAX_CORTANTE: f64 = 85.0;
/// 22.2.2.1.
pub(super) const EPSILON_CU: f64 = 0.003;
/// 20.2.2.2.
pub(super) const ES_MPA: f64 = 200_000.0;
/// 22.2.2.4.1.
pub(super) const BLOQUE: f64 = 0.85;
/// Relativa: solo absorbe el error de punto flotante.
pub(super) const TOLERANCIA: f64 = 1e-9;

/// Fila de la Tabla 18.10.6.5(b) que corresponde a fy.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Grado {
    G420,
    G550,
    G690,
}

/// `base ** exponente` de Python: la función `pow` de la biblioteca de C, sin que el
/// compilador la cambie por un producto.
pub(super) fn potencia(base: f64, exponente: f64) -> f64 {
    base.powf(black_box(exponente))
}

/// `sum()` de Python 3.12 o posterior sobre decimales: compensación de Neumaier.
pub(super) fn suma(valores: impl IntoIterator<Item = f64>) -> f64 {
    let mut valores = valores.into_iter();
    let Some(primero) = valores.next() else {
        return 0.0;
    };
    // `sum` parte del entero 0: el primer sumando entra sin compensar.
    let (mut total, mut compensacion) = (0.0 + primero, 0.0_f64);
    for x in valores {
        let nuevo = total + x;
        compensacion += if total.abs() >= x.abs() {
            (total - nuevo) + x
        } else {
            (x - nuevo) + total
        };
        total = nuevo;
    }
    if compensacion != 0.0 && compensacion.is_finite() {
        total + compensacion
    } else {
        total
    }
}

/// `min()` de una lista no vacía: conserva el primero entre iguales.
pub(super) fn minimo(valores: &[f64]) -> f64 {
    valores.iter().copied().reduce(menor).unwrap_or(f64::NAN)
}

/// `max()` de una lista no vacía: conserva el primero entre iguales.
pub(super) fn maximo(valores: &[f64]) -> f64 {
    valores.iter().copied().reduce(mayor).unwrap_or(f64::NAN)
}

/// a <= b sin que el error de punto flotante de 0.45 m × 1000 cambie el resultado.
pub(super) fn no_mayor(a: f64, b: f64) -> bool {
    a <= b + TOLERANCIA * mayor(a.abs(), b.abs())
}

/// Raíz de f'c con el tope de 85 MPa de 18.10.4.1.
pub(super) fn raiz_fc(fc: f64) -> f64 {
    menor(fc, FC_MAX_CORTANTE).sqrt()
}

/// Tabla 22.2.2.4.3.
pub(super) fn beta_1(fc: f64) -> f64 {
    if fc <= 28.0 {
        0.85
    } else if fc >= 55.0 {
        0.65
    } else {
        0.85 - 0.05 * (fc - 28.0) / 7.0
    }
}

/// El grado igual o superior a fy.
pub(super) fn grado(fy: f64) -> Grado {
    if no_mayor(fy, 420.0) {
        Grado::G420
    } else if no_mayor(fy, 550.0) {
        Grado::G550
    } else {
        Grado::G690
    }
}

// --- 18.10.3: cortante de diseño ---

/// Sobrerresistencia a flexión, Tabla 18.10.3.3.3.
pub(super) fn omega_v(hwcs_lw: f64) -> f64 {
    if hwcs_lw <= 1.0 {
        1.0
    } else if hwcs_lw >= 2.0 {
        1.5
    } else {
        1.0 + 0.5 * (hwcs_lw - 1.0)
    }
}

pub(super) fn hn_en_pies(hn_m: f64) -> f64 {
    hn_m / METROS_POR_PIE
}

/// Amplificación dinámica, Tabla 18.10.3.3.3: 0.8 + 0.09 hn^(1/3) >= 1.0, hn en pies.
pub(super) fn omega_dinamico(hwcs_lw: f64, hn_m: f64) -> f64 {
    if hwcs_lw < 2.0 {
        return 1.0;
    }
    mayor(1.0, 0.8 + 0.09 * potencia(hn_en_pies(hn_m), 1.0 / 3.0))
}

/// 18.10.3.3.2: solo se amplifica la parte sísmica horizontal.
pub(super) fn cortante_diseno(vu_no_sismico: f64, vu_eh: f64, factor: f64) -> f64 {
    vu_no_sismico.abs() + factor * vu_eh.abs()
}

// --- 18.10.4: resistencia al cortante ---

/// 18.10.4.1: 0.25 hasta hw/lw = 1.5, 0.17 desde 2.0, lineal entre ambos.
pub(super) fn alfa_c(hw_lw: f64) -> f64 {
    if hw_lw <= 1.5 {
        0.25
    } else if hw_lw >= 2.0 {
        0.17
    } else {
        0.25 - 0.08 * (hw_lw - 1.5) / 0.5
    }
}

/// Ec. 11.5.4.4 con el coeficiente en MPa. `nu` en N, negativo en tracción.
pub(super) fn alfa_c_traccion(nu: f64, ag: f64) -> f64 {
    mayor(0.0, 0.17 * (1.0 + nu / (3.5 * ag)))
}

/// Ec. 18.10.4.1, en N.
pub(super) fn resistencia_nominal(
    alfa: f64,
    lam: f64,
    fc: f64,
    rho_t: f64,
    fyt: f64,
    acv: f64,
) -> f64 {
    (alfa * lam * raiz_fc(fc) + rho_t * fyt) * acv
}

/// 18.10.4.4: 0.66 para el conjunto y 0.83 para un segmento.
pub(super) fn tope_resistencia(coeficiente: f64, fc: f64, area: f64, alfa_sh: f64) -> f64 {
    alfa_sh * coeficiente * raiz_fc(fc) * area
}

/// Umbrales de la forma coeficiente × lambda × raíz(f'c) × Acv, en N.
pub(super) fn esfuerzo_cortante(coeficiente: f64, lam: f64, fc: f64, acv: f64) -> f64 {
    coeficiente * lam * raiz_fc(fc) * acv
}

/// (phi exigente, phi favorable) para cortante: ACI 318-25 21.2.4.1 frente a CDCRD T5
/// 5.5.5.1. Si el dato no se conoce no se supone a favor.
pub(super) fn phis_cortante(
    omega_v_usado: Option<f64>,
    usa_omega_0: bool,
    vn_menor_que_v_de_mn: Option<bool>,
) -> (f64, f64) {
    if vn_menor_que_v_de_mn == Some(false) {
        return (0.75, 0.75);
    }
    let excepcion = usa_omega_0 || omega_v_usado.is_some_and(|o| o >= 1.5);
    let favorable = if excepcion || vn_menor_que_v_de_mn.is_none() {
        0.75
    } else {
        0.60
    };
    (0.60, favorable)
}

// --- 18.10.2: refuerzo distribuido ---

/// Datos del umbral de cortante bajo de la Tabla 11.6.1.
pub(super) struct Umbral {
    pub alfa: f64,
    pub phi: f64,
    /// 0.5 en ACI 318-25 11.6.1 y 0.042 en CDCRD T5 5.11.13.1.
    pub coeficiente: f64,
}

/// 18.10.2.1: 0.0025, reducible a la Tabla 11.6.1 con cortante bajo.
pub(super) fn rho_t_minima(
    ve: f64,
    (lam, fc, acv): (f64, f64, f64),
    umbral: &Umbral,
    db_mm: f64,
    fy: f64,
) -> f64 {
    let coeficiente = umbral.coeficiente * umbral.phi * umbral.alfa;
    let bajo = no_mayor(ve, esfuerzo_cortante(0.083, lam, fc, acv))
        && no_mayor(ve, esfuerzo_cortante(coeficiente, lam, fc, acv));
    if bajo && no_mayor(db_mm, 16.0) && fy >= 420.0 {
        0.0020
    } else {
        0.0025
    }
}

/// 18.10.2.4(a): cuantía longitudinal en 0.15 lw desde cada extremo.
pub(super) fn rho_extremo_minima(fc: f64, fy: f64) -> f64 {
    0.5 * fc.sqrt() / fy
}

// --- 18.10.6: elementos de borde ---

/// delta_u / hwcs con el piso de 0.005 de 18.10.6.2(a).
pub(super) fn deriva_de_diseno(delta_u: f64, hwcs: f64) -> f64 {
    mayor(delta_u / hwcs, 0.005)
}

/// Lado derecho de la Ec. 18.10.6.2a.
pub(super) fn limite_por_desplazamiento(lw: f64, c: f64) -> f64 {
    lw / (600.0 * c)
}

/// 18.10.6.2(b)(ii): b >= raíz(c lw / 40).
pub(super) fn ancho_minimo_por_estabilidad(c: f64, lw: f64) -> f64 {
    (c * lw / 40.0).sqrt()
}

/// Ec. 18.10.6.2b con el piso de 0.015, en la forma
/// (1/100)(4 - (1/50)(lw/b)(c/b) - Ve/(0.66 raíz(f'c) Acv)).
pub(super) fn capacidad_deriva(lw: f64, b: f64, c: f64, ve: f64, fc: f64, acv: f64) -> f64 {
    let valor = (4.0 - (lw / b) * (c / b) / 50.0 - ve / (0.66 * raiz_fc(fc) * acv)) / 100.0;
    mayor(valor, 0.015)
}

/// 18.10.6.3: sección bruta y respuesta lineal. `pu` en N, `mu` en N mm.
pub(super) fn esfuerzo_fibra_extrema(pu: f64, mu: f64, lw: f64, bw: f64) -> f64 {
    pu / (lw * bw) + 6.0 * mu.abs() / (bw * lw * lw)
}

/// 18.10.6.4(a): el mayor de c - 0.1 lw y c/2.
pub(super) fn longitud_borde_minima(c: f64, lw: f64) -> f64 {
    mayor(c - 0.1 * lw, c / 2.0)
}

/// 18.10.6.2(b)(i): el mayor de lw y Mu/(4 Vu). `mu` en N mm, `vu` en N.
pub(super) fn altura_confinada_minima(lw: f64, mu: f64, vu: f64) -> f64 {
    mayor(lw, mu.abs() / (4.0 * vu.abs()))
}

/// Ec. 18.7.5.3: 100 + (350 - hx)/3, entre 100 y 150 mm.
pub(super) fn separacion_so(hx: f64) -> f64 {
    menor(150.0, mayor(100.0, 100.0 + (350.0 - hx) / 3.0))
}

/// Tabla 18.10.6.5(b): (múltiplo de db, tope en mm) en zona crítica y fuera de ella.
pub(super) fn separacion_tabla_borde(fy: f64, db: f64, zona_critica: bool) -> f64 {
    let (multiplo, tope) = match (grado(fy), zona_critica) {
        (Grado::G420, true) => (6.0, 150.0),
        (Grado::G420, false) => (8.0, 200.0),
        (Grado::G550, true) => (5.0, 150.0),
        (Grado::G690, true) => (4.0, 150.0),
        (Grado::G550 | Grado::G690, false) => (6.0, 150.0),
    };
    menor(multiplo * db, tope)
}

/// 18.10.6.4(e): 18.7.5.3 con un tercio de la dimensión menor, y la Tabla 18.10.6.5(b).
pub(super) fn separacion_maxima_borde_especial(
    dimension_menor: f64,
    db: f64,
    fy: f64,
    hx: f64,
) -> f64 {
    let base = [
        dimension_menor / 3.0,
        separacion_so(hx),
        separacion_tabla_borde(fy, db, true),
    ];
    let limite = minimo(&base);
    match grado(fy) {
        Grado::G420 => menor(limite, 6.0 * db),
        Grado::G550 => menor(limite, 5.0 * db),
        Grado::G690 => limite,
    }
}

/// 18.10.6.4(f): el menor de 350 mm y (2/3) b.
pub(super) fn hx_maximo_borde_especial(b: f64) -> f64 {
    menor(350.0, 2.0 * b / 3.0)
}

/// Tabla 18.10.6.4(g): Ash/(s bc) para estribos rectilíneos, el mayor de (a) y (b).
pub(super) fn confinamiento_requerido(ag: f64, ach: f64, fc: f64, fyt: f64) -> f64 {
    mayor(0.3 * (ag / ach - 1.0), 0.09) * fc / fyt
}

/// 18.10.6.5(b): cuantía de borde sobre la que hacen falta estribos.
pub(super) fn rho_borde_limite(fy: f64) -> f64 {
    2.8 / fy
}

/// Tensión de una barra a `x` de la fibra comprimida, con compresión positiva. Dentro del
/// bloque se descuenta el hormigón que la barra desplaza (22.2).
pub(super) fn acero(x: f64, c: f64, fy: f64, a: f64, fc: f64) -> f64 {
    let tension = mayor(-fy, menor(fy, ES_MPA * EPSILON_CU * (c - x) / c));
    tension - if x < a { BLOQUE * fc } else { 0.0 }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn suma_compensa_como_sum_de_python() {
        assert_eq!(suma([93.7, 86.9, 68.4]), 249.0);
        assert_eq!(suma([0.1, 0.2, 0.3]), 0.6);
        assert_eq!(suma([]), 0.0);
        assert!(suma([-0.0]).is_sign_positive());
    }

    #[test]
    fn no_mayor_absorbe_el_error_de_punto_flotante() {
        assert!(no_mayor(0.45 * 1000.0, 450.0) && no_mayor(450.0, 0.45 * 1000.0));
        assert!(!no_mayor(450.001, 450.0));
    }

    #[test]
    fn las_tablas_dan_los_valores_de_la_norma() {
        assert_eq!(beta_1(28.0), 0.85);
        assert_eq!(beta_1(60.0), 0.65);
        assert_eq!(omega_v(1.5), 1.25);
        assert_eq!(alfa_c(1.0), 0.25);
        assert_eq!(alfa_c(2.5), 0.17);
        assert_eq!(phis_cortante(Some(1.5), false, Some(true)), (0.60, 0.75));
        assert_eq!(phis_cortante(Some(1.2), false, Some(true)), (0.60, 0.60));
        assert_eq!(phis_cortante(None, false, None), (0.60, 0.75));
        assert_eq!(phis_cortante(None, true, Some(false)), (0.75, 0.75));
        assert_eq!(separacion_tabla_borde(420.0, 19.05, true), 6.0 * 19.05);
        assert_eq!(separacion_tabla_borde(550.0, 40.0, false), 150.0);
        assert_eq!(separacion_so(200.0), 150.0);
        assert_eq!(hx_maximo_borde_especial(300.0), 200.0);
    }

    #[test]
    fn la_amplificacion_dinamica_usa_hn_en_pies() {
        let omega = omega_dinamico(5.0, 30.0);
        assert!((omega - 1.215_539).abs() < 1e-6, "{omega}");
        assert_eq!(omega_dinamico(1.9, 300.0), 1.0);
    }
}
