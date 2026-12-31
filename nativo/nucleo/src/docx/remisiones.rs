//! Las remisiones: marcas que ocupan el sitio de un número hasta que el documento los conoce
//! todos, y la comprobación de que al final no queda ninguna.

use crate::{ErrorNucleo, Resultado};

/// Marcas que encierran una remisión hasta que se conoce su número. Son de uso privado en
/// Unicode: no aparecen en un texto corriente.
pub(super) const ABRE_REMISION: char = '\u{E000}';
pub(super) const CIERRA_REMISION: char = '\u{E001}';

/// Texto que ocupa el sitio de una remisión a `clave` hasta que `Documento::resolver` lo cambia.
pub fn remision(clave: &str) -> String {
    format!("{ABRE_REMISION}{clave}{CIERRA_REMISION}")
}

/// Cuánto de un párrafo se copia en un mensaje para que se le reconozca.
pub(super) const LARGO_DE_UNA_CITA: usize = 120;

/// El texto lleva una marca de datos, una cita o una remisión que debió cambiarse.
pub fn tiene_sobrantes(texto: &str) -> bool {
    texto.contains("{{") || texto.contains("[[") || texto.contains(ABRE_REMISION)
}

/// El texto de un trozo de XML: sin etiquetas y con sus caracteres de verdad.
pub(super) fn texto_de(xml: &str) -> String {
    let mut dentro = false;
    let sin_etiquetas: String = xml
        .chars()
        .filter(|c| match c {
            '<' => {
                dentro = true;
                false
            }
            '>' => {
                dentro = false;
                false
            }
            _ => !dentro,
        })
        .collect();
    sin_etiquetas
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

/// `texto` con cada remisión cambiada por su número, sin escapar: lo escapa quien lo escriba.
pub(super) fn con_numeros(
    texto: &str,
    numero: &impl Fn(&str) -> Option<String>,
) -> Resultado<String> {
    let (mut nuevo, mut resto) = (String::with_capacity(texto.len()), texto);
    while let Some(abre) = resto.find(ABRE_REMISION) {
        let dentro = &resto[abre + ABRE_REMISION.len_utf8()..];
        let Some(largo) = dentro.find(CIERRA_REMISION) else {
            break;
        };
        let clave = &dentro[..largo];
        let escrito = numero(clave).ok_or_else(|| {
            ErrorNucleo::Entrada(format!("la remisión [[{clave}]] no tiene destino"))
        })?;
        nuevo.push_str(&resto[..abre]);
        nuevo.push_str(&escrito);
        resto = &dentro[largo + CIERRA_REMISION.len_utf8()..];
    }
    nuevo.push_str(resto);
    Ok(nuevo)
}
