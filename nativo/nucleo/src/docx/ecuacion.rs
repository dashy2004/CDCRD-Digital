//! Ecuaciones nativas de Word a partir de un subconjunto de LaTeX.
//!
//! Admite fracciones, raíces, índices, paréntesis que crecen, letras griegas, relaciones,
//! sumatorias, funciones, `\text{…}`, primas y espacios. No admite matrices ni alineaciones.
//! Una orden desconocida o una llave sin cerrar es un error que dice dónde está.

mod lexico;
mod llano;
mod omml;
#[cfg(test)]
mod pruebas;
mod simbolos;
mod sintaxis;

use std::fmt;

use omml::Apariencia;
use sintaxis::Nodo;

use super::elementos::{Alineacion, Parrafo};

const ESPACIO_DE_NOMBRES: &str =
    r#"xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math""#;

/// Lo que no se entendió de una fórmula y en qué carácter, contando desde 1.
#[derive(Debug, Clone, PartialEq)]
pub struct ErrorDeEcuacion {
    pub posicion: usize,
    pub mensaje: String,
}

impl ErrorDeEcuacion {
    pub(super) fn nuevo(posicion: usize, mensaje: impl Into<String>) -> Self {
        Self {
            posicion,
            mensaje: mensaje.into(),
        }
    }
}

impl fmt::Display for ErrorDeEcuacion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} (posición {})", self.mensaje, self.posicion)
    }
}

impl std::error::Error for ErrorDeEcuacion {}

/// Una fórmula ya entendida, lista para escribirse.
#[derive(Debug, Clone, PartialEq)]
pub struct Ecuacion {
    fuente: String,
    nodos: Vec<Nodo>,
}

impl Ecuacion {
    pub fn analizar(fuente: &str) -> Result<Self, ErrorDeEcuacion> {
        Ok(Self {
            fuente: fuente.to_owned(),
            nodos: sintaxis::analizar(fuente)?,
        })
    }

    /// El texto del que salió.
    pub fn fuente(&self) -> &str {
        &self.fuente
    }

    /// La fórmula en una línea de texto, para un título, un índice o un mensaje.
    pub fn llano(&self) -> String {
        llano::llano(&self.nodos)
    }

    /// Esta fórmula seguida de «= valor unidad»: de «V = 0.15 × 62,379» y «9,315 kN» sale
    /// «V = 0.15 × 62,379 = 9,315 kN». La unidad es texto libre.
    #[must_use]
    pub fn con_resultado(&self, valor: &str, unidad: &str) -> Self {
        let mut nodos = self.nodos.clone();
        nodos.push(Nodo::Texto("=".into()));
        nodos.extend(valor_con_unidad(valor, unidad));
        let fuente = format!("{} = {valor} {unidad}", self.fuente);
        Self {
            fuente: fuente.trim_end().to_owned(),
            nodos,
        }
    }

    /// Un valor con su unidad, sin nada a la izquierda.
    #[must_use]
    pub fn valor(valor: &str, unidad: &str) -> Self {
        Self {
            fuente: format!("{valor} {unidad}").trim_end().to_owned(),
            nodos: valor_con_unidad(valor, unidad),
        }
    }

    fn matematica(&self, a: &Apariencia, numero: Option<&str>) -> String {
        let mut formula = String::new();
        omml::escribir(&self.nodos, a, &mut formula);
        match numero {
            Some(n) => omml::numerada(&formula, n, a),
            None => formula,
        }
    }

    /// Dentro de una línea de texto.
    pub(super) fn en_linea(&self, puntos: f64, color: &str) -> String {
        let a = Apariencia { puntos, color };
        format!(
            "<m:oMath {ESPACIO_DE_NOMBRES}>{}</m:oMath>",
            self.matematica(&a, None)
        )
    }

    /// En su propio renglón. El número, si lo lleva, queda en el margen derecho.
    pub(super) fn en_bloque(
        &self,
        puntos: f64,
        color: &str,
        alineacion: Alineacion,
        numero: Option<&str>,
    ) -> String {
        let a = Apariencia { puntos, color };
        let lado = match alineacion {
            Alineacion::Izquierda | Alineacion::Justificado => "left",
            Alineacion::Centro => "center",
            Alineacion::Derecha => "right",
        };
        format!(
            r#"<m:oMathPara {ESPACIO_DE_NOMBRES}><m:oMathParaPr><m:jc m:val="{lado}"/></m:oMathParaPr><m:oMath>{}</m:oMath></m:oMathPara>"#,
            self.matematica(&a, numero)
        )
    }
}

fn valor_con_unidad(valor: &str, unidad: &str) -> Vec<Nodo> {
    let mut nodos = vec![Nodo::Texto(valor.to_owned())];
    if !unidad.trim().is_empty() {
        nodos.push(Nodo::Normal(format!("\u{00A0}{}", unidad.trim())));
    }
    nodos
}

impl Parrafo {
    /// Una fórmula entre el texto del párrafo.
    pub fn formula(self, e: &Ecuacion, puntos: f64, color: &str) -> Self {
        self.crudo(&e.en_linea(puntos, color))
    }

    /// Una fórmula sola en el párrafo, con su número a la derecha si lo lleva.
    pub fn ecuacion(
        self,
        e: &Ecuacion,
        puntos: f64,
        color: &str,
        alineacion: Alineacion,
        numero: Option<&str>,
    ) -> Self {
        self.crudo(&e.en_bloque(puntos, color, alineacion, numero))
    }
}
