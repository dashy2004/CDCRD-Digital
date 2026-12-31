//! Ayudas de las pruebas de hojas: hojas escritas como JSON y libros `.xlsx` mínimos.

#[allow(dead_code)]
pub mod libros;

use std::io::Write;
use std::path::PathBuf;

use cdcrd_nucleo::hojas::{Celda, Hoja, Libro};
use serde_json::Value;
use zip::write::SimpleFileOptions;

/// Cada fila es un arreglo; `null` es una celda vacía, `{"error": …}` un error de fórmula, y un
/// entero se distingue de un decimal.
pub fn hoja_de(filas: &Value) -> Hoja {
    let celda = |v: &Value| match v {
        Value::Null => Celda::Vacia,
        Value::Object(o) if o.contains_key("error") => Celda::Error,
        Value::Bool(b) => Celda::Logico(*b),
        Value::Number(n) => match n.as_i64() {
            Some(i) => Celda::Entero(i),
            None => Celda::Real(n.as_f64().unwrap()),
        },
        Value::String(s) => Celda::Texto(s.clone()),
        otro => panic!("celda no admitida en una prueba: {otro}"),
    };
    let fila = |f: &Value| f.as_array().unwrap().iter().map(celda).collect();
    filas.as_array().unwrap().iter().map(fila).collect()
}

#[allow(dead_code)]
pub fn libro_de(hojas: &[(&str, Value)]) -> Libro {
    hojas
        .iter()
        .map(|(nombre, filas)| ((*nombre).to_owned(), hoja_de(filas)))
        .collect()
}

/// Escribe un `.xlsx` con las partes dadas (`(ruta interna, contenido)`).
#[allow(dead_code)]
pub fn escribir_zip(nombre: &str, partes: &[(&str, &str)]) -> PathBuf {
    let carpeta = PathBuf::from(env!("CARGO_TARGET_TMPDIR"));
    let ruta = carpeta.join(format!("{}-{nombre}", std::process::id()));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&ruta).unwrap());
    for (interna, contenido) in partes {
        zip.start_file(*interna, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contenido.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
    ruta
}

/// Libro con una hoja: `filas` es el contenido de `<sheetData>`.
#[allow(dead_code)]
pub fn escribir_xlsx(nombre: &str, filas: &str, compartidas: &str) -> PathBuf {
    const PRINCIPAL: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let tipos = r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/sharedStrings.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml"/></Types>"#;
    let libro = format!(
        r#"<workbook xmlns="{PRINCIPAL}" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="Hoja Uno" sheetId="1" r:id="rId1"/></sheets></workbook>"#
    );
    let relaciones = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;
    let estilos = format!(
        r#"<styleSheet xmlns="{PRINCIPAL}"><numFmts count="1"><numFmt numFmtId="164" formatCode="dd/mm/yyyy"/></numFmts><cellXfs count="3"><xf numFmtId="0"/><xf numFmtId="14"/><xf numFmtId="164"/></cellXfs></styleSheet>"#
    );
    let hoja =
        format!(r#"<worksheet xmlns="{PRINCIPAL}"><sheetData>{filas}</sheetData></worksheet>"#);
    let cadenas = format!(r#"<sst xmlns="{PRINCIPAL}">{compartidas}</sst>"#);
    escribir_zip(
        nombre,
        &[
            ("[Content_Types].xml", tipos),
            ("xl/workbook.xml", &libro),
            ("xl/_rels/workbook.xml.rels", relaciones),
            ("xl/styles.xml", &estilos),
            ("xl/sharedStrings.xml", &cadenas),
            ("xl/worksheets/sheet1.xml", &hoja),
        ],
    )
}
