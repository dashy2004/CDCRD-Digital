//! De qué está hecho el sistema resistente, leído de su fila de la Tabla 11.

/// De qué está hecho el sistema de la Tabla 11, por su clave y su nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ClaseDeSistema {
    pub muros: bool,
    /// Tiene columnas que son del sistema: pórticos, duales y columnas en voladizo.
    pub porticos: bool,
    pub arriostrado: bool,
}

impl ClaseDeSistema {
    pub(super) fn de(id: &str, nombre: &str) -> Self {
        let nombre = nombre.to_lowercase();
        Self {
            muros: nombre.contains("muros"),
            porticos: !id.trim().to_uppercase().starts_with("M-"),
            arriostrado: nombre.contains("arriostr"),
        }
    }

    /// La condición 1 de 2.10.3.2: pórticos de acero arriostrados o muros de corte.
    pub(super) fn admite_lamina_flexible(self, id: &str) -> bool {
        let id = id.trim().to_uppercase();
        id.starts_with("M-") || id.starts_with("PA-")
    }
}
