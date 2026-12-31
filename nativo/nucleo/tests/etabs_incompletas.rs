//! Exportaciones de ETABS a medias: casos o combinaciones sin seleccionar, elementos sin
//! diseñar y lo que no se puede afirmar cuando falta una tabla.

#[allow(dead_code)] // cada prueba usa una parte
mod etabs_comun;

use etabs_comun::{leer, modelo, tabla, Hojas};
use serde_json::json;

const CASOS: &str = "Load Case Definitions - Summary";
const BASE: &str = "Base Reactions";
const DERIVAS: &str = "Story Drifts";
const CORTANTES: &str = "Story Forces";

fn avisos_de(hojas: &Hojas) -> Vec<String> {
    leer(hojas).unwrap().1
}

/// El aviso de que a una tabla le faltan casos.
fn sin_filas<'a>(avisos: &'a [String], nombre: &str) -> Option<&'a String> {
    let marca = format!("«{nombre}» no trae filas de");
    avisos.iter().find(|a| a.contains(&marca))
}

#[test]
fn sin_patrones_no_se_sabe_si_hay_viento() {
    let mut hojas = modelo();
    hojas.retain(|(n, _)| *n != "Load Pattern Definitions");
    assert_eq!(leer(&hojas).unwrap().0.tiene_viento, None);
    tabla_vacia(&mut hojas);
    assert_eq!(leer(&hojas).unwrap().0.tiene_viento, None);
}

fn tabla_vacia(hojas: &mut Hojas) {
    hojas.push(("Load Pattern Definitions", json!([["Name", "Type"], []])));
}

#[test]
fn un_caso_definido_sin_resultados_se_avisa() {
    let mut hojas = modelo();
    let casos = tabla(&mut hojas, CASOS);
    casos.push(json!(["Ey", "Response Spectrum"]));
    casos.push(json!(["Modal", "Modal - Eigen"])); // no da reacciones
    casos.push(json!(["Pandeo", "Buckling"]));
    let avisos = avisos_de(&hojas);
    for nombre in [BASE, CORTANTES] {
        let a = sin_filas(&avisos, nombre).unwrap_or_else(|| panic!("{nombre}: {avisos:?}"));
        assert!(a.contains(": Ey."), "{a}");
    }
    // Sin cortante no se sabe si debía tener deriva.
    assert_eq!(sin_filas(&avisos, DERIVAS), None);
}

#[test]
fn solo_se_espera_deriva_de_un_caso_con_cortante() {
    let mut hojas = modelo();
    let casos = tabla(&mut hojas, CASOS);
    casos.push(json!(["Dead", "Linear Static"]));
    casos.push(json!(["Ey", "Response Spectrum"]));
    tabla(&mut hojas, BASE).push(json!(["Ey", "Max", 1, 900, 0]));
    let cortantes = tabla(&mut hojas, CORTANTES);
    cortantes.push(json!(["N2", "Dead", "Bottom", 0.5, 0])); // gravedad casi simétrica
    cortantes.push(json!(["N2", "Ey", "Bottom", 10, 1900]));
    let avisos = avisos_de(&hojas);
    let a = sin_filas(&avisos, DERIVAS).unwrap();
    assert!(a.contains(": Ey."), "{a}");
    assert_eq!(sin_filas(&avisos, BASE), None);
    assert_eq!(sin_filas(&avisos, CORTANTES), None);
}

#[test]
fn una_combinacion_con_resultados_a_medias_se_avisa() {
    let mut hojas = modelo();
    tabla(&mut hojas, BASE).push(json!(["DConS1", null, 0, 0, 5000]));
    let avisos = avisos_de(&hojas);
    assert!(sin_filas(&avisos, CORTANTES).unwrap().contains("DConS1"));
    // DConS2 no está en ninguna tabla: no se seleccionaron las combinaciones, y no hacen falta.
    assert!(!avisos.join("\n").contains("DConS2"), "{avisos:?}");
}

#[test]
fn los_elementos_de_hormigon_sin_disenar_se_cuentan() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Frame Section Property Definitions - Summary").push(json!([
        "W12",
        "A992",
        "Steel I/Wide Flange",
        100,
        1,
        1
    ]));
    let asignados = tabla(&mut hojas, "Frame Assignments - Section Properties");
    asignados.push(json!(["N1", 99, "C1"]));
    asignados.push(json!(["N1", 98, "W12"])); // acero: no va en esas tablas
    let avisos = avisos_de(&hojas);
    let a = avisos.iter().find(|a| a.contains("diseño")).unwrap();
    assert!(
        a.contains("1 de 3 elementos") && a.contains("99 (N1)"),
        "{a}"
    );
}

#[test]
fn un_libro_completo_no_da_estos_avisos() {
    let avisos = avisos_de(&modelo()).join("\n");
    assert!(!avisos.contains("no trae filas de"), "{avisos}");
    assert!(!avisos.contains("hormigón"), "{avisos}");
}
