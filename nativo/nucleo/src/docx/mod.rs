//! Escritor mínimo de Word (`.docx`): párrafos, tablas, imágenes, gráficas, encabezado y pie.

mod ecuacion;
mod elementos;
mod grafico;
mod paquete;
mod partes;
mod remisiones;

pub use ecuacion::{Ecuacion, ErrorDeEcuacion};
pub use elementos::{Alineacion, Borde, Celda, Fila, Parrafo, Tabla, Trazo, Vertical};
pub use grafico::Grafico;
pub use paquete::{Documento, Pagina};
pub use remisiones::{remision, tiene_sobrantes};

/// Colores y fuentes de la memoria.
pub mod estilo {
    pub const CUERPO: &str = "Cambria";
    pub const INTERFAZ: &str = "Segoe UI";
    pub const INTERFAZ_FUERTE: &str = "Segoe UI Semibold";
    pub const ACENTO: &str = "0F5C66";
    pub const ACENTO_CLARO: &str = "1A7F8E";
    pub const TINTA: &str = "1F2933";
    pub const GRIS: &str = "5F6B76";
    pub const FONDO_ENCABEZADO: &str = "EAF2F3";
    pub const LINEA: &str = "C9D3D6";
    pub const RESERVA: &str = "9AA7AD";
    pub const REJILLA: &str = "E1E7E9";
    /// Fondo de las filas de una tabla que hay que revisar.
    pub const FONDO_AVISO: &str = "FBE9E7";
    pub const ALERTA: &str = "B42318";
    /// Un veredicto favorable y el fondo de su celda.
    pub const BIEN: &str = "1E7B4B";
    pub const FONDO_BIEN: &str = "E7F4EC";
}

pub(crate) fn twips_de_cm(cm: f64) -> i64 {
    (cm * 1440.0 / 2.54).round() as i64
}

pub(crate) fn twips_de_pt(pt: f64) -> i64 {
    (pt * 20.0).round() as i64
}

pub(crate) fn emu_de_cm(cm: f64) -> i64 {
    (cm * 360_000.0).round() as i64
}

/// Escapa el texto y quita los caracteres de control que XML no admite.
pub(crate) fn escapar(s: &str) -> String {
    let mut r = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => r.push_str("&amp;"),
            '<' => r.push_str("&lt;"),
            '>' => r.push_str("&gt;"),
            '"' => r.push_str("&quot;"),
            '\t' | '\n' | '\r' => r.push(' '),
            '\0'..='\x1F' | '\u{FFFE}' | '\u{FFFF}' => {}
            _ => r.push(c),
        }
    }
    r
}

#[cfg(test)]
mod pruebas {
    use super::escapar;

    #[test]
    fn escapa_y_limpia() {
        assert_eq!(
            escapar("ø3/8\" <a> & b\x0C"),
            "ø3/8&quot; &lt;a&gt; &amp; b"
        );
    }
}
