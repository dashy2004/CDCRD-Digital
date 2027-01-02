//! Irregularidades verticales V-1 a V-6, CDCRD T2 Tabla 14.
//!
//! Los pisos llegan ordenados de arriba hacia abajo. La resistencia lateral
//! debe venir de una evaluación de capacidad del sistema sismorresistente, no
//! del cortante demandado. Un campo requerido ausente da INCOMPLETO.

mod pisos;
#[cfg(test)]
mod pruebas;
mod reglas;
mod requisitos;

use super::numeros::{copia, dividir, num, suma_py, Malformada, Res, PREFIJO_MALFORMADA};
use pisos::{leer_pisos, Piso, EJES};
use reglas::{Reglas, FUENTE, REGLAS};
use requisitos::{amplificaciones_v3, chequeo_desfase};
use serde_json::{json, Value};

const TABLA: &str = "CDCRD T2 Tabla 14";
const SUPERIOR: &str = "piso inmediatamente superior";
const TRES: &str = "promedio de tres pisos superiores";

/// Los umbrales de la Tabla 14, para el cálculo que mide por su cuenta la rigidez, la dimensión
/// y la resistencia de cada piso. Salen de la misma capa máquina que usa este verificador.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Umbrales {
    /// De V-1 y de V-2: parte de la rigidez del piso superior y parte del promedio de los tres
    /// superiores por debajo de las cuales hay piso suave.
    pub piso_suave: [[f64; 2]; 2],
    /// De V-3: veces la dimensión del piso adyacente.
    pub dimension: f64,
    /// De V-5 y de V-6: parte de la resistencia del piso superior.
    pub piso_debil: [f64; 2],
    /// De V-3: por lo que se multiplican las fuerzas de conexiones y colectores.
    pub amplificacion: f64,
    /// Categorías en que V-4 admite la excepción de la columna.
    pub excepcion_de_columna: Vec<String>,
    categorias: Vec<(String, Vec<String>, Vec<String>)>,
}

impl Umbrales {
    fn de(&self, tipo: &str) -> Option<&(String, Vec<String>, Vec<String>)> {
        self.categorias.iter().find(|(id, _, _)| id == tipo)
    }

    /// Si la Tabla 14 aplica ese tipo en la categoría de diseño sísmico.
    pub fn aplica(&self, tipo: &str, cds: &str) -> bool {
        self.de(tipo)
            .is_some_and(|(_, aplica, _)| aplica.iter().any(|c| c == cds))
    }

    /// Si 2.10.4.2 prohíbe ese tipo en la categoría de diseño sísmico.
    pub fn prohibida(&self, tipo: &str, cds: &str) -> bool {
        self.de(tipo)
            .is_some_and(|(_, _, no)| no.iter().any(|c| c == cds))
    }
}

pub(crate) fn umbrales() -> Result<Umbrales, String> {
    let reglas = REGLAS.as_ref().map_err(Clone::clone)?;
    Ok(Umbrales {
        piso_suave: [0, 1].map(|i| [reglas.rigidez[i].superior, reglas.rigidez[i].promedio_tres]),
        dimension: reglas.dimension_adyacente,
        piso_debil: [0, 1].map(|i| reglas.resistencia[i].superior),
        amplificacion: reglas.amplificacion_conexiones,
        excepcion_de_columna: reglas.excepcion_columna_cds.clone(),
        categorias: reglas.categorias.clone(),
    })
}

/// Renglón de salida; lo que no se asigna queda en `null` e INCOMPLETO.
#[derive(Default)]
pub(super) struct Chequeo<'a> {
    pub tipo: Option<&'a str>,
    pub piso: Value,
    pub direccion: Option<&'a str>,
    pub demanda: Value,
    pub capacidad: Value,
    pub ratio: Value,
    pub presente: Option<bool>,
    pub estado: Option<&'a str>,
    pub clausula: Option<&'a str>,
    pub motivo: Option<&'a str>,
    pub comparacion: Option<&'a str>,
}

impl Chequeo<'_> {
    pub(super) fn general(motivo: &str) -> Value {
        Chequeo {
            motivo: Some(motivo),
            ..Chequeo::default()
        }
        .a_json()
    }

    pub(super) fn a_json(&self) -> Value {
        let mut fila = json!({
            "tipo": self.tipo,
            "piso": self.piso,
            "direccion": self.direccion,
            "demanda": self.demanda,
            "capacidad": self.capacidad,
            "ratio": self.ratio,
            "presente": self.presente,
            "estado": self.estado.unwrap_or("INCOMPLETO"),
            "clausula": self.clausula.unwrap_or(TABLA),
        });
        if let Some(motivo) = self.motivo {
            fila["motivo"] = json!(motivo);
        }
        if let Some(comparacion) = self.comparacion {
            fila["comparacion"] = json!(comparacion);
        }
        fila
    }
}

pub fn verificar(entrada: &Value) -> Value {
    let chequeos = evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        vec![Chequeo::general(&format!("{PREFIJO_MALFORMADA}{motivo}"))]
    });
    let hay = |estado: &str| chequeos.iter().any(|c| c["estado"] == estado);
    let veredicto = if hay("INCOMPLETO") {
        "INCOMPLETO"
    } else if hay("NO CUMPLE") {
        "NO CUMPLE"
    } else {
        "CUMPLE"
    };
    let mut presentes: Vec<&str> = chequeos
        .iter()
        .filter(|c| c["presente"] == true)
        .filter_map(|c| c["tipo"].as_str())
        .collect();
    presentes.sort_unstable();
    presentes.dedup();
    json!({
        "id": copia(entrada.get("id")),
        "cds": copia(entrada.get("cds")),
        "fuente_limites": FUENTE,
        "chequeos": chequeos,
        "veredicto": veredicto,
        "irregularidades_presentes": presentes,
    })
}

fn evaluar(entrada: &Value) -> Res<Vec<Value>> {
    let reglas = match &*REGLAS {
        Ok(reglas) => reglas,
        Err(e) => {
            return Ok(vec![Chequeo::general(&format!(
                "Capa maquina invalida: {e}"
            ))])
        }
    };
    let cds = entrada.get("cds").and_then(Value::as_str).unwrap_or("");
    let Some(entrada) = entrada
        .as_object()
        .filter(|_| matches!(cds, "C" | "D" | "E" | "F"))
    else {
        return Ok(vec![Chequeo::general("Se requiere cds C, D, E o F.")]);
    };
    if entrada.get("orden_pisos").and_then(Value::as_str) != Some("superior_a_inferior") {
        return Ok(vec![Chequeo::general(
            "Declarar orden_pisos = superior_a_inferior; las comparaciones dependen del orden.",
        )]);
    }
    let pisos = match entrada.get("pisos").and_then(Value::as_array) {
        Some(pisos) if pisos.len() >= 2 => pisos,
        _ => {
            return Ok(vec![Chequeo::general(
                "Se requieren al menos dos pisos ordenados de arriba hacia abajo.",
            )]);
        }
    };
    let pisos = match leer_pisos(pisos) {
        Ok(pisos) => pisos,
        Err(fila) => return Ok(vec![fila]),
    };
    let mut chequeos = Vec::new();
    for (i, piso) in pisos.iter().enumerate() {
        if let Some(superior) = i.checked_sub(1).and_then(|j| pisos.get(j)) {
            for eje in 0..EJES.len() {
                comparar_con_superiores(reglas, cds, &pisos, i, eje, &mut chequeos)?;
                chequeos.push(comparar_dimension(reglas, cds, piso, superior, eje)?);
            }
        }
        chequeos.push(chequeo_desfase(reglas, cds, piso));
    }
    if chequeos
        .iter()
        .any(|c| c["tipo"] == "V-3" && c["presente"] == true)
    {
        chequeos.extend(amplificaciones_v3(reglas, entrada)?);
    }
    Ok(chequeos)
}

/// Comparación de la Tabla 14. La relación es estricta: la igualdad no dispara
/// la irregularidad.
struct Comparacion<'a> {
    tipo: &'a str,
    piso: &'a str,
    eje: usize,
    actual: f64,
    /// El dato de entrada tal como llegó, para devolverlo sin convertir.
    actual_crudo: Value,
    referencia: f64,
    umbral: f64,
    prohibida: bool,
    mayor: bool,
    detalle: &'a str,
}

fn comparar(c: &Comparacion) -> Res<Value> {
    let limite = c.umbral * c.referencia;
    let (presente, demanda, capacidad, ratio) = if c.mayor {
        (
            c.actual > limite,
            c.actual_crudo.clone(),
            num(limite)?,
            dividir(c.actual, limite)?,
        )
    } else {
        (
            c.actual < limite,
            num(limite)?,
            c.actual_crudo.clone(),
            dividir(limite, c.actual)?,
        )
    };
    let clausula = format!("{TABLA}, {}", c.tipo);
    Ok(Chequeo {
        tipo: Some(c.tipo),
        piso: json!(c.piso),
        direccion: EJES.get(c.eje).map(|e| e.mayuscula),
        demanda,
        capacidad,
        ratio: num(ratio)?,
        presente: Some(presente),
        estado: Some(if presente && c.prohibida {
            "NO CUMPLE"
        } else {
            "CUMPLE"
        }),
        clausula: Some(&clausula),
        motivo: None,
        comparacion: Some(c.detalle),
    }
    .a_json())
}

/// Magnitud de un piso que se compara con la de los pisos de encima.
#[derive(Clone, Copy)]
enum Magnitud {
    Rigidez,
    Resistencia,
}

impl Magnitud {
    fn de(self, piso: &Piso, eje: usize) -> f64 {
        let valores = match self {
            Magnitud::Rigidez => piso.rigidez,
            Magnitud::Resistencia => piso.resistencia,
        };
        valores.get(eje).copied().unwrap_or(f64::NAN)
    }

    fn prefijo(self) -> &'static str {
        match self {
            Magnitud::Rigidez => "rigidez",
            Magnitud::Resistencia => "resistencia",
        }
    }
}

/// V-1, V-2 (rigidez) y V-5, V-6 (resistencia) contra los pisos de encima.
fn comparar_con_superiores(
    reglas: &Reglas,
    cds: &str,
    pisos: &[Piso],
    i: usize,
    eje: usize,
    chequeos: &mut Vec<Value>,
) -> Res<()> {
    let aplica = |lista: &[String]| lista.iter().any(|c| c == cds);
    let (Some(piso), Some(superior)) = (pisos.get(i), i.checked_sub(1).and_then(|j| pisos.get(j)))
    else {
        return Ok(());
    };
    if !aplica(&reglas.cds_rigidez_resistencia) {
        return Ok(());
    }
    let menor_que =
        |tipo, magnitud: Magnitud, prohibidas: &[String], referencia, umbral, detalle| {
            comparar(&Comparacion {
                tipo,
                piso: piso.nombre,
                eje,
                actual: magnitud.de(piso, eje),
                actual_crudo: copia(piso.crudo.get(&pisos::clave(magnitud.prefijo(), eje))),
                referencia,
                umbral,
                prohibida: aplica(prohibidas),
                mayor: false,
                detalle,
            })
        };
    let tres_superiores = i.checked_sub(3).and_then(|desde| pisos.get(desde..i));
    let clave = pisos::clave(Magnitud::Rigidez.prefijo(), eje);
    for r in &reglas.rigidez {
        let (rigidez, prohibidas) = (Magnitud::Rigidez, &r.prohibida_cds);
        let encima = rigidez.de(superior, eje);
        chequeos.push(menor_que(
            r.tipo, rigidez, prohibidas, encima, r.superior, SUPERIOR,
        )?);
        if let Some(tres) = tres_superiores {
            // `sum()` de Python compensa el redondeo: una suma simple puede dar otro veredicto.
            let crudos: Vec<&Value> = tres.iter().filter_map(|p| p.crudo.get(&clave)).collect();
            let promedio = suma_py(&crudos) / 3.0;
            chequeos.push(menor_que(
                r.tipo,
                rigidez,
                prohibidas,
                promedio,
                r.promedio_tres,
                TRES,
            )?);
        }
    }
    for r in &reglas.resistencia {
        let (resistencia, prohibidas) = (Magnitud::Resistencia, &r.prohibida_cds);
        let encima = resistencia.de(superior, eje);
        chequeos.push(menor_que(
            r.tipo,
            resistencia,
            prohibidas,
            encima,
            r.superior,
            SUPERIOR,
        )?);
    }
    Ok(())
}

/// V-3: la dimensión horizontal del sistema en un piso supera el 130 % de la
/// del piso adyacente, en cualquiera de los dos sentidos.
fn comparar_dimension(
    reglas: &Reglas,
    cds: &str,
    piso: &Piso,
    superior: &Piso,
    eje: usize,
) -> Res<Value> {
    let (propia, encima) = (piso.dimension[eje], superior.dimension[eje]);
    let clave = pisos::clave("dimension_sistema", eje);
    // `max` y `min` de Python devuelven el primer argumento en caso de empate.
    let mayor_es_encima = encima > propia;
    let (actual, origen) = if mayor_es_encima {
        (encima, superior)
    } else {
        (propia, piso)
    };
    let detalle = format!("pisos adyacentes: {}", superior.nombre);
    comparar(&Comparacion {
        tipo: "V-3",
        piso: piso.nombre,
        eje,
        actual,
        actual_crudo: copia(origen.crudo.get(&clave)),
        referencia: if encima < propia { encima } else { propia },
        umbral: reglas.dimension_adyacente,
        prohibida: reglas.dimension_prohibida_cds.iter().any(|c| c == cds),
        mayor: true,
        detalle: &detalle,
    })
}
