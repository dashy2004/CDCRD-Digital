//! Lo que el `proyecto.json` declara para el diafragma y las irregularidades: lo que el libro de
//! ETABS no dice y solo puede afirmar una persona. Todo con su motivo escrito.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use super::entrada::Proyecto;
use super::entrada_comprobar::TOPE_DE_PESO_KN;
use super::peso::normal;
use crate::{ErrorNucleo, Resultado};

pub(super) const CLASES: [&str; 3] = ["flexible", "rigido", "semirrigido"];
/// Las irregularidades que se pueden declarar, por su clave de las Tablas 12 y 14.
pub(super) const DECLARABLES: [&str; 11] = [
    "H-1", "H-2", "H-3", "H-4", "H-5", "V-1", "V-2", "V-3", "V-4", "V-5", "V-6",
];
/// Tope físico, amplio, de una dimensión en planta, en m.
const TOPE_DE_DIMENSION_M: f64 = 10_000.0;

/// El diafragma de uno o varios pisos del modelo.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DiafragmaDeclarado {
    /// Pisos de «Story Definitions» a los que se aplica.
    pub pisos: Vec<String>,
    /// Es una lámina metálica acanalada sin losa de concreto (2.10.3.2).
    #[serde(default)]
    pub lamina_metalica: bool,
    /// Clase que se adopta en vez de la que decide el programa: «flexible», «rigido» o
    /// «semirrigido».
    #[serde(default)]
    pub clase: Option<String>,
    /// La clase con el sismo en X o en Y, si no es la misma en las dos direcciones.
    #[serde(default)]
    pub clase_x: Option<String>,
    #[serde(default)]
    pub clase_y: Option<String>,
    /// Dimensión en planta del nivel a lo largo de X y de Y, en m, en vez de la medida.
    #[serde(default)]
    pub dimension_x_m: Option<f64>,
    #[serde(default)]
    pub dimension_y_m: Option<f64>,
    pub motivo: String,
}

/// Lo que se declara de una irregularidad que el libro no deja medir.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IrregularidadDeclarada {
    pub hay: bool,
    pub motivo: String,
    /// Para H-4 y V-4: si el elemento vertical discontinuo es una columna.
    #[serde(default)]
    pub el_elemento_discontinuo_es_columna: Option<bool>,
    /// Para H-4 y V-4: si sus soportes y conexiones se diseñaron con Ω0 (2.10.6.4).
    #[serde(default)]
    pub soportes_con_omega0: Option<bool>,
}

/// Resistencia a cargas laterales de un piso, en kN, en X y en Y.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResistenciaDePiso {
    pub piso: String,
    pub x_kn: f64,
    pub y_kn: f64,
}

/// La resistencia de cada piso, que no sale del análisis: la da quien diseñó.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Resistencias {
    pub pisos: Vec<ResistenciaDePiso>,
    pub motivo: String,
}

pub(super) type Declaradas = BTreeMap<String, IrregularidadDeclarada>;

fn error<T>(mensaje: impl Into<String>) -> Resultado<T> {
    Err(ErrorNucleo::Entrada(mensaje.into()))
}

fn sin_motivo(motivo: &str) -> bool {
    motivo.trim().is_empty()
}

impl DiafragmaDeclarado {
    /// La clase declarada para el sismo en esa dirección (0 es X y 1 es Y).
    pub(super) fn clase_en(&self, direccion: usize) -> Option<&str> {
        let propia = [&self.clase_x, &self.clase_y][direccion];
        propia.as_deref().or(self.clase.as_deref())
    }
}

impl Proyecto {
    /// El diafragma declarado para un piso del modelo.
    pub(super) fn diafragma_de(&self, piso: &str) -> Option<&DiafragmaDeclarado> {
        let suyo = |d: &&DiafragmaDeclarado| d.pisos.iter().any(|p| normal(p) == normal(piso));
        self.diafragmas.iter().find(suyo)
    }

    /// Lo que se puede rechazar de estas claves sin abrir el libro.
    pub(super) fn comprobar_irregulares(&self) -> Resultado<()> {
        let mut vistos = BTreeSet::new();
        for d in &self.diafragmas {
            let nombres = d.pisos.join(", ");
            if d.pisos.is_empty() || d.pisos.iter().any(|p| p.trim().is_empty()) {
                return error("en «diafragmas», una entrada no dice sus «pisos»");
            }
            for piso in &d.pisos {
                if !vistos.insert(normal(piso)) {
                    return error(format!(
                        "en «diafragmas», el piso «{piso}» está declarado dos veces"
                    ));
                }
            }
            if sin_motivo(&d.motivo) {
                return error(format!(
                    "en «diafragmas», lo declarado para «{nombres}» no dice por qué: falta su «motivo»"
                ));
            }
            for clase in [&d.clase, &d.clase_x, &d.clase_y].into_iter().flatten() {
                if !CLASES.contains(&clase.as_str()) {
                    return error(format!(
                        "en «diafragmas», la clase «{clase}» de «{nombres}» no existe: es «flexible», \
                         «rigido» o «semirrigido» (CDCRD 2.10.3)"
                    ));
                }
            }
            let dimensiones = [d.dimension_x_m, d.dimension_y_m];
            if dimensiones.iter().flatten().count() == 1 {
                return error(format!(
                    "en «diafragmas», «{nombres}» declara una sola dimensión: hacen falta \
                     «dimension_x_m» y «dimension_y_m»"
                ));
            }
            let posible = |x: &f64| x.is_finite() && *x > 0.0 && *x <= TOPE_DE_DIMENSION_M;
            if !dimensiones.iter().flatten().all(posible) {
                return error(format!(
                    "en «diafragmas», las dimensiones de «{nombres}» deben ser metros, mayores que \
                     cero y de no más de {TOPE_DE_DIMENSION_M} m"
                ));
            }
            let con_clase = d.clase.is_some() || d.clase_x.is_some() || d.clase_y.is_some();
            if !d.lamina_metalica && !con_clase && d.dimension_x_m.is_none() {
                return error(format!(
                    "en «diafragmas», la entrada de «{nombres}» no declara nada: ni \
                     «lamina_metalica», ni «clase», ni dimensiones"
                ));
            }
        }
        for (clave, declarada) in &self.irregularidades {
            if !DECLARABLES.contains(&clave.as_str()) {
                return error(format!(
                    "en «irregularidades», «{clave}» no es una clave de las Tablas 12 y 14: van de \
                     «H-1» a «H-5» y de «V-1» a «V-6»"
                ));
            }
            if sin_motivo(&declarada.motivo) {
                return error(format!(
                    "en «irregularidades», «{clave}» se declara sin decir por qué: falta su «motivo»"
                ));
            }
            let de_desfase = matches!(clave.as_str(), "H-4" | "V-4");
            let con_excepcion = declarada.el_elemento_discontinuo_es_columna.is_some()
                || declarada.soportes_con_omega0.is_some();
            if con_excepcion && !de_desfase {
                return error(format!(
                    "en «irregularidades», «{clave}» no tiene la excepción de la columna: \
                     «el_elemento_discontinuo_es_columna» y «soportes_con_omega0» son de H-4 y V-4"
                ));
            }
        }
        let Some(resistencias) = &self.resistencia_de_piso else {
            return Ok(());
        };
        if sin_motivo(&resistencias.motivo) {
            return error(
                "«resistencia_de_piso» no dice de dónde salen sus números: falta su «motivo»",
            );
        }
        let mut pisos = BTreeSet::new();
        for r in &resistencias.pisos {
            if r.piso.trim().is_empty() || !pisos.insert(normal(&r.piso)) {
                return error(format!(
                    "en «resistencia_de_piso», el piso «{}» está vacío o repetido",
                    r.piso
                ));
            }
            let posible = |x: f64| x.is_finite() && x > 0.0 && x <= TOPE_DE_PESO_KN;
            if !posible(r.x_kn) || !posible(r.y_kn) {
                return error(format!(
                    "en «resistencia_de_piso», la resistencia de «{}» debe ser un número de kN, \
                     finito y mayor que cero, en X y en Y",
                    r.piso
                ));
            }
        }
        if resistencias.pisos.len() < 2 {
            return error(
                "«resistencia_de_piso» trae menos de dos pisos: el piso débil compara cada piso \
                 con el de encima",
            );
        }
        Ok(())
    }
}
