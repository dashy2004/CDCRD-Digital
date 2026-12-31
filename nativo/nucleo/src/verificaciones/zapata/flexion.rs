//! Flexión en la cara de la columna y opciones de armado.

use super::super::numeros::{a_flotante, dividir, malformada, mayor, num_redondeado, Res};
use super::chequeos::{chk, incompleto};
use super::{Objeto, Zapata};
use serde_json::{json, Value};

/// ACI 318-19 Tabla 21.2.1: factor de reducción para flexión.
const PHI_FLEXION: f64 = 0.90;
/// Brazo interno aproximado jd = 0.95 d.
const BRAZO_SOBRE_D: f64 = 0.95;
/// ACI 318-19 7.6.1.1: cuantía mínima de retracción y temperatura.
const CUANTIA_MINIMA: f64 = 0.0018;
const CLAUSULA: &str = "ACI 318-19 22.2 / As_min 7.6.1.1";
/// Barras ofrecidas, con su área en mm2.
const BARRAS: [(&str, f64); 3] = [
    ("#4 (1/2\")", 129.0),
    ("#5 (5/8\")", 198.0),
    ("#6 (3/4\")", 285.0),
];
const SEPARACIONES_M: [f64; 5] = [0.10, 0.125, 0.15, 0.20, 0.25];

/// As requerido contra As provisto en una dirección. `volado` es la distancia
/// de la cara de la columna al borde y `ancho` el lado perpendicular.
pub(super) fn chequear(z: &Zapata, qu: f64, eje: &str, volado: f64, ancho: f64) -> Res<Objeto> {
    let mu = qu * ancho * volado * volado / 2.0;
    let brazo = PHI_FLEXION * z.fy * BRAZO_SOBRE_D * z.d * 1000.0;
    let as_calculado = dividir(mu * 1e6, brazo)?;
    let as_minimo = CUANTIA_MINIMA * ancho * 1000.0 * z.h * 1000.0;
    let as_requerido = mayor(as_calculado, as_minimo);
    let nombre = format!("Flexion direccion {eje} (As requerido vs provisto)");
    let clave = format!("As_provisto_{eje}_mm2");
    let mut fila = match z.zapata.get(&clave) {
        None | Some(Value::Null) => incompleto(
            &nombre,
            num_redondeado(as_requerido, 1)?,
            Value::Null,
            "mm2",
            CLAUSULA,
            &format!("No se declaro {clave}; no se puede verificar flexion."),
        ),
        Some(provisto) => match a_flotante(provisto) {
            Some(provisto) => chk(&nombre, as_requerido, provisto, "mm2", CLAUSULA)?,
            None => return malformada(format!("{clave} no es un numero")),
        },
    };
    let gobierna = if as_minimo >= as_calculado {
        "As_min"
    } else {
        "flexion"
    };
    fila.insert("Mu_kNm".to_owned(), num_redondeado(mu, 1)?);
    fila.insert(
        "As_calculado_mm2".to_owned(),
        num_redondeado(as_calculado, 0)?,
    );
    fila.insert("As_minimo_mm2".to_owned(), num_redondeado(as_minimo, 0)?);
    fila.insert(
        "As_requerido_mm2".to_owned(),
        num_redondeado(as_requerido, 0)?,
    );
    fila.insert("gobierna".to_owned(), json!(gobierna));
    fila.insert(
        "opciones_armado".to_owned(),
        Value::Array(armados(as_requerido, ancho)?),
    );
    Ok(fila)
}

/// Por cada barra, la primera separación de la lista que provee el acero
/// requerido (la lista va de menor a mayor, igual que en el motor en Python).
fn armados(as_requerido: f64, ancho: f64) -> Res<Vec<Value>> {
    let mut opciones = Vec::new();
    for (barra, area) in BARRAS {
        for separacion in SEPARACIONES_M {
            let provisto = area * (ancho / separacion);
            if provisto >= as_requerido {
                opciones.push(json!({
                    "barra": barra,
                    "separacion_m": separacion,
                    "As_provisto_mm2": num_redondeado(provisto, 0)?,
                }));
                break;
            }
        }
    }
    Ok(opciones)
}
