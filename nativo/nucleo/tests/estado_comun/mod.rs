//! Tablas de diseño inventadas que no dan un resultado utilizable, y un libro con número de
//! licencia, para las pruebas del lector y de la memoria.
#![allow(dead_code)]

use serde_json::{json, Value};

use crate::etabs_comun::{tabla, Hojas};

pub const COLUMNAS: &str = "Concrete Column Design Summary - ACI 318-19";
pub const NUDOS: &str = "Concrete Joint Design Summary - ACI 318-19";
pub const PATRONES: &str = "Load Pattern Definitions";
/// Inventado: ningún libro real entra en el repositorio.
pub const LICENCIA: &str = "*9ZQ7INVENTADO42";
const SIN: &str = "No Message";

fn filas(v: Value) -> Vec<Value> {
    v.as_array().unwrap().clone()
}

/// Dos columnas en modo «Design», que no dan relación P-M-M, cada una con su `Status`.
pub fn con_columnas_en_diseno(t: &mut Hojas, estados: [&str; 2]) {
    *tabla(t, COLUMNAS) = filas(json!([
        [
            "Story",
            "UniqueName",
            "DesignSect",
            "DesignOpt",
            "Status",
            "PMMRatio",
            "PMMCombo",
            "AsMin",
            "As",
            "WarnMsg",
            "ErrMsg"
        ],
        [null, null, null, null, null, null, null, "mm²", "mm²"],
        ["N2", 10, "C1", "Design", estados[0], null, null, 1600, 3400, SIN, SIN],
        ["N2", 11, "C1", "Design", estados[1], null, null, 1600, 2000, SIN, SIN]
    ]));
}

/// Dos nudos que ETABS no revisó.
pub fn con_nudos_sin_revisar(t: &mut Hojas) {
    let sin_revisar = "Joint check not done.";
    *tabla(t, NUDOS) = filas(json!([
        [
            "Story",
            "UniqueName",
            "DesignSect",
            "Status",
            "BCMajRatio",
            "BCMinRatio",
            "JSMajRatio",
            "JSMinRatio",
            "WarnMsg",
            "ErrMsg"
        ],
        [],
        [
            "N2",
            10,
            "C1",
            sin_revisar,
            null,
            null,
            null,
            null,
            SIN,
            SIN
        ],
        [
            "N2",
            11,
            "C1",
            sin_revisar,
            null,
            null,
            null,
            null,
            SIN,
            SIN
        ]
    ]));
}

/// Cambia el tipo de los patrones de un tipo a otro.
pub fn con_tipo_de_patron(t: &mut Hojas, de: &str, a: &str) {
    for fila in tabla(t, PATRONES).iter_mut().skip(2) {
        if fila[2] == de {
            fila[2] = json!(a);
        }
    }
}

pub fn con_licencia(t: &mut Hojas) {
    *tabla(t, "Program Control") = filas(json!([
        ["ProgramName", "Version", "ConcFrmCode", "LicenseNum"],
        [],
        ["ETABS", "23.3.0", "ACI 318-19", LICENCIA]
    ]));
}
