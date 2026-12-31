//! Cuándo una tabla de diseño de ETABS no se puede usar, y lo que se dice en su lugar.
//!
//! Una tabla con todos sus elementos en error, sin revisar o sin resultado no se imprime: sus
//! rayas y sus ceros se leerían como un diseño.

use super::super::Generador;
use super::Edificio;
use crate::etabs::Etabs;

/// Las claves de `estado_diseno`.
pub(super) const COLUMNAS: &str = "col";
pub(super) const VIGAS: &str = "viga";
pub(super) const NUDOS: &str = "nudo";
/// Cómo se llama en la memoria lo que cuenta cada clave.
const TABLAS: [(&str, &str); 3] = [(COLUMNAS, "columnas"), (VIGAS, "vigas"), (NUDOS, "nudos")];

/// Por qué la tabla de diseño de `clave` no se puede usar, con la cuenta; `None` si se puede.
pub(super) fn no_utilizable(e: &Etabs, clave: &str) -> Option<String> {
    let estado = e.estado_diseno.get(clave).filter(|s| s.n > 0)?;
    let n = estado.n;
    if estado.sin_revisar == n {
        Some(format!("ETABS no revisó ninguno de sus {n} elementos"))
    } else if estado.con_error == n {
        Some(format!("sus {n} elementos terminan con error de diseño"))
    } else if estado.sin_dato == n {
        Some(format!("ninguno de sus {n} elementos trae un resultado"))
    } else {
        None
    }
}

impl Generador<'_> {
    /// La frase que va en vez de la tabla, y su observación.
    pub(super) fn sin_tabla_de_diseno(&mut self, ed: &Edificio, que: &str, causa: &str) {
        self.parrafo_de(
            &format!("No se imprime la tabla de {que} de ETABS: {causa}."),
            10.0,
        );
        self.observar(
            ed,
            format!(
                "la tabla de diseño de {que} de ETABS no es utilizable y no se imprime: {causa}. El diseño de esos \
                 elementos no sale de este reporte."
            ),
        );
    }

    /// Las columnas en modo «Design» no dan la relación P-M-M: se dice una vez, con su causa.
    /// Devuelve si era el caso.
    pub(super) fn columnas_en_modo_diseno(&mut self, ed: &Edificio) -> bool {
        let estado = ed.e.estado_diseno.get(COLUMNAS);
        let Some(estado) = estado.filter(|s| s.en_modo_diseno > 0) else {
            return false;
        };
        let (en_diseno, n) = (estado.en_modo_diseno, estado.n);
        self.nota(
            "Columnas en modo de diseño: ETABS calcula el acero requerido y no da la relación P-M-M, que sale como \
             «—». La relación solo existe en modo de verificación («Check»), con el armado definido en la sección.",
        );
        self.observar(
            ed,
            format!(
                "{en_diseno} de {n} columnas están en modo «Design» y ETABS no da su relación P-M-M: falta pasarlas a \
                 «Check» con su armado para comprobarlas."
            ),
        );
        true
    }

    /// Los elementos que ETABS deja con error, por tabla y con su cuenta. De una tabla que no se
    /// imprime ya se dijo.
    pub(super) fn errores_de_diseno(&mut self, ed: &Edificio) {
        for (clave, que) in TABLAS {
            let estado = ed.e.estado_diseno.get(clave);
            let Some(estado) = estado.filter(|s| s.con_error > 0) else {
                continue;
            };
            if no_utilizable(ed.e, clave).is_some() {
                continue;
            }
            self.observar(
                ed,
                format!(
                    "{} de {} {que} terminan con error de diseño en ETABS («See Errors»): lo que la tabla da de ellas \
                     no es un diseño válido.",
                    estado.con_error, estado.n
                ),
            );
        }
    }
}
