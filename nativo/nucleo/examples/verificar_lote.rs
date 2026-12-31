//! Corre un lote de verificaciones en un solo proceso, para la prueba de
//! paridad con el motor en Python (`nativo/pruebas/paridad_verificaciones.py`).
//!
//! Lee por la entrada estándar un arreglo de `{"verificacion", "entrada"}` y
//! escribe el arreglo de resultados, en el mismo orden. Una verificación
//! desconocida da `null`. La verificación auxiliar `_redondeo`, con entrada
//! `{"x", "decimales"}`, devuelve `redondear(x, decimales)`, y `_eco` devuelve su
//! entrada tal como se leyó.

use cdcrd_nucleo::verificaciones;
use serde_json::Value;
use std::io::{self, Read, Write};
use std::process::ExitCode;

fn resolver(caso: &Value) -> Value {
    let entrada = caso.get("entrada").unwrap_or(&Value::Null);
    match caso.get("verificacion").and_then(Value::as_str) {
        Some("_redondeo") => redondeo(entrada),
        Some("_eco") => entrada.clone(),
        Some(nombre) => verificaciones::verificar(nombre, entrada).unwrap_or(Value::Null),
        None => Value::Null,
    }
}

fn redondeo(entrada: &Value) -> Value {
    let x = entrada.get("x").and_then(Value::as_f64);
    let decimales = entrada.get("decimales").and_then(Value::as_u64);
    match (x, decimales.and_then(|d| u32::try_from(d).ok())) {
        (Some(x), Some(decimales)) => Value::from(verificaciones::redondear(x, decimales)),
        _ => Value::Null,
    }
}

fn correr() -> Result<(), String> {
    let mut texto = String::new();
    io::stdin()
        .read_to_string(&mut texto)
        .map_err(|e| format!("no se pudo leer: {e}"))?;
    let lote: Vec<Value> =
        serde_json::from_str(&texto).map_err(|e| format!("el lote no es un arreglo JSON: {e}"))?;
    let resultados: Vec<Value> = lote.iter().map(resolver).collect();
    let mut salida = io::stdout().lock();
    serde_json::to_writer(&mut salida, &resultados)
        .map_err(|e| format!("no se pudo escribir: {e}"))?;
    salida
        .flush()
        .map_err(|e| format!("no se pudo escribir: {e}"))
}

fn main() -> ExitCode {
    match correr() {
        Ok(()) => ExitCode::SUCCESS,
        Err(motivo) => {
            eprintln!("verificar_lote: {motivo}");
            ExitCode::from(2)
        }
    }
}
