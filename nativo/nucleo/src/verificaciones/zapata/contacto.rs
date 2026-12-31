//! Presión máxima de contacto con carga excéntrica, haya o no levantamiento.

use super::super::numeros::{dividir, num_redondeado, Res};
use super::entrada::Zapata;
use super::filas::{chk, incompleto};
use super::ubicacion::sin_conformidad;
use super::Objeto;
use serde_json::{json, Value};

const UNIDAD: &str = "kN/m2";
const MOTIVO_SIN_EQUILIBRIO: &str = "La resultante cae en el borde o fuera de la zapata \
     (e >= lado/2): no hay equilibrio con el suelo en compresion.";
const MOTIVO_BIAXIAL: &str = "Hay levantamiento con excentricidad en las dos direcciones: la \
     presion lineal no vale y este modelo no calcula el contacto parcial biaxial; la real es \
     mayor.";

/// Cómo se apoya la zapata bajo una carga positiva con momentos de servicio.
pub(super) enum Contacto {
    /// Toda la base en compresión: P/A + M/S.
    Total(f64),
    /// Levantamiento con excentricidad en una sola dirección: 2P / (3 b (lado/2 − e)).
    Parcial(f64),
    /// La resultante cae en el borde o fuera (e ≥ lado/2).
    SinEquilibrio,
    /// Levantamiento con excentricidad en las dos direcciones. Lleva la presión lineal, que
    /// es menor que la real.
    Biaxial(f64),
}

impl Contacto {
    pub fn de(z: &Zapata, p: f64, mx: f64, my: f64) -> Res<Self> {
        let media = dividir(p, z.area)?;
        let (por_my, por_mx) = (dividir(my.abs(), z.sx)?, dividir(mx.abs(), z.sy)?);
        let lineal = media + por_my + por_mx;
        if media - por_my - por_mx >= 0.0 {
            return Ok(Self::Total(lineal));
        }
        if mx != 0.0 && my != 0.0 {
            return Ok(Self::Biaxial(lineal));
        }
        let (momento, lado, ancho) = if my != 0.0 {
            (my.abs(), z.b, z.l)
        } else {
            (mx.abs(), z.l, z.b)
        };
        let excentricidad = dividir(momento, p)?;
        if excentricidad >= lado / 2.0 {
            return Ok(Self::SinEquilibrio);
        }
        let apoyada = 3.0 * ancho * (lado / 2.0 - excentricidad);
        Ok(Self::Parcial(dividir(2.0 * p, apoyada)?))
    }

    /// La presión máxima; `None` si no hay equilibrio.
    pub fn maxima(&self) -> Option<f64> {
        match self {
            Self::Total(q) | Self::Parcial(q) | Self::Biaxial(q) => Some(*q),
            Self::SinEquilibrio => None,
        }
    }

    pub fn hay_levantamiento(&self) -> bool {
        !matches!(self, Self::Total(_))
    }

    /// El renglón de presión contra la admisible.
    pub fn fila(&self, nombre: &str, clausula: &str, admisible: f64) -> Res<Objeto> {
        let Some(maxima) = self.maxima() else {
            let capacidad = num_redondeado(admisible, 6)?;
            let mut fila = incompleto(
                nombre,
                Value::Null,
                capacidad,
                UNIDAD,
                clausula,
                MOTIVO_SIN_EQUILIBRIO,
            );
            fila.insert("estado".to_owned(), json!("NO CUMPLE"));
            return Ok(fila);
        };
        let fila = chk(nombre, maxima, admisible, UNIDAD, clausula)?;
        // Si la lineal ya no cumple, la real tampoco: ese NO CUMPLE se mantiene.
        let biaxial = matches!(self, Self::Biaxial(_)).then_some(MOTIVO_BIAXIAL);
        Ok(sin_conformidad(fila, biaxial))
    }
}
