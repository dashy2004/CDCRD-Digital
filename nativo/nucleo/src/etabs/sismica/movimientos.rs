//! Los desplazamientos de los nudos, de la tabla «Joint Displacements».
//!
//! De un caso estático o espectral se guarda un valor por nudo; de un caso modal, uno por nudo y
//! por modo. Solo los dos desplazamientos horizontales.

use std::collections::HashMap;

use crate::etabs::unidades::Magnitud;
use crate::Resultado;

use super::hoja::{texto_en, Tabla};

/// Paso de un caso espectral que se guarda: su máximo.
const MAXIMO: &str = "Max";
const MINIMO: &str = "Min";
const MODO: &str = "Mode";
/// Modos por caso por encima de los cuales el número de modo no es creíble.
const TOPE_DE_MODOS: usize = 10_000;

/// Desplazamiento horizontal de un nudo, en m: en X y en Y.
pub type Horizontal = [f64; 2];

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Movimientos {
    /// Caso estático o espectral → nudo → desplazamiento.
    pub de_caso: HashMap<String, HashMap<String, Horizontal>>,
    /// Caso modal → nudo → desplazamiento de cada modo, el primero en la posición 0.
    pub modales: HashMap<String, HashMap<String, Vec<Horizontal>>>,
}

/// Una fila de la tabla, venga del libro o de un archivo.
pub(super) struct Fila<'a> {
    pub caso: &'a str,
    pub nudo: &'a str,
    pub tipo_de_paso: &'a str,
    pub numero_de_paso: Option<f64>,
    pub u: Horizontal,
}

impl Movimientos {
    /// El desplazamiento de un nudo en un caso estático o espectral.
    pub fn de(&self, caso: &str, nudo: &str) -> Option<Horizontal> {
        self.de_caso.get(caso)?.get(nudo).copied()
    }

    /// Los desplazamientos modales de un nudo.
    pub fn modal(&self, caso: &str, nudo: &str) -> Option<&[Horizontal]> {
        self.modales.get(caso)?.get(nudo).map(Vec::as_slice)
    }

    pub fn tiene(&self, caso: &str) -> bool {
        self.de_caso.contains_key(caso) || self.modales.contains_key(caso)
    }

    pub(super) fn anotar(&mut self, f: &Fila) -> Result<(), String> {
        match f.tipo_de_paso {
            MINIMO => Ok(()),
            "" | MAXIMO => {
                let nudos = self.de_caso.entry(f.caso.to_owned()).or_default();
                match nudos.insert(f.nudo.to_owned(), f.u) {
                    None => Ok(()),
                    Some(_) => Err(format!(
                        "el nudo «{}» está dos veces en el caso «{}»",
                        f.nudo, f.caso
                    )),
                }
            }
            MODO => {
                let numero = f.numero_de_paso.unwrap_or(0.0);
                if numero < 1.0 || numero.fract() != 0.0 || numero > TOPE_DE_MODOS as f64 {
                    return Err(format!(
                        "el caso «{}» trae un modo sin un número entero mayor que cero",
                        f.caso
                    ));
                }
                let modo = numero as usize;
                let nudos = self.modales.entry(f.caso.to_owned()).or_default();
                let suyos = nudos.entry(f.nudo.to_owned()).or_default();
                if suyos.len() < modo {
                    suyos.resize(modo, [f64::NAN; 2]);
                }
                if !suyos[modo - 1][0].is_nan() {
                    return Err(format!(
                        "el modo {modo} del nudo «{}» está dos veces en el caso «{}»",
                        f.nudo, f.caso
                    ));
                }
                suyos[modo - 1] = f.u;
                Ok(())
            }
            otro => Err(format!(
                "el caso «{}» trae pasos «{otro}»: se esperaba un caso estático, uno espectral \
                 (Max) o uno modal (Mode)",
                f.caso
            )),
        }
    }

    /// Comprueba que a ningún nudo de un caso modal le falte un modo.
    pub(super) fn cerrar(&self) -> Result<(), String> {
        for (caso, nudos) in &self.modales {
            let modos = nudos.values().map(Vec::len).max().unwrap_or(0);
            let incompleto = nudos
                .iter()
                .find(|(_, u)| u.len() != modos || u.iter().any(|m| m[0].is_nan()));
            if let Some((nudo, _)) = incompleto {
                return Err(format!(
                    "al nudo «{nudo}» le falta algún modo de los {modos} del caso «{caso}»"
                ));
            }
        }
        Ok(())
    }
}

/// Lee la tabla del libro.
pub(super) fn de_tabla(
    tabla: &Tabla,
    interesa: &dyn Fn(&str) -> bool,
    m: &mut Movimientos,
) -> Resultado<()> {
    let caso = tabla.texto(&["OutputCase"])?;
    let nudo = tabla.texto(&["UniqueName"])?;
    let tipo = tabla.texto_opcional(&["StepType"]);
    let numero = match tabla.texto_opcional(&["StepNumber"]) {
        Some(_) => Some(tabla.numero(&["StepNumber"], Magnitud::Adimensional)?),
        None => None,
    };
    let ux = tabla.numero(&["Ux"], Magnitud::Longitud)?;
    let uy = tabla.numero(&["Uy"], Magnitud::Longitud)?;
    for fila in tabla.filas() {
        let caso = texto_en(fila, caso);
        if !interesa(&caso) {
            continue;
        }
        let anotada = m.anotar(&Fila {
            caso: &caso,
            nudo: &texto_en(fila, nudo),
            tipo_de_paso: &tipo.map(|t| texto_en(fila, t)).unwrap_or_default(),
            numero_de_paso: match numero {
                Some(columna) => columna.en(fila, tabla)?,
                None => None,
            },
            u: [
                ux.exigido(fila, tabla, "Ux")?,
                uy.exigido(fila, tabla, "Uy")?,
            ],
        });
        anotada.map_err(|causa| tabla.falla(causa))?;
    }
    m.cerrar().map_err(|causa| tabla.falla(causa))
}
