//! Renglones de la salida: demanda contra capacidad, o INCOMPLETO con su motivo.

use super::super::numeros::{dividir, num_redondeado, Res};
use super::Objeto;
use serde_json::{json, Value};

pub(super) fn incompleto(
    nombre: &str,
    demanda: Value,
    capacidad: Value,
    unidad: &str,
    clausula: &str,
    motivo: &str,
) -> Objeto {
    let fila = json!({
        "chequeo": nombre,
        "demanda": demanda,
        "capacidad": capacidad,
        "ratio": null,
        "estado": "INCOMPLETO",
        "unidad": unidad,
        "clausula": clausula,
        "motivo": motivo,
    });
    fila.as_object().cloned().unwrap_or_default()
}

/// Renglón demanda/capacidad. Con capacidad nula o negativa el ratio no está
/// definido y el renglón queda INCOMPLETO.
pub(super) fn chk(
    nombre: &str,
    demanda: f64,
    capacidad: f64,
    unidad: &str,
    clausula: &str,
) -> Res<Objeto> {
    let demanda_salida = num_redondeado(demanda, 6)?;
    let capacidad_salida = num_redondeado(capacidad, 6)?;
    if capacidad <= 0.0 {
        let motivo = "Capacidad nula o negativa: ratio indefinido.";
        return Ok(incompleto(
            nombre,
            demanda_salida,
            capacidad_salida,
            unidad,
            clausula,
            motivo,
        ));
    }
    let ratio = dividir(demanda, capacidad)?;
    let fila = json!({
        "chequeo": nombre,
        "demanda": demanda_salida,
        "capacidad": capacidad_salida,
        "unidad": unidad,
        "ratio": num_redondeado(ratio, 6)?,
        "estado": if ratio <= 1.0 { "CUMPLE" } else { "NO CUMPLE" },
        "clausula": clausula,
    });
    Ok(fila.as_object().cloned().unwrap_or_default())
}

/// Renglón INCOMPLETO del que no se llegó a calcular nada.
pub(super) fn sin_valores(nombre: &str, unidad: &str, clausula: &str, motivo: &str) -> Objeto {
    incompleto(nombre, Value::Null, Value::Null, unidad, clausula, motivo)
}
