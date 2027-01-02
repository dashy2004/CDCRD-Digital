//! La tabla «Joint Displacements» en un archivo `.csv` o `.csv.gz`, con los encabezados de ETABS
//! en la primera fila y sin fila de unidades: la unidad la declara el proyecto.
//!
//! Se lee fila a fila: un caso modal de un edificio grande tiene cientos de miles, y de cada
//! una solo quedan dos números.

use std::fs::File;
use std::io::{BufRead, BufReader, Read};
use std::path::Path;

use flate2::read::MultiGzDecoder;

use crate::etabs::unidades::{factor, Magnitud};
use crate::{ErrorNucleo, Resultado};

use super::hoja::llano;
use super::movimientos::{Fila, Movimientos};

/// Bytes de una fila por encima de los cuales el archivo no es la tabla que se espera.
const TOPE_DE_FILA: usize = 64 * 1024;

fn falla(ruta: &Path, causa: impl std::fmt::Display) -> ErrorNucleo {
    ErrorNucleo::Formato {
        ruta: ruta.display().to_string(),
        causa: causa.to_string(),
    }
}

/// Parte una fila de CSV por las comas, respetando las comillas dobles.
pub(super) fn campos(fila: &str) -> Vec<String> {
    let mut campos = vec![String::new()];
    let mut entre_comillas = false;
    let mut letras = fila.chars().peekable();
    while let Some(c) = letras.next() {
        let ultimo = campos.len() - 1;
        match c {
            '"' if entre_comillas && letras.peek() == Some(&'"') => {
                campos[ultimo].push('"');
                letras.next();
            }
            '"' => entre_comillas = !entre_comillas,
            ',' if !entre_comillas => campos.push(String::new()),
            _ => campos[ultimo].push(c),
        }
    }
    campos.iter().map(|c| c.trim().to_owned()).collect()
}

/// Dónde está cada columna que se usa.
struct Columnas {
    caso: usize,
    nudo: usize,
    tipo: Option<usize>,
    numero: Option<usize>,
    ux: usize,
    uy: usize,
}

impl Columnas {
    fn de(encabezados: &[String]) -> Result<Self, String> {
        let llanos: Vec<String> = encabezados.iter().map(|e| llano(e)).collect();
        let opcional = |nombre: &str| llanos.iter().position(|e| *e == llano(nombre));
        let exigida =
            |nombre: &str| opcional(nombre).ok_or_else(|| format!("no trae la columna «{nombre}»"));
        Ok(Self {
            caso: exigida("OutputCase")?,
            nudo: exigida("UniqueName")?,
            tipo: opcional("StepType"),
            numero: opcional("StepNumber"),
            ux: exigida("Ux")?,
            uy: exigida("Uy")?,
        })
    }
}

/// Añade a `m` los desplazamientos de los casos que interesan.
pub(super) fn leer(
    ruta: &Path,
    unidad: &str,
    interesa: &dyn Fn(&str) -> bool,
    m: &mut Movimientos,
) -> Resultado<()> {
    let a_metros = factor(unidad, Magnitud::Longitud).map_err(|_| {
        falla(
            ruta,
            format!("«{unidad}», la unidad declarada en «desplazamientos», no es de longitud"),
        )
    })?;
    let archivo = File::open(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    let comprimido = ruta
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("gz"));
    let fuente: Box<dyn Read> = if comprimido {
        Box::new(MultiGzDecoder::new(archivo))
    } else {
        Box::new(archivo)
    };
    let mut lector = BufReader::new(fuente);
    let mut linea = String::new();
    let mut columnas: Option<Columnas> = None;
    let mut numero_de_fila = 0_usize;
    loop {
        linea.clear();
        let leidos = (&mut lector)
            .take(TOPE_DE_FILA as u64 + 1)
            .read_line(&mut linea)
            .map_err(|e| falla(ruta, format!("no se pudo leer: {e}")))?;
        if leidos == 0 {
            break;
        }
        if leidos > TOPE_DE_FILA {
            return Err(falla(
                ruta,
                "trae una fila demasiado larga para ser la tabla",
            ));
        }
        numero_de_fila += 1;
        let texto = linea
            .trim_start_matches('\u{FEFF}')
            .trim_end_matches(['\r', '\n']);
        if texto.trim().is_empty() {
            continue;
        }
        let fila = campos(texto);
        let Some(c) = &columnas else {
            columnas = Some(Columnas::de(&fila).map_err(|causa| falla(ruta, causa))?);
            continue;
        };
        let en = |posicion: usize| fila.get(posicion).map_or("", String::as_str);
        if !interesa(en(c.caso)) {
            continue;
        }
        let en_fila = |causa: String| falla(ruta, format!("fila {numero_de_fila}: {causa}"));
        let numero = |posicion: usize, que: &str| -> Resultado<f64> {
            let valor: f64 = en(posicion)
                .parse()
                .map_err(|_| en_fila(format!("«{}» no es un número en «{que}»", en(posicion))))?;
            if !valor.is_finite() {
                return Err(en_fila(format!("«{que}» no es un número finito")));
            }
            Ok(valor)
        };
        let anotada = m.anotar(&Fila {
            caso: en(c.caso),
            nudo: en(c.nudo),
            tipo_de_paso: c.tipo.map_or("", en),
            numero_de_paso: match c.numero.filter(|p| !en(*p).is_empty()) {
                Some(posicion) => Some(numero(posicion, "StepNumber")?),
                None => None,
            },
            u: [
                a_metros.aplicar(numero(c.ux, "Ux")?),
                a_metros.aplicar(numero(c.uy, "Uy")?),
            ],
        });
        anotada.map_err(en_fila)?;
    }
    if columnas.is_none() {
        return Err(falla(ruta, "está vacío"));
    }
    m.cerrar().map_err(|causa| falla(ruta, causa))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn una_fila_se_parte_por_las_comas_que_no_estan_entre_comillas() {
        assert_eq!(campos("N2,7,\"a, b\",1.5"), ["N2", "7", "a, b", "1.5"]);
        assert_eq!(campos("\"di \"\"no\"\"\",,x"), ["di \"no\"", "", "x"]);
    }
}
