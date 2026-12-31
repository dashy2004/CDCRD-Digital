//! Lee libros de tablas exportados por ETABS y escribe en JSON lo que entrega a la memoria.
//!
//! Con rutas en la línea de órdenes, un libro por línea. Sin ellas, recibe por la entrada
//! estándar el lote de la prueba de paridad (`nativo/pruebas/paridad_etabs.py`):
//! `[{"ruta": libro} | {"etabs": contrato}]`; el contrato se lee y se devuelve igual.
//!
//! Cada resultado es `{"ok": etabs, "avisos": […]}` o `{"error": mensaje}`.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use cdcrd_nucleo::etabs::{leer_libro, Etabs};
use serde_json::{json, Value};

fn leer(ruta: &str) -> Value {
    match leer_libro(Path::new(ruta)) {
        Ok(l) => json!({"ok": l.etabs, "avisos": l.avisos}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn atender(pedido: &Value) -> Value {
    if let Some(ruta) = pedido.get("ruta").and_then(Value::as_str) {
        return leer(ruta);
    }
    match serde_json::from_value::<Etabs>(pedido["etabs"].clone()) {
        Ok(etabs) => json!({"ok": etabs, "avisos": []}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn resultados(rutas: &[String]) -> Result<Vec<Value>, String> {
    if !rutas.is_empty() {
        return Ok(rutas.iter().map(|r| leer(r)).collect());
    }
    let mut entrada = String::new();
    io::stdin()
        .read_to_string(&mut entrada)
        .map_err(|e| format!("no se pudo leer: {e}"))?;
    let lote: Vec<Value> = serde_json::from_str(&entrada)
        .map_err(|e| format!("el lote no es un arreglo JSON: {e}"))?;
    Ok(lote.iter().map(atender).collect())
}

fn correr() -> Result<(), String> {
    let rutas: Vec<String> = std::env::args().skip(1).collect();
    let mut salida = io::stdout().lock();
    // Uno por línea: el lote se compara sin tener que cargarlo entero.
    for r in resultados(&rutas)? {
        writeln!(salida, "{r}").map_err(|e| format!("no se pudo escribir: {e}"))?;
    }
    Ok(())
}

fn main() -> ExitCode {
    match correr() {
        Ok(()) => ExitCode::SUCCESS,
        Err(motivo) => {
            eprintln!("leer_etabs: {motivo}");
            ExitCode::from(2)
        }
    }
}
