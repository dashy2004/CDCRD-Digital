//! Lo que el libro dice de su propio diseño, el viento cargado con patrones de otro tipo y el
//! número de licencia, que no se lee. Datos inventados.

mod estado_comun;
#[allow(dead_code)]
mod etabs_comun;

use cdcrd_nucleo::etabs::EstadoDiseno;
use cdcrd_nucleo::etabs::{DisenoMuros, Pila};
use estado_comun::{
    con_columnas_en_diseno, con_licencia, con_nudos_sin_revisar, con_tipo_de_patron, LICENCIA,
    PATRONES,
};
use etabs_comun::{con_muros, falla, leer, modelo, tabla, Hojas};
use serde_json::json;

#[test]
fn con_patrones_de_otro_tipo_no_se_sabe_si_hay_viento() {
    let mut hojas = modelo();
    assert_eq!(leer(&hojas).unwrap().0.tiene_viento, Some(false));
    tabla(&mut hojas, PATRONES).push(json!(["VX", "No", "Other", 0]));
    assert_eq!(leer(&hojas).unwrap().0.tiene_viento, None);
    con_tipo_de_patron(&mut hojas, "Other", "Wind");
    assert_eq!(leer(&hojas).unwrap().0.tiene_viento, Some(true));
}

#[test]
fn las_columnas_en_modo_de_diseno_y_sus_errores_se_cuentan() {
    let mut hojas = modelo();
    let (e, _) = leer(&hojas).unwrap();
    assert!(
        !e.estado_diseno.contains_key("col"),
        "{:?}",
        e.estado_diseno
    );
    con_columnas_en_diseno(&mut hojas, ["No Message", "See Errors"]);
    let (e, _) = leer(&hojas).unwrap();
    let esperado = EstadoDiseno {
        n: 2,
        con_error: 1,
        en_modo_diseno: 2,
        ..EstadoDiseno::default()
    };
    assert_eq!(e.estado_diseno["col"], esperado);
    // El acero sí viene; la relación, en ninguna.
    let grupo = &e.col["N2|C1"];
    assert_eq!(grupo.sin_valor.get("PMMRatio"), Some(&2));
    assert_eq!(grupo.sin_valor.get("As"), None);
}

#[test]
fn los_nudos_sin_revisar_se_cuentan() {
    let mut hojas = modelo();
    con_nudos_sin_revisar(&mut hojas);
    let (e, _) = leer(&hojas).unwrap();
    let esperado = EstadoDiseno {
        n: 2,
        sin_revisar: 2,
        sin_dato: 2,
        ..EstadoDiseno::default()
    };
    assert_eq!(e.estado_diseno["nudo"], esperado);
}

#[test]
fn el_numero_de_licencia_no_se_lee() {
    let mut hojas = modelo();
    con_licencia(&mut hojas);
    let (e, avisos) = leer(&hojas).unwrap();
    let leido = format!("{}{avisos:?}{e:?}", serde_json::to_string(&e).unwrap());
    assert!(!leido.contains(LICENCIA), "{leido}");
    assert_eq!(e.version, "ETABS v23.3.0");
    // Tampoco sale en el error de un libro que no se puede leer.
    tabla(&mut hojas, "Program Control")[2][0] = json!("SAFE");
    let error = falla(&hojas);
    assert!(
        error.contains("SAFE") && !error.contains(LICENCIA),
        "{error}"
    );
}

#[test]
fn un_parentesis_en_el_nombre_de_un_patron_no_es_una_variante() {
    let mut hojas = modelo();
    *tabla(
        &mut hojas,
        "Load Pattern Definitions - Auto Seismic - User Coefficient",
    ) = json!([
        ["Name", "C", "Weight Used", "Base Shear"],
        [null, null, "kN", "kN"],
        ["S(X)", 0.1, 9806.65, 980.665],
        ["S(Y)", 0.2, 9806.65, 1961.33],
        ["Qx(1/2)", 0.3, 9806.65, 2941.995]
    ])
    .as_array()
    .unwrap()
    .clone();
    let (e, _) = leer(&hojas).unwrap();
    let patrones: Vec<&str> = e.auto_seis.keys().map(String::as_str).collect();
    assert_eq!(patrones, ["S(X)", "S(Y)", "Qx"]);
    assert_eq!(e.auto_seis["S(Y)"].c, Some(0.2));
}

/// La pila «MH2» con dos estaciones de refuerzo uniforme: cuantía requerida y colocada de cada una.
fn pila_de_dos_estaciones(estaciones: [(f64, f64); 2]) -> Pila {
    let sin = "No Message";
    let mut hojas: Hojas = con_muros();
    let resumen = tabla(&mut hojas, "Shear Wall Pier Design Summary - ACI 318-19");
    resumen.retain(|f| f[1] != "MH2");
    for (nivel, (requerida, colocada)) in ["N2", "N1"].into_iter().zip(estaciones) {
        resumen.push(json!([
            nivel,
            "MH2",
            "Uniform",
            null,
            requerida,
            colocada,
            null,
            "Top Leg 1",
            1200,
            300,
            3000,
            null,
            sin,
            sin
        ]));
    }
    let muros = leer(&hojas).unwrap().0.muros.unwrap();
    let DisenoMuros::Disenado(d) = muros.diseno else {
        panic!("el modelo de prueba tiene muros diseñados");
    };
    d.pilas["MH2"].clone()
}

#[test]
fn la_pila_se_marca_si_cualquier_estacion_queda_corta_de_cuantia() {
    // La de mayor requerida cumple (1.00 frente a 1.20); la otra no (0.80 frente a 0.25).
    let pila = pila_de_dos_estaciones([(1.00, 1.20), (0.80, 0.25)]);
    assert_eq!((pila.rho_req, pila.rho_act), (Some(1.0), Some(1.2)));
    assert_eq!(pila.rho_insuficiente, 1);
    let cumple = pila_de_dos_estaciones([(1.00, 1.20), (0.80, 0.90)]);
    assert_eq!((cumple.rho_req, cumple.rho_insuficiente), (Some(1.0), 0));
}
