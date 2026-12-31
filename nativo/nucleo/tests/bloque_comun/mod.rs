//! Un bloque inventado en sus tres libros de Excel, y el manifiesto que los declara.
#![allow(dead_code)]

use std::path::{Path, PathBuf};

use serde_json::{json, Value};

use crate::etabs_comun::{con_muros, con_titulo, nombre_de_hoja, Hojas};
use crate::hojas_comun::libros::escribir_libro;

/// Carpeta temporal que se borra sola.
pub struct Carpeta(pub PathBuf);

impl Carpeta {
    pub fn nueva(nombre: &str) -> Self {
        let c = std::env::temp_dir().join(format!("cdcrd-b-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        Self(c)
    }

    pub fn escribir(&self, nombre: &str, texto: &str) -> PathBuf {
        let ruta = self.0.join(nombre);
        std::fs::write(&ruta, texto).unwrap();
        ruta
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

pub fn escribir_fuentes(carpeta: &Path) {
    escribir_modelo(carpeta, &con_muros());
    escribir_libro(
        &carpeta.join("hojas.xlsx"),
        &[
            ("Imprimir (1)", espectro()),
            ("Imprimir (3)", tabla_del_espectro()),
            ("Cuasiestatico", cuasiestatico()),
        ],
    );
    escribir_libro(
        &carpeta.join("art38.xlsx"),
        &[("Art.38(1)", art38()), ("Art.38(2)", art38())],
    );
}

pub fn escribir_modelo(carpeta: &Path, tablas: &Hojas) {
    let hojas: Vec<(String, Value)> = tablas
        .iter()
        .enumerate()
        .map(|(i, (tabla, filas))| (nombre_de_hoja(i), con_titulo(tabla, filas)))
        .collect();
    let hojas: Vec<(&str, Value)> = hojas.iter().map(|(n, f)| (n.as_str(), f.clone())).collect();
    escribir_libro(&carpeta.join("etabs.xlsx"), &hojas);
}

pub fn manifiesto(carpeta: &Path) -> PathBuf {
    let ruta = carpeta.join("fuentes.json");
    let man = json!({"bloques": [{
        "nombre": "Bloque A",
        "etabs_xlsx": "etabs.xlsx",
        "espectro": "hojas.xlsx",
        "art38": "art38.xlsx"
    }]});
    std::fs::write(&ruta, man.to_string()).unwrap();
    ruta
}

fn espectro() -> Value {
    json!([
        [null, "Uso:", null, "Oficinas"],
        [null, "Ubicación :", null, "Ciudad X"],
        [null, "No. De Pisos :", null, 1.0],
        [null, "Dirección x-x", null, 40.0],
        ["I=", "II", "Categoría Ocupacional"],
        ["Z=", 2.0, "Zonificación Sísmica"],
        ["Rd (final)=", 4.0, "Sin reducción"],
        ["Fa =", 1.0, null, "Fv =", 1.3],
        ["SDS", 7.521, "Sds= Fa x 2/3 Ss x g"],
        ["SD1", 5.271]
    ])
}

fn tabla_del_espectro() -> Value {
    json!([
        ["Período", "Aceleración", null, "Período", "Aceleración"],
        [0.0, 0.75, null, 0.5, 1.88],
        [0.1, 1.88, null, 1.5, 0.9]
    ])
}

pub fn cuasiestatico() -> Value {
    json!([
        ["CORTANTE BASAL"],
        ["Carga Muerta:", null, 900.0],
        ["Entrepisos:", 0.2, 500.0],
        ["Carga Total de Edificio:", null, 1000.0],
        ["Ta =", 0.57, null, "Ta =", 0.57],
        ["V x-x =", 190.0, null, "V y-y =", 190.0],
        ["V x-x (65%) =", 123.5, null, "V y-y (65%) =", 123.5],
        ["Ex-x", 100.0, "OK", 1.0],
        [null, null, "Ct=", 0.0466]
    ])
}

fn art38() -> Value {
    json!([
        [],
        [
            "Story",
            "Point",
            null,
            null,
            "Ratio X-X",
            null,
            null,
            "Ratio Y-Y"
        ],
        [2.0, "A", null, null, 1.01, 1.02, null, 1.10, 1.11, "Ok", "Ok"],
        [1.0, "A", null, null, 1.04, 1.04, null, 1.05, 1.06, "Ok"]
    ])
}
