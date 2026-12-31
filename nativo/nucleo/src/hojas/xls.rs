//! Los `.xls`, con `calamine`, entregados como los entrega `xlrd`: hojas rectangulares, todos
//! los números decimales, los lógicos como 1 o 0 y las fechas como su número de serie.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use calamine::{Data, Range, Reader, SheetType, Xls, XlsError};

use super::celda::{Celda, Hoja};
use super::xls_integridad::comprobar;
use super::Libro;

fn convertir(dato: &Data) -> Result<Celda, String> {
    let decimal = |x: f64| {
        x.is_finite()
            .then_some(Celda::Real(x))
            .ok_or_else(|| "la hoja trae un número no finito".to_owned())
    };
    Ok(match dato {
        Data::Int(i) => Celda::Real(*i as f64),
        Data::Float(x) => decimal(*x)?,
        Data::DateTime(f) => decimal(f.as_f64())?,
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => Celda::Texto(s.clone()),
        Data::Bool(b) => Celda::Entero(i64::from(*b)),
        Data::Error(_) | Data::Empty => Celda::Vacia,
    })
}

fn hoja_de(rango: &Range<Data>) -> Result<Hoja, String> {
    let Some((ultima_fila, ultima_columna)) = rango.end() else {
        return Ok(Hoja::new());
    };
    (0..=ultima_fila)
        .map(|f| {
            (0..=ultima_columna)
                .map(|c| rango.get_value((f, c)).map_or(Ok(Celda::Vacia), convertir))
                .collect()
        })
        .collect()
}

fn leer_libro(ruta: &Path) -> Result<Libro, String> {
    comprobar(ruta)?;
    let mut xls: Xls<_> = calamine::open_workbook(ruta)
        .map_err(|e: XlsError| format!("no es un libro de Excel válido: {e}"))?;
    let nombres: Vec<String> = xls
        .sheets_metadata()
        .iter()
        .filter(|h| h.typ == SheetType::WorkSheet)
        .map(|h| h.name.clone())
        .collect();
    let mut libro = Libro::default();
    for nombre in nombres {
        if libro.hoja(&nombre).is_some() {
            return Err(format!("el libro tiene dos hojas llamadas «{nombre}»"));
        }
        let rango = xls
            .worksheet_range(&nombre)
            .map_err(|e| format!("hoja «{nombre}»: {e}"))?;
        let hoja = hoja_de(&rango).map_err(|e| format!("hoja «{nombre}»: {e}"))?;
        libro.insertar(nombre, hoja);
    }
    Ok(libro)
}

/// `calamine` puede entrar en pánico con un archivo dañado; aquí sale como un error.
pub(super) fn leer(ruta: &Path) -> Result<Libro, String> {
    catch_unwind(AssertUnwindSafe(|| leer_libro(ruta)))
        .unwrap_or_else(|_| Err("el archivo .xls está dañado".into()))
}
