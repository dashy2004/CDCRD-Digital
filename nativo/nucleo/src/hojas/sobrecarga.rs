//! Cuantificación de sobrecarga y encabezado del libro de cargas.

use serde_json::{json, Value};

use super::celda::{recortar, Celda};
use super::rotulos::{norma, normalizar, valor};
use super::{error, Libro};
use crate::Resultado;

const ROTULO_BLOQUE: &str = "cuantificacion de sobre carga";

#[derive(Clone, Copy, PartialEq)]
enum Seccion {
    Ninguna,
    Pesos,
    Vivas,
    Resumen,
}

#[derive(Default)]
struct Bloque {
    titulo: Option<String>,
    espesores: Vec<Value>,
    pesos: Vec<Value>,
    vivas: Vec<Value>,
    resumen: Vec<Value>,
}

/// `[nombre, n1, n2, …]`
fn con_nombre(nombre: &str, numeros: &[f64]) -> Value {
    std::iter::once(Value::from(nombre))
        .chain(numeros.iter().map(|x| Value::from(*x)))
        .collect()
}

/// «losa de 12», «losa de 15»…
fn es_fila_de_espesor(texto: &str) -> bool {
    texto
        .strip_prefix("losa de ")
        .is_some_and(|r| r.starts_with(|c: char| c.is_ascii_digit()))
}

fn bloque(filas: &[Vec<Celda>]) -> Value {
    let mut b = Bloque::default();
    let mut seccion = Seccion::Ninguna;
    for fila in filas {
        // La primera celda de texto de la fila es su rótulo.
        let primera = fila.iter().enumerate().find_map(|(c, v)| {
            let original = recortar(v.texto()?);
            (!original.is_empty()).then_some((c, original))
        });
        let Some((c, original)) = primera else {
            if seccion == Seccion::Resumen && !b.resumen.is_empty() {
                break; // la tabla resumen termina en la primera fila sin texto
            }
            continue;
        };
        let texto = normalizar(original);
        let nums: Vec<f64> = fila[c + 1..].iter().filter_map(Celda::numero).collect();
        if b.titulo.is_none() && nums.is_empty() && !texto.contains("carga muerta") {
            b.titulo = Some(original.to_owned());
        } else if es_fila_de_espesor(&texto) {
            if let Some(cuatro) = nums.get(..4) {
                b.espesores.push(json!(cuatro)); // h, densidad, peso propio, qd
            }
        } else if texto == "pesos propios" {
            seccion = Seccion::Pesos;
        } else if texto == "carga viva" {
            seccion = Seccion::Vivas;
        } else if texto.starts_with("qu=") {
            seccion = Seccion::Ninguna;
        } else if texto == "descripcion" {
            seccion = Seccion::Resumen;
        } else {
            match (seccion, nums.as_slice()) {
                // nombre, espesor, densidad, peso
                (Seccion::Pesos, [a, d, p, ..]) => {
                    b.pesos.push(con_nombre(original, &[*a, *d, *p]));
                }
                (Seccion::Vivas, [viva, ..]) => b.vivas.push(con_nombre(original, &[*viva])),
                // descripción, qd, ql, qu
                (Seccion::Resumen, [qd, ql, qu, ..]) => {
                    b.resumen.push(con_nombre(original, &[*qd, *ql, *qu]));
                }
                _ => {}
            }
        }
    }
    json!({
        "titulo": b.titulo, "espesores": b.espesores, "pesos": b.pesos,
        "vivas": b.vivas, "resumen": b.resumen,
    })
}

/// Bloques de sobrecarga (entrepiso, techo, …) de la primera hoja que los trae.
pub fn sobrecarga_de(libro: &Libro) -> Resultado<Vec<Value>> {
    for (_, hoja) in libro.hojas() {
        let inicios: Vec<usize> = hoja
            .iter()
            .enumerate()
            .filter(|(_, f)| f.iter().any(|v| norma(v).starts_with(ROTULO_BLOQUE)))
            .map(|(r, _)| r)
            .collect();
        if inicios.is_empty() {
            continue;
        }
        let fines = inicios.iter().skip(1).copied().chain([hoja.len()]);
        return Ok(inicios
            .iter()
            .zip(fines)
            .map(|(&r0, fin)| bloque(&hoja[r0 + 1..fin]))
            .collect());
    }
    Err(error(
        "el libro no tiene ninguna hoja de «Cuantificación de Sobre Carga»",
    ))
}

/// Proyecto y fecha que declara la primera hoja con el rótulo «Proyecto».
pub fn encabezado_de(libro: &Libro) -> Value {
    for (_, hoja) in libro.hojas() {
        if let Some(proyecto) = valor(hoja, "Proyecto") {
            let fecha = valor(hoja, "Fecha").map(|f| match f {
                Celda::Fecha(f) => f.corta().to_owned(),
                otra => otra.como_texto(),
            });
            return json!({"proyecto": proyecto.como_texto(), "fecha": fecha});
        }
    }
    json!({"proyecto": null, "fecha": null})
}
