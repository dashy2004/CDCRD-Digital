//! Tablas de ETABS que vienen fuera del libro, cada una en un `.csv` o `.csv.gz` con el nombre
//! de la tabla: «Floor Object Connectivity.csv».
//!
//! Solo las de geometría, que no llevan más unidad que la de longitud de las coordenadas: un
//! CSV no trae la fila de unidades, y esa la declara el proyecto. Las de fuerzas y resultados
//! van en el libro. Una tabla que está en el libro y suelta tiene que decir lo mismo en los dos
//! sitios, y todas tienen que ser del mismo modelo: un paño o una barra que nombre un nudo que
//! no está es un error, no un dato que se pierde.

use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::MultiGzDecoder;

use crate::hojas::{Celda, Hoja, Libro};
use crate::{ErrorNucleo, Resultado};

use super::archivos::campos;
use super::hoja::{como_texto, llano, titulo_de, DATOS, ENCABEZADOS, UNIDADES};
use super::{Sismica, AREAS, COLUMNAS, DIAFRAGMAS, LOSAS, PUNTOS, RIOSTRAS, SECCIONES, VIGAS};

/// Las tablas que pueden venir sueltas.
const ADMITIDAS: [&str; 8] = [
    PUNTOS, COLUMNAS, VIGAS, RIOSTRAS, LOSAS, SECCIONES, AREAS, DIAFRAGMAS,
];
/// Columnas que llevan la unidad de longitud declarada.
const COORDENADAS: [&str; 3] = ["x", "y", "z"];
/// Columnas que identifican el objeto en el archivo y no dicen nada del modelo.
const SIN_COMPARAR: [&str; 1] = ["guid"];
/// Cifras con que se comparan dos números escritos de dos maneras.
const DECIMALES: usize = 6;
/// Tamaño por encima del cual un archivo no es una tabla de geometría.
const TOPE_DE_BYTES: u64 = 256 * 1024 * 1024;

/// Las tablas sueltas de un proyecto.
#[derive(Debug, Clone, PartialEq)]
pub struct TablasSueltas<'a> {
    pub rutas: Vec<PathBuf>,
    /// Unidad de longitud de las coordenadas.
    pub unidad_de_longitud: &'a str,
}

fn falla(ruta: &Path, causa: impl std::fmt::Display) -> ErrorNucleo {
    ErrorNucleo::Formato {
        ruta: ruta.display().to_string(),
        causa: causa.to_string(),
    }
}

/// El nombre del archivo sin `.csv` ni `.csv.gz` y sin lo que siga a un punto y coma.
fn rotulo_de(ruta: &Path) -> Option<String> {
    let nombre = ruta.file_name()?.to_string_lossy().to_lowercase();
    let sin_gz = nombre.strip_suffix(".gz").unwrap_or(&nombre);
    let tabla = sin_gz.strip_suffix(".csv")?;
    Some(llano(tabla.split(';').next().unwrap_or(tabla)))
}

/// La tabla admitida que lleva ese archivo en su nombre, si es una.
pub fn tabla_suelta_de(ruta: &Path) -> Option<&'static str> {
    let rotulo = rotulo_de(ruta)?;
    ADMITIDAS.into_iter().find(|t| llano(t) == rotulo)
}

/// El texto del archivo, descomprimido si hace falta.
fn texto_de(ruta: &Path) -> Resultado<String> {
    let archivo = File::open(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    let comprimido = ruta
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"));
    let fuente: Box<dyn Read> = if comprimido {
        Box::new(MultiGzDecoder::new(archivo))
    } else {
        Box::new(archivo)
    };
    let mut texto = String::new();
    let leidos = fuente.take(TOPE_DE_BYTES + 1).read_to_string(&mut texto);
    let leidos = leidos.map_err(|e| falla(ruta, format!("no se pudo leer: {e}")))?;
    if leidos as u64 > TOPE_DE_BYTES {
        return Err(falla(
            ruta,
            "es demasiado grande para ser una tabla de geometría",
        ));
    }
    Ok(texto)
}

/// El archivo como una hoja del libro: título, encabezados, unidades y filas.
fn hoja_de(ruta: &Path, tabla: &str, unidad: &str) -> Resultado<Hoja> {
    let texto = texto_de(ruta)?;
    let sin_marca = texto.trim_start_matches('\u{FEFF}');
    let mut filas = sin_marca
        .lines()
        .filter(|l| !l.trim().is_empty())
        .map(campos);
    let Some(encabezados) = filas.next() else {
        return Err(falla(ruta, "está vacío"));
    };
    let celda = |texto: &String| match texto.is_empty() {
        true => Celda::Vacia,
        false => Celda::from(texto.as_str()),
    };
    let unidades = encabezados.iter().map(|e| {
        let es_coordenada = COORDENADAS.contains(&llano(e).as_str());
        if es_coordenada {
            Celda::from(unidad)
        } else {
            Celda::Vacia
        }
    });
    let mut hoja: Hoja = vec![
        vec![Celda::from(format!("TABLE:  {tabla}").as_str())],
        encabezados.iter().map(celda).collect(),
        unidades.collect(),
    ];
    hoja.extend(filas.map(|fila| fila.iter().map(celda).collect::<Vec<Celda>>()));
    if hoja.len() <= DATOS {
        return Err(falla(ruta, "no trae ninguna fila de datos"));
    }
    Ok(hoja)
}

/// Un valor escrito de la misma manera venga de donde venga: «3E3», «3000» y «3000.0».
fn normal(celda: &Celda) -> String {
    let texto = como_texto(celda);
    match texto.parse::<f64>() {
        Ok(numero) if numero.is_finite() => format!("{:.*}", DECIMALES, numero + 0.0),
        _ => texto,
    }
}

fn fila_de(hoja: &Hoja, numero: usize) -> &[Celda] {
    hoja.get(numero).map_or(&[][..], Vec::as_slice)
}

/// Dice en qué no coinciden la tabla del libro y la del archivo, en las columnas que las dos
/// traen. El orden de las filas y la manera de escribir los números no cuentan.
fn comparar(tabla: &str, del_libro: &Hoja, suelta: &Hoja) -> Result<(), String> {
    let encabezados = |hoja: &Hoja| {
        let fila = fila_de(hoja, ENCABEZADOS).iter();
        fila.map(|c| llano(&como_texto(c))).collect::<Vec<String>>()
    };
    let (del_a, del_b) = (encabezados(del_libro), encabezados(suelta));
    let comunes: Vec<(usize, usize)> = del_a
        .iter()
        .enumerate()
        .filter(|(_, e)| !e.is_empty() && !SIN_COMPARAR.contains(&e.as_str()))
        .filter_map(|(i, e)| Some((i, del_b.iter().position(|otro| otro == e)?)))
        .collect();
    if comunes.is_empty() {
        return Err(format!(
            "la tabla «{tabla}» está en el libro y suelta, y no tienen ninguna columna en común"
        ));
    }
    for (i, j) in &comunes {
        let unidad = |hoja: &Hoja, k: usize| {
            let celda = fila_de(hoja, UNIDADES).get(k);
            celda.map(como_texto).unwrap_or_default().to_lowercase()
        };
        let (a, b) = (unidad(del_libro, *i), unidad(suelta, *j));
        if !a.is_empty() && !b.is_empty() && a != b {
            return Err(format!(
                "la tabla «{tabla}» está en el libro y suelta, con la columna «{}» en «{a}» en el \
                 libro y en «{b}» en el archivo: en unidades distintas no se comparan; deje una \
                 sola o declare la misma unidad",
                del_a[*i]
            ));
        }
    }
    let filas = |hoja: &Hoja, de_b: bool| {
        let datos = hoja.iter().skip(DATOS);
        let con_algo = datos.filter(|f| f.iter().any(|c| !como_texto(c).is_empty()));
        let mut suyas: Vec<Vec<String>> = con_algo
            .map(|f| {
                let en = |(i, j): &(usize, usize)| {
                    let k = if de_b { *j } else { *i };
                    f.get(k).map(normal).unwrap_or_default()
                };
                comunes.iter().map(en).collect()
            })
            .collect();
        suyas.sort();
        suyas
    };
    let (a, b) = (filas(del_libro, false), filas(suelta, true));
    let sobra = b.iter().find(|fila| a.binary_search(fila).is_err());
    let falta = a.iter().find(|fila| b.binary_search(fila).is_err());
    match (sobra, falta) {
        (None, None) if a.len() == b.len() => Ok(()),
        (Some(fila), _) => Err(format!(
            "la tabla «{tabla}» del archivo no coincide con la del libro: la fila «{}» no está \
             en el libro ({} filas en el libro y {} en el archivo)",
            fila.join(", "),
            a.len(),
            b.len()
        )),
        (None, Some(fila)) => Err(format!(
            "la tabla «{tabla}» del archivo no coincide con la del libro: le falta la fila «{}» \
             ({} filas en el libro y {} en el archivo)",
            fila.join(", "),
            a.len(),
            b.len()
        )),
        (None, None) => Err(format!(
            "la tabla «{tabla}» del archivo no coincide con la del libro: {} filas en el libro y \
             {} en el archivo",
            a.len(),
            b.len()
        )),
    }
}

/// Añade al libro las tablas sueltas y devuelve cuáles son. La que ya está en el libro se
/// compara con él: si dicen lo mismo vale la del libro, y si no, es un error.
pub(super) fn anadir(libro: &mut Libro, s: &TablasSueltas) -> Resultado<Vec<&'static str>> {
    let mut puestas = Vec::new();
    for ruta in &s.rutas {
        let Some(tabla) = tabla_suelta_de(ruta) else {
            return Err(falla(
                ruta,
                format!(
                    "no lleva en su nombre ninguna de las tablas de geometría que pueden venir \
                     sueltas ({}); las de fuerzas y resultados van en el libro, con sus unidades",
                    ADMITIDAS.join(", ")
                ),
            ));
        };
        if puestas.contains(&tabla) {
            let causa = format!("la tabla «{tabla}» está dos veces entre las tablas sueltas");
            return Err(falla(ruta, causa));
        }
        let hoja = hoja_de(ruta, tabla, s.unidad_de_longitud.trim())?;
        let comparada = {
            let mut del_libro = libro.hojas();
            let ya = del_libro.find(|(_, h)| titulo_de(h).as_deref() == Some(tabla));
            ya.map(|(_, otra)| comparar(tabla, otra, &hoja))
        };
        match comparada {
            Some(resultado) => resultado.map_err(|causa| falla(ruta, causa))?,
            None => libro.insertar(format!("suelta: {tabla}"), hoja),
        }
        puestas.push(tabla);
    }
    Ok(puestas)
}

/// Comprueba que las tablas sueltas y el libro son del mismo modelo: todo nudo que nombra un
/// paño o una barra tiene que estar en «Point Object Connectivity». Si los nudos son los
/// sueltos, se comprueban todas las tablas que los nombran.
pub(super) fn del_mismo_modelo(s: &Sismica, sueltas: &[&'static str]) -> Resultado<()> {
    if sueltas.is_empty() || s.puntos.is_empty() {
        return Ok(());
    }
    let de_barras = |barras: &[super::Barra]| {
        let extremos = barras.iter().flat_map(|b| [b.i.clone(), b.j.clone()]);
        extremos.collect::<Vec<String>>()
    };
    let de_losas = s
        .losas
        .iter()
        .flatten()
        .flat_map(|l| l.puntos.iter().cloned());
    let nombrados = [
        (LOSAS, de_losas.collect()),
        (COLUMNAS, de_barras(&s.columnas)),
        (VIGAS, de_barras(&s.vigas)),
        (RIOSTRAS, de_barras(&s.riostras)),
    ];
    for (tabla, nudos) in nombrados {
        if !sueltas.contains(&tabla) && !sueltas.contains(&PUNTOS) {
            continue;
        }
        let mut ajenos: Vec<&String> = nudos
            .iter()
            .filter(|n| !s.puntos.contains_key(*n))
            .collect();
        ajenos.sort();
        ajenos.dedup();
        if let Some(primero) = ajenos.first() {
            return Err(ErrorNucleo::Entrada(format!(
                "la tabla «{tabla}» nombra {} nudo(s) que no están en «{PUNTOS}», por ejemplo \
                 «{primero}»: las tablas sueltas y el libro no son del mismo modelo",
                ajenos.len()
            )));
        }
    }
    Ok(())
}
