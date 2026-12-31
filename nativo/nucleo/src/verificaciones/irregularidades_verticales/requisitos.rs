//! Requisitos que acompañan a V-3 y V-4: declaraciones que el modelo no
//! puede deducir y que el proyectista debe confirmar.

use super::super::numeros::{num, Res};
use super::pisos::Piso;
use super::reglas::Reglas;
use super::Chequeo;
use serde_json::{json, Map, Value};

/// V-4: desfase en el plano, prohibido salvo la excepción de columna de
/// 2.10.4.2.3.1 con soporte y conexiones verificados con Omega0.
pub(super) fn chequeo_desfase(reglas: &Reglas, cds: &str, piso: &Piso) -> Value {
    let base = Chequeo {
        tipo: Some("V-4"),
        piso: json!(piso.nombre),
        ..Chequeo::default()
    };
    if !piso.desfase {
        return Chequeo {
            presente: Some(false),
            estado: Some("CUMPLE"),
            clausula: Some("CDCRD T2 2.10.4.2.3 y Tabla 14"),
            ..base
        }
        .a_json();
    }
    let bandera = |clave: &str| piso.crudo.get(clave).and_then(Value::as_bool);
    let columna = bandera("elemento_discontinuo_columna");
    let omega = bandera("soporte_y_conexiones_omega0_verificados");
    let admite_excepcion = reglas.excepcion_columna_cds.iter().any(|c| c == cds);
    let (estado, motivo) = match (columna, omega) {
        _ if !admite_excepcion => ("NO CUMPLE", "V-4 prohibida sin excepcion aplicable."),
        (Some(false), _) => ("NO CUMPLE", "V-4 prohibida sin excepcion aplicable."),
        (Some(true), Some(true)) => (
            "CUMPLE",
            "Excepcion de columna y soporte/conexiones con Omega0 verificados.",
        ),
        (Some(true), Some(false)) => (
            "NO CUMPLE",
            "Falta verificar soporte y conexiones con Omega0.",
        ),
        _ => (
            "INCOMPLETO",
            "Declarar si el elemento es columna y si soporte/conexiones se verificaron con Omega0.",
        ),
    };
    Chequeo {
        presente: Some(true),
        estado: Some(estado),
        clausula: Some("CDCRD T2 2.10.4.2.3/2.10.4.2.3.1"),
        motivo: Some(motivo),
        ..base
    }
    .a_json()
}

/// T2 2.10.4.2.4: con V-3 presente, las fuerzas de las conexiones de diafragma
/// y de los colectores se amplifican 25 % y hay que declarar que se verificó.
pub(super) fn amplificaciones_v3(reglas: &Reglas, entrada: &Map<String, Value>) -> Res<Vec<Value>> {
    let grupos = [
        (
            "conexiones_diafragma_25pct_verificadas",
            "conexiones de diafragma",
            reglas.amplificacion_conexiones,
        ),
        (
            "colectores_25pct_verificados",
            "colectores y sus conexiones",
            reglas.amplificacion_colectores,
        ),
    ];
    grupos
        .iter()
        .map(|(clave, nombre, factor)| {
            let verificado = entrada.get(*clave).and_then(Value::as_bool);
            let cumple = verificado == Some(true);
            Ok(Chequeo {
                tipo: Some("V-3"),
                piso: json!(nombre),
                demanda: num(*factor)?,
                capacidad: if cumple { num(*factor)? } else { Value::Null },
                ratio: if cumple { json!(1.0) } else { Value::Null },
                presente: Some(true),
                estado: Some(match verificado {
                    Some(true) => "CUMPLE",
                    Some(false) => "NO CUMPLE",
                    None => "INCOMPLETO",
                }),
                clausula: Some("CDCRD T2 2.10.4.2.4"),
                motivo: (!cumple)
                    .then_some("Declarar y verificar amplificacion de fuerzas de 25%."),
                ..Chequeo::default()
            }
            .a_json())
        })
        .collect()
}
