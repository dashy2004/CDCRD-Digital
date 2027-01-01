//! Campos que se repiten en el formulario del muro especial: los de cada ala y los del
//! detallado de cada borde.

use super::super::campos::{Campo, Clase};

pub(super) const fn campo(
    clave: &'static str,
    rotulo: &'static str,
    unidad: &'static str,
    clase: Clase,
) -> Campo {
    Campo {
        clave,
        rotulo,
        unidad,
        clase,
        omision: "",
    }
}

pub(super) const fn numero(
    clave: &'static str,
    rotulo: &'static str,
    unidad: &'static str,
) -> Campo {
    campo(clave, rotulo, unidad, Clase::Numero)
}

pub(super) const fn si_no(clave: &'static str, rotulo: &'static str) -> Campo {
    campo(clave, rotulo, "", Clase::SiNo)
}

pub(super) const fn texto(clave: &'static str, rotulo: &'static str) -> Campo {
    campo(clave, rotulo, "", Clase::Texto)
}

/// Campos de un ala; `$ala` es `seccion.ala_1` o `seccion.ala_2`.
macro_rules! ala {
    ($ala:literal) => {
        &[
            numero(concat!($ala, ".espesor"), "Espesor", "m"),
            numero(
                concat!($ala, ".vuelo_a"),
                "Vuelo a, desde la cara del alma",
                "m",
            ),
            numero(
                concat!($ala, ".vuelo_b"),
                "Vuelo b, desde la otra cara",
                "m",
            ),
            numero(
                concat!($ala, ".alma_vecina_a"),
                "Distancia libre al alma vecina, lado a",
                "m",
            ),
            numero(
                concat!($ala, ".alma_vecina_b"),
                "Distancia libre al alma vecina, lado b",
                "m",
            ),
            si_no(
                concat!($ala, ".sin_alma_vecina_a"),
                "Sin alma vecina en el lado a",
            ),
            si_no(
                concat!($ala, ".sin_alma_vecina_b"),
                "Sin alma vecina en el lado b",
            ),
            numero(concat!($ala, ".rho_l"), "Cuantía vertical", ""),
            numero(concat!($ala, ".db_l"), "Barra vertical", "m"),
            numero(
                concat!($ala, ".s_l"),
                "Separación de la barra vertical",
                "m",
            ),
            numero(concat!($ala, ".capas"), "Capas", ""),
        ]
    };
}

/// Campos de un elemento especial de borde; `$borde` es `borde` o `borde.extremo_n`.
macro_rules! elemento {
    ($borde:literal) => {
        &[
            numero(concat!($borde, ".elemento.l_be"), "Longitud l_be", "m"),
            numero(concat!($borde, ".elemento.b"), "Ancho b", "m"),
            numero(
                concat!($borde, ".elemento.bc1"),
                "Núcleo bc1, a lo largo del muro",
                "m",
            ),
            numero(
                concat!($borde, ".elemento.bc2"),
                "Núcleo bc2, en el espesor",
                "m",
            ),
            numero(
                concat!($borde, ".elemento.s"),
                "Separación de estribos s",
                "m",
            ),
            numero(
                concat!($borde, ".elemento.hx"),
                "Separación entre barras soportadas hx",
                "m",
            ),
            numero(
                concat!($borde, ".elemento.db_long"),
                "Barra longitudinal",
                "m",
            ),
            numero(
                concat!($borde, ".elemento.Ash1_mm2"),
                "Ramas que cruzan bc1",
                "mm²",
            ),
            numero(
                concat!($borde, ".elemento.Ash2_mm2"),
                "Ramas que cruzan bc2",
                "mm²",
            ),
            numero(
                concat!($borde, ".elemento.extension_vertical"),
                "Altura confinada",
                "m",
            ),
            numero(
                concat!($borde, ".elemento.ancho_en_ala"),
                "Ancho del elemento en el ala",
                "m",
            ),
        ]
    };
}

/// Campos de un borde sin elemento especial; `$borde` es `borde` o `borde.extremo_n`.
macro_rules! sin_elemento {
    ($borde:literal) => {
        &[
            si_no(
                concat!($borde, ".sin_elemento.ganchos_o_estribos_U"),
                "Ganchos o estribos en U en el refuerzo horizontal",
            ),
            numero(
                concat!($borde, ".sin_elemento.rho_borde"),
                "Cuantía de borde",
                "",
            ),
            numero(
                concat!($borde, ".sin_elemento.s_borde"),
                "Separación de estribos",
                "m",
            ),
            numero(
                concat!($borde, ".sin_elemento.hx"),
                "Separación entre barras soportadas hx",
                "m",
            ),
            numero(
                concat!($borde, ".sin_elemento.db_long"),
                "Barra longitudinal",
                "m",
            ),
            si_no(
                concat!($borde, ".sin_elemento.zona_critica"),
                "Dentro de la zona crítica",
            ),
            numero(
                concat!($borde, ".sin_elemento.longitud_estribada"),
                "Longitud estribada",
                "m",
            ),
        ]
    };
}

pub(super) const ALA_1: &[Campo] = ala!("seccion.ala_1");
pub(super) const ALA_2: &[Campo] = ala!("seccion.ala_2");
pub(super) const ELEMENTO: &[Campo] = elemento!("borde");
pub(super) const ELEMENTO_1: &[Campo] = elemento!("borde.extremo_1");
pub(super) const ELEMENTO_2: &[Campo] = elemento!("borde.extremo_2");
pub(super) const SIN_ELEMENTO: &[Campo] = sin_elemento!("borde");
pub(super) const SIN_ELEMENTO_1: &[Campo] = sin_elemento!("borde.extremo_1");
pub(super) const SIN_ELEMENTO_2: &[Campo] = sin_elemento!("borde.extremo_2");
