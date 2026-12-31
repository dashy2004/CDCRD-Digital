//! Verificaciones contra el CDCRD, con el mismo contrato JSON que `calculo/verificaciones`.
//!
//! Cada verificación recibe un objeto JSON y devuelve otro con sus chequeos y
//! su veredicto. Los límites normativos no están escritos en el código: se
//! incrustan al compilar desde `datos/machine/*.json`, que es la única fuente.
//!
//! Garantías comunes:
//! - Un dato ausente o desconocido nunca da un veredicto CUMPLE.
//! - Una entrada malformada devuelve INCOMPLETO con el motivo, nunca un pánico.
//!   El motivo empieza por "Entrada malformada: ".
//!
//! Diferencias deliberadas con el motor en Python, todas hacia INCOMPLETO:
//! donde Python lanzaría una excepción; donde escribiría NaN o infinito, que
//! JSON no admite; un booleano donde Python llamaría a `float()` (lo leería
//! como 0 o 1); y en la irregularidad torsional, una lista u objeto donde va
//! un texto o algo distinto de true/false en `diafragma_flexible` y
//! `vivienda_unifamiliar_2_niveles`.
//!
//! Lo demás se replica tal cual, también lo discutible: en la zapata un
//! momento sin declarar cuenta como cero (`campos::supuesto` lo dice).
//!
//! Quien lea el JSON debe usar `serde_json` con `float_roundtrip`: sin ella un
//! decimal de 17 cifras puede leerse con un bit de diferencia y cambiar un
//! veredicto que esté justo en el límite.

#[cfg(test)]
mod apoyo_pruebas;
mod cadenas;
pub mod campos;
mod cortante_dinamico;
mod deriva;
mod irregularidad_torsional;
mod irregularidades_verticales;
mod masa_modal;
mod numeros;
pub mod presentacion;
mod zapata;

pub use numeros::redondear;

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use crate::{ErrorNucleo, Resultado};

/// Nombres de las verificaciones, en el orden en que se presentan.
pub const NOMBRES: [&str; 6] = [
    "deriva",
    "masa-modal",
    "cortante-dinamico",
    "zapata",
    "irregularidad-torsional",
    "irregularidades-verticales",
];

/// Una verificación guardada en el proyecto. El resultado no se guarda: se calcula al usarlo.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Verificacion {
    /// Uno de `NOMBRES`.
    pub tipo: String,
    #[serde(default)]
    pub nombre: String,
    #[serde(default)]
    pub en_memoria: bool,
    #[serde(default)]
    pub entrada: Value,
}

impl Verificacion {
    /// Si hay algo escrito que no se entiende, INCOMPLETO sin calcular nada.
    pub fn resultado(&self) -> Resultado<Value> {
        let malos = campos::no_entendidos(&self.tipo, &self.entrada);
        if !malos.is_empty() {
            return Ok(json!({"veredicto": "INCOMPLETO", "chequeos": [{
                "chequeo": "Datos que no se entienden",
                "estado": "INCOMPLETO",
                "motivo": format!("No se entiende {}. Mientras no se corrija, no se calcula nada.",
                                  malos.join("; ")),
            }]}));
        }
        verificar(&self.tipo, &campos::sin_blancos(&self.tipo, &self.entrada)).ok_or_else(|| {
            ErrorNucleo::Entrada(format!("no existe la verificación «{}»", self.tipo))
        })
    }

    /// Título de la verificación y el nombre que se le dio.
    pub fn rotulo(&self) -> String {
        let titulo = titulo(&self.tipo).unwrap_or(&self.tipo);
        match self.nombre.trim() {
            "" => titulo.to_owned(),
            nombre => format!("{titulo} — {nombre}"),
        }
    }
}

/// Entrada de ejemplo de la verificación `nombre`.
pub fn ejemplo(nombre: &str) -> Option<Value> {
    let texto = match nombre {
        "deriva" => include_str!("../../../ejemplos/deriva.json"),
        "masa-modal" => include_str!("../../../ejemplos/masa-modal.json"),
        "cortante-dinamico" => include_str!("../../../ejemplos/cortante-dinamico.json"),
        "zapata" => include_str!("../../../ejemplos/zapata.json"),
        "irregularidad-torsional" => include_str!("../../../ejemplos/irregularidad-torsional.json"),
        "irregularidades-verticales" => {
            include_str!("../../../ejemplos/irregularidades-verticales.json")
        }
        _ => return None,
    };
    serde_json::from_str(texto).ok()
}

/// Corre la verificación `nombre` sobre `entrada`. `None` si el nombre no existe.
pub fn verificar(nombre: &str, entrada: &Value) -> Option<Value> {
    let motor: fn(&Value) -> Value = match nombre {
        "deriva" => deriva::verificar,
        "masa-modal" => masa_modal::verificar,
        "cortante-dinamico" => cortante_dinamico::verificar,
        "zapata" => zapata::verificar,
        "irregularidad-torsional" => irregularidad_torsional::verificar,
        "irregularidades-verticales" => irregularidades_verticales::verificar,
        _ => return None,
    };
    Some(motor(entrada))
}

/// Título legible de la verificación `nombre`.
pub fn titulo(nombre: &str) -> Option<&'static str> {
    Some(match nombre {
        "deriva" => "Derivas de piso",
        "masa-modal" => "Participación modal de masas",
        "cortante-dinamico" => "Escalado del cortante dinámico",
        "zapata" => "Zapata aislada",
        "irregularidad-torsional" => "Irregularidad torsional",
        "irregularidades-verticales" => "Irregularidades verticales",
        _ => return None,
    })
}

/// Veredicto de un resultado. La zapata lo entrega en `resumen.estado` y las
/// demás en `veredicto`; aquí se lee igual para todas.
pub fn veredicto(resultado: &Value) -> Option<&str> {
    resultado
        .get("veredicto")
        .or_else(|| {
            resultado
                .get("resumen")
                .and_then(|resumen| resumen.get("estado"))
        })
        .and_then(Value::as_str)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_dato_mal_escrito_no_deja_calcular() {
        let mut v = Verificacion {
            tipo: "zapata".into(),
            nombre: String::new(),
            en_memoria: true,
            entrada: ejemplo("zapata").unwrap(),
        };
        assert!(v.resultado().unwrap()["chequeos"].as_array().unwrap().len() > 5);
        campos::poner(&mut v.entrada, "cargas.Mx_serv", json!("450,5"));
        let r = v.resultado().unwrap();
        assert_eq!(veredicto(&r), Some("INCOMPLETO"));
        assert_eq!(r["chequeos"].as_array().unwrap().len(), 1);
        assert!(r["chequeos"][0]["motivo"]
            .as_str()
            .unwrap()
            .contains("450,5"));
    }

    #[test]
    fn ninguna_entrada_ajena_produce_panico_ni_cumple() {
        let rarezas = [
            json!(null),
            json!(true),
            json!(-1.5),
            json!("texto"),
            json!([[]]),
            json!({}),
            json!({"pisos": [null], "modos": [[]], "direcciones": [1], "derivas": [[]],
                   "desplazamientos": "x", "zapata": 1, "columna": [], "materiales": "",
                   "suelo": null, "cargas": {}, "ecc_accidental": true}),
            json!({"id": {"a": [1]}, "cds": {"b": 2}, "pisos": {"0": 1}, "derivas": {"k": 1},
                   "orden_pisos": 3, "modos": "", "direcciones": null, "ecc_accidental": true}),
        ];
        for nombre in NOMBRES {
            for rareza in &rarezas {
                let r = verificar(nombre, rareza).expect("la verificacion existe");
                assert_eq!(veredicto(&r), Some("INCOMPLETO"), "{nombre}: {rareza}");
                assert!(r["chequeos"].is_array(), "{nombre}: {rareza}");
            }
        }
    }
}
