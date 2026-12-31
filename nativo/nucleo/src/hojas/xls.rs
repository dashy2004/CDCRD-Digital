//! Los `.xls`, con `calamine`: hojas rectangulares y todos los números decimales, como los
//! entrega `xlrd`. Los lógicos, las fechas y los errores de fórmula llevan su tipo, como en el
//! `.xlsx`: `xlrd` los daría como 1 o 0, como número de serie y como celda vacía.

use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::Path;

use calamine::{Data, Range, Reader, SheetType, Xls, XlsError};

use super::celda::{Celda, Hoja};
use super::fecha::Fecha;
use super::xls_integridad::preparar;
use super::Libro;

fn finito(x: f64) -> Result<f64, String> {
    x.is_finite()
        .then_some(x)
        .ok_or_else(|| "la hoja trae un número no finito".to_owned())
}

fn convertir(dato: &Data, desde_1904: bool) -> Result<Celda, String> {
    Ok(match dato {
        Data::Int(i) => Celda::Real(*i as f64),
        Data::Float(x) => Celda::Real(finito(*x)?),
        // Fuera de los años 1 a 9999 queda como celda con error, igual que en el `.xlsx`.
        Data::DateTime(f) => Fecha::desde_serie(finito(f.as_f64())?, desde_1904, f.is_duration())
            .map_or(Celda::Error, Celda::Fecha),
        Data::String(s) | Data::DateTimeIso(s) | Data::DurationIso(s) => Celda::Texto(s.clone()),
        Data::Bool(b) => Celda::Logico(*b),
        Data::Error(_) => Celda::Error,
        Data::Empty => Celda::Vacia,
    })
}

fn hoja_de(rango: &Range<Data>, desde_1904: bool) -> Result<Hoja, String> {
    let Some((ultima_fila, ultima_columna)) = rango.end() else {
        return Ok(Hoja::new());
    };
    let celda = |f, c| match rango.get_value((f, c)) {
        Some(dato) => convertir(dato, desde_1904),
        None => Ok(Celda::Vacia),
    };
    (0..=ultima_fila)
        .map(|f| (0..=ultima_columna).map(|c| celda(f, c)).collect())
        .collect()
}

fn leer_libro(ruta: &Path) -> Result<Libro, String> {
    let mut xls = Xls::new(preparar(ruta)?)
        .map_err(|e: XlsError| format!("no es un libro de Excel válido: {e}"))?;
    let nombres: Vec<String> = xls
        .sheets_metadata()
        .iter()
        .filter(|h| h.typ == SheetType::WorkSheet)
        .map(|h| h.name.clone())
        .collect();
    let desde_1904 = xls.has_1904_epoch();
    let mut libro = Libro::default();
    for nombre in nombres {
        if libro.hoja(&nombre).is_some() {
            return Err(format!("el libro tiene dos hojas llamadas «{nombre}»"));
        }
        let rango = xls
            .worksheet_range(&nombre)
            .map_err(|e| format!("hoja «{nombre}»: {e}"))?;
        let hoja = hoja_de(&rango, desde_1904).map_err(|e| format!("hoja «{nombre}»: {e}"))?;
        libro.insertar(nombre, hoja);
    }
    Ok(libro)
}

/// `calamine` puede entrar en pánico con un archivo dañado; aquí sale como un error.
pub(super) fn leer(ruta: &Path) -> Result<Libro, String> {
    catch_unwind(AssertUnwindSafe(|| leer_libro(ruta)))
        .unwrap_or_else(|_| Err("el archivo .xls está dañado".into()))
}

#[cfg(test)]
mod pruebas {
    use calamine::{CellErrorType, ExcelDateTime, ExcelDateTimeType};

    use super::*;

    fn fecha(serie: f64, tipo: ExcelDateTimeType) -> Data {
        Data::DateTime(ExcelDateTime::new(serie, tipo, false))
    }

    #[test]
    fn los_logicos_las_fechas_y_los_errores_llevan_su_tipo() {
        assert_eq!(convertir(&Data::Bool(true), false), Ok(Celda::Logico(true)));
        assert_eq!(
            convertir(&Data::Bool(false), false),
            Ok(Celda::Logico(false))
        );
        // 45904 es el 4 de septiembre de 2025; en el calendario de 1904, cuatro años y un día más.
        let dia = fecha(45904.0, ExcelDateTimeType::DateTime);
        let Ok(Celda::Fecha(leida)) = convertir(&dia, false) else {
            panic!("una fecha no es un número");
        };
        assert_eq!(leida.corta(), "04/09/2025");
        let Ok(Celda::Fecha(de_1904)) = convertir(&dia, true) else {
            panic!("una fecha no es un número");
        };
        assert_eq!(de_1904.corta(), "05/09/2029");
        let duracion = fecha(1.5, ExcelDateTimeType::TimeDelta);
        let Ok(Celda::Fecha(leida)) = convertir(&duracion, false) else {
            panic!("una duración no es un número");
        };
        assert_eq!(leida.texto(), "1 day, 12:00:00");
        assert_eq!(
            convertir(&Data::Error(CellErrorType::NA), false),
            Ok(Celda::Error)
        );
        assert_eq!(convertir(&Data::Empty, false), Ok(Celda::Vacia));
    }

    #[test]
    fn los_numeros_siguen_siendo_decimales() {
        assert_eq!(convertir(&Data::Int(5), false), Ok(Celda::Real(5.0)));
        assert_eq!(convertir(&Data::Float(2.5), false), Ok(Celda::Real(2.5)));
        assert!(convertir(&Data::Float(f64::INFINITY), false).is_err());
        // Una fecha fuera de rango es una celda con error, no un número.
        let lejana = fecha(1e7, ExcelDateTimeType::DateTime);
        assert_eq!(convertir(&lejana, false), Ok(Celda::Error));
    }
}
