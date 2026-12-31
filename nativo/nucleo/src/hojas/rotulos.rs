//! Búsqueda por rótulo: el texto se compara sin tildes, mayúsculas ni espacios de más.

use serde_json::Value;
use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::UnicodeNormalization;

use super::celda::{es_espacio, recortar, Celda, Hoja};
use super::{error, Libro};
use crate::Resultado;

/// Columnas que se miran a la derecha de un rótulo.
const ALCANCE_DERECHA: usize = 4;

pub(crate) fn normalizar(texto: &str) -> String {
    let sin_tildes: String = texto
        .nfkd()
        .filter(|c| canonical_combining_class(*c) == 0)
        .collect();
    let unido = sin_tildes
        .split(es_espacio)
        .filter(|p| !p.is_empty())
        .collect::<Vec<_>>()
        .join(" ");
    recortar(unido.trim_end_matches(':')).to_lowercase()
}

/// Texto comparable de una celda; vacío si no es texto.
pub(super) fn norma(celda: &Celda) -> String {
    celda.texto().map(normalizar).unwrap_or_default()
}

pub(super) fn rotulos<'a>(
    hoja: &'a Hoja,
    rotulo: &str,
) -> impl Iterator<Item = (usize, usize)> + 'a {
    let objetivo = normalizar(rotulo);
    hoja.iter().enumerate().flat_map(move |(r, fila)| {
        let objetivo = objetivo.clone();
        fila.iter()
            .enumerate()
            .filter(move |(_, v)| v.texto().is_some() && norma(v) == objetivo)
            .map(move |(c, _)| (r, c))
    })
}

/// Celdas no vacías a la derecha de `(r, c)`, dentro del alcance.
pub(super) fn a_la_derecha(hoja: &Hoja, (r, c): (usize, usize)) -> impl Iterator<Item = &Celda> {
    hoja[r]
        .iter()
        .skip(c + 1)
        .take(ALCANCE_DERECHA)
        .filter(|v| !v.vacia())
}

fn sin_espacios(celda: &Celda) -> Celda {
    match celda {
        Celda::Texto(s) => Celda::from(recortar(s)),
        otra => otra.clone(),
    }
}

/// Primer valor a la derecha de la primera aparición del rótulo; los textos, sin espacios.
pub(super) fn valor(hoja: &Hoja, rotulo: &str) -> Option<Celda> {
    let lugar = rotulos(hoja, rotulo).next()?;
    a_la_derecha(hoja, lugar).next().map(sin_espacios)
}

/// Primer número a la derecha de la aparición `n` (desde 0) del rótulo.
pub(super) fn numero_en(hoja: &Hoja, rotulo: &str, n: usize) -> Option<Celda> {
    let lugar = rotulos(hoja, rotulo).nth(n)?;
    a_la_derecha(hoja, lugar)
        .find(|v| v.numero().is_some())
        .cloned()
}

pub(super) fn numero(hoja: &Hoja, rotulo: &str) -> Option<Celda> {
    numero_en(hoja, rotulo, 0)
}

/// Segundo número a la derecha del rótulo (la carga que acompaña a su factor).
pub(super) fn segundo_numero(hoja: &Hoja, rotulo: &str) -> Option<Celda> {
    let lugar = rotulos(hoja, rotulo).next()?;
    a_la_derecha(hoja, lugar)
        .filter(|v| v.numero().is_some())
        .nth(1)
        .cloned()
}

/// Primera hoja que contiene todos los rótulos.
pub(super) fn hoja_con<'a>(libro: &'a Libro, pedidos: &[&str]) -> Resultado<&'a Hoja> {
    libro
        .hojas()
        .map(|(_, h)| h)
        .find(|h| pedidos.iter().all(|x| rotulos(h, x).next().is_some()))
        .ok_or_else(|| {
            error(format!(
                "ninguna hoja contiene los rótulos: {}",
                pedidos.join(", ")
            ))
        })
}

/// El valor tal como va a `data.json`; `null` si el rótulo o su valor no están.
pub(super) fn a_json(celda: Option<Celda>, rotulo: &str) -> Resultado<Value> {
    celda.unwrap_or_default().a_json().ok_or_else(|| {
        error(format!(
            "la celda junto a «{rotulo}» es una fecha; se esperaba un número o un texto"
        ))
    })
}

/// Celda `c` de una fila que el encabezado exige más larga de lo que es.
pub(super) fn en<'a>(fila: &'a [Celda], c: usize, hoja: &str) -> Resultado<&'a Celda> {
    fila.get(c).ok_or_else(|| {
        error(format!(
            "la hoja «{hoja}» tiene una fila más corta que su encabezado"
        ))
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn normaliza_tildes_espacios_y_dos_puntos() {
        assert_eq!(normalizar("  Ubicación :"), "ubicacion");
        assert_eq!(normalizar("Area      (m²):"), "area (m2)");
        assert_eq!(normalizar("Cant.\u{a0}de\nLosas::"), "cant. de losas");
    }
}
