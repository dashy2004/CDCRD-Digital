//! Comprueba un `.xls` antes de entregarlo a `calamine`: que esté completo, porque `calamine`
//! devuelve sin avisar lo que alcanza a leer de un archivo cortado, y que no pida más memoria
//! de la que un libro de estos puede necesitar.

use std::fs::File;
use std::io::{Read, Seek};
use std::path::Path;

use super::limites::{Presupuesto, HOJAS};
use super::xls_sst::longitudes;

const BOF: u16 = 0x0809;
const EOF: u16 = 0x000A;
const HOJA: u16 = 0x0085; // BOUNDSHEET
const CADENAS: u16 = 0x00FC; // SST
const CELDA_CON_CADENA: u16 = 0x00FD; // LABELSST
const CONTINUACION: u16 = 0x003C;
const NUMERO: u16 = 0x0203;
const RK: u16 = 0x027E;
const VARIOS_RK: u16 = 0x00BD; // MULRK
const ETIQUETA: u16 = 0x0204;
const ETIQUETA_CON_FORMATO: u16 = 0x00D6; // RSTRING
const LOGICO: u16 = 0x0205; // BOOLERR
const FORMULA: u16 = 0x0006;
const FORMULA_COMPARTIDA: u16 = 0x04BC; // SHRFMLA
const FORMULA_MATRICIAL: u16 = 0x0221; // ARRAY
/// Fórmulas por el tamaño de la mayor compartida: lo que `calamine` llegaría a reconstruir.
const FORMULAS_MAXIMAS: usize = 256 * 1024 * 1024;
const FLUJO_MAXIMO: u64 = 128 * 1024 * 1024;
const CABECERA: usize = 512;
/// Donde empieza la lista de sectores dentro de la cabecera.
const TABLA_EN_CABECERA: usize = 76;
/// Desde este valor, las marcas de fin de cadena y de sector libre.
const FIN_DE_CADENA: u32 = 0xFFFF_FFFE;
const INCOMPLETO: &str = "el archivo .xls está dañado o incompleto";

/// El registro que empieza en `inicio`: su tipo, sus datos y dónde empieza el siguiente.
fn registro(flujo: &[u8], inicio: usize) -> Option<(u16, &[u8], usize)> {
    let cabecera = flujo.get(inicio..inicio.checked_add(4)?)?;
    let tipo = u16::from_le_bytes([cabecera[0], cabecera[1]]);
    let largo = usize::from(u16::from_le_bytes([cabecera[2], cabecera[3]]));
    let datos = flujo.get(inicio + 4..inicio + 4 + largo)?;
    Some((tipo, datos, inicio + 4 + largo))
}

fn u16_en(datos: &[u8], lugar: usize) -> Option<usize> {
    let bytes = datos.get(lugar..lugar + 2)?.try_into().ok()?;
    Some(usize::from(u16::from_le_bytes(bytes)))
}

fn u32_en(datos: &[u8], lugar: usize) -> Option<usize> {
    let bytes = datos.get(lugar..lugar + 4)?.try_into().ok()?;
    usize::try_from(u32::from_le_bytes(bytes)).ok()
}

/// Recorre una parte del libro desde su `BOF` hasta el `EOF` que la cierra, entregando cada
/// registro; las partes anidadas (gráficos) van dentro. Devuelve dónde termina.
fn parte<'a>(flujo: &'a [u8], inicio: usize, mut ver: impl FnMut(u16, &'a [u8])) -> Option<usize> {
    let (tipo, _, mut lugar) = registro(flujo, inicio)?;
    if tipo != BOF {
        return None;
    }
    let mut abiertas = 1usize;
    while abiertas > 0 {
        let (tipo, datos, siguiente) = registro(flujo, lugar)?;
        match tipo {
            BOF => abiertas += 1,
            EOF => abiertas -= 1,
            _ => ver(tipo, datos),
        }
        lugar = siguiente;
    }
    Some(lugar)
}

/// Lo que hace falta de la parte global del libro.
#[derive(Default)]
struct Global<'a> {
    /// Dónde empieza cada hoja.
    hojas: Vec<Option<usize>>,
    /// El registro de textos compartidos y sus continuaciones.
    textos: Vec<&'a [u8]>,
}

fn global(flujo: &[u8]) -> Option<Global<'_>> {
    let mut g = Global::default();
    let mut en_textos = false;
    parte(flujo, 0, |tipo, datos| {
        match tipo {
            HOJA => g.hojas.push(u32_en(datos, 0)),
            CADENAS => g.textos = vec![datos],
            CONTINUACION if en_textos => g.textos.push(datos),
            _ => {}
        }
        en_textos = tipo == CADENAS || (tipo == CONTINUACION && en_textos);
    })?;
    Some(g)
}

/// Lo que se va contando en una hoja, para que `calamine` no gaste de más.
#[derive(Default)]
struct Hoja {
    /// Filas y columnas del rectángulo que ocupan sus celdas.
    filas: usize,
    columnas: usize,
    texto: usize,
    formulas: usize,
    formula_compartida: usize,
    huerfana: bool,
}

impl Hoja {
    fn ver(&mut self, tipo: u16, datos: &[u8], largos: &[usize]) {
        match tipo {
            CELDA_CON_CADENA => match u32_en(datos, 6).and_then(|i| largos.get(i)) {
                Some(largo) => self.texto = self.texto.saturating_add(*largo),
                None => self.huerfana = true,
            },
            ETIQUETA | ETIQUETA_CON_FORMATO => self.texto = self.texto.saturating_add(datos.len()),
            FORMULA => self.formulas += 1,
            FORMULA_COMPARTIDA | FORMULA_MATRICIAL => {
                self.formula_compartida = self.formula_compartida.max(datos.len());
            }
            _ => {}
        }
        if matches!(
            tipo,
            NUMERO
                | RK
                | VARIOS_RK
                | ETIQUETA
                | ETIQUETA_CON_FORMATO
                | LOGICO
                | FORMULA
                | CELDA_CON_CADENA
        ) {
            let columna = if tipo == VARIOS_RK {
                datos.len().checked_sub(2).and_then(|i| u16_en(datos, i))
            } else {
                u16_en(datos, 2)
            };
            if let (Some(fila), Some(columna)) = (u16_en(datos, 0), columna) {
                self.filas = self.filas.max(fila + 1);
                self.columnas = self.columnas.max(columna + 1);
            }
        }
    }
}

fn revisar(flujo: &[u8]) -> Result<(), String> {
    let danado = || INCOMPLETO.to_owned();
    let g = global(flujo).ok_or_else(danado)?;
    if g.hojas.len() > HOJAS {
        return Err("el libro trae demasiadas hojas".into());
    }
    let largos = if g.textos.is_empty() {
        Vec::new()
    } else {
        longitudes(&g.textos).ok_or_else(danado)?
    };
    let mut inicios = g
        .hojas
        .into_iter()
        .collect::<Option<Vec<_>>>()
        .ok_or_else(danado)?;
    inicios.sort_unstable();
    let mut presupuesto = Presupuesto::default();
    let mut hasta = 0;
    for inicio in inicios {
        // Cada hoja ocupa su propio tramo: así ningún registro se recorre dos veces.
        if inicio < hasta {
            return Err(danado());
        }
        let mut hoja = Hoja::default();
        hasta = parte(flujo, inicio, |tipo, datos| hoja.ver(tipo, datos, &largos))
            .ok_or_else(danado)?;
        if hoja.huerfana {
            return Err(danado());
        }
        if hoja.formulas.saturating_mul(hoja.formula_compartida) > FORMULAS_MAXIMAS {
            return Err("el libro trae demasiadas fórmulas".into());
        }
        presupuesto.celdas(hoja.filas * hoja.columnas)?;
        presupuesto.texto(hoja.texto)?;
    }
    Ok(())
}

/// La cabecera lista los primeros sectores de la tabla de asignación: cada entrada es un
/// sector del archivo o está libre. `cfb` no mira las que sobran; `xlrd`, sí.
fn cabecera_sana(cabecera: &[u8; CABECERA], largo: u64) -> bool {
    let potencia = u16::from_le_bytes([cabecera[30], cabecera[31]]);
    if !(potencia == 9 || potencia == 12) {
        return false;
    }
    let sectores = largo.div_ceil(1 << potencia).saturating_sub(1);
    let (entradas, _) = cabecera[TABLA_EN_CABECERA..].as_chunks::<4>();
    entradas.iter().all(|e| {
        let sector = u32::from_le_bytes(*e);
        sector >= FIN_DE_CADENA || u64::from(sector) < sectores
    })
}

pub(super) fn comprobar(ruta: &Path) -> Result<(), String> {
    let mut archivo = File::open(ruta).map_err(|e| e.to_string())?;
    let mut cabecera = [0; CABECERA];
    let largo = archivo.metadata().map_err(|e| e.to_string())?.len();
    archivo
        .read_exact(&mut cabecera)
        .and_then(|()| archivo.rewind())
        .map_err(|e| format!("no es un libro de Excel válido: {e}"))?;
    if !cabecera_sana(&cabecera, largo) {
        return Err(INCOMPLETO.into());
    }
    let mut contenedor = cfb::CompoundFile::open_strict(archivo)
        .map_err(|e| format!("no es un libro de Excel válido: {e}"))?;
    let nombre = ["Workbook", "Book"]
        .into_iter()
        .find(|n| contenedor.is_stream(n))
        .ok_or("no es un libro de Excel válido: le falta el flujo Workbook")?;
    let mut flujo = Vec::new();
    contenedor
        .open_stream(nombre)
        .and_then(|s| s.take(FLUJO_MAXIMO + 1).read_to_end(&mut flujo))
        .map_err(|e| format!("{INCOMPLETO}: {e}"))?;
    if flujo.len() as u64 > FLUJO_MAXIMO {
        return Err("el libro es demasiado grande".into());
    }
    revisar(&flujo)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn r(tipo: u16, datos: &[u8]) -> Vec<u8> {
        let mut v = tipo.to_le_bytes().to_vec();
        v.extend((datos.len() as u16).to_le_bytes());
        v.extend(datos);
        v
    }

    /// Un libro de una hoja con una celda que usa la cadena `indice`.
    fn libro(indice: u32) -> Vec<u8> {
        let globales = |lugar: u32| {
            let mut sst = 1u32.to_le_bytes().to_vec();
            sst.extend(1u32.to_le_bytes());
            sst.extend([1, 0, 0, b'a']);
            [
                r(BOF, &[]),
                r(HOJA, &lugar.to_le_bytes()),
                r(CADENAS, &sst),
                r(EOF, &[]),
            ]
            .concat()
        };
        let lugar = globales(0).len() as u32;
        let mut celda = vec![0; 6];
        celda.extend(indice.to_le_bytes());
        let hoja = [r(BOF, &[]), r(CELDA_CON_CADENA, &celda), r(EOF, &[])].concat();
        [globales(lugar), hoja].concat()
    }

    #[test]
    fn acepta_un_libro_completo_y_rechaza_uno_cortado() {
        let bueno = libro(0);
        assert!(revisar(&bueno).is_ok());
        for corte in [3, bueno.len() - 1, bueno.len() - 4] {
            assert!(revisar(&bueno[..corte]).is_err(), "corte en {corte}");
        }
        assert!(revisar(&libro(5)).is_err());
    }

    #[test]
    fn rechaza_una_cabecera_con_sectores_que_no_existen() {
        let mut cabecera = [0xFF; CABECERA];
        cabecera[30..32].copy_from_slice(&9u16.to_le_bytes());
        cabecera[TABLA_EN_CABECERA..TABLA_EN_CABECERA + 4].copy_from_slice(&0u32.to_le_bytes());
        assert!(cabecera_sana(&cabecera, 1024));
        cabecera[200..204].copy_from_slice(&7u32.to_le_bytes());
        assert!(!cabecera_sana(&cabecera, 1024));
        assert!(cabecera_sana(&cabecera, 9 * 512));
    }
}
