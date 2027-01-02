//! Combinación de las respuestas modales (2.10.8.2.1.5): CQC o SRSS.
//!
//! La respuesta combinada de una magnitud es √(Σi Σj ρij·ri·rj), con la respuesta de cada modo
//! con su signo. Por eso la deriva se combina modo a modo: la diferencia de dos máximos ya
//! combinados no es la deriva.

/// Coeficiente de correlación entre dos modos de frecuencias `wi` y `wj` y amortiguamientos
/// `zi` y `zj` (Der Kiureghian). Con el mismo amortiguamiento ζ se reduce a
/// 8ζ²(1 + r)·r^1.5 / ((1 − r²)² + 4ζ²·r·(1 + r)²), con r = wj/wi.
pub(super) fn correlacion(wi: f64, wj: f64, zi: f64, zj: f64) -> f64 {
    if wi == wj && zi == zj {
        return 1.0;
    }
    let r = wj / wi;
    let arriba = 8.0 * (zi * zj).sqrt() * (zi + r * zj) * r.powf(1.5);
    let abajo = (1.0 - r * r).powi(2)
        + 4.0 * zi * zj * r * (1.0 + r * r)
        + 4.0 * (zi * zi + zj * zj) * r * r;
    if abajo > 0.0 {
        arriba / abajo
    } else {
        0.0
    }
}

/// La matriz de correlación de los modos de un caso.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Correlacion {
    modos: usize,
    /// Por filas.
    rho: Vec<f64>,
}

impl Correlacion {
    /// CQC con el período y el amortiguamiento de cada modo.
    pub fn cqc(periodos: &[f64], amortiguamientos: &[f64]) -> Self {
        let modos = periodos.len();
        let w: Vec<f64> = periodos.iter().map(|t| std::f64::consts::TAU / t).collect();
        let mut rho = Vec::with_capacity(modos * modos);
        for i in 0..modos {
            for j in 0..modos {
                let (zi, zj) = (amortiguamientos[i], amortiguamientos[j]);
                rho.push(correlacion(w[i], w[j], zi, zj));
            }
        }
        Self { modos, rho }
    }

    /// SRSS: los modos no se correlacionan.
    pub fn srss(modos: usize) -> Self {
        let uno_en_la_diagonal = |k: usize| f64::from(u8::from(k / modos == k % modos));
        Self {
            modos,
            rho: (0..modos * modos).map(uno_en_la_diagonal).collect(),
        }
    }

    /// La respuesta combinada de las respuestas de cada modo, con su signo.
    pub fn combinar(&self, respuestas: &[f64]) -> f64 {
        debug_assert_eq!(respuestas.len(), self.modos);
        let mut suma = 0.0;
        for (i, ri) in respuestas.iter().enumerate() {
            for (j, rj) in respuestas.iter().enumerate() {
                suma += self.rho[i * self.modos + j] * ri * rj;
            }
        }
        suma.max(0.0).sqrt()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const TAU: f64 = std::f64::consts::TAU;

    #[test]
    fn la_correlacion_vale_1_en_un_modo_consigo_y_cae_al_separarse_las_frecuencias() {
        assert_eq!(correlacion(7.0, 7.0, 0.05, 0.05), 1.0);
        // Períodos 0.8 s y 0.1 s, ζ = 0.05: r = 0.125.
        // 8 × 0.0025 × 1.125 × 0.125^1.5 = 0.000994369;
        // (1 − 0.015625)² + 4 × 0.0025 × 0.125 × 1.125² = 0.968994 + 0.001582 = 0.970576.
        let rho = correlacion(TAU / 0.1, TAU / 0.8, 0.05, 0.05);
        assert!((rho - 0.000_994_369 / 0.970_576).abs() < 1e-8, "{rho}");
        // Es simétrica: da lo mismo cuál de los dos modos va primero.
        let al_reves = correlacion(TAU / 0.8, TAU / 0.1, 0.05, 0.05);
        assert!((rho - al_reves).abs() < 1e-12);
        // Dos modos casi iguales se suman casi enteros: r = 0.95 da 0.79.
        let juntos = correlacion(1.0, 0.95, 0.05, 0.05);
        assert!((0.78..0.80).contains(&juntos), "{juntos}");
    }

    #[test]
    fn combinar_con_cqc_cuenta_el_signo_de_cada_modo_y_con_srss_no() {
        let c = Correlacion::cqc(&[0.8, 0.1], &[0.05, 0.05]);
        let rho = 0.000_994_369 / 0.970_576;
        // 7 y −1.6: √(49 + 2.56 − 2 × ρ × 7 × 1.6).
        let esperado = (49.0 + 2.56 - 2.0 * rho * 7.0 * 1.6_f64).sqrt();
        assert!((c.combinar(&[7.0, -1.6]) - esperado).abs() < 1e-9);
        assert!(c.combinar(&[7.0, -1.6]) < c.combinar(&[7.0, 1.6]));
        let s = Correlacion::srss(2);
        assert!((s.combinar(&[3.0, -4.0]) - 5.0).abs() < 1e-12);
    }
}
