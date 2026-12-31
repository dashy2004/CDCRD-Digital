//! Los mensajes que deja el diseño en cada fila.

use super::tablas::Fila;

const SIN_MENSAJE: &str = "No Message";

/// ETABS a veces pega el mismo mensaje dos veces seguidas.
fn sin_repetir(mensaje: &str) -> &str {
    let (primera, segunda) = mensaje
        .split_at_checked(mensaje.len() / 2)
        .unwrap_or(("", mensaje));
    if primera == segunda {
        primera
    } else {
        mensaje
    }
}

/// Aviso y error de la fila, si los trae.
pub(super) fn mensajes_de<'a>(f: &Fila<'a>) -> impl Iterator<Item = &'a str> {
    [f.texto("WarnMsg"), f.texto("ErrMsg")]
        .into_iter()
        .filter(|m| !m.is_empty() && *m != SIN_MENSAJE)
        .map(sin_repetir)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn mitades_iguales() {
        for (mensaje, esperado) in [
            ("abab", "ab"),
            ("ab", "ab"),
            ("aba", "aba"),
            ("ñañañaña", "ñaña"),
            ("aña", "aña"), // la mitad cae dentro de un carácter
            ("éé", "é"),
        ] {
            assert_eq!(sin_repetir(mensaje), esperado);
        }
    }
}
