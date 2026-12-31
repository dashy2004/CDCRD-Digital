//! Búsqueda por rótulo: el texto se compara sin tildes, mayúsculas ni espacios de más.

use serde_json::Value;
use unicode_normalization::char::canonical_combining_class;
use unicode_normalization::UnicodeNormalization;

use super::celda::{es_espacio, recortar, Celda, Hoja};
use super::{cuasi, error, espectro, Libro};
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

/// Si el texto de la celda es uno de los rótulos que buscan las hojas de espectro y de cortante.
fn es_rotulo_conocido(celda: &Celda) -> bool {
    let texto = norma(celda);
    !texto.is_empty()
        && espectro::rotulos_de_campos()
            .chain(cuasi::rotulos_de_campos())
            .any(|rotulo| normalizar(rotulo) == texto)
}

/// Si en esta celda acaba lo que pertenece al rótulo: un error de fórmula, un valor lógico, una
/// fecha u otro rótulo conocido. Una celda en blanco o un texto suelto (una unidad, un «=») no.
fn corta_la_busqueda(celda: &Celda) -> bool {
    match celda {
        Celda::Vacia | Celda::Entero(_) | Celda::Real(_) => false,
        Celda::Texto(_) => es_rotulo_conocido(celda),
        Celda::Error | Celda::Logico(_) | Celda::Fecha(_) => true,
    }
}

/// Los números de un rótulo: los que hay a su derecha, dentro del alcance, antes de la primera
/// celda que corta la búsqueda. Así no se toma el número del rótulo vecino.
fn numeros_del_rotulo(hoja: &Hoja, (r, c): (usize, usize)) -> impl Iterator<Item = &Celda> {
    hoja[r]
        .iter()
        .skip(c + 1)
        .take(ALCANCE_DERECHA)
        .take_while(|v| !corta_la_busqueda(v))
        .filter(|v| v.numero().is_some())
}

/// Primer número de la aparición `n` (desde 0) del rótulo.
pub(super) fn numero_en(hoja: &Hoja, rotulo: &str, n: usize) -> Option<Celda> {
    let lugar = rotulos(hoja, rotulo).nth(n)?;
    numeros_del_rotulo(hoja, lugar).next().cloned()
}

pub(super) fn numero(hoja: &Hoja, rotulo: &str) -> Option<Celda> {
    numero_en(hoja, rotulo, 0)
}

/// Segundo número del rótulo (la carga que acompaña a su factor).
pub(super) fn segundo_numero(hoja: &Hoja, rotulo: &str) -> Option<Celda> {
    let lugar = rotulos(hoja, rotulo).next()?;
    numeros_del_rotulo(hoja, lugar).nth(1).cloned()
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

    fn fila(celdas: Vec<Celda>) -> Hoja {
        vec![celdas]
    }

    #[test]
    fn el_numero_de_un_rotulo_no_es_el_de_su_vecino() {
        // Fa = | #N/A | Fv = | 1.5: el 1.5 es de Fv.
        let con_error = fila(vec!["Fa =".into(), Celda::Error, "Fv =".into(), 1.5.into()]);
        assert_eq!(numero(&con_error, "Fa ="), None);
        assert_eq!(numero(&con_error, "Fv ="), Some(Celda::Real(1.5)));
        // En blanco y luego otro rótulo: tampoco.
        let en_blanco = fila(vec!["Fa =".into(), Celda::Vacia, "Fv =".into(), 1.5.into()]);
        assert_eq!(numero(&en_blanco, "Fa ="), None);
        // Un lógico tras el primer número corta el segundo.
        let cortada = fila(vec![
            "Entrepisos".into(),
            0.15.into(),
            Celda::Logico(true),
            570.0.into(),
        ]);
        assert_eq!(numero(&cortada, "Entrepisos"), Some(Celda::Real(0.15)));
        assert_eq!(segundo_numero(&cortada, "Entrepisos"), None);
    }

    #[test]
    fn una_celda_en_blanco_o_una_unidad_no_cortan_la_busqueda() {
        let hoja = fila(vec![
            "Fa =".into(),
            Celda::Vacia,
            "=".into(),
            1.2.into(),
            "g".into(),
        ]);
        assert_eq!(numero(&hoja, "Fa ="), Some(Celda::Real(1.2)));
        let pares = fila(vec![
            "Techo".into(),
            0.1.into(),
            "ton".into(),
            45.5.into(),
            "X=".into(),
            0.75.into(),
        ]);
        assert_eq!(segundo_numero(&pares, "Techo"), Some(Celda::Real(45.5)));
        // Sin su carga, el segundo número no es el de «X=».
        let sin_carga = fila(vec!["Techo".into(), 0.1.into(), "X=".into(), 0.75.into()]);
        assert_eq!(segundo_numero(&sin_carga, "Techo"), None);
    }

    #[test]
    fn normaliza_tildes_espacios_y_dos_puntos() {
        assert_eq!(normalizar("  Ubicación :"), "ubicacion");
        assert_eq!(normalizar("Area      (m²):"), "area (m2)");
        assert_eq!(normalizar("Cant.\u{a0}de\nLosas::"), "cant. de losas");
    }
}
