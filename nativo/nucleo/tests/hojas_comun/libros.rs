//! Libros de cargas inventados, para las pruebas del núcleo y de la ventana.

use std::io::Write;
use std::path::Path;

use cdcrd_nucleo::losas::Nivel;
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;

/// Escribe un `.xlsx` con las hojas dadas, en el mismo formato que admite `hoja_de`.
pub fn escribir_libro(ruta: &Path, hojas: &[(&str, Value)]) {
    const PRINCIPAL: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    const RELACIONES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    let escapar = |s: &str| s.replace('&', "&amp;").replace('<', "&lt;");
    let celda = |r: usize, c: usize, v: &Value| {
        let letra = char::from(b'A' + u8::try_from(c).unwrap());
        match v {
            Value::Null => String::new(),
            // Un error de fórmula, como lo guarda Excel: `{"error": "#DIV/0!"}`.
            Value::Object(o) if o.contains_key("error") => format!(
                r#"<c r="{letra}{r}" t="e"><v>{}</v></c>"#,
                escapar(o["error"].as_str().unwrap())
            ),
            Value::String(s) => format!(
                r#"<c r="{letra}{r}" t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                escapar(s)
            ),
            otro => format!(r#"<c r="{letra}{r}"><v>{otro}</v></c>"#),
        }
    };
    let fila = |(i, f): (usize, &Value)| {
        let celdas = f.as_array().unwrap().iter().enumerate();
        let celdas: String = celdas.map(|(c, v)| celda(i + 1, c, v)).collect();
        format!(r#"<row r="{0}">{celdas}</row>"#, i + 1)
    };
    let numeradas = || hojas.iter().enumerate().map(|(i, h)| (i + 1, h));
    let lista: String = numeradas()
        .map(|(i, (nombre, _))| {
            let nombre = escapar(nombre);
            format!(r#"<sheet name="{nombre}" sheetId="{i}" r:id="rId{i}"/>"#)
        })
        .collect();
    let relaciones: String = numeradas()
        .map(|(i, _)| {
            format!(r#"<Relationship Id="rId{i}" Type="{RELACIONES}/worksheet" Target="worksheets/sheet{i}.xml"/>"#)
        })
        .collect();
    let mut partes = vec![
        (
            "[Content_Types].xml".to_owned(),
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/></Types>"#
                .to_owned(),
        ),
        (
            "xl/workbook.xml".to_owned(),
            format!(
                r#"<workbook xmlns="{PRINCIPAL}" xmlns:r="{RELACIONES}"><sheets>{lista}</sheets></workbook>"#
            ),
        ),
        (
            "xl/_rels/workbook.xml.rels".to_owned(),
            format!(
                r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{relaciones}</Relationships>"#
            ),
        ),
    ];
    partes.extend(numeradas().map(|(i, (_, filas))| {
        let filas: String = filas
            .as_array()
            .unwrap()
            .iter()
            .enumerate()
            .map(fila)
            .collect();
        (
            format!("xl/worksheets/sheet{i}.xml"),
            format!(r#"<worksheet xmlns="{PRINCIPAL}"><sheetData>{filas}</sheetData></worksheet>"#),
        )
    }));
    let mut zip = zip::ZipWriter::new(std::fs::File::create(ruta).unwrap());
    for (interna, contenido) in partes {
        zip.start_file(interna, SimpleFileOptions::default())
            .unwrap();
        zip.write_all(contenido.as_bytes()).unwrap();
    }
    zip.finish().unwrap();
}

/// La hoja «Cargas» de un libro inventado: entrepiso y techo.
pub fn hoja_de_sobrecarga() -> Value {
    json!([
        [null, "Proyecto:", "Edificio de ejemplo"],
        [null, "Fecha:", "01/02/2026"],
        [null, "Cuantificación de Sobre Carga"],
        [null, "ENTREPISO"],
        [null, "Losa de 12", 0.12, 2.4, 0.288, 0.469],
        [null, "Losa de 15", 0.15, 2.4, 0.36, 0.541],
        [null, "Pesos Propios"],
        [null, "Mosaicos", 0.03, 2.3, 0.069],
        [null, "Carga Viva"],
        [null, "Oficinas", null, "ql =", 0.25],
        [null, "Descripción", "qd", "ql", "qu"],
        [null, "Interior (h=0.12)", 0.469, 0.25, 0.9628],
        [],
        [null, "Cuantificación de Sobre Carga"],
        [null, "TECHO PLANO"],
        [null, "Losa de 12.5", 0.125, 2.4, 0.3, 0.484],
        [null, "Losa de 15", 0.15, 2.4, 0.36, 0.544],
        [null, "Pesos Propios"],
        [null, "Fino", 0.08, 1.8, 0.144],
        [null, "Carga Viva"],
        [null, "Techo", null, "ql =", 0.1],
        [null, "Descripción", "qd", "ql", "qu"],
        [null, "Techo (h=0.15)", 0.544, 0.1, 0.8128]
    ])
}

/// Hojas «Espesor …» y «Carga …» que coinciden con las losas dadas: `(id, Lx, Ly, h, qu)`.
pub fn hojas_del_nivel(losas: &[(u32, f64, f64, f64, f64)]) -> (Value, Value) {
    let cuenta = json!(["Cant. de Losas:", losas.len()]);
    let espesor = losas
        .iter()
        .map(|(id, lx, ly, h, _)| json!([id, lx, ly, "2D", 10, lx, h - 0.02, "Usar h =", h]));
    let carga = losas.iter().map(|(id, lx, ly, h, qu)| {
        json!([
            id,
            lx,
            ly,
            h,
            lx * ly,
            1.5,
            0.12,
            (qu - 0.4) / 1.2,
            0.25,
            qu
        ])
    });
    let titulos_e = json!(["LOSA", "Lx", "Ly", "Cond.", "K", "Ln", "h [cm]"]);
    let titulos_c = json!([
        "LOSA",
        "Lx (m)",
        "Ly (m)",
        "Espesor (m)",
        "Area (m2)",
        "Q mamp (Ton)",
        "Qmap (Ton/m2)",
        "Q muerta (Ton/m2)",
        "Q viva (Ton/m2)",
        "Q ultima (Ton/m2)"
    ]);
    (
        [cuenta.clone(), titulos_e]
            .into_iter()
            .chain(espesor)
            .collect(),
        [cuenta, titulos_c].into_iter().chain(carga).collect(),
    )
}

/// Libro con las losas de un nivel, tal como las da su listado.
pub fn libro_del_nivel(ruta: &Path, nivel: &str, listado: &Nivel) {
    let (espesor, carga) = (format!("Espesor {nivel}"), format!("Carga {nivel}"));
    libro_con_hojas(ruta, &espesor, &carga, listado);
}

/// El mismo libro, con los nombres de hoja dados.
pub fn libro_con_hojas(ruta: &Path, de_espesor: &str, de_carga: &str, listado: &Nivel) {
    let n = |s: &str| s.parse::<f64>().unwrap();
    let losas: Vec<_> = listado
        .mom
        .iter()
        .map(|(id, m)| (*id, n(&m.lx), n(&m.ly), n(&m.h_cm) / 100.0, n(&m.q)))
        .collect();
    let (espesor, carga) = hojas_del_nivel(&losas);
    escribir_libro(
        ruta,
        &[
            ("Cargas", hoja_de_sobrecarga()),
            (de_espesor, espesor),
            (de_carga, carga),
        ],
    );
}
