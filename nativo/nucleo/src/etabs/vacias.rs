//! Celdas numéricas vacías: cuáles son un error y cuáles deja ETABS en blanco.

use super::campos::{Campo, Clase, Definicion, CARGAS_LOSA, COMBOS, FUENTE_MASA, PORTICO};
use super::tablas::Valor;

/// Tabla, campo y el otro campo de su fila sin el que no dice nada: una combinación sin
/// términos, un conjunto sin cargas y una fuente de masa sin patrones traen los dos en blanco.
const SEGUN_OTRO: [(&str, &str, &str); 3] = [
    (COMBOS, "SF", "LoadName"),
    (CARGAS_LOSA, "LoadValue", "LoadPattern"),
    (FUENTE_MASA, "Multiplier", "LoadPattern"),
];
/// Un perfil variable o una lista de autoselección no tiene propiedades propias.
pub(super) const PROPIEDADES: [&str; 3] = ["Area", "I33", "I22"];
/// Así empieza el nombre de toda forma de hormigón, que siempre las tiene.
const HORMIGON: &str = "Concrete";

/// El primer campo de la fila que viene vacío y no puede.
pub(super) fn exigido_vacio(d: &'static Definicion, fila: &[Valor]) -> Option<&'static Campo> {
    let campos = d.campos.iter().zip(fila);
    campos
        .filter(|(c, v)| matches!(c.clase, Clase::Numero(_)) && **v == Valor::Vacio)
        .map(|(c, _)| c)
        .find(|c| se_exige(d, c, fila))
}

fn se_exige(d: &Definicion, campo: &Campo, fila: &[Valor]) -> bool {
    let valor = |clave: &str| {
        let posicion = d.campos.iter().position(|c| c.clave == clave);
        posicion.and_then(|i| fila.get(i)).unwrap_or(&Valor::Vacio)
    };
    let rector = SEGUN_OTRO
        .iter()
        .find(|(tabla, clave, _)| *tabla == d.nombre && *clave == campo.clave);
    if let Some((_, _, otro)) = rector {
        return *valor(otro) != Valor::Vacio;
    }
    if d.nombre == PORTICO && PROPIEDADES.iter().all(|p| *valor(p) == Valor::Vacio) {
        let de_hormigon = matches!(valor("Shape"), Valor::Texto(s) if s.starts_with(HORMIGON));
        return de_hormigon && campo.presencia.es_exigida();
    }
    campo.presencia.es_exigida()
}
