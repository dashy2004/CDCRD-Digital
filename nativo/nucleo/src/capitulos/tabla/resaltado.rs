//! Filas que se resaltan por cumplir una condición sobre una de sus columnas.

use serde_json::Value;

use super::columnas::{Columna, Origen};
use super::{Celda, Fila};
use crate::capitulos::bloques::{sobran, Objeto};
use crate::capitulos::lector::Lector;

/// Con qué se compara la celda.
enum Condicion {
    Numero(Comparacion, f64),
    Texto(String),
}

/// Compara el valor de la celda con el límite.
type Comparacion = fn(f64, f64) -> bool;

/// Lo que se le dice a quien escribió un número como texto: así no se compara, y callarlo
/// dejaría sin resaltar una fila que debía estarlo.
fn consejo_para(texto: &str) -> &'static str {
    if texto.trim().replace(',', "").parse::<f64>().is_ok() {
        ": está escrito como texto; quítele las comillas, o escriba \"—\" si no hay valor"
    } else {
        ""
    }
}

const NUMERICAS: [(&str, Comparacion); 4] = [
    ("mayor_que", |x, limite| x > limite),
    ("mayor_o_igual", |x, limite| x >= limite),
    ("menor_que", |x, limite| x < limite),
    ("menor_o_igual", |x, limite| x <= limite),
];

impl Lector<'_> {
    /// Marca las filas que cumplen alguna de las reglas de «resaltar».
    pub(super) fn resaltar(&mut self, o: &Objeto, columnas: &[Columna], filas: &mut [Fila]) {
        let reglas: Vec<&Value> = match o.get("resaltar") {
            None | Some(Value::Null) => return,
            Some(Value::Array(a)) => a.iter().collect(),
            Some(una) => vec![una],
        };
        for regla in reglas {
            let Some((i, condicion)) = self.regla(regla, columnas) else {
                continue;
            };
            for fila in filas.iter_mut() {
                let Some(celda) = fila.celdas.get(i) else {
                    continue;
                };
                match self.cumple(celda, &condicion) {
                    Ok(si) => fila.resaltada |= si,
                    Err(e) => self.error(format!(
                        "resaltar: fila {}, columna «{}»: {e}",
                        fila.nombre, columnas[i].nombre
                    )),
                }
            }
        }
    }

    /// La columna que mira una regla y su condición.
    fn regla(&mut self, regla: &Value, columnas: &[Columna]) -> Option<(usize, Condicion)> {
        let Some(r) = regla.as_object() else {
            self.error(format!(
                "«resaltar» es {{\"columna\": …, \"mayor_que\": …}} y llegó {regla}"
            ));
            return None;
        };
        let nombres: Vec<&str> = NUMERICAS.iter().map(|n| n.0).chain(["igual_a"]).collect();
        let admitidas: Vec<&str> = std::iter::once("columna")
            .chain(nombres.iter().copied())
            .collect();
        sobran(self, r, &admitidas, "resaltar");
        let columna = self.columna_de_regla(r.get("columna"), columnas);
        let puestas: Vec<&str> = nombres
            .iter()
            .copied()
            .filter(|n| r.contains_key(*n))
            .collect();
        let [nombre] = puestas.as_slice() else {
            self.error(format!(
                "resaltar lleva una sola condición de entre: {}",
                nombres.join(", ")
            ));
            return None;
        };
        let condicion = match NUMERICAS.iter().find(|n| n.0 == *nombre) {
            Some((_, compara)) => {
                let limite = self.numero(&r[*nombre], &format!("resaltar, «{nombre}»"))?;
                Condicion::Numero(*compara, limite.x)
            }
            None => match &r[*nombre] {
                Value::Number(n) => Condicion::Numero(|x, y| x == y, n.as_f64()?),
                Value::String(s) => Condicion::Texto(self.sustituir(s)),
                otro => {
                    self.error(format!(
                        "resaltar, «igual_a»: hace falta un texto o un número y llegó {otro}"
                    ));
                    return None;
                }
            },
        };
        Some((columna?, condicion))
    }

    /// La posición de la columna, dada por su título, por su campo o por su número. El número
    /// se cuenta desde 0, como en el primer contrato; el nombre no deja lugar a dudas.
    fn columna_de_regla(&mut self, v: Option<&Value>, columnas: &[Columna]) -> Option<usize> {
        let hallada = match v {
            Some(Value::Number(n)) => n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|i| *i < columnas.len()),
            Some(Value::String(s)) => columnas.iter().position(|c| {
                c.nombre == *s || matches!(&c.origen, Origen::Campo(campo) if campo == s)
            }),
            _ => None,
        };
        if hallada.is_none() {
            let nombres: Vec<String> = columnas
                .iter()
                .enumerate()
                .map(|(i, c)| format!("{i} «{}»", c.nombre))
                .collect();
            self.error(format!(
                "resaltar: «columna» es el título de la columna, su campo o su número contado desde 0; \
                 la tabla tiene: {}",
                nombres.join(", ")
            ));
        }
        hallada
    }

    fn cumple(&self, celda: &Celda, condicion: &Condicion) -> Result<bool, String> {
        match (condicion, celda.numero) {
            (Condicion::Texto(t), _) => Ok(celda.texto == *t),
            (Condicion::Numero(compara, limite), Some(x)) => Ok(compara(x, *limite)),
            (Condicion::Numero(..), None) if celda.vacia => Ok(false),
            (Condicion::Numero(..), None) => Err(format!(
                "«{}» no es un número y la condición lo necesita{}",
                celda.texto,
                consejo_para(&celda.texto)
            )),
        }
    }
}
