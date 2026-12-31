//! Lo que el libro dice de su propio diseño, el viento cargado con patrones de otro tipo y el
//! número de licencia, que no se lee. Datos inventados.

mod estado_comun;
#[allow(dead_code)]
mod etabs_comun;

use cdcrd_nucleo::etabs::EstadoDiseno;
use estado_comun::{
    con_columnas_en_diseno, con_licencia, con_nudos_sin_revisar, con_tipo_de_patron, LICENCIA,
    PATRONES,
};
use etabs_comun::{falla, leer, modelo, tabla};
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
