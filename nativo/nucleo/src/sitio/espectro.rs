//! Parámetros y forma del espectro de diseño elástico, con 5 % de amortiguamiento.
//!
//! CDCRD 2.9.4.4 y 2.9.4.5; R-001 Art. 34. Las dos normas dan la misma forma.

use serde::Serialize;
use serde_json::Value;

use super::datos::{leer, ESPECTRO_CDCRD};
use crate::verificaciones::redondear;

/// Último período de la curva, en s. Ninguna de las dos normas define un tramo de período largo.
pub const PERIODO_FINAL: f64 = 6.0;
/// Fracción del MCE que se toma para diseño fuera del campo cercano (ecuaciones 7 y 8).
const DOS_TERCIOS: f64 = 2.0 / 3.0;
/// Ordenada en T = 0 respecto de la meseta (ecuación 11).
const ARRANQUE: f64 = 0.4;
/// T0 = 0.2 · SD1 / SDS.
const FRACCION_T0: f64 = 0.2;
/// Holgura con que un valor calculado alcanza un umbral del Código. SD1 = 2/3 × 0.30 sale
/// 0.19999999999999998 y es el 0.20 de la Tabla 10: sin holgura caería en la categoría de abajo.
pub const HOLGURA_DE_UMBRAL: f64 = 1e-9;

/// Si `valor` llega a `umbral`, con la holgura de la aritmética. Es la única comparación con que
/// se leen los umbrales de SDS, SD1 y S1 (Tablas 9, 10 y 15, ecuación 24 y 2.10.8.2.1.7).
pub fn alcanza(valor: f64, umbral: f64) -> bool {
    valor >= umbral - HOLGURA_DE_UMBRAL
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Parametros {
    pub sms: f64,
    pub sm1: f64,
    pub sds: f64,
    pub sd1: f64,
    /// En campo cercano la meseta arranca en T = 0 y no hay T0.
    pub t0: Option<f64>,
    pub ts: f64,
}

/// `Ss` y `S1` en g. En campo cercano no se reduce a dos tercios (ecuaciones 9 y 10).
pub fn parametros(ss: f64, s1: f64, fa: f64, fv: f64, campo_cercano: bool) -> Parametros {
    let (sms, sm1) = (fa * ss, fv * s1);
    let factor = if campo_cercano { 1.0 } else { DOS_TERCIOS };
    let (sds, sd1) = (factor * sms, factor * sm1);
    let ts = sd1 / sds;
    Parametros {
        sms,
        sm1,
        sds,
        sd1,
        t0: (!campo_cercano).then_some(FRACCION_T0 * ts),
        ts,
    }
}

impl Parametros {
    /// Aceleración espectral de diseño en g para el período `t`, en s.
    pub fn sa(&self, t: f64) -> f64 {
        match self.t0 {
            Some(t0) if t < t0 => self.sds * (ARRANQUE + (1.0 - ARRANQUE) * t / t0),
            _ if t <= self.ts => self.sds,
            _ => self.sd1 / t,
        }
    }

    /// Puntos `(T, Sa)` de la curva, con los quiebres exactos.
    pub fn curva(&self) -> Vec<(f64, f64)> {
        let tramo = |desde: f64, hasta: f64, paso: f64| {
            let n = ((hasta - desde) / paso).round() as usize;
            (1..=n).map(move |k| redondear(desde + k as f64 * paso, 4))
        };
        let mut periodos: Vec<f64> = std::iter::once(0.0)
            .chain(tramo(0.0, 1.0, 0.05))
            .chain(tramo(1.0, 3.0, 0.1))
            .chain(tramo(3.0, PERIODO_FINAL, 0.25))
            .chain(self.t0)
            .chain(std::iter::once(self.ts))
            .filter(|t| *t <= PERIODO_FINAL)
            .collect();
        periodos.sort_by(f64::total_cmp);
        periodos.dedup_by(|a, b| (*a - *b).abs() < 1e-9);
        periodos.into_iter().map(|t| (t, self.sa(t))).collect()
    }
}

/// Categoría de diseño sísmico del CDCRD (2.9.5), para las dos columnas de las Tablas 9 y 10.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Categorias {
    pub riesgo_i_ii_iii: String,
    pub riesgo_iv: String,
}

/// La más severa de las Tablas 9 y 10; con S1 ≥ 0.75 g rigen 2.9.5.1 y 2.9.5.2.
pub fn categorias(sds: f64, sd1: f64, s1: f64) -> Categorias {
    const S1_EXTREMO: f64 = 0.75;
    if alcanza(s1, S1_EXTREMO) {
        return Categorias {
            riesgo_i_ii_iii: "E".to_owned(),
            riesgo_iv: "F".to_owned(),
        };
    }
    let datos: Value = leer(ESPECTRO_CDCRD, "espectro de diseño del CDCRD");
    let tabla = &datos["categoria_diseno_sismico"];
    let en_tabla = |filas: &Value, minimo: &str, maximo: &str, x: f64, columna: &str| {
        let fila = filas.as_array().into_iter().flatten().find(|f| {
            f[minimo].as_f64().is_none_or(|m| alcanza(x, m))
                && f[maximo].as_f64().is_none_or(|m| !alcanza(x, m))
        });
        fila.and_then(|f| f[columna].as_str())
            .unwrap_or("?")
            .to_owned()
    };
    let peor = |columna: &str| {
        let por_sds = en_tabla(&tabla["por_SDS"], "SDS_min", "SDS_max", sds, columna);
        let por_sd1 = en_tabla(&tabla["por_SD1"], "SD1_min", "SD1_max", sd1, columna);
        por_sds.max(por_sd1)
    };
    Categorias {
        riesgo_i_ii_iii: peor("riesgo_I_II_III"),
        riesgo_iv: peor("riesgo_IV"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn parametros_de_la_zona_i_del_r001_en_sitio_d() {
        // Ss = 1.55, S1 = 0.75, Fa = 1.2, Fv = 1.5 (Tablas 1 y 6 del R-001).
        let p = parametros(1.55, 0.75, 1.2, 1.5, false);
        assert!(cerca(p.sms, 1.86) && cerca(p.sm1, 1.125));
        assert!(cerca(p.sds, 1.24) && cerca(p.sd1, 0.75));
        assert!(cerca(p.ts, 0.75 / 1.24) && cerca(p.t0.unwrap(), 0.2 * 0.75 / 1.24));
    }

    #[test]
    fn en_campo_cercano_no_se_reduce_a_dos_tercios_ni_hay_rampa() {
        let p = parametros(1.0, 0.5, 1.2, 1.5, true);
        assert!(cerca(p.sds, 1.2) && cerca(p.sd1, 0.75) && p.t0.is_none());
        assert!(cerca(p.sa(0.0), 1.2) && cerca(p.sa(p.ts), 1.2));
        assert!(cerca(p.sa(1.5), 0.5));
    }

    #[test]
    fn la_curva_arranca_en_04_sds_sube_a_la_meseta_y_cae_con_1_entre_t() {
        let p = parametros(1.55, 0.75, 1.2, 1.5, false);
        let t0 = p.t0.unwrap();
        assert!(cerca(p.sa(0.0), 0.4 * 1.24));
        assert!(cerca(p.sa(t0 / 2.0), 0.7 * 1.24));
        assert!(cerca(p.sa(t0), 1.24) && cerca(p.sa(p.ts), 1.24));
        assert!(cerca(p.sa(1.0), 0.75) && cerca(p.sa(3.0), 0.25));
    }

    #[test]
    fn la_curva_trae_los_quiebres_y_va_en_orden() {
        let p = parametros(0.95, 0.55, 1.2, 1.5, false);
        let c = p.curva();
        assert_eq!(c[0], (0.0, p.sa(0.0)));
        assert!(c.windows(2).all(|w| w[0].0 < w[1].0));
        for quiebre in [p.t0.unwrap(), p.ts] {
            assert!(c.iter().any(|(t, _)| cerca(*t, quiebre)), "falta {quiebre}");
        }
        let (t, sa) = c[c.len() - 1];
        assert!(cerca(t, PERIODO_FINAL) && cerca(sa, p.sd1 / PERIODO_FINAL));
    }

    #[test]
    fn la_categoria_es_la_mas_severa_de_las_dos_tablas() {
        let c = categorias(0.40, 0.10, 0.2);
        assert_eq!(
            (c.riesgo_i_ii_iii.as_str(), c.riesgo_iv.as_str()),
            ("C", "D")
        );
        let c = categorias(0.10, 0.25, 0.3);
        assert_eq!(
            (c.riesgo_i_ii_iii.as_str(), c.riesgo_iv.as_str()),
            ("D", "D")
        );
        let c = categorias(0.10, 0.05, 0.1);
        assert_eq!(
            (c.riesgo_i_ii_iii.as_str(), c.riesgo_iv.as_str()),
            ("A", "A")
        );
    }

    #[test]
    fn los_limites_de_las_tablas_9_y_10_caen_en_la_categoria_mayor() {
        assert_eq!(categorias(0.167, 0.0, 0.1).riesgo_i_ii_iii, "B");
        assert_eq!(categorias(0.50, 0.0, 0.1).riesgo_i_ii_iii, "D");
        assert_eq!(categorias(0.0, 0.133, 0.1).riesgo_iv, "D");
    }

    #[test]
    fn un_umbral_se_alcanza_aunque_la_aritmetica_se_quede_un_pelo_corta() {
        // Clase B, S1 = 0.30 g: SD1 = 2/3 × 1.0 × 0.30 = 0.19999999999999998, que es 0.20.
        let sd1 = 2.0 / 3.0 * 0.30;
        assert!(sd1 < 0.20 && alcanza(sd1, 0.20));
        assert_eq!(categorias(0.10, sd1, 0.30).riesgo_i_ii_iii, "D");
        // SDS = 2/3 × 0.75 = 0.5 y S1 = 0.75 − 1e-12 también llegan.
        assert_eq!(categorias(2.0 / 3.0 * 0.75, 0.0, 0.1).riesgo_i_ii_iii, "D");
        assert_eq!(categorias(0.1, 0.1, 0.75 - 1e-12).riesgo_i_ii_iii, "E");
        // Lo que de verdad queda por debajo no llega.
        assert!(!alcanza(0.1999, 0.20));
        assert_eq!(categorias(0.10, 0.1999, 0.30).riesgo_i_ii_iii, "C");
    }

    #[test]
    fn con_s1_de_075_o_mas_rigen_las_categorias_e_y_f() {
        let c = categorias(1.2, 0.75, 0.75);
        assert_eq!(
            (c.riesgo_i_ii_iii.as_str(), c.riesgo_iv.as_str()),
            ("E", "F")
        );
    }
}
