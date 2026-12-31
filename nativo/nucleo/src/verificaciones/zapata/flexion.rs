//! Flexión en la cara de la columna y opciones de armado.

use super::super::numeros::{dividir, mayor, num_redondeado, Res};
use super::entrada::{Eje, Zapata};
use super::filas::{chk, incompleto};
use super::Objeto;
use serde_json::{json, Value};

/// ACI 318-19 Tabla 21.2.1: factor de reducción para flexión.
const PHI_FLEXION: f64 = 0.90;
/// Brazo interno aproximado jd = 0.95 d.
const BRAZO_SOBRE_D: f64 = 0.95;
/// CDCRD T5 5.8.15.1, p. 384, y ACI 318-19 8.6.1.1: cuantía mínima sobre el área total.
const CUANTIA_MINIMA: f64 = 0.0018;
const CLAUSULA: &str = "ACI 318-19 22.2 / As_min CDCRD T5 5.8.15.1, p. 384; ACI 318-19 8.6.1.1";
/// Barras ofrecidas, con su área en mm2.
const BARRAS: [(&str, f64); 3] = [
    ("#4 (1/2\")", 129.0),
    ("#5 (5/8\")", 198.0),
    ("#6 (3/4\")", 285.0),
];
const SEPARACIONES_M: [f64; 5] = [0.10, 0.125, 0.15, 0.20, 0.25];

/// Acero a flexión en la cara de la columna, por dirección. Áreas en mm².
pub(super) struct Acero {
    pub eje: Eje,
    /// Distancia de la cara de la columna al borde de la zapata.
    pub voladizo: f64,
    /// Lado perpendicular a `eje`.
    pub ancho: f64,
    pub d: f64,
    mu: f64,
    calculado: f64,
    minimo: f64,
    pub requerido: f64,
    pub provisto: Option<f64>,
}

impl Acero {
    pub fn calcular(z: &Zapata, eje: Eje, qu: f64) -> Res<Self> {
        let (lado, c, ancho, d) = z.direccion(eje);
        let voladizo = (lado - c) / 2.0;
        let mu = qu * ancho * voladizo * voladizo / 2.0;
        let brazo = PHI_FLEXION * z.fy * BRAZO_SOBRE_D * d * 1000.0;
        let calculado = dividir(mu * 1e6, brazo)?;
        let minimo = CUANTIA_MINIMA * ancho * 1000.0 * z.h * 1000.0;
        Ok(Self {
            eje,
            voladizo,
            ancho,
            d,
            mu,
            calculado,
            minimo,
            requerido: mayor(calculado, minimo),
            provisto: z.as_provisto(eje),
        })
    }
}

pub(super) fn nombre(eje: Eje) -> String {
    format!(
        "Flexion direccion {} (As requerido vs provisto)",
        eje.nombre()
    )
}

/// As requerido contra As provisto en una dirección.
pub(super) fn chequear(a: &Acero) -> Res<Objeto> {
    let nombre = nombre(a.eje);
    let mut fila = match a.provisto {
        None => incompleto(
            &nombre,
            num_redondeado(a.requerido, 1)?,
            Value::Null,
            "mm2",
            CLAUSULA,
            &format!(
                "No se declaro As_provisto_{}_mm2; no se puede verificar flexion.",
                a.eje.nombre()
            ),
        ),
        Some(provisto) => chk(&nombre, a.requerido, provisto, "mm2", CLAUSULA)?,
    };
    let gobierna = if a.minimo >= a.calculado {
        "As_min"
    } else {
        "flexion"
    };
    fila.insert("Mu_kNm".to_owned(), num_redondeado(a.mu, 1)?);
    fila.insert(
        "As_calculado_mm2".to_owned(),
        num_redondeado(a.calculado, 0)?,
    );
    fila.insert("As_minimo_mm2".to_owned(), num_redondeado(a.minimo, 0)?);
    fila.insert(
        "As_requerido_mm2".to_owned(),
        num_redondeado(a.requerido, 0)?,
    );
    fila.insert("gobierna".to_owned(), json!(gobierna));
    fila.insert(
        "opciones_armado".to_owned(),
        Value::Array(armados(a.requerido, a.ancho)?),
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
