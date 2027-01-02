//! Umbrales de la Tabla 14 leídos de la capa máquina.

use serde::Deserialize;
use std::sync::LazyLock;

pub(super) const FUENTE: &str = "datos/machine/irregularidades_verticales.json";
const CAPA_MAQUINA: &str =
    include_str!("../../../../../datos/machine/irregularidades_verticales.json");

#[derive(Deserialize)]
struct Archivo {
    valores: Vec<Cruda>,
}

#[derive(Deserialize)]
struct Cruda {
    id: String,
    #[serde(default)]
    cds_aplicable: Vec<String>,
    #[serde(default)]
    prohibida_cds: Vec<String>,
    #[serde(default)]
    excepcion_columna_cds: Vec<String>,
    rigidez_menor_que_superior: Option<f64>,
    rigidez_menor_que_promedio_tres_superiores: Option<f64>,
    dimension_mayor_que_adyacente: Option<f64>,
    resistencia_menor_que_superior: Option<f64>,
    amplificacion_conexiones_diafragma: Option<f64>,
    amplificacion_colectores_y_conexiones: Option<f64>,
}

/// Irregularidad de rigidez (V-1, V-2): contra el piso superior y contra el
/// promedio de los tres superiores.
pub(super) struct Rigidez {
    pub tipo: &'static str,
    pub superior: f64,
    pub promedio_tres: f64,
    pub prohibida_cds: Vec<String>,
}

/// Irregularidad de resistencia lateral (V-5, V-6) contra el piso superior.
pub(super) struct Resistencia {
    pub tipo: &'static str,
    pub superior: f64,
    pub prohibida_cds: Vec<String>,
}

pub(super) struct Reglas {
    /// CDS en que se revisan rigidez y resistencia (las de V-1 en la Tabla 14).
    pub cds_rigidez_resistencia: Vec<String>,
    pub rigidez: [Rigidez; 2],
    pub resistencia: [Resistencia; 2],
    pub dimension_adyacente: f64,
    pub dimension_prohibida_cds: Vec<String>,
    pub amplificacion_conexiones: f64,
    pub amplificacion_colectores: f64,
    pub excepcion_columna_cds: Vec<String>,
    /// De cada tipo: su clave, las categorías en que aplica y aquellas en que se prohíbe.
    pub categorias: Vec<(String, Vec<String>, Vec<String>)>,
}

pub(super) static REGLAS: LazyLock<Result<Reglas, String>> = LazyLock::new(cargar);

fn cargar() -> Result<Reglas, String> {
    let archivo: Archivo = serde_json::from_str(CAPA_MAQUINA).map_err(|e| e.to_string())?;
    let mut ids: Vec<&str> = archivo.valores.iter().map(|r| r.id.as_str()).collect();
    ids.sort_unstable();
    if ids != ["V-1", "V-2", "V-3", "V-4", "V-5", "V-6"] {
        return Err("faltan tipos V-1 a V-6".to_owned());
    }
    let regla = |id: &str| {
        archivo
            .valores
            .iter()
            .find(|r| r.id == id)
            .ok_or_else(|| format!("falta {id}"))
    };
    let umbral = |valor: Option<f64>| {
        valor
            .filter(|v| v.is_finite() && *v > 0.0)
            .ok_or_else(|| "umbral no positivo o no finito".to_owned())
    };
    let rigidez = |tipo: &'static str| -> Result<Rigidez, String> {
        let r = regla(tipo)?;
        Ok(Rigidez {
            tipo,
            superior: umbral(r.rigidez_menor_que_superior)?,
            promedio_tres: umbral(r.rigidez_menor_que_promedio_tres_superiores)?,
            prohibida_cds: r.prohibida_cds.clone(),
        })
    };
    let resistencia = |tipo: &'static str| -> Result<Resistencia, String> {
        let r = regla(tipo)?;
        Ok(Resistencia {
            tipo,
            superior: umbral(r.resistencia_menor_que_superior)?,
            prohibida_cds: r.prohibida_cds.clone(),
        })
    };
    let (v1, v3, v4) = (regla("V-1")?, regla("V-3")?, regla("V-4")?);
    let amplificacion =
        |valor: Option<f64>| valor.ok_or_else(|| "falta la amplificacion de V-3".to_owned());
    Ok(Reglas {
        cds_rigidez_resistencia: v1.cds_aplicable.clone(),
        rigidez: [rigidez("V-1")?, rigidez("V-2")?],
        resistencia: [resistencia("V-5")?, resistencia("V-6")?],
        dimension_adyacente: umbral(v3.dimension_mayor_que_adyacente)?,
        dimension_prohibida_cds: v3.prohibida_cds.clone(),
        amplificacion_conexiones: amplificacion(v3.amplificacion_conexiones_diafragma)?,
        amplificacion_colectores: amplificacion(v3.amplificacion_colectores_y_conexiones)?,
        excepcion_columna_cds: v4.excepcion_columna_cds.clone(),
        categorias: archivo
            .valores
            .iter()
            .map(|r| {
                (
                    r.id.clone(),
                    r.cds_aplicable.clone(),
                    r.prohibida_cds.clone(),
                )
            })
            .collect(),
    })
}
