//! La hoja de cortante basal por el método cuasiestático.

use serde_json::{json, Map, Value};

use super::celda::{recortar, Celda, Hoja};
use super::rotulos::{a_json, a_la_derecha, hoja_con, numero, numero_en, rotulos, segundo_numero};
use super::{error, Libro};
use crate::Resultado;

const OBLIGATORIAS: [&str; 3] = ["total", "Vx", "Vy"];

#[derive(Clone, Copy)]
enum Tipo {
    Numero,
    Segundo,
    /// Los textos junto a «Sistema Estructural Sismo Resistente», unidos.
    Sistema,
    /// Los dos períodos aproximados.
    Periodos,
}

/// Claves de la salida, en orden, con su rótulo.
const CAMPOS: [(&str, &str, Tipo); 30] = [
    ("pisos", "No. De Pisos", Tipo::Numero),
    ("htotal", "Altura Total de Edificio", Tipo::Numero),
    ("dx", "Dirección x-x", Tipo::Numero),
    ("dy", "Dirección y-y", Tipo::Numero),
    (
        "sistema",
        "Sistema Estructural Sismo Resistente",
        Tipo::Sistema,
    ),
    ("muerta", "Carga Muerta", Tipo::Numero),
    ("viva_part", "Totales", Tipo::Numero),
    ("total", "Carga Total de Edificio", Tipo::Numero),
    ("viva_entrepiso", "Entrepisos", Tipo::Segundo),
    ("viva_comun", "Común", Tipo::Segundo),
    ("viva_techo", "Techo", Tipo::Segundo),
    ("phi_entrepiso", "Entrepisos", Tipo::Numero),
    ("phi_comun", "Común", Tipo::Numero),
    ("phi_techo", "Techo", Tipo::Numero),
    ("Ct", "Ct=", Tipo::Numero),
    ("X", "X=", Tipo::Numero),
    ("Ko", "Ko=", Tipo::Numero),
    ("Ta", "Ta =", Tipo::Periodos),
    ("Tx1", "Tx1 =", Tipo::Numero),
    ("Ty1", "Ty1 =", Tipo::Numero),
    ("Tx", "Tx =", Tipo::Numero),
    ("Ty", "Ty =", Tipo::Numero),
    ("CBX", "CBX =", Tipo::Numero),
    ("CBY", "CBY =", Tipo::Numero),
    ("Vx", "V x-x =", Tipo::Numero),
    ("Vy", "V y-y =", Tipo::Numero),
    ("Vx65", "V x-x (65%) =", Tipo::Numero),
    ("Vy65", "V y-y (65%) =", Tipo::Numero),
    ("Ex", "Ex-x", Tipo::Numero),
    ("Ey", "Ey-y", Tipo::Numero),
];

/// Los rótulos que esta hoja busca.
pub(super) fn rotulos_de_campos() -> impl Iterator<Item = &'static str> {
    CAMPOS.into_iter().map(|(_, rotulo, _)| rotulo)
}

fn sistema(hoja: &Hoja, rotulo: &str) -> Option<Celda> {
    let lugar = rotulos(hoja, rotulo).next()?;
    let textos: Vec<&str> = a_la_derecha(hoja, lugar)
        .filter_map(|v| v.texto())
        .map(recortar)
        .collect();
    let unido = textos.join(" ");
    (!unido.is_empty()).then_some(Celda::Texto(unido))
}

/// `[fuerza, comentario, factor]` de la fila de escalado; `None` si no trae dos números.
fn escalado(hoja: &Hoja, rotulo: &str) -> Option<Value> {
    let lugar = rotulos(hoja, rotulo).next()?;
    let numeros: Vec<f64> = a_la_derecha(hoja, lugar)
        .filter_map(|v| v.numero())
        .collect();
    let texto = a_la_derecha(hoja, lugar)
        .find_map(|v| v.texto())
        .map_or("", recortar);
    match numeros[..] {
        [fuerza, factor, ..] => Some(json!([fuerza, texto, factor])),
        _ => None,
    }
}

const ROTULOS: [&str; 2] = ["CORTANTE BASAL", "Carga Total de Edificio"];

pub(super) fn tiene_cuasi(libro: &Libro) -> bool {
    hoja_con(libro, &ROTULOS).is_ok()
}

/// Cargas, períodos y cortantes de la hoja que rotula el cortante basal.
pub fn cuasi_de(libro: &Libro) -> Resultado<Value> {
    let h = hoja_con(libro, &ROTULOS)?;
    let (campos, filas_de_escalado) = CAMPOS.split_at(CAMPOS.len() - 2);
    let mut salida = Map::new();
    for &(clave, rotulo, tipo) in campos {
        let dato = match tipo {
            Tipo::Numero => a_json(numero(h, rotulo), rotulo)?,
            Tipo::Segundo => a_json(segundo_numero(h, rotulo), rotulo)?,
            Tipo::Sistema => a_json(sistema(h, rotulo), rotulo)?,
            Tipo::Periodos => Value::Array(
                [0, 1]
                    .into_iter()
                    .filter_map(|n| numero_en(h, rotulo, n))
                    .map(|c| a_json(Some(c), rotulo))
                    .collect::<Resultado<_>>()?,
            ),
        };
        salida.insert(clave.to_owned(), dato);
    }
    salida.insert("texto_cargas".to_owned(), json!([]));
    let faltan: Vec<&str> = OBLIGATORIAS
        .into_iter()
        .filter(|k| salida.get(*k).is_none_or(Value::is_null))
        .collect();
    if !faltan.is_empty() {
        return Err(error(format!(
            "la hoja de cuasiestático no tiene valor para: {}",
            faltan.join(", ")
        )));
    }
    for &(clave, rotulo, _) in filas_de_escalado {
        if let Some(fila) = escalado(h, rotulo) {
            salida.insert(clave.to_owned(), fila);
        }
    }
    Ok(Value::Object(salida))
}
