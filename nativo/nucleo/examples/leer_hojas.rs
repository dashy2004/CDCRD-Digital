//! Lee un lote de libros en un solo proceso, para la prueba de paridad con el motor en Python
//! (`nativo/pruebas/paridad_hojas.py`).
//!
//! Recibe por la entrada estándar `[{"ruta", "trabajos": [{"funcion", …}]}]` y escribe, por
//! cada libro, `{"celdas": R, "resultados": [R]}`, donde `R` es `{"ok": valor}` o
//! `{"error": mensaje}`. Una función desconocida da `null`.

use std::io::{self, Read, Write};
use std::path::Path;
use std::process::ExitCode;

use cdcrd_nucleo::hojas::{self, Celda, Libro};
use cdcrd_nucleo::Resultado;
use serde_json::{json, Map, Value};

fn respuesta(r: Resultado<Value>) -> Value {
    match r {
        Ok(v) => json!({"ok": v}),
        Err(e) => json!({"error": e.to_string()}),
    }
}

fn celda(c: &Celda) -> Value {
    match c {
        // Como en el volcado del Python: un error de fórmula no trae valor.
        Celda::Vacia | Celda::Error => Value::Null,
        Celda::Entero(i) => json!(i),
        Celda::Real(x) => json!(x),
        Celda::Texto(s) => json!(s),
        Celda::Logico(b) => json!(b),
        Celda::Fecha(f) => json!({"fecha": f.texto(), "corta": f.corta()}),
    }
}

fn volcado(libro: &Libro) -> Value {
    libro
        .hojas()
        .map(|(nombre, hoja)| {
            let filas: Vec<Vec<Value>> =
                hoja.iter().map(|f| f.iter().map(celda).collect()).collect();
            json!([nombre, filas])
        })
        .collect()
}

fn texto<'a>(trabajo: &'a Value, clave: &str) -> &'a str {
    trabajo.get(clave).and_then(Value::as_str).unwrap_or("")
}

fn hoja<'a>(libro: &'a Libro, trabajo: &Value) -> Resultado<(&'a str, &'a hojas::Hoja)> {
    hojas::hoja_del_nivel(
        libro,
        texto(trabajo, "prefijo"),
        texto(trabajo, "nivel"),
        trabajo.get("indicada").and_then(Value::as_str),
    )
}

fn resolver(libro: &Libro, ruta: &Path, trabajo: &Value) -> Value {
    let r = match texto(trabajo, "funcion") {
        "sobrecarga" => hojas::sobrecarga_de(libro).map(Value::from),
        "encabezado" => Ok(hojas::encabezado_de(libro)),
        "hoja_del_nivel" => hoja(libro, trabajo).map(|(n, _)| json!(n)),
        "espesores" => hoja(libro, trabajo).and_then(|(n, h)| hojas::espesores_de(h, n)),
        "cargas" => hoja(libro, trabajo).and_then(|(n, h)| hojas::cargas_de(h, n)),
        "espectro" => hojas::espectro_de(libro),
        "tabla_espectro" => Ok(json!(hojas::tabla_espectro_de(libro))),
        "cuasi" => hojas::cuasi_de(libro),
        "art38" => hojas::art38_de(libro).map(Value::from),
        "bloque" => {
            let art = trabajo.get("art38").and_then(Value::as_str).map(Path::new);
            hojas::hojas_de_bloque(ruta, art)
        }
        _ => return Value::Null,
    };
    respuesta(r)
}

fn leer(pedido: &Value) -> Value {
    let ruta = Path::new(texto(pedido, "ruta"));
    let sin_trabajos = Vec::new();
    let trabajos = pedido
        .get("trabajos")
        .and_then(Value::as_array)
        .unwrap_or(&sin_trabajos);
    let mut salida = Map::new();
    match hojas::abrir(ruta) {
        Ok(libro) => {
            salida.insert("celdas".into(), json!({"ok": volcado(&libro)}));
            let resultados = trabajos.iter().map(|t| resolver(&libro, ruta, t)).collect();
            salida.insert("resultados".into(), resultados);
        }
        Err(e) => {
            salida.insert("celdas".into(), json!({"error": e.to_string()}));
        }
    }
    Value::Object(salida)
}

/// Con `diferencias`, el pedido es `{"hoja", "listado"}` y no hay libro que abrir.
fn atender(pedido: &Value) -> Value {
    match pedido.get("diferencias") {
        Some(d) => respuesta(hojas::diferencias_de_luces(&d["hoja"], &d["listado"])),
        None => leer(pedido),
    }
}

fn correr() -> Result<(), String> {
    let mut entrada = String::new();
    io::stdin()
        .read_to_string(&mut entrada)
        .map_err(|e| format!("no se pudo leer: {e}"))?;
    let lote: Vec<Value> = serde_json::from_str(&entrada)
        .map_err(|e| format!("el lote no es un arreglo JSON: {e}"))?;
    let resultados: Vec<Value> = lote.iter().map(atender).collect();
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
            eprintln!("leer_hojas: {motivo}");
            ExitCode::from(2)
        }
    }
}
