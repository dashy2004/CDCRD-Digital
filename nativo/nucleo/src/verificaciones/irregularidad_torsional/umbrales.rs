//! Umbrales de las Tablas 12 y 13 y de 2.10.8.1.14, leídos de la capa máquina.

use serde::Deserialize;
use std::sync::LazyLock;

pub(super) const FUENTE: &str = "datos/machine/irregularidades_horizontales.json";
const CAPA_MAQUINA: &str =
    include_str!("../../../../../datos/machine/irregularidades_horizontales.json");

#[derive(Deserialize)]
struct Archivo {
    valores: Vec<Irregularidad>,
    clasificacion_torsional: Clasificacion,
    amplificacion_torsion_accidental: Amplificacion,
}

#[derive(Deserialize)]
struct Irregularidad {
    id: String,
    cit_mayor_que: Option<f64>,
}

#[derive(Deserialize)]
struct Clasificacion {
    extrema: Extrema,
    tope: Tope,
}

#[derive(Deserialize)]
struct Extrema {
    cit_mayor_que: f64,
}

#[derive(Deserialize)]
struct Tope {
    cit_no_excede: f64,
}

#[derive(Deserialize)]
struct Amplificacion {
    divisor_desplazamiento_promedio: f64,
    #[serde(rename = "Ax_minimo")]
    ax_minimo: f64,
    #[serde(rename = "Ax_maximo")]
    ax_maximo: f64,
}

pub(super) struct Umbrales {
    /// Tabla 12, H-1: hay irregularidad torsional si CIT supera este valor.
    pub h1: f64,
    /// Tabla 13: por encima de este valor la irregularidad es extrema.
    pub extrema: f64,
    /// 2.10.4.1.2.1: el CIT no puede exceder este valor en ningún caso.
    pub tope: f64,
    pub ax_divisor: f64,
    pub ax_min: f64,
    pub ax_max: f64,
}

pub(super) static UMBRALES: LazyLock<Result<Umbrales, String>> = LazyLock::new(|| {
    let archivo: Archivo = serde_json::from_str(CAPA_MAQUINA).map_err(|e| e.to_string())?;
    let h1 = archivo
        .valores
        .iter()
        .rfind(|fila| fila.id == "H-1")
        .and_then(|fila| fila.cit_mayor_que)
        .ok_or_else(|| "falta el umbral de CIT de H-1".to_owned())?;
    let ax = archivo.amplificacion_torsion_accidental;
    Ok(Umbrales {
        h1,
        extrema: archivo.clasificacion_torsional.extrema.cit_mayor_que,
        tope: archivo.clasificacion_torsional.tope.cit_no_excede,
        ax_divisor: ax.divisor_desplazamiento_promedio,
        ax_min: ax.ax_minimo,
        ax_max: ax.ax_maximo,
    })
});
