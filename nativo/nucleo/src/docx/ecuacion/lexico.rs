//! Parte la fórmula en piezas, cada una con la posición en que empieza.

use super::ErrorDeEcuacion;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Pieza {
    /// `\nombre` o `\,`, sin la barra.
    Orden(String),
    /// El contenido de `\text{…}`, tal cual.
    Texto(String),
    Abre,
    Cierra,
    Sub,
    Sup,
    Prima,
    Car(char),
}

/// Órdenes cuyo argumento es texto y no fórmula.
const DE_TEXTO: [&str; 5] = ["text", "mathrm", "textrm", "mbox", "operatorname"];

/// Las piezas con su posición, que cuenta caracteres desde 1.
pub(super) fn partir(fuente: &str) -> Result<Vec<(Pieza, usize)>, ErrorDeEcuacion> {
    let letras: Vec<char> = fuente.chars().collect();
    let mut piezas = Vec::new();
    let mut i = 0;
    while i < letras.len() {
        let (c, posicion) = (letras[i], i + 1);
        i += 1;
        let pieza = match c {
            // Un espacio de no separación, como el de los miles, sí se escribe.
            c if c.is_ascii_whitespace() => continue,
            '{' => Pieza::Abre,
            '}' => Pieza::Cierra,
            '_' => Pieza::Sub,
            '^' => Pieza::Sup,
            '\'' => Pieza::Prima,
            '\\' => {
                let orden = orden(&letras, &mut i).ok_or_else(|| {
                    ErrorDeEcuacion::nuevo(posicion, "hay una barra invertida suelta al final")
                })?;
                if DE_TEXTO.contains(&orden.as_str()) {
                    Pieza::Texto(texto(&letras, &mut i, &orden)?)
                } else {
                    Pieza::Orden(orden)
                }
            }
            otro => Pieza::Car(otro),
        };
        piezas.push((pieza, posicion));
    }
    Ok(piezas)
}

/// El nombre que sigue a la barra: letras, o un solo carácter que no lo es.
fn orden(letras: &[char], i: &mut usize) -> Option<String> {
    let primera = *letras.get(*i)?;
    if !primera.is_ascii_alphabetic() {
        *i += 1;
        return Some(primera.to_string());
    }
    let fin = letras[*i..]
        .iter()
        .position(|c| !c.is_ascii_alphabetic())
        .map_or(letras.len(), |n| *i + n);
    let nombre = letras[*i..fin].iter().collect();
    *i = fin;
    Some(nombre)
}

/// Lo que va entre las llaves de `\text{…}`, con sus espacios.
fn texto(letras: &[char], i: &mut usize, orden: &str) -> Result<String, ErrorDeEcuacion> {
    while letras.get(*i).is_some_and(|c| c.is_whitespace()) {
        *i += 1;
    }
    if letras.get(*i) != Some(&'{') {
        return Err(ErrorDeEcuacion::nuevo(
            *i + 1,
            format!("después de \\{orden} va su texto entre llaves"),
        ));
    }
    let abre = *i + 1;
    *i += 1;
    let (mut hondo, mut s) = (1_u32, String::new());
    while let Some(&c) = letras.get(*i) {
        *i += 1;
        match c {
            '\\' if matches!(letras.get(*i), Some('{' | '}' | '\\')) => {
                s.push(letras[*i]);
                *i += 1;
                continue;
            }
            '{' => hondo += 1,
            '}' => hondo -= 1,
            _ => {}
        }
        if hondo == 0 {
            return Ok(s);
        }
        s.push(c);
    }
    Err(ErrorDeEcuacion::nuevo(
        abre,
        "esta llave no se cierra".to_owned(),
    ))
}
