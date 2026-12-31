//! Avisos sobre lo que el libro no trae: la memoria saldría sin ello y conviene saberlo antes.

use super::campos::{
    AREA, ASIG_AREA, ASIG_PILAS, ASIG_PORTICO, CARGAS_LOSA, CASOS, COLUMNAS, COMBOS, CONCRETOS,
    FUENTE_MASA, MASA, MATERIALES, MUROS, MUROS_COMBOS, MUROS_PREF, NUDOS, PATRONES, PILAS,
    PORTICO, PROGRAMA, SISMO_AUTO, VIGAS,
};
use super::tablas::{Fila, Tablas};

/// Tablas sin las que la memoria sale con huecos.
#[rustfmt::skip]
const ESPERADAS: [&str; 17] = [
    PROGRAMA, MATERIALES, CONCRETOS, PORTICO, AREA, PATRONES, CARGAS_LOSA, FUENTE_MASA, CASOS,
    COMBOS, ASIG_PORTICO, ASIG_AREA, MASA, SISMO_AUTO, COLUMNAS, VIGAS, NUDOS,
];

pub(super) fn revisar(tablas: &mut Tablas) {
    let faltan: Vec<&str> = ESPERADAS.into_iter().filter(|t| !tablas.tiene(t)).collect();
    if !faltan.is_empty() {
        tablas.avisar(format!(
            "El libro no trae estas tablas, o están vacías, y sus datos faltan: {}.",
            faltan.join(", ")
        ));
    }
    revisar_muros(tablas);
}

fn revisar_muros(tablas: &mut Tablas) {
    if !tablas.tiene(PILAS) && !tablas.tiene(MUROS) {
        if tablas.filas(AREA).any(|f| f.texto("Type") == "Wall") {
            tablas.avisar(format!(
                "El modelo define secciones de muro y el libro no trae «{PILAS}»: si los muros tienen pilas, la memoria sale sin ellos."
            ));
        }
        return;
    }
    if !tablas.tiene(ASIG_PILAS) {
        tablas.avisar(format!(
            "El libro no trae «{ASIG_PILAS}»: todos los muros se cuentan como si no tuvieran pila asignada."
        ));
    }
    if !tablas.tiene(MUROS) {
        return;
    }
    for t in [PILAS, MUROS_PREF, MUROS_COMBOS] {
        if !tablas.tiene(t) {
            tablas.avisar(format!(
                "El libro no trae «{t}», del diseño de muros: ese dato queda vacío."
            ));
        }
    }
    let sin_flexion = |f: Fila| f.numero("DCRatio").is_none() && f.numero("ReinfPcent").is_none();
    if tablas.filas(MUROS).all(sin_flexion) {
        tablas.avisar(format!(
            "La tabla «{MUROS}» no trae ni la relación D/C ni la cuantía requerida de ninguna pila."
        ));
    }
}
