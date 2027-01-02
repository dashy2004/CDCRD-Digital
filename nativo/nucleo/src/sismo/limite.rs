//! La deriva admisible de la Tabla 19 (2.10.11) para el sistema y la categoría de riesgo.

use serde::{Deserialize, Serialize};

use super::entrada::Proyecto;
use super::parametros::Diseno;
use super::pasos::{cita, n, Cita, Registro};
use crate::{ErrorNucleo, Resultado};

const TABLA_19: &str = include_str!("../../../../datos/machine/derivas_limites.json");
const ADMISIBLE: Cita = cita("2.10.11", "Tabla 19", 95);
/// Claves del proyecto para cada fila, en el orden de la tabla.
const CLAVES: [&str; 4] = [
    "hasta_4_niveles_sin_muros",
    "mamposteria_en_voladizo",
    "muros_de_ductilidad_limitada",
    "demas",
];
const DEMAS: usize = 3;
/// Sistemas de la Tabla 11, por una parte de su nombre, con fila propia en la Tabla 19.
const SIN_FILA_SUPUESTA: [&str; 2] = ["mamposteria", "ductilidad limitada"];
/// Deriva a la que 2.10.11.2 limita las estructuras con solo dos líneas de resistencia.
const CON_DOS_LINEAS: f64 = 0.010;

#[derive(Deserialize)]
struct Fila {
    tipo: String,
    #[serde(rename = "I_II")]
    i_ii: f64,
    #[serde(rename = "III")]
    iii: f64,
    #[serde(rename = "IV")]
    iv: f64,
}

#[derive(Deserialize)]
struct Tabla {
    valores: Vec<Fila>,
}

/// La deriva admisible, como fracción de la altura del tramo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Limite {
    pub fraccion: f64,
    pub fila_de_la_tabla_19: String,
    pub de_donde_sale: String,
    pub cita: Cita,
}

/// Las filas de la Tabla 19, con la clave con que el proyecto las elige.
pub(super) fn filas() -> Resultado<Vec<super::publico::Opcion>> {
    let tabla: Tabla = serde_json::from_str(TABLA_19).map_err(|e| {
        ErrorNucleo::Entrada(format!("no se pudo leer la Tabla 19 de datos/machine: {e}"))
    })?;
    let filas = CLAVES.iter().zip(tabla.valores);
    Ok(filas
        .map(|(clave, f)| super::publico::Opcion {
            clave: (*clave).to_owned(),
            nombre: f.tipo,
        })
        .collect())
}

/// `Ok(None)` si falta un dato para fijarlo, que queda anotado.
pub(super) fn limite(p: &Proyecto, ds: &Diseno, r: &mut Registro) -> Resultado<Option<Limite>> {
    let tabla: Tabla = serde_json::from_str(TABLA_19).map_err(|e| {
        ErrorNucleo::Entrada(format!("no se pudo leer la Tabla 19 de datos/machine: {e}"))
    })?;
    let fila = match p.tabla_19.as_deref().map(str::trim) {
        // Con un sistema de muros de mampostería o de ductilidad limitada la fila puede no ser
        // la de «las demás»: no se supone, se pide.
        None if SIN_FILA_SUPUESTA
            .iter()
            .any(|x| ds.sistema_nombre.to_lowercase().contains(x)) =>
        {
            return Ok(r.falta(
                "deriva admisible",
                format!(
                    "el sistema {} ({}) es de muros de mampostería o de ductilidad limitada, y \
                     la Tabla 19 tiene filas propias para ellos: la fila no se supone",
                    ds.sistema, ds.sistema_nombre
                ),
                "«tabla_19» en el proyecto: «mamposteria_en_voladizo», \
                 «muros_de_ductilidad_limitada» o «demas»",
            ))
        }
        None => DEMAS,
        Some(clave) => CLAVES.iter().position(|c| *c == clave).ok_or_else(|| {
            ErrorNucleo::Entrada(format!(
                "«tabla_19» vale «{clave}», que no es una fila de la Tabla 19; las claves son: {}",
                CLAVES.join(", ")
            ))
        })?,
    };
    let Some(f) = tabla.valores.get(fila) else {
        return Err(ErrorNucleo::Entrada(
            "la Tabla 19 de datos/machine no trae sus cuatro filas".to_owned(),
        ));
    };
    let de_tabla = match ds.categoria_de_riesgo.as_str() {
        "IV" => f.iv,
        "III" => f.iii,
        _ => f.i_ii,
    };
    let mut fraccion = de_tabla;
    let mut de_donde_sale = format!(
        "Tabla 19, fila «{}», categoría de riesgo {}: {}·hpx{}",
        f.tipo,
        ds.categoria_de_riesgo,
        n(de_tabla),
        if p.tabla_19.is_some() {
            "; la fila la declara el proyecto"
        } else {
            "; es la fila general, que se toma si el proyecto no declara otra en «tabla_19»"
        }
    );
    let en_d_e_f = matches!(
        ds.categoria_de_diseno_sismico.as_deref(),
        Some("D" | "E" | "F")
    );
    if en_d_e_f && ds.sistema.starts_with("P-") {
        let Some(rho) = ds.rho else {
            return Ok(r.falta(
                "deriva admisible",
                "en pórticos a momento, 2.10.11.1 divide el límite entre ρ, y ρ no está fijado",
                "«redundancia» en el proyecto",
            ));
        };
        fraccion /= rho;
        de_donde_sale.push_str(&format!(
            "; dividido entre ρ = {} por ser de pórticos a momento en la categoría {} (2.10.11.1)",
            n(rho),
            ds.categoria_de_diseno_sismico
                .as_deref()
                .unwrap_or_default()
        ));
    }
    if en_d_e_f && fraccion > CON_DOS_LINEAS {
        match p.dos_lineas_de_resistencia {
            Some(true) => {
                fraccion = CON_DOS_LINEAS;
                de_donde_sale
                    .push_str("; limitado a 0.010·hpx por tener solo dos líneas de resistencia (2.10.11.2)");
            }
            Some(false) => de_donde_sale
                .push_str("; el proyecto declara que hay más de dos líneas de resistencia (2.10.11.2)"),
            None => {
                return Ok(r.falta(
                    "deriva admisible",
                    format!(
                        "el límite de la Tabla 19 es {}·hpx, y 2.10.11.2 lo baja a 0.010·hpx si en \
                         alguna dirección hay solo dos líneas de resistencia: eso no sale del libro",
                        n(fraccion)
                    ),
                    "«dos_lineas_de_resistencia» en el proyecto: true o false",
                ))
            }
        }
    }
    Ok(Some(Limite {
        fraccion,
        fila_de_la_tabla_19: f.tipo.clone(),
        de_donde_sale,
        cita: ADMISIBLE,
    }))
}
