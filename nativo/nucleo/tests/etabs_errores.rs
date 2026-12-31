//! Libros de ETABS incompletos, dañados o leídos del disco: qué se rechaza y cómo se dice.

#[allow(dead_code)] // cada prueba usa una parte
mod etabs_comun;
#[path = "hojas_comun/libros.rs"]
#[allow(dead_code)]
mod libros;

use std::path::{Path, PathBuf};

use cdcrd_nucleo::etabs::leer_libro;
use etabs_comun::{con_muros, con_titulo, falla, leer, modelo, nombre_de_hoja, tabla, Hojas};
use serde_json::{json, Value};

#[test]
fn faltan_tablas_obligatorias() {
    let mut hojas = modelo();
    hojas.retain(|(n, _)| *n != "Base Reactions");
    tabla(&mut hojas, "Story Drifts").truncate(2); // sin filas de datos
    let m = falla(&hojas);
    assert!(m.contains("Base Reactions, Story Drifts"), "{m}");
    assert!(m.contains("Export"), "{m}"); // dice cómo exportarlas
}

#[test]
fn tablas_repetidas() {
    let mut hojas = modelo();
    let otra = hojas
        .iter()
        .find(|(n, _)| *n == "Story Drifts")
        .unwrap()
        .clone();
    hojas.push(otra);
    let m = falla(&hojas);
    assert!(m.contains("dos veces") && m.contains("Story Drifts"), "{m}");

    let mut hojas = modelo();
    let vigas = hojas
        .iter()
        .find(|(n, _)| n.starts_with("Concrete Beam"))
        .unwrap();
    let otra = ("Concrete Beam Design Summary - ACI 318-14", vigas.1.clone());
    hojas.push(otra);
    let m = falla(&hojas);
    assert!(m.contains("ACI 318-14") && m.contains("ACI 318-19"), "{m}");
}

#[test]
fn numero_ilegible_es_un_error_con_su_sitio() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Story Drifts")[3][3] = json!("O/S");
    let m = falla(&hojas);
    for parte in ["Story Drifts", "fila 5", "Drift", "O/S"] {
        assert!(m.contains(parte), "falta «{parte}» en: {m}");
    }
    for mala in [json!(true), json!("nan"), json!("inf"), json!("1,5")] {
        tabla(&mut hojas, "Story Drifts")[3][3] = mala;
        assert!(falla(&hojas).contains("no es un número"));
    }
    tabla(&mut hojas, "Story Drifts")[3][3] = json!(" 0.005 "); // número escrito como texto
    assert_eq!(leer(&hojas).unwrap().0.drift["N2|Ex|X"], 0.005);
}

#[test]
fn unidad_desconocida_u_omitida() {
    for (unidad, parte) in [
        (json!("parsec"), "parsec"),
        (json!("kN"), "kN"),
        (json!(null), "no trae unidad"),
    ] {
        let mut hojas = modelo();
        tabla(&mut hojas, "Story Definitions")[1][2] = unidad;
        let m = falla(&hojas);
        assert!(
            m.contains("Story Definitions") && m.contains("Height") && m.contains(parte),
            "{m}"
        );
    }
}

#[test]
fn fila_de_unidades_ausente() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Story Drifts").remove(1);
    let m = falla(&hojas);
    assert!(m.contains("unidades") && m.contains("Story Drifts"), "{m}");
}

#[test]
fn fila_cortada_y_celda_vacia() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Story Forces")[3] = json!(["N2", "Ex", "Bottom", -1961.33]);
    let m = falla(&hojas);
    assert!(m.contains("fila 5") && m.contains("VY"), "{m}");
    // El motor en Python la toma por cero.
    tabla(&mut hojas, "Story Forces")[3] = json!(["N2", "Ex", "Bottom", null, 98.0665]);
    let m = falla(&hojas);
    assert!(m.contains("fila 5") && m.contains("VX"), "{m}");
}

#[test]
fn datos_fuera_de_la_cabecera() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Story Drifts")[2] = json!(["N2", "Ex", "X", 0.0021, 7]);
    let m = falla(&hojas);
    assert!(m.contains("sin encabezado") && m.contains("fila 4"), "{m}");
}

#[test]
fn columnas_que_faltan_o_se_repiten() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Story Drifts")[0][3] = json!("Deriva");
    let m = falla(&hojas);
    assert!(m.contains("no trae la columna «Drift»"), "{m}");

    let mut hojas = modelo();
    tabla(&mut hojas, "Story Drifts")[0] =
        json!(["Story", "Output Case", "Direction", "Drift", "Drift"]);
    assert!(falla(&hojas).contains("repite la columna"));

    let mut hojas = modelo();
    let sismo = "Load Pattern Definitions - Auto Seismic - User Coefficient";
    tabla(&mut hojas, sismo)[0][2] = json!("Peso");
    let (e, avisos) = leer(&hojas).unwrap();
    assert_eq!(e.auto_seis["Qx"].w, None);
    assert!(
        avisos.iter().any(|a| a.contains("Weight Used")),
        "{avisos:?}"
    );
}

/// ETABS omite una columna vacía de arriba abajo, por ejemplo si ningún muro tiene pila.
#[test]
fn columna_omitida_por_vacia_se_avisa() {
    let mut hojas = con_muros();
    let filas = tabla(&mut hojas, "Area Assignments - Pier Labels");
    let cabecera = filas[0].as_array().unwrap();
    let pila = cabecera.iter().position(|c| c == "Pier Name").unwrap();
    for fila in filas.iter_mut().filter_map(Value::as_array_mut) {
        fila.truncate(pila); // es la última
    }
    let (e, avisos) = leer(&hojas).unwrap();
    assert!(e.muros.is_some());
    assert!(avisos.iter().any(|a| a.contains("Pier Name")), "{avisos:?}");
}

struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str) -> Self {
        let ruta = std::env::temp_dir().join(format!("cdcrd-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&ruta).unwrap();
        Self(ruta)
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn escribir(ruta: &Path, hojas: &Hojas) {
    let nombres: Vec<String> = (0..hojas.len()).map(nombre_de_hoja).collect();
    let filas = hojas.iter().map(|(n, f)| con_titulo(n, f));
    let paginas: Vec<(&str, Value)> = nombres.iter().map(String::as_str).zip(filas).collect();
    libros::escribir_libro(ruta, &paginas);
}

#[test]
fn lee_un_xlsx_del_disco() {
    let carpeta = Carpeta::nueva("etabs-disco");
    let ruta = carpeta.0.join("torre.xlsx");
    let hojas = con_muros();
    escribir(&ruta, &hojas);
    assert_eq!(leer_libro(&ruta).unwrap().etabs, leer(&hojas).unwrap().0);
    let ausente = leer_libro(&carpeta.0.join("no.xlsx")).unwrap_err();
    assert!(ausente.to_string().contains("no existe"));
}

#[test]
fn una_celda_de_error_no_pasa_por_vacia() {
    let carpeta = Carpeta::nueva("etabs-error");
    let ruta = carpeta.0.join("torre.xlsx");
    let mut hojas = modelo();
    tabla(&mut hojas, "Story Drifts")[3][3] = json!("#N/A");
    escribir(&ruta, &hojas);
    let m = leer_libro(&ruta).unwrap_err().to_string();
    assert!(
        m.contains("torre.xlsx") && m.contains("«#N/A» no es un número"),
        "{m}"
    );
}

#[test]
fn un_xls_no_sirve_porque_corta_las_tablas() {
    let m = leer_libro(Path::new("torre.XLS")).unwrap_err().to_string();
    assert!(m.contains(".xlsx"), "{m}");
}
