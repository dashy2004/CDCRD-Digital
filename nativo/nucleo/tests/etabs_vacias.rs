//! Libros de ETABS con celdas vacías o exportados a medias: qué es un error, qué se avisa y qué
//! deja vacío el propio programa.

#[allow(dead_code)] // cada prueba usa una parte
mod etabs_comun;

use etabs_comun::{con_muros, falla, leer, modelo, tabla, Hojas};
use serde_json::{json, Value};

const COLUMNAS: &str = "Concrete Column Design Summary - ACI 318-19";
const VIGAS: &str = "Concrete Beam Design Summary - ACI 318-19";
const NUDOS: &str = "Concrete Joint Design Summary - ACI 318-19";
const MUROS: &str = "Shear Wall Pier Design Summary - ACI 318-19";
const PORTICO: &str = "Frame Section Property Definitions - Summary";

/// Posición de una columna; las filas de datos empiezan en la 2.
fn columna(hojas: &mut Hojas, nombre: &str, encabezado: &str) -> usize {
    let cabecera = tabla(hojas, nombre)[0].as_array().unwrap();
    cabecera.iter().position(|c| c == encabezado).unwrap()
}

fn poner(hojas: &mut Hojas, nombre: &str, dato: usize, encabezado: &str, valor: Value) {
    let c = columna(hojas, nombre, encabezado);
    let fila = tabla(hojas, nombre)[dato + 2].as_array_mut().unwrap();
    if fila.len() <= c {
        fila.resize(c + 1, Value::Null);
    }
    fila[c] = valor;
}

fn aviso_con<'a>(avisos: &'a [String], parte: &str) -> &'a str {
    let hallado = avisos.iter().find(|a| a.contains(parte));
    hallado.unwrap_or_else(|| panic!("ningún aviso con «{parte}»: {avisos:?}"))
}

#[test]
fn un_numero_exigido_vacio_es_un_error_con_su_sitio() {
    let modal = "Modal Participating Mass Ratios";
    for (nombre, encabezado) in [
        ("Story Definitions", "Height"),
        ("Material Properties - Concrete Data", "Fc"),
        (PORTICO, "Area"),
        (PORTICO, "I33"),
        (PORTICO, "I22"),
        ("Shell Uniform Load Sets", "Load Value"),
        ("Mass Source Definition", "Multiplier"),
        ("Load Combination Definitions", "SF"),
        ("Mass Summary by Story", "UX"),
        ("Mass Summary by Story", "UY"),
        ("Base Reactions", "FX"),
        ("Base Reactions", "FY"),
        ("Base Reactions", "FZ"),
        ("Story Drifts", "Drift"),
        ("Story Forces", "VX"),
        ("Story Forces", "VY"),
        (modal, "Mode"),
        (modal, "Period"),
        (modal, "UX"),
        (modal, "SumUY"),
        (modal, "RZ"),
        (MUROS, "Length"),
        (MUROS, "Thickness"),
    ] {
        for vacio in [Value::Null, json!("  ")] {
            let mut hojas = con_muros();
            poner(&mut hojas, nombre, 0, encabezado, vacio);
            // La hoja lleva encima la fila «TABLE:».
            let m = falla(&hojas);
            for parte in [nombre, "fila 4", encabezado, "vacía"] {
                assert!(m.contains(parte), "falta «{parte}» en: {m}");
            }
        }
    }
}

#[test]
fn una_fila_de_continuacion_o_sin_su_dato_rector_puede_ir_vacia() {
    let mut hojas = modelo();
    // Una combinación sin términos, un conjunto sin cargas y una fuente de masa sin patrones.
    tabla(&mut hojas, "Load Combination Definitions").push(json!(["Vacía", "Linear Add"]));
    tabla(&mut hojas, "Shell Uniform Load Sets").push(json!(["Sin cargas"]));
    tabla(&mut hojas, "Mass Source Definition").push(json!(["Propia"]));
    let (e, _) = leer(&hojas).unwrap();
    assert!(e.combos["Vacía"].terms.is_empty());
    assert_eq!(e.mass_source.len(), 2);
}

#[test]
fn una_fuente_de_masa_sin_la_columna_del_factor_no_pesa_cero() {
    let mut hojas = modelo();
    let filas = tabla(&mut hojas, "Mass Source Definition");
    for fila in filas.iter_mut().filter_map(Value::as_array_mut) {
        fila.truncate(2);
    }
    let m = falla(&hojas);
    assert!(m.contains("no trae la columna «Multiplier»"), "{m}");
}

#[test]
fn un_perfil_sin_propiedades_propias_se_admite_y_se_avisa() {
    let mut hojas = modelo();
    tabla(&mut hojas, PORTICO).push(json!(["VAR1", null, "Nonprismatic"]));
    let (e, avisos) = leer(&hojas).unwrap();
    assert_eq!(e.frame["VAR1"].area, 0.0);
    assert!(aviso_con(&avisos, "VAR1").contains("propiedades"));

    // Una sección de hormigón siempre las tiene.
    let mut hojas = modelo();
    tabla(&mut hojas, PORTICO).push(json!(["C2", "C280", "Concrete Rectangular"]));
    let m = falla(&hojas);
    assert!(m.contains("fila 6") && m.contains("Area"), "{m}");
}

#[test]
fn una_losa_sin_espesor_se_avisa() {
    let mut hojas = modelo();
    let areas = "Area Section Property Definitions - Summary";
    poner(&mut hojas, areas, 0, "Total Thickness", Value::Null);
    let (_, avisos) = leer(&hojas).unwrap();
    assert!(aviso_con(&avisos, "Total Thickness").contains("L15"));
}

#[test]
fn el_diseno_con_celdas_vacias_se_avisa_con_su_cuenta_y_ejemplos() {
    let mut hojas = modelo();
    // De la columna 10 falta una estación; de la 11, la única.
    poner(&mut hojas, COLUMNAS, 1, "PMMRatio", Value::Null);
    poner(&mut hojas, COLUMNAS, 2, "PMMRatio", Value::Null);
    poner(&mut hojas, VIGAS, 0, "VRebar", Value::Null);
    poner(&mut hojas, VIGAS, 1, "VRebar", Value::Null);
    let (e, avisos) = leer(&hojas).unwrap();
    let a = aviso_con(&avisos, "PMMRatio");
    assert!(a.contains("2 de 2 elementos"), "{a}");
    assert!(a.contains("10 (N2), 11 (N2)"), "{a}");
    let a = aviso_con(&avisos, "VRebar");
    assert!(
        a.contains("1 de 1 elementos") && a.contains("20 (N2)"),
        "{a}"
    );
    assert_eq!(e.col["N2|C1"].sin_valor["PMMRatio"], 1);
    assert_eq!(e.beam["N2|V3070"].sin_valor["VRebar"], 1);
}

#[test]
fn los_nudos_sin_verificar_se_cuentan() {
    let (_, avisos) = leer(&modelo()).unwrap();
    // El 11 trae el mensaje de que excede y no cuenta; el 12 no trae ninguna relación.
    let a = aviso_con(&avisos, NUDOS);
    assert!(a.contains("1 de 3 nudos") && a.contains("12 (N2)"), "{a}");
}
