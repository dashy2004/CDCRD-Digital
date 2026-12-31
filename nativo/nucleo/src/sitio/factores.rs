//! Factores de sitio Fa y Fv: Tablas 7 y 8 del CDCRD (2.9.2) y Tablas 4 y 5 del R-001 (Art. 21).

use serde::Deserialize;
use serde_json::Value;

use super::datos::{leer, TABLAS_CDCRD, TABLAS_R001};
use super::{ClaseSitio, Codigo};
use crate::{ErrorNucleo, Resultado};

#[derive(Deserialize)]
struct Tablas {
    #[serde(rename = "Fa")]
    fa: Tabla,
    #[serde(rename = "Fv")]
    fv: Tabla,
}

#[derive(Deserialize)]
struct Tabla {
    #[serde(alias = "puntos_Ss", alias = "puntos_S1")]
    puntos: Vec<f64>,
    clases: Value,
}

impl Tabla {
    /// Interpolación lineal entre columnas (nota «a» de las tablas). La última columna vale
    /// para todo valor mayor; por debajo de la primera, la tabla no dice nada.
    fn factor(&self, clase: ClaseSitio, x: f64, nombre: &str) -> Resultado<f64> {
        let fila: Vec<f64> = self.clases[clase.letra()]
            .as_array()
            .map(|f| f.iter().filter_map(Value::as_f64).collect())
            .unwrap_or_default();
        if fila.len() != self.puntos.len() || fila.is_empty() {
            return Err(ErrorNucleo::Entrada(format!(
                "la tabla de {nombre} no trae la clase de sitio {}",
                clase.letra()
            )));
        }
        let (primero, ultimo) = (self.puntos[0], self.puntos[self.puntos.len() - 1]);
        if x < primero {
            return Err(ErrorNucleo::Entrada(format!(
                "{nombre}: la tabla empieza en {primero} g y el valor de referencia es {x:.3} g"
            )));
        }
        if x >= ultimo {
            return Ok(fila[fila.len() - 1]);
        }
        let i = self.puntos.iter().rposition(|p| *p <= x).unwrap_or(0);
        let t = (x - self.puntos[i]) / (self.puntos[i + 1] - self.puntos[i]);
        Ok(fila[i] + t * (fila[i + 1] - fila[i]))
    }
}

/// `(Fa, Fv)` para la clase de sitio y los valores de referencia, en g.
pub fn factores(codigo: Codigo, clase: ClaseSitio, ss: f64, s1: f64) -> Resultado<(f64, f64)> {
    let tablas: Tablas = match codigo {
        Codigo::Cdcrd => leer(TABLAS_CDCRD, "factores de sitio del CDCRD"),
        Codigo::R001 => leer(TABLAS_R001, "factores de sitio del R-001"),
    };
    Ok((
        tablas.fa.factor(clase, ss, "Fa")?,
        tablas.fv.factor(clase, s1, "Fv")?,
    ))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn cerca(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn lee_las_columnas_de_la_tabla_7_y_la_tabla_8() {
        let (fa, fv) = factores(Codigo::Cdcrd, ClaseSitio::D, 0.70, 0.30).unwrap();
        assert!(cerca(fa, 1.20) && cerca(fv, 1.80), "{fa} {fv}");
        let (fa, fv) = factores(Codigo::Cdcrd, ClaseSitio::E, 0.50, 0.20).unwrap();
        assert!(cerca(fa, 1.70) && cerca(fv, 3.20), "{fa} {fv}");
    }

    #[test]
    fn interpola_entre_columnas() {
        let (fa, fv) = factores(Codigo::Cdcrd, ClaseSitio::C, 0.75, 0.25).unwrap();
        assert!(cerca(fa, 1.05) && cerca(fv, 1.55), "{fa} {fv}");
    }

    #[test]
    fn la_ultima_columna_vale_para_todo_valor_mayor() {
        let (fa, fv) = factores(Codigo::Cdcrd, ClaseSitio::D, 1.51, 0.77).unwrap();
        assert!(cerca(fa, 1.20) && cerca(fv, 1.50), "{fa} {fv}");
    }

    #[test]
    fn por_debajo_de_la_tabla_es_un_error() {
        let e = factores(Codigo::Cdcrd, ClaseSitio::D, 0.45, 0.30).unwrap_err();
        assert!(e.to_string().contains("empieza en 0.5"), "{e}");
    }

    #[test]
    fn el_r001_da_mas_fa_que_el_cdcrd_en_sitio_d_con_ss_bajo() {
        // Tabla 4 del R-001, clase D: 1.4 en Ss = 0.50. Tabla 7 del CDCRD: 1.30.
        let (r001, _) = factores(Codigo::R001, ClaseSitio::D, 0.50, 0.30).unwrap();
        let (cdcrd, _) = factores(Codigo::Cdcrd, ClaseSitio::D, 0.50, 0.30).unwrap();
        assert!(cerca(r001, 1.4) && cerca(cdcrd, 1.3), "{r001} {cdcrd}");
    }

    #[test]
    fn los_valores_de_zona_del_r001_dan_la_tabla_6() {
        let (fa, fv) = factores(Codigo::R001, ClaseSitio::D, 0.95, 0.55).unwrap();
        assert!(cerca(fa, 1.2) && cerca(fv, 1.5), "{fa} {fv}");
        let (fa, fv) = factores(Codigo::R001, ClaseSitio::E, 1.55, 0.75).unwrap();
        assert!(cerca(fa, 1.0) && cerca(fv, 2.4), "{fa} {fv}");
    }
}
