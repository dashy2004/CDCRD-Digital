//! La fila de la Tabla 16 que el proyecto declara, cuando no es la del sistema de la Tabla 11.

use super::entrada::Proyecto;
use super::pasos::{n, Registro};
use super::tablas::{self, EleccionDePeriodo, FilaDePeriodo};
use crate::Resultado;

/// Una fila declarada que no es la del sistema y da un período mayor baja el cortante: sin su
/// motivo no se acepta.
pub(super) fn revisar_la_fila_declarada(
    p: &Proyecto,
    sistema: &str,
    hn_m: f64,
    declarada: &FilaDePeriodo,
    r: &mut Registro,
) -> Resultado<()> {
    if p.tabla_16.is_none() {
        return Ok(());
    }
    let EleccionDePeriodo::Deducida(propia) = tablas::fila_de_periodo(sistema, None)? else {
        return Ok(());
    };
    let ta = |f: &FilaDePeriodo| f.ct * hn_m.powf(f.x);
    if propia.clave == declarada.clave || ta(declarada) <= ta(&propia) {
        return Ok(());
    }
    let dicho = format!(
        "la fila «{}» declarada en «tabla_16» no es la del sistema {sistema}, «{}», y da un \
         período aproximado mayor, {} s en vez de {} s, es decir, menos cortante",
        declarada.tipo,
        propia.tipo,
        n(ta(declarada)),
        n(ta(&propia))
    );
    match p
        .tabla_16_motivo
        .as_deref()
        .map(str::trim)
        .filter(|m| !m.is_empty())
    {
        Some(motivo) => r.avisar(format!("Tabla 16: {dicho}. Motivo declarado: {motivo}.")),
        None => {
            let _: Option<()> = r.falta(
                "fila de la Tabla 16",
                dicho,
                "«tabla_16_motivo» en el proyecto, con la razón; o quitar «tabla_16»",
            );
        }
    }
    Ok(())
}
