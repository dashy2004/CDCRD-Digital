//! Flexión en la cara de la columna y opciones de armado.

use super::super::numeros::{dividir, mayor, num_redondeado, Res};
use super::entrada::{Eje, Zapata};
use super::filas::{chk, incompleto};
use super::ubicacion::sin_conformidad;
use super::Objeto;
use serde_json::{json, Value};

/// ACI 318-19 Tabla 21.2.1: factor de reducción para flexión, solo con la sección controlada
/// por tracción.
const PHI_FLEXION: f64 = 0.90;
/// ACI 318-19 22.2.2.4.1: tensión del bloque de compresión sobre f'c.
const BLOQUE: f64 = 0.85;
/// ACI 318-19 22.2.2.1: deformación última del hormigón.
const EPSILON_CU: f64 = 0.003;
/// ACI 318-19 20.2.2.2: módulo del acero, MPa.
const ES_MPA: f64 = 200_000.0;
const MOTIVO_NO_ALCANZA: &str = "La seccion no alcanza a flexion: Mu supera lo que el bloque de \
     compresion puede equilibrar con cualquier acero; aumente el peralte.";
const MOTIVO_NO_CONTROLADA: &str = "Con el mayor entre el acero requerido y el provisto la \
     seccion no queda controlada por traccion (et < ety + 0.003): phi = 0.90 no vale (ACI 318-19 \
     21.2.2).";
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
    /// Por resistencia; `None` si la sección no alcanza con ningún acero.
    calculado: Option<f64>,
    minimo: f64,
    pub provisto: Option<f64>,
    /// Si phi = 0.90 vale con el mayor entre el acero requerido y el provisto.
    controlada: bool,
}

impl Acero {
    pub fn calcular(z: &Zapata, eje: Eje, qu: f64) -> Res<Self> {
        let (lado, c, ancho, d) = z.direccion(eje);
        let voladizo = (lado - c) / 2.0;
        let mu = qu * ancho * voladizo * voladizo / 2.0;
        let (b_mm, d_mm) = (ancho * 1000.0, d * 1000.0);
        let calculado = acero_por_resistencia(mu, b_mm, d_mm, z.fc, z.fy)?;
        let minimo = CUANTIA_MINIMA * ancho * 1000.0 * z.h * 1000.0;
        let provisto = z.as_provisto(eje);
        let controlada = match calculado {
            Some(calculado) => {
                let colocado = mayor(mayor(calculado, minimo), provisto.unwrap_or(0.0));
                controlada_por_traccion(colocado, b_mm, d_mm, z.fc, z.fy)?
            }
            None => false,
        };
        Ok(Self {
            eje,
            voladizo,
            ancho,
            d,
            mu,
            calculado,
            minimo,
            provisto,
            controlada,
        })
    }

    /// El mayor entre el calculado y el mínimo; `None` si la sección no alcanza.
    pub fn requerido(&self) -> Option<f64> {
        self.calculado
            .map(|calculado| mayor(calculado, self.minimo))
    }
}

/// ACI 318-19 Tabla 22.2.2.4.3: relación a/c del bloque de compresión.
fn beta_1(fc: f64) -> f64 {
    if fc <= 28.0 {
        0.85
    } else if fc >= 55.0 {
        0.65
    } else {
        0.85 - 0.05 * (fc - 28.0) / 7.0
    }
}

/// As (mm²) que da φ·As·fy·(d − a/2) = Mu con a = As·fy / (0.85·f'c·b), en forma cerrada.
/// `None` si la cuadrática no tiene solución: la sección no alcanza. `b` y `d` en mm.
fn acero_por_resistencia(mu: f64, b: f64, d: f64, fc: f64, fy: f64) -> Res<Option<f64>> {
    let rn = dividir(mu * 1e6, PHI_FLEXION * b * d * d)?;
    let discriminante = 1.0 - 2.0 * rn / (BLOQUE * fc);
    if discriminante < 0.0 {
        return Ok(None);
    }
    let acero = dividir(BLOQUE * fc * b * d, fy)? * (1.0 - discriminante.sqrt());
    Ok(Some(acero))
}

/// ACI 318-19 21.2.2: εt ≥ εty + 0.003, con c = a / β1. `b` y `d` en mm.
fn controlada_por_traccion(acero: f64, b: f64, d: f64, fc: f64, fy: f64) -> Res<bool> {
    let c = dividir(dividir(acero * fy, BLOQUE * fc * b)?, beta_1(fc))?;
    Ok(c <= d * EPSILON_CU / (2.0 * EPSILON_CU + fy / ES_MPA))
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
    let (Some(calculado), Some(requerido)) = (a.calculado, a.requerido()) else {
        return que_no_alcanza(a, &nombre);
    };
    let mut fila = match a.provisto {
        None => incompleto(
            &nombre,
            num_redondeado(requerido, 1)?,
            Value::Null,
            "mm2",
            CLAUSULA,
            &format!(
                "No se declaro As_provisto_{}_mm2; no se puede verificar flexion.",
                a.eje.nombre()
            ),
        ),
        Some(provisto) => chk(&nombre, requerido, provisto, "mm2", CLAUSULA)?,
    };
    let gobierna = if a.minimo >= calculado {
        "As_min"
    } else {
        "flexion"
    };
    fila.insert("Mu_kNm".to_owned(), num_redondeado(a.mu, 1)?);
    fila.insert("As_calculado_mm2".to_owned(), num_redondeado(calculado, 0)?);
    fila.insert("As_minimo_mm2".to_owned(), num_redondeado(a.minimo, 0)?);
    fila.insert("As_requerido_mm2".to_owned(), num_redondeado(requerido, 0)?);
    fila.insert("gobierna".to_owned(), json!(gobierna));
    fila.insert(
        "opciones_armado".to_owned(),
        Value::Array(armados(requerido, a.ancho)?),
    );
    Ok(sin_dar_por_buena(fila, a.controlada))
}

/// Con la sección sin controlar por tracción, phi = 0.90 no vale: lo que ya no cumple sigue sin
/// cumplir y lo demás queda INCOMPLETO con el motivo.
fn sin_dar_por_buena(mut fila: Objeto, controlada: bool) -> Objeto {
    if controlada {
        return fila;
    }
    let incompleta = fila.get("estado").is_some_and(|e| e == "INCOMPLETO");
    let previo = fila
        .get("motivo")
        .and_then(Value::as_str)
        .map(str::to_owned);
    match previo {
        Some(previo) if incompleta => {
            let motivo = format!("{previo} {MOTIVO_NO_CONTROLADA}");
            fila.insert("motivo".to_owned(), json!(motivo));
            fila
        }
        _ => sin_conformidad(fila, Some(MOTIVO_NO_CONTROLADA)),
    }
}

/// El renglón NO CUMPLE de una sección que ningún acero hace alcanzar.
fn que_no_alcanza(a: &Acero, nombre: &str) -> Res<Objeto> {
    let provisto = match a.provisto {
        Some(provisto) => num_redondeado(provisto, 6)?,
        None => Value::Null,
    };
    let mut fila = incompleto(
        nombre,
        Value::Null,
        provisto,
        "mm2",
        CLAUSULA,
        MOTIVO_NO_ALCANZA,
    );
    fila.insert("estado".to_owned(), json!("NO CUMPLE"));
    fila.insert("Mu_kNm".to_owned(), num_redondeado(a.mu, 1)?);
    fila.insert("As_calculado_mm2".to_owned(), Value::Null);
    fila.insert("As_minimo_mm2".to_owned(), num_redondeado(a.minimo, 0)?);
    fila.insert("As_requerido_mm2".to_owned(), Value::Null);
    fila.insert("gobierna".to_owned(), json!("flexion"));
    fila.insert("opciones_armado".to_owned(), json!([]));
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
