//! El archivo que exporta ETABS, por dentro: fórmulas sin calcular, celdas y filas desordenadas
//! y tablas enormes que no hacen falta.

#[allow(dead_code)] // cada prueba usa una parte
mod etabs_comun;
#[path = "hojas_comun/libros.rs"]
#[allow(dead_code)]
mod libros;

use std::io::{Read, Write};
use std::path::PathBuf;

use cdcrd_nucleo::etabs::{leer_libro, Lectura};
use cdcrd_nucleo::hojas::abrir;
use etabs_comun::{con_titulo, modelo, nombre_de_hoja, Hojas};
use serde_json::{json, Value};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const DERIVAS: &str = "Story Drifts";

/// Un libro en una carpeta temporal que se borra sola.
struct Libro {
    carpeta: PathBuf,
    ruta: PathBuf,
}

impl Libro {
    fn nuevo(nombre: &str, tablas: &Hojas) -> Self {
        let carpeta = std::env::temp_dir().join(format!("cdcrd-x-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        let ruta = carpeta.join("torre.xlsx");
        let nombres: Vec<String> = (0..tablas.len()).map(nombre_de_hoja).collect();
        let filas = tablas.iter().map(|(n, f)| con_titulo(n, f));
        let paginas: Vec<(&str, Value)> = nombres.iter().map(String::as_str).zip(filas).collect();
        libros::escribir_libro(&ruta, &paginas);
        Self { carpeta, ruta }
    }

    /// Cambia un trozo del XML de la hoja que lleva una tabla.
    fn cambiar(&self, tabla: &str, viejo: &str, nuevo: &str) {
        let mut previo = ZipArchive::new(std::fs::File::open(&self.ruta).unwrap()).unwrap();
        let mut partes: Vec<(String, String)> = Vec::new();
        for i in 0..previo.len() {
            let mut parte = previo.by_index(i).unwrap();
            let mut texto = String::new();
            parte.read_to_string(&mut texto).unwrap();
            partes.push((parte.name().to_owned(), texto));
        }
        drop(previo);
        let marca = format!("TABLE:  {tabla}<");
        let hoja = partes.iter_mut().find(|(_, x)| x.contains(&marca)).unwrap();
        assert_eq!(hoja.1.matches(viejo).count(), 1, "{viejo} en {}", hoja.1);
        hoja.1 = hoja.1.replace(viejo, nuevo);
        let mut zip = ZipWriter::new(std::fs::File::create(&self.ruta).unwrap());
        for (nombre, texto) in partes {
            zip.start_file(nombre, SimpleFileOptions::default())
                .unwrap();
            zip.write_all(texto.as_bytes()).unwrap();
        }
        zip.finish().unwrap();
    }

    fn leer(&self) -> Lectura {
        leer_libro(&self.ruta).unwrap()
    }

    fn falla(&self) -> String {
        leer_libro(&self.ruta).unwrap_err().to_string()
    }
}

impl Drop for Libro {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.carpeta);
    }
}

/// La deriva de la primera fila de datos, en la celda D4.
const CELDA: &str = r#"<c r="D4"><v>0.0021</v></c>"#;

#[test]
fn una_formula_sin_valor_guardado_no_pasa_por_vacia() {
    for sin_valor in [
        r#"<c r="D4"><f>1+1</f></c>"#,
        r#"<c r="D4"><f>1+1</f><v/></c>"#,
        r#"<c r="D4"><f>1+1</f><v></v></c>"#,
    ] {
        let libro = Libro::nuevo("formula", &modelo());
        libro.cambiar(DERIVAS, CELDA, sin_valor);
        let m = libro.falla();
        for parte in ["D4", "fórmula", "abra el libro en Excel y guárdelo"] {
            assert!(m.contains(parte), "falta «{parte}» en: {m}");
        }
        // Las hojas de cálculo de la memoria se leen como antes.
        assert!(abrir(&libro.ruta).is_ok());
    }
    let libro = Libro::nuevo("formula-calculada", &modelo());
    let calculada = r#"<c r="D4"><f>0.001*9</f><v>0.009</v></c>"#;
    libro.cambiar(DERIVAS, CELDA, calculada);
    assert_eq!(libro.leer().etabs.drift["N2|Ex|X"], 0.009);
}

#[test]
fn una_formula_que_da_texto_vacio_es_una_celda_vacia() {
    let libro = Libro::nuevo("formula-vacia", &modelo());
    let vacia = r#"<c r="D4" t="str"><f>""</f><v></v></c>"#;
    libro.cambiar(DERIVAS, CELDA, vacia);
    let m = libro.falla();
    assert!(m.contains("Drift") && m.contains("está vacía"), "{m}");
}

#[test]
fn las_celdas_repetidas_o_desordenadas_son_un_error() {
    for (nueva, que) in [
        (format!("{CELDA}{CELDA}"), "D4"),
        (format!(r#"{CELDA}<c r="C4"><v>1</v></c>"#), "C4"),
        (r#"<c r="D9"><v>0.0021</v></c>"#.to_owned(), "D9"),
    ] {
        let libro = Libro::nuevo("celdas", &modelo());
        libro.cambiar(DERIVAS, CELDA, &nueva);
        let m = libro.falla();
        assert!(m.contains(que) && m.contains("orden"), "{m}");
        assert!(abrir(&libro.ruta).is_ok());
    }
}

#[test]
fn las_filas_repetidas_o_desordenadas_son_un_error() {
    for (vieja, nueva, que) in [
        (r#"<row r="5">"#, r#"<row r="4">"#, "fila 4"),
        (r#"<row r="4">"#, r#"<row r="9">"#, "fila 5"),
    ] {
        let libro = Libro::nuevo("filas", &modelo());
        // Sin referencias en las celdas, solo cuenta el número de la fila.
        for r in ["A4", "B4", "C4", "D4", "A5", "B5", "C5", "D5"] {
            libro.cambiar(DERIVAS, &format!(r#" r="{r}""#), "");
        }
        libro.cambiar(DERIVAS, vieja, nueva);
        let m = libro.falla();
        assert!(m.contains(que) && m.contains("orden"), "{m}");
        assert!(abrir(&libro.ruta).is_ok());
    }
}

#[test]
fn una_tabla_enorme_que_no_se_usa_no_impide_leer_el_libro() {
    let mut tablas = modelo();
    tablas.push(("Joint Displacements", json!([["Joint"], [], [7]])));
    let libro = Libro::nuevo("enorme", &tablas);
    // Más celdas de las que se admiten en una fila.
    let muchas = "<c/>".repeat(600_000);
    let ultima = r#"<c r="A4"><v>7</v></c>"#;
    libro.cambiar("Joint Displacements", ultima, &muchas);
    assert_eq!(libro.leer().etabs.n_col, 2);

    let libro = Libro::nuevo("enorme-usada", &modelo());
    libro.cambiar(DERIVAS, CELDA, &muchas);
    assert!(libro.falla().contains("demasiado grande"));
}

#[test]
fn las_hojas_que_no_son_de_etabs_se_siguen_avisando() {
    let libro = Libro::nuevo("ajena", &modelo());
    libro.cambiar(
        "Project Information",
        "TABLE:  Project Information",
        "Apuntes",
    );
    let avisos = libro.leer().avisos;
    assert!(avisos.iter().any(|a| a.contains("«Hoja 1»")), "{avisos:?}");
}
