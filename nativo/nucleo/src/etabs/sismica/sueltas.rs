//! Tablas de ETABS que vienen fuera del libro, cada una en un `.csv` o `.csv.gz` con el nombre
//! de la tabla: «Floor Object Connectivity.csv».
//!
//! Solo las de geometría, que no llevan más unidad que la de longitud de las coordenadas: un
//! CSV no trae la fila de unidades, y esa la declara el proyecto. Las de fuerzas y resultados
//! van en el libro. Una tabla que está en el libro y suelta tiene que decir lo mismo en los dos
//! sitios, y todas tienen que ser del mismo modelo: un paño o una barra que nombre un nudo que
//! no está es un error, no un dato que se pierde (`sueltas_modelo`). Entre el libro y el archivo
//! las coordenadas de un nudo pueden diferir hasta 2 mm, con aviso.

use std::collections::HashMap;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};

use flate2::read::MultiGzDecoder;

use crate::etabs::unidades::{factor, Magnitud};
use crate::hojas::{Celda, Hoja, Libro};
use crate::{ErrorNucleo, Resultado};

use super::archivos::campos;
use super::hoja::{como_texto, llano, titulo_de, DATOS, ENCABEZADOS, UNIDADES};
use super::{AREAS, COLUMNAS, DIAFRAGMAS, LOSAS, PUNTOS, RIOSTRAS, SECCIONES, VIGAS};

/// Las tablas que pueden venir sueltas.
const ADMITIDAS: [&str; 8] = [
    PUNTOS, COLUMNAS, VIGAS, RIOSTRAS, LOSAS, SECCIONES, AREAS, DIAFRAGMAS,
];
/// Columnas que llevan la unidad de longitud declarada.
const COORDENADAS: [&str; 3] = ["x", "y", "z"];
/// Las que además llevan esa unidad sin ser coordenadas.
const LARGOS: [&str; 1] = ["length"];
/// Diferencia, en mm, hasta la que un nudo del archivo es el del libro.
const MISMO_NUDO_MM: f64 = 2.0;
/// Columnas que no dicen nada del modelo: el identificador del archivo y la etiqueta que ETABS
/// pone a cada nudo, que en los nudos automáticos cambia de una exportación a otra.
const SIN_COMPARAR: [&str; 2] = ["guid", "pointbay"];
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
        let suyo = llano(e);
        let es_coordenada = COORDENADAS.contains(&suyo.as_str()) || LARGOS.contains(&suyo.as_str());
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
fn comparar(tabla: &str, del_libro: &Hoja, suelta: &Hoja) -> Result<Option<String>, String> {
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
    if a != b {
        // Los mismos nudos con las coordenadas apenas distintas son el mismo modelo.
        if let Some(por_nudos) = comparar_nudos(tabla, del_libro, suelta, &del_a, &comunes) {
            return por_nudos;
        }
    }
    let sobra = b.iter().find(|fila| a.binary_search(fila).is_err());
    let falta = a.iter().find(|fila| b.binary_search(fila).is_err());
    match (sobra, falta) {
        (None, None) if a.len() == b.len() => Ok(None),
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

/// Un número de milímetros sin ceros de más.
fn en_mm(x: f64) -> String {
    let texto = format!("{x:.1}");
    texto.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Compara nudo a nudo una tabla con coordenadas: lo demás tiene que ser igual y las
/// coordenadas pueden diferir hasta `MISMO_NUDO_MM`. `None` si la tabla no es de nudos o no
/// se pueden casar por su nombre: entonces vale la comparación fila a fila.
fn comparar_nudos(
    tabla: &str,
    del_libro: &Hoja,
    suelta: &Hoja,
    encabezados: &[String],
    comunes: &[(usize, usize)],
) -> Option<Result<Option<String>, String>> {
    let es = |i: usize, nombres: &[&str]| nombres.contains(&encabezados[i].as_str());
    let (clave, _) = *comunes.iter().find(|(i, _)| es(*i, &["uniquename"]))?;
    let de_coordenadas: Vec<&(usize, usize)> = comunes
        .iter()
        .filter(|(i, _)| es(*i, &COORDENADAS))
        .collect();
    let (primera, _) = **de_coordenadas.first()?;
    let unidad = fila_de(del_libro, UNIDADES).get(primera).map(como_texto)?;
    let a_metros = factor(&unidad, Magnitud::Longitud).ok()?;
    // De cada nudo: lo que no es coordenada, ya normal, y sus coordenadas.
    let nudos = |hoja: &Hoja, de_b: bool| {
        let mut suyos: HashMap<String, (Vec<String>, Vec<f64>)> = HashMap::new();
        for f in hoja.iter().skip(DATOS) {
            let en = |(i, j): &(usize, usize)| f.get(if de_b { *j } else { *i });
            let nombre = en(&(clave, comunes.iter().find(|c| c.0 == clave)?.1))
                .map(como_texto)
                .unwrap_or_default();
            if nombre.is_empty() {
                continue;
            }
            let otras = comunes.iter().filter(|c| !es(c.0, &COORDENADAS));
            let coordenadas = de_coordenadas
                .iter()
                .map(|c| como_texto(en(c)?).parse::<f64>().ok());
            let coordenadas: Option<Vec<f64>> = coordenadas.collect();
            let otras = otras
                .map(|c| en(c).map(normal).unwrap_or_default())
                .collect();
            suyos.insert(nombre, (otras, coordenadas?));
        }
        Some(suyos)
    };
    let (a, b) = (nudos(del_libro, false)?, nudos(suelta, true)?);
    if a.len() != b.len() {
        return None;
    }
    let (mut distintos, mut mayor): (usize, Option<(f64, &String)>) = (0, None);
    for (nombre, (otras, coordenadas)) in &b {
        let (del_libro, suyas) = a.get(nombre)?;
        if del_libro != otras {
            return None;
        }
        let pares = coordenadas.iter().zip(suyas);
        let aparte = pares
            .map(|(x, y)| a_metros.aplicar((x - y).abs()) * 1000.0)
            .fold(0.0, f64::max);
        if aparte > 1e-6 {
            distintos += 1;
            if mayor.is_none_or(|(m, _)| aparte > m) {
                mayor = Some((aparte, nombre));
            }
        }
    }
    let (aparte, nombre) = mayor?;
    Some(if aparte <= MISMO_NUDO_MM + 1e-9 {
        Ok(Some(format!(
            "La tabla «{tabla}» del archivo y la del libro difieren en las coordenadas de \
             {distintos} nudo(s), hasta {} mm en «{nombre}»: entra en la tolerancia de \
             {MISMO_NUDO_MM} mm y rigen las del libro.",
            en_mm(aparte)
        )))
    } else {
        Err(format!(
            "la tabla «{tabla}» del archivo no coincide con la del libro: el nudo «{nombre}» \
             está a {} mm de donde lo pone el libro, y se admiten hasta {MISMO_NUDO_MM} mm \
             ({distintos} nudos con coordenadas distintas)",
            en_mm(aparte)
        ))
    })
}

/// Añade al libro las tablas sueltas y devuelve cuáles son. La que ya está en el libro se
/// compara con él: si dicen lo mismo vale la del libro, y si no, es un error.
pub(super) fn anadir(
    libro: &mut Libro,
    s: &TablasSueltas,
) -> Resultado<(Vec<&'static str>, Vec<String>)> {
    let mut puestas = Vec::new();
    let mut avisos = Vec::new();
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
            Some(resultado) => avisos.extend(resultado.map_err(|causa| falla(ruta, causa))?),
            None => libro.insertar(format!("suelta: {tabla}"), hoja),
        }
        puestas.push(tabla);
    }
    Ok((puestas, avisos))
}
