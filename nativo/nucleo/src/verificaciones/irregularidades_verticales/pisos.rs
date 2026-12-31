//! Lectura y validación de los pisos antes de comparar.

use super::super::numeros::{es_espacio_py, positivo};
use super::Chequeo;
use serde_json::{json, Map, Value};

pub(super) struct Eje {
    pub minuscula: &'static str,
    pub mayuscula: &'static str,
}

pub(super) const EJES: [Eje; 2] = [
    Eje {
        minuscula: "x",
        mayuscula: "X",
    },
    Eje {
        minuscula: "y",
        mayuscula: "Y",
    },
];

/// Magnitudes exigidas por piso y dirección, con el sufijo de su unidad.
const MAGNITUDES: [(&str, &str); 3] = [
    ("rigidez", "kn_m"),
    ("resistencia", "kn"),
    ("dimension_sistema", "m"),
];

pub(super) struct Piso<'a> {
    pub nombre: &'a str,
    pub crudo: &'a Map<String, Value>,
    pub rigidez: [f64; 2],
    pub resistencia: [f64; 2],
    pub dimension: [f64; 2],
    pub desfase: bool,
}

/// Nombre del campo de entrada, por ejemplo `rigidez_x_kn_m`.
pub(super) fn clave(prefijo: &str, eje: usize) -> String {
    let letra = EJES.get(eje).map_or("", |e| e.minuscula);
    let sufijo = MAGNITUDES
        .iter()
        .find(|(p, _)| *p == prefijo)
        .map_or("", |(_, s)| s);
    format!("{prefijo}_{letra}_{sufijo}")
}

/// Valida todos los pisos; el error es el renglón INCOMPLETO del primer fallo.
pub(super) fn leer_pisos(pisos: &[Value]) -> Result<Vec<Piso<'_>>, Value> {
    let mut leidos: Vec<Piso> = Vec::with_capacity(pisos.len());
    for (indice, piso) in pisos.iter().enumerate() {
        let crudo = piso.as_object();
        let nombre = crudo.and_then(|p| p.get("piso")).and_then(Value::as_str);
        let (Some(crudo), Some(nombre)) = (crudo, nombre.filter(|n| !n.chars().all(es_espacio_py)))
        else {
            return Err(fila(None, json!(indice), None, "Piso sin nombre valido."));
        };
        if leidos.iter().any(|p| p.nombre == nombre) {
            return Err(fila(None, json!(nombre), None, "Nombre de piso duplicado."));
        }
        leidos.push(leer_piso(nombre, crudo)?);
    }
    Ok(leidos)
}

fn leer_piso<'a>(nombre: &'a str, crudo: &'a Map<String, Value>) -> Result<Piso<'a>, Value> {
    let mut valores = [[0.0; 2]; 3];
    for (eje, letras) in EJES.iter().enumerate() {
        for (magnitud, (prefijo, _)) in MAGNITUDES.iter().enumerate() {
            let campo = clave(prefijo, eje);
            let Some(valor) = positivo(crudo.get(&campo)) else {
                let motivo = format!("{campo} debe ser positivo, finito y evaluado para el sistema sismorresistente.");
                return Err(fila(None, json!(nombre), Some(letras.mayuscula), &motivo));
            };
            valores[magnitud][eje] = valor;
        }
    }
    let Some(desfase) = crudo.get("desfase_en_plano").and_then(Value::as_bool) else {
        let motivo = "desfase_en_plano requiere true o false; no se infiere de ETABS.";
        return Err(fila(Some("V-4"), json!(nombre), None, motivo));
    };
    let [rigidez, resistencia, dimension] = valores;
    Ok(Piso {
        nombre,
        crudo,
        rigidez,
        resistencia,
        dimension,
        desfase,
    })
}

fn fila(tipo: Option<&str>, piso: Value, direccion: Option<&str>, motivo: &str) -> Value {
    Chequeo {
        tipo,
        piso,
        direccion,
        motivo: Some(motivo),
        ..Chequeo::default()
    }
    .a_json()
}
