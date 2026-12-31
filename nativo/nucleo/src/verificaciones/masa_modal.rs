//! Participación modal de masas acumulada y número de modos, CDCRD T2 2.10.8.2.1.2.
//!
//! `sum_ux` y `sum_uy` son fracciones acumuladas entre 0 y 1, con todos los
//! modos en orden desde 1. Un porcentaje (90 en vez de 0.90) no se acepta.

use super::numeros::{copia, dividir, num, num_redondeado, Malformada, Res, PREFIJO_MALFORMADA};
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashSet;
use std::sync::LazyLock;

const FUENTE: &str = "datos/machine/participacion_modal.json";
const CAPA_MAQUINA: &str = include_str!("../../../../datos/machine/participacion_modal.json");
const CLAUSULA: &str = "CDCRD T2 2.10.8.2.1.2";
const CLAVES: [(&str, &str); 2] = [("X", "sum_ux"), ("Y", "sum_uy")];
/// Holgura de la serie acumulada frente al redondeo de la tabla de origen.
const HOLGURA_DECRECE: f64 = 1e-9;

#[derive(Deserialize)]
struct Regla {
    participacion_minima_fraccion: f64,
    direcciones_horizontales: Vec<String>,
}

static REGLA: LazyLock<Result<f64, String>> = LazyLock::new(|| {
    let regla: Regla = serde_json::from_str(CAPA_MAQUINA).map_err(|e| e.to_string())?;
    let minimo = regla.participacion_minima_fraccion;
    let direcciones_ok = regla.direcciones_horizontales == ["X", "Y"];
    if !minimo.is_finite() || minimo <= 0.0 || minimo > 1.0 || !direcciones_ok {
        return Err("limite o direcciones invalidos en la capa maquina".to_owned());
    }
    Ok(minimo)
});

struct Fila<'a> {
    direccion: Option<&'a str>,
    demanda: Value,
    capacidad: Value,
    ratio: Value,
    estado: &'a str,
    motivo: Option<&'a str>,
    primer_modo: Option<usize>,
}

impl Fila<'_> {
    fn incompleta<'a>(direccion: Option<&'a str>, demanda: Value, motivo: &'a str) -> Fila<'a> {
        Fila {
            direccion,
            demanda,
            capacidad: Value::Null,
            ratio: Value::Null,
            estado: "INCOMPLETO",
            motivo: Some(motivo),
            primer_modo: None,
        }
    }

    fn a_json(&self) -> Value {
        let mut fila = json!({
            "direccion": self.direccion,
            "demanda": self.demanda,
            "capacidad": self.capacidad,
            "ratio": self.ratio,
            "estado": self.estado,
            "clausula": CLAUSULA,
            "unidad": "fraccion",
            "primer_modo_suficiente": self.primer_modo,
        });
        if let Some(motivo) = self.motivo {
            fila["motivo"] = json!(motivo);
        }
        fila
    }
}

struct Resultado {
    chequeos: Vec<Value>,
    modos_analizados: Option<usize>,
    modos_minimos: Option<usize>,
    veredicto: &'static str,
}

impl Resultado {
    fn incompleto(chequeos: Vec<Value>, modos_analizados: Option<usize>) -> Self {
        Resultado {
            chequeos,
            modos_analizados,
            modos_minimos: None,
            veredicto: "INCOMPLETO",
        }
    }
}

pub fn verificar(entrada: &Value) -> Value {
    let r = evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        let motivo = format!("{PREFIJO_MALFORMADA}{motivo}");
        Resultado::incompleto(
            vec![Fila::incompleta(None, Value::Null, &motivo).a_json()],
            None,
        )
    });
    json!({
        "id": copia(entrada.get("id")),
        "chequeos": r.chequeos,
        "fuente_limites": FUENTE,
        "modos_analizados": r.modos_analizados,
        "modos_minimos_requeridos": r.modos_minimos,
        "veredicto": r.veredicto,
    })
}

fn evaluar(entrada: &Value) -> Res<Resultado> {
    let unica = |demanda: Value, motivo: &str| {
        Resultado::incompleto(vec![Fila::incompleta(None, demanda, motivo).a_json()], None)
    };
    let Some(entrada) = entrada.as_object() else {
        return Ok(unica(Value::Null, "La entrada debe ser un objeto JSON."));
    };
    let minimo = match &*REGLA {
        Ok(minimo) => *minimo,
        Err(e) => {
            return Ok(unica(
                Value::Null,
                &format!("No se pudo leer la capa maquina: {e}"),
            ));
        }
    };
    let modos = match entrada.get("modos").and_then(Value::as_array) {
        Some(modos) if !modos.is_empty() => modos,
        _ => return Ok(unica(num(minimo)?, "Falta la lista de modos analizados.")),
    };
    let series = match leer_series(modos) {
        Ok(series) => series,
        Err(errores) => {
            let motivo = sin_repetir(&errores).join("; ");
            let fila = |d| Fila::incompleta(Some(d), json!(minimo), &motivo).a_json();
            return Ok(Resultado::incompleto(
                vec![fila("X"), fila("Y")],
                Some(modos.len()),
            ));
        }
    };
    let mut chequeos = Vec::new();
    let mut primeros = Vec::new();
    for ((direccion, _), valores) in CLAVES.iter().zip(&series) {
        let primero = valores.iter().position(|v| *v >= minimo).map(|i| i + 1);
        primeros.extend(primero);
        chequeos.push(fila_direccion(direccion, minimo, valores, primero)?);
    }
    // El número de modos lo gobierna la dirección que llega más tarde al mínimo.
    let modos_minimos = primeros
        .iter()
        .copied()
        .max()
        .filter(|_| primeros.len() == CLAVES.len());
    Ok(Resultado {
        chequeos,
        modos_analizados: Some(modos.len()),
        modos_minimos,
        veredicto: if modos_minimos.is_some() {
            "CUMPLE"
        } else {
            "NO CUMPLE"
        },
    })
}

fn fila_direccion(
    direccion: &str,
    minimo: f64,
    valores: &[f64],
    primero: Option<usize>,
) -> Res<Value> {
    let logrado = valores.last().copied().unwrap_or(0.0);
    let ratio = if logrado > 0.0 {
        num_redondeado(dividir(minimo, logrado)?, 6)?
    } else {
        Value::Null
    };
    Ok(Fila {
        direccion: Some(direccion),
        demanda: num(minimo)?,
        capacidad: num_redondeado(logrado, 6)?,
        ratio,
        estado: if primero.is_some() {
            "CUMPLE"
        } else {
            "NO CUMPLE"
        },
        motivo: None,
        primer_modo: primero,
    }
    .a_json())
}

/// Series acumuladas de X y de Y, o la lista de errores de la tabla de modos.
/// Sin una serie completa no puede deducirse el primer modo que da el 90 %.
fn leer_series(modos: &[Value]) -> Result<[Vec<f64>; 2], Vec<String>> {
    let mut series = [Vec::new(), Vec::new()];
    let mut errores = Vec::new();
    for (posicion, modo) in modos.iter().enumerate() {
        let numero = posicion + 1;
        let Some(modo) = modo.as_object() else {
            errores.push(format!("modo {numero} no es un objeto"));
            continue;
        };
        if !es_el_numero(modo.get("modo"), numero) {
            errores.push(format!(
                "los modos deben numerarse desde 1 sin saltos (posicion {numero})"
            ));
        }
        for ((_, clave), serie) in CLAVES.iter().zip(series.iter_mut()) {
            match leer_fraccion(modo.get(*clave)) {
                Ok(valor) => {
                    if serie
                        .last()
                        .is_some_and(|previo| valor + HOLGURA_DECRECE < *previo)
                    {
                        errores.push(format!("{clave} decrece en modo {numero}"));
                    }
                    serie.push(valor);
                }
                Err(falla) => errores.push(format!("{clave} {falla} en modo {numero}")),
            }
        }
    }
    if errores.is_empty() {
        Ok(series)
    } else {
        Err(errores)
    }
}

fn leer_fraccion(v: Option<&Value>) -> Result<f64, &'static str> {
    let Some(valor) = v
        .and_then(Value::as_number)
        .and_then(serde_json::Number::as_f64)
    else {
        return Err("ausente o no numerico");
    };
    if !(0.0..=1.0).contains(&valor) {
        return Err("fuera de [0, 1]");
    }
    Ok(valor)
}

/// `modo == numero` de Python: un entero o un flotante de igual valor, nunca un booleano.
fn es_el_numero(v: Option<&Value>, numero: usize) -> bool {
    match v.and_then(Value::as_number) {
        Some(n) if n.is_f64() => n.as_f64() == Some(numero as f64),
        Some(n) => n.as_u64() == u64::try_from(numero).ok(),
        None => false,
    }
}

/// `dict.fromkeys(errores)`: quita repetidos y conserva el primer orden.
fn sin_repetir(errores: &[String]) -> Vec<&str> {
    let mut vistos = HashSet::new();
    errores
        .iter()
        .map(String::as_str)
        .filter(|error| vistos.insert(*error))
        .collect()
}

#[cfg(test)]
mod pruebas {
    use super::super::apoyo_pruebas::{comprobar, INCOMPLETO};
    use super::verificar;
    use serde_json::json;

    #[test]
    fn tipos_equivocados_dan_incompleto() {
        let base = json!({"modos": [{"modo": 1, "sum_ux": 0.95, "sum_uy": 0.95}]});
        let casos = [
            (json!({}), ("CUMPLE", false)),
            // Python acepta 1.0 como número de modo; un booleano no.
            (json!({"/modos/0/modo": 1.0}), ("CUMPLE", false)),
            (json!({"/modos/0/modo": true}), INCOMPLETO),
            (json!({"/modos/0/sum_ux": "0.95"}), INCOMPLETO),
            (json!({"/modos/0/sum_uy": true}), INCOMPLETO),
            (json!({"/modos/0": null}), INCOMPLETO),
            (json!({"/modos": []}), INCOMPLETO),
            (json!({"/modos": {"1": 0.95}}), INCOMPLETO),
        ];
        comprobar(verificar, &base, &casos);
        let r = verificar(&json!([1, 2]));
        assert_eq!(
            r["chequeos"][0]["motivo"],
            "La entrada debe ser un objeto JSON."
        );
        assert_eq!(r["veredicto"], "INCOMPLETO");
    }

    #[test]
    fn el_motivo_lista_cada_error_una_sola_vez_y_en_orden() {
        let modo = json!({"modo": 1, "sum_ux": 2, "sum_uy": 0.5});
        let r = verificar(&json!({"modos": [modo, modo, 7, 7]}));
        let motivo = "sum_ux fuera de [0, 1] en modo 1; \
            los modos deben numerarse desde 1 sin saltos (posicion 2); \
            sum_ux fuera de [0, 1] en modo 2; modo 3 no es un objeto; modo 4 no es un objeto";
        assert_eq!(r["chequeos"][0]["motivo"], motivo);
        assert_eq!(r["chequeos"][1]["direccion"], "Y");
        assert_eq!(r["modos_analizados"], 4);
        assert!(r["modos_minimos_requeridos"].is_null());
    }

    #[test]
    fn sin_participacion_no_hay_ratio_y_no_cumple() {
        let r = verificar(&json!({"modos": [{"modo": 1, "sum_ux": 0, "sum_uy": 0.9}]}));
        assert!(r["chequeos"][0]["ratio"].is_null());
        assert_eq!(r["chequeos"][0]["estado"], "NO CUMPLE");
        assert_eq!(r["chequeos"][1]["primer_modo_suficiente"], 1);
        assert_eq!(r["veredicto"], "NO CUMPLE");
    }
}
