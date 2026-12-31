//! Libros que con pocos bytes pedirían mucha memoria o que se leerían a medias: todos deben
//! terminar en un error claro (o en la misma lectura que el Python), nunca en un pánico.

mod hojas_comun;

use std::path::Path;

use cdcrd_nucleo::hojas::{abrir, cargas_de, Celda};
use hojas_comun::{escribir_xlsx, escribir_zip, hoja_de};
use serde_json::json;

const PRINCIPAL: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const DE_LIBRO: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml";
const RELACIONES: &str = r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="t/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#;

fn error_de(ruta: &Path) -> String {
    abrir(ruta).unwrap_err().to_string()
}

/// La fecha de la única celda, como `dd/mm/aaaa`.
fn fecha_de(ruta: &Path) -> String {
    match &abrir(ruta).unwrap().hoja("Hoja Uno").unwrap()[0][0] {
        Celda::Fecha(f) => f.corta().to_owned(),
        otra => panic!("no es una fecha: {otra:?}"),
    }
}

/// Un libro con los tipos de contenido, las hojas y las propiedades que se pidan.
fn libro_crudo(nombre: &str, tipos: &str, propiedades: &str, hojas: &str) -> std::path::PathBuf {
    let tipos = format!(
        r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">{tipos}</Types>"#
    );
    let libro = format!(
        r#"<workbook xmlns="{PRINCIPAL}" xmlns:r="r">{propiedades}<sheets>{hojas}</sheets></workbook>"#
    );
    let hoja = format!(
        r#"<worksheet xmlns="{PRINCIPAL}"><sheetData><row><c s="1"><v>1</v></c></row></sheetData></worksheet>"#
    );
    // El estilo 1 es el formato de fecha 14.
    let estilos = format!(
        r#"<styleSheet xmlns="{PRINCIPAL}"><cellXfs><xf numFmtId="0"/><xf numFmtId="14"/></cellXfs></styleSheet>"#
    );
    escribir_zip(
        nombre,
        &[
            ("[Content_Types].xml", &tipos),
            ("xl/workbook.xml", &libro),
            ("xl/_rels/workbook.xml.rels", RELACIONES),
            ("xl/styles.xml", &estilos),
            ("xl/worksheets/sheet1.xml", &hoja),
        ],
    )
}

fn declarado() -> String {
    format!(r#"<Override PartName="/xl/workbook.xml" ContentType="{DE_LIBRO}"/>"#)
}

const UNA_HOJA: &str = r#"<sheet name="Hoja Uno" sheetId="1" r:id="rId1"/>"#;

#[test]
fn un_texto_compartido_repetido_no_agota_la_memoria() {
    let compartida = format!("<si><t>{}</t></si>", "x".repeat(1 << 20));
    let celdas = r#"<c t="s"><v>0</v></c>"#.repeat(70);
    let ruta = escribir_xlsx("texto.xlsx", &format!("<row>{celdas}</row>"), &compartida);
    assert!(error_de(&ruta).contains("demasiado texto"));
}

#[test]
fn una_fila_con_demasiados_elementos_da_error() {
    let celdas = "<c/>".repeat(600_000);
    let ruta = escribir_xlsx("nodos.xlsx", &format!("<row>{celdas}</row>"), "");
    assert!(error_de(&ruta).contains("demasiado grande"));
}

#[test]
fn una_fila_muy_lejana_da_error() {
    let lejos = r#"<row r="1048576"><c r="XFD1048576"><v>1</v></c></row>"#;
    let lejos = escribir_xlsx("lejos.xlsx", lejos, "");
    // Una sola celda lejana cabe; muchas filas anchas, no.
    assert!(abrir(&lejos).is_ok());
    let anchas: String = (1..=300)
        .map(|i| format!(r#"<row r="{i}"><c r="XFD{i}"><v>1</v></c></row>"#))
        .collect();
    let ruta = escribir_xlsx("anchas.xlsx", &anchas, "");
    assert!(error_de(&ruta).contains("demasiado grande"));
}

#[test]
fn hojas_repetidas_dan_error() {
    let dos = format!("{UNA_HOJA}{UNA_HOJA}");
    let ruta = libro_crudo("repetidas.xlsx", &declarado(), "", &dos);
    assert!(error_de(&ruta).contains("repite la hoja"));
}

#[test]
fn un_paquete_que_no_declara_su_libro_da_error() {
    let ruta = libro_crudo("sin-tipo.xlsx", "", "", UNA_HOJA);
    assert!(error_de(&ruta).contains("no declara su libro"));
    let por_defecto = format!(r#"<Default Extension="xml" ContentType="{DE_LIBRO}"/>"#);
    let ruta = libro_crudo("por-defecto.xlsx", &por_defecto, "", UNA_HOJA);
    assert_eq!(fecha_de(&ruta), "01/01/1900");
}

#[test]
fn el_calendario_de_1904_se_reconoce_como_en_openpyxl() {
    let casos = [
        ("True", "02/01/1904"),
        ("on", "02/01/1904"),
        ("false", "01/01/1900"),
        ("0", "01/01/1900"),
    ];
    for (valor, esperada) in casos {
        let propiedades = format!(r#"<workbookPr date1904="{valor}"/>"#);
        let nombre = format!("calendario-{valor}.xlsx");
        let ruta = libro_crudo(&nombre, &declarado(), &propiedades, UNA_HOJA);
        assert_eq!(fecha_de(&ruta), esperada, "{valor}");
    }
}

#[test]
fn una_fila_ajena_al_espacio_de_nombres_no_cuenta() {
    let filas = concat!(
        r#"<row r="1"><c><v>1</v></c></row>"#,
        r#"<extLst><row xmlns="otro" r="2"><c><v>2</v></c></row></extLst>"#,
    );
    let ruta = escribir_xlsx("ajena.xlsx", filas, "");
    assert_eq!(abrir(&ruta).unwrap().hoja("Hoja Uno").unwrap().len(), 1);
}

#[test]
fn una_cantidad_de_losas_absurda_da_error() {
    let hoja = |cantidad: f64| {
        hoja_de(&json!([
            ["Cant. de Losas:", cantidad],
            [
                "LOSA",
                "Lx (m)",
                "Ly (m)",
                "Espesor (m)",
                "Espesor Eq. (m)",
                "Area (m2)",
                "Q mamp (Ton)",
                "Qmap (Ton/m2)",
                "Q muerta (Ton/m2)",
                "Q viva (Ton/m2)",
                "Q ultima (Ton/m2)"
            ],
            [1, 6.85, 5.2, 0.2, 0.13, 35.62, 4.212, 0.1182, 0.6112, 0.2, 1.0535]
        ]))
    };
    assert_eq!(cargas_de(&hoja(1.0), "Carga").unwrap()["declaradas"], 1);
    let mensaje = cargas_de(&hoja(1e300), "Carga").unwrap_err().to_string();
    assert!(mensaje.contains("fuera de rango"), "{mensaje}");
}
