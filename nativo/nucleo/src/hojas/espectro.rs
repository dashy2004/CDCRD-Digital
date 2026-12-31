//! La hoja de espectro: parámetros sísmicos y tabla período – aceleración.

use serde_json::{Map, Value};

use super::celda::{entero_como_texto, recortar, Celda, Hoja};
use super::rotulos::{a_json, a_la_derecha, hoja_con, norma, numero, rotulos, valor};
use super::{error, Libro};
use crate::verificaciones::redondear;
use crate::Resultado;

const OBLIGATORIAS: [&str; 2] = ["SDS", "SD1"];

#[derive(Clone, Copy)]
enum Tipo {
    Texto,
    Numero,
    /// Texto, con los enteros escritos sin decimales.
    Categoria,
    /// El comentario que acompaña a «Rd (final)=».
    Nota,
}

/// Claves de la salida, en orden, con su rótulo.
const CAMPOS: [(&str, &str, Tipo); 25] = [
    ("proyecto", "Proyecto", Tipo::Texto),
    ("uso", "Uso", Tipo::Texto),
    ("ubicacion", "Ubicación", Tipo::Texto),
    ("pisos", "No. De Pisos", Tipo::Numero),
    ("h1", "Altura de 1er Entrepiso", Tipo::Numero),
    ("hotros", "Altura otros entrepisos", Tipo::Numero),
    ("htotal", "Altura Total de Edificio", Tipo::Numero),
    ("dx", "Dirección x-x", Tipo::Numero),
    ("dy", "Dirección y-y", Tipo::Numero),
    ("I", "I=", Tipo::Categoria),
    ("Z", "Z=", Tipo::Categoria),
    ("U", "U=", Tipo::Categoria),
    ("S", "S=", Tipo::Categoria),
    ("sistema", "Sistema Estructural =", Tipo::Texto),
    ("Rd", "Rd=", Tipo::Numero),
    ("Rd_final", "Rd (final)=", Tipo::Numero),
    ("Rd_nota", "Rd (final)=", Tipo::Nota),
    ("Ss", "Ss =", Tipo::Numero),
    ("S1", "S1 =", Tipo::Numero),
    ("Fa", "Fa =", Tipo::Numero),
    ("Fv", "Fv =", Tipo::Numero),
    ("SDS", "SDS", Tipo::Numero),
    ("SD1", "SD1", Tipo::Numero),
    ("To", "To =", Tipo::Numero),
    ("Ts", "Ts =", Tipo::Numero),
];

/// Los rótulos que esta hoja busca.
pub(super) fn rotulos_de_campos() -> impl Iterator<Item = &'static str> {
    CAMPOS.into_iter().map(|(_, rotulo, _)| rotulo)
}

fn como_categoria(celda: Celda) -> Celda {
    match celda {
        Celda::Entero(i) => Celda::Texto(i.to_string()),
        Celda::Real(x) if x.fract() == 0.0 => Celda::Texto(entero_como_texto(x)),
        otra => otra,
    }
}

fn nota(hoja: &Hoja) -> Option<Celda> {
    let lugar = rotulos(hoja, "Rd (final)=").next()?;
    a_la_derecha(hoja, lugar)
        .find_map(|v| v.texto())
        .map(|s| Celda::from(recortar(s)))
}

const ROTULOS: [&str; 4] = ["SDS", "SD1", "Fa =", "Fv ="];

pub(super) fn tiene_espectro(libro: &Libro) -> bool {
    hoja_con(libro, &ROTULOS).is_ok()
}

/// Parámetros sísmicos de la hoja que rotula SDS, SD1, Fa y Fv.
pub fn espectro_de(libro: &Libro) -> Resultado<Value> {
    let h = hoja_con(libro, &ROTULOS)?;
    for rotulo in OBLIGATORIAS {
        if numero(h, rotulo).is_none() {
            return Err(error(format!(
                "la hoja de espectro no tiene valor para «{rotulo}» (¿fórmula sin calcular?)"
            )));
        }
    }
    let mut salida = Map::new();
    for (clave, rotulo, tipo) in CAMPOS {
        let celda = match tipo {
            Tipo::Texto => valor(h, rotulo),
            Tipo::Numero => numero(h, rotulo),
            Tipo::Categoria => valor(h, rotulo).map(como_categoria),
            Tipo::Nota => nota(h),
        };
        salida.insert(clave.to_owned(), a_json(celda, rotulo)?);
    }
    Ok(Value::Object(salida))
}

/// Puntos `(período, aceleración)` de las columnas rotuladas así en una hoja.
fn puntos_de(hoja: &Hoja) -> Vec<(f64, f64)> {
    let mut puntos = Vec::new();
    for (r, fila) in hoja.iter().enumerate() {
        for (c, par) in fila.windows(2).enumerate() {
            if norma(&par[0]) != "periodo" || norma(&par[1]) != "aceleracion" {
                continue;
            }
            puntos.extend(hoja[r + 1..].iter().map_while(|abajo| {
                let periodo = abajo.get(c)?.numero()?;
                let aceleracion = abajo.get(c + 1)?.numero()?;
                Some((redondear(periodo, 6), aceleracion))
            }));
        }
    }
    puntos
}

/// Tabla del espectro de diseño de la primera hoja que la trae, ordenada por período. Si un
/// período se repite, vale su última aceleración.
pub fn tabla_espectro_de(libro: &Libro) -> Vec<(f64, f64)> {
    let mut puntos = libro
        .hojas()
        .map(|(_, h)| puntos_de(h))
        .find(|p| !p.is_empty())
        .unwrap_or_default();
    // Orden estable: los repetidos quedan en el orden en que aparecieron.
    puntos.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));
    puntos.dedup_by(|nuevo, puesto| {
        let repetido = nuevo.0 == puesto.0;
        if repetido {
            puesto.1 = nuevo.1;
        }
        repetido
    });
    puntos
}
