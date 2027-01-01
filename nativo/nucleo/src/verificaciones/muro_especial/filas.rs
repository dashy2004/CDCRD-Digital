//! Renglones de la salida: demanda contra capacidad, o INCOMPLETO con su motivo. El estado
//! sale de los valores sin redondear.

use super::super::numeros::{num_redondeado, Res};
use super::calculo::no_mayor;
use super::lectura::Objeto;
use super::tipos::Entrada;
use serde_json::{json, Value};

pub(super) const ACI: &str = "ACI 318-25 (SI) ";
pub(super) const REMISION: &str = "CDCRD T5 5.15.7.1, p. 479 -> ";
pub(super) const CUMPLE: &str = "CUMPLE";
pub(super) const NO_CUMPLE: &str = "NO CUMPLE";
pub(super) const INCOMPLETO: &str = "INCOMPLETO";

/// Cláusula de ACI 318-25 a la que remite el Código.
pub(super) fn clausula(resto: &str) -> String {
    format!("{REMISION}{ACI}{resto}")
}

fn objeto(valor: Value) -> Objeto {
    match valor {
        Value::Object(o) => o,
        _ => Objeto::new(),
    }
}

/// Número redondeado a seis cifras, o nulo si falta.
pub(super) fn redondeo(valor: Option<f64>) -> Res<Value> {
    valor.map_or(Ok(Value::Null), |x| num_redondeado(x, 6))
}

pub(super) fn incompleto(
    nombre: &str,
    demanda: Value,
    capacidad: Value,
    unidad: &str,
    clausula: &str,
    motivo: &str,
) -> Objeto {
    objeto(json!({
        "chequeo": nombre,
        "demanda": demanda,
        "capacidad": capacidad,
        "unidad": unidad,
        "ratio": null,
        "estado": INCOMPLETO,
        "clausula": clausula,
        "motivo": motivo,
    }))
}

/// Renglón INCOMPLETO del que no se llegó a calcular nada.
pub(super) fn sin_valores(nombre: &str, unidad: &str, clausula: &str, motivo: &str) -> Objeto {
    incompleto(nombre, Value::Null, Value::Null, unidad, clausula, motivo)
}

/// Cumple si demanda <= capacidad.
pub(super) fn fila(
    nombre: &str,
    demanda: f64,
    capacidad: f64,
    unidad: &str,
    clausula: &str,
) -> Res<Objeto> {
    let ratio = if capacidad > 0.0 {
        num_redondeado(demanda / capacidad, 6)?
    } else {
        Value::Null
    };
    let cumple = no_mayor(demanda, capacidad);
    Ok(objeto(json!({
        "chequeo": nombre,
        "demanda": num_redondeado(demanda, 6)?,
        "capacidad": num_redondeado(capacidad, 6)?,
        "unidad": unidad,
        "ratio": ratio,
        "estado": if cumple { CUMPLE } else { NO_CUMPLE },
        "clausula": clausula,
    })))
}

/// El renglón con un dato más al final.
pub(super) fn con(mut fila: Objeto, clave: &str, valor: impl Into<Value>) -> Objeto {
    fila.insert(clave.to_owned(), valor.into());
    fila
}

/// Renglón de un requisito que se declara con true, false o null.
pub(super) fn declarado(
    nombre: &str,
    valor: Option<bool>,
    clausula: &str,
    motivo_falta: &str,
    motivo_no: &str,
) -> Objeto {
    let Some(valor) = valor else {
        return sin_valores(nombre, "", clausula, motivo_falta);
    };
    let fila = objeto(json!({
        "chequeo": nombre,
        "demanda": null,
        "capacidad": null,
        "unidad": "",
        "ratio": null,
        "estado": if valor { CUMPLE } else { NO_CUMPLE },
        "clausula": clausula,
    }));
    if valor {
        fila
    } else {
        con(fila, "motivo", motivo_no)
    }
}

pub(super) fn estado(fila: &Objeto) -> &str {
    fila.get("estado")
        .and_then(Value::as_str)
        .unwrap_or(INCOMPLETO)
}

pub(super) fn ratio(fila: &Objeto) -> Option<f64> {
    fila.get("ratio").and_then(Value::as_f64)
}

/// El renglón pasado a INCOMPLETO con su motivo.
pub(super) fn a_incompleto(fila: Objeto, motivo: &str) -> Objeto {
    con(con(fila, "estado", INCOMPLETO), "motivo", motivo)
}

/// Si las dos lecturas no dan el mismo estado no se elige: INCOMPLETO con el motivo.
pub(super) fn dos_lecturas(exigente: Objeto, favorable: &Objeto, motivo: &str) -> Objeto {
    if estado(&exigente) == estado(favorable) {
        return exigente;
    }
    let copia = |clave: &str| favorable.get(clave).cloned().unwrap_or(Value::Null);
    let lectura = json!({
        "demanda": copia("demanda"),
        "capacidad": copia("capacidad"),
        "ratio": copia("ratio"),
        "estado": copia("estado"),
    });
    con(a_incompleto(exigente, motivo), "lectura_favorable", lectura)
}

/// Un CUMPLE obtenido sin un dato que podría empeorarlo pasa a INCOMPLETO.
pub(super) fn sin_conformidad(fila: Objeto, motivo: Option<&str>) -> Objeto {
    match motivo {
        Some(motivo) if !motivo.is_empty() && estado(&fila) == CUMPLE => a_incompleto(fila, motivo),
        _ => fila,
    }
}

/// Renglón INCOMPLETO si falta alguno de los datos; `None` si están todos. Cada dato va con
/// su nombre y con si falta.
pub(super) fn faltan(
    nombre: &str,
    unidad: &str,
    clausula: &str,
    datos: &[(&str, bool)],
) -> Option<Objeto> {
    let ausentes: Vec<&str> = datos
        .iter()
        .filter(|(_, falta)| *falta)
        .map(|(clave, _)| *clave)
        .collect();
    if ausentes.is_empty() {
        return None;
    }
    let motivo = format!("Falta {}.", ausentes.join(", "));
    Some(sin_valores(nombre, unidad, clausula, &motivo))
}

/// Magnitudes derivadas en N y mm que comparten los chequeos.
pub(super) struct Geometria {
    pub lw: f64,
    pub bw: f64,
    pub acv: f64,
    pub razon_segmento: f64,
    pub razon_muro: f64,
    /// 18.10.4.2: la mayor de las dos.
    pub razon_vn: f64,
    /// 18.10.4.4: se permite 1.0.
    pub alfa_sh: f64,
    pub hwcs_lw: Option<f64>,
}

impl Geometria {
    pub fn de(v: &Entrada) -> Self {
        let (lw, bw) = (v.lw * 1000.0, v.bw * 1000.0);
        let razon_segmento = v.hw / v.lw;
        let razon_muro = match (v.hw_muro, v.lw_muro) {
            (Some(alto), Some(largo)) => alto / largo,
            _ => razon_segmento,
        };
        Self {
            lw,
            bw,
            acv: lw * bw,
            razon_segmento,
            razon_muro,
            razon_vn: super::super::numeros::mayor(razon_segmento, razon_muro),
            alfa_sh: 1.0,
            hwcs_lw: v.hwcs.map(|hwcs| hwcs / v.lw),
        }
    }
}
