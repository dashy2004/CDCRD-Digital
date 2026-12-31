//! Art. 38: relación entre desplazamiento máximo y promedio por nivel.

use serde_json::{json, Value};

use super::celda::{es_espacio, recortar, Celda, Hoja};
use super::rotulos::{en, norma};
use super::{error, Libro};
use crate::Resultado;

/// Cifras del número de caso si el nombre de la hoja contiene «Art.38(n)».
fn numero_de_caso(nombre: &str) -> Option<&str> {
    nombre.char_indices().find_map(|(i, _)| {
        let resto = &nombre[i..];
        let inicio = resto.get(..3)?;
        inicio
            .eq_ignore_ascii_case("art")
            .then(|| tras_art(&resto[3..]))?
    })
}

/// Sigue a «art»: punto opcional, `38`, y el número entre paréntesis.
fn tras_art(s: &str) -> Option<&str> {
    let s = s.strip_prefix('.').unwrap_or(s);
    let s = s.trim_start_matches(es_espacio).strip_prefix("38")?;
    let s = s.trim_start_matches(es_espacio).strip_prefix('(')?;
    let s = s.trim_start_matches(es_espacio);
    // Como «\d» en Python, también reconoce cifras de otros alfabetos (luego se rechazan).
    let fin = s.find(|c: char| !c.is_numeric())?;
    let cierra = s[fin..].trim_start_matches(es_espacio).starts_with(')');
    (fin > 0 && cierra).then(|| &s[..fin])
}

struct Columnas {
    fila: usize,
    story: usize,
    point: usize,
    rx: usize,
    ry: usize,
}

fn columnas(hoja: &Hoja, nombre: &str) -> Resultado<Columnas> {
    let (fila, cabecera) = hoja
        .iter()
        .enumerate()
        .find(|(_, f)| {
            f.iter().any(|v| norma(v) == "ratio x-x") && f.iter().any(|v| norma(v) == "story")
        })
        .ok_or_else(|| {
            error(format!(
                "la hoja «{nombre}» no tiene el encabezado Story / Ratio X-X"
            ))
        })?;
    // Si un encabezado se repite, vale el primero.
    let columna = |rotulo: &str| {
        cabecera
            .iter()
            .position(|v| v.texto().is_some() && norma(v) == rotulo)
    };
    let (Some(story), Some(rx), Some(ry), Some(point)) = (
        columna("story"),
        columna("ratio x-x"),
        columna("ratio y-y"),
        columna("point"),
    ) else {
        return Err(error(format!(
            "la hoja «{nombre}» no tiene las columnas Point y Ratio Y-Y"
        )));
    };
    if ry < rx + 2 {
        return Err(error(format!(
            "la hoja «{nombre}» no deja dos columnas para Ratio X-X"
        )));
    }
    Ok(Columnas {
        fila,
        story,
        point,
        rx,
        ry,
    })
}

/// La fila de un nivel en el punto A; `None` si es otra cosa. Una relación que no es un número
/// o que no está sale como `null`.
fn nivel(fila: &[Celda], col: &Columnas, hoja: &str) -> Resultado<Option<Value>> {
    // La fila llega hasta su última celda escrita: si la última relación está vacía, es más
    // corta que el encabezado, y lo que le falta es un dato sin valor, no otra clase de fila.
    let corta = fila.len() <= col.ry + 1;
    let celda = |c: usize| match fila.get(c) {
        None if corta => Ok(None),
        _ => en(fila, c, hoja).map(Some),
    };
    let Some(story) = celda(col.story)?.and_then(Celda::numero) else {
        return Ok(None);
    };
    if story < 1.0 || celda(col.point)?.map(norma).as_deref() != Some("a") {
        return Ok(None);
    }
    // Un texto, un error de fórmula o una celda vacía dejan la relación sin valor, pero el
    // nivel sigue: perderlo lo daría por conforme.
    let relacion = |c: usize| fila.get(c).and_then(Celda::numero);
    let [rx1, rx2, ry1, ry2] = [col.rx, col.rx + 1, col.ry, col.ry + 1].map(relacion);
    if story >= i64::MAX as f64 {
        return Err(error(format!(
            "la hoja «{hoja}» trae un número de nivel fuera de rango"
        )));
    }
    let avisos: Vec<&str> = fila
        .get(col.ry + 2..)
        .unwrap_or_default()
        .iter()
        .filter_map(Celda::texto)
        .map(recortar)
        .filter(|s| !s.is_empty())
        .collect();
    Ok(Some(json!({
        "story": story.trunc() as i64,
        "rx1": rx1, "rx2": rx2, "ry1": ry1, "ry2": ry2,
        "ok": avisos,
    })))
}

/// Orden numérico de dos cadenas de cifras, sin límite de tamaño.
fn orden_de_caso(cifras: &str) -> (usize, &str) {
    let significativas = cifras.trim_start_matches('0');
    (significativas.len(), significativas)
}

/// Una entrada por hoja «Art.38(n)», ordenadas por `n`.
pub fn art38_de(libro: &Libro) -> Resultado<Vec<Value>> {
    let mut casos: Vec<(&str, Value)> = Vec::new();
    for (nombre, hoja) in libro.hojas() {
        let Some(caso) = numero_de_caso(nombre) else {
            continue;
        };
        if !caso.is_ascii() {
            return Err(error(format!(
                "la hoja «{nombre}» numera el caso con cifras no admitidas"
            )));
        }
        let col = columnas(hoja, nombre)?;
        let mut filas = Vec::new();
        for fila in &hoja[col.fila + 1..] {
            filas.extend(nivel(fila, &col, nombre)?);
        }
        casos.push((caso, json!({"caso": caso, "hoja": nombre, "filas": filas})));
    }
    if casos.is_empty() {
        return Err(error("el libro no tiene hojas «Art.38(n)»"));
    }
    casos.sort_by_key(|(caso, _)| orden_de_caso(caso));
    Ok(casos.into_iter().map(|(_, v)| v).collect())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_el_nombre_de_la_hoja() {
        for (nombre, caso) in [
            ("Art.38(1)", "1"),
            ("ART 38 ( 12 )", "12"),
            ("art38(3)", "3"),
            ("Bloque Art. 38(2) rev", "2"),
        ] {
            assert_eq!(numero_de_caso(nombre), Some(caso), "{nombre}");
        }
        assert_eq!(numero_de_caso("Art.38(２)"), Some("２"));
        for nombre in ["Art.38", "Art.39(1)", "Art.38()", "Art.38(1", "Artículo"] {
            assert_eq!(numero_de_caso(nombre), None, "{nombre}");
        }
    }
}
