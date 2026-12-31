//! Casos límite de las irregularidades verticales.

use super::super::apoyo_pruebas::{comprobar, con, INCOMPLETO, MALFORMADA, QUITAR};
use super::verificar;
use serde_json::{json, Value};

fn piso(nombre: &str) -> Value {
    json!({"piso": nombre, "rigidez_x_kn_m": 100, "rigidez_y_kn_m": 100.0,
        "resistencia_x_kn": 100, "resistencia_y_kn": 100, "dimension_sistema_x_m": 10,
        "dimension_sistema_y_m": 10, "desfase_en_plano": false})
}

fn base() -> Value {
    json!({"id": "V", "cds": "D", "orden_pisos": "superior_a_inferior",
           "pisos": [piso("P2"), piso("P1")]})
}

#[test]
fn no_se_asume_orden_cds_nombres_ni_capacidades() {
    let desborda = json!({"/pisos/0/dimension_sistema_x_m": 1.5e308,
                          "/pisos/1/dimension_sistema_x_m": 1.5e308});
    let casos = [
        (json!({}), ("CUMPLE", false)),
        (json!({"/orden_pisos": QUITAR}), INCOMPLETO),
        (json!({"/cds": "B"}), INCOMPLETO),
        (json!({"/cds": "d"}), INCOMPLETO),
        (json!({"/pisos/1/piso": "P2"}), INCOMPLETO),
        (json!({"/pisos/1/piso": " \u{1f}"}), INCOMPLETO),
        (json!({"/pisos/0/rigidez_y_kn_m": "100"}), INCOMPLETO),
        (json!({"/pisos/0/resistencia_x_kn": true}), INCOMPLETO),
        (json!({"/pisos/0/desfase_en_plano": 0}), INCOMPLETO),
        (json!({"/pisos": [piso("P1")]}), INCOMPLETO),
        (json!({"/pisos/1": null}), INCOMPLETO),
        (json!({"/pisos/1/desfase_en_plano": true}), INCOMPLETO),
        // El producto umbral por referencia desbordaría: Python escribiría Infinity.
        (desborda, MALFORMADA),
    ];
    comprobar(verificar, &base(), &casos);
    assert_eq!(verificar(&json!([{}]))["veredicto"], "INCOMPLETO");
}

#[test]
fn v3_exige_declarar_las_dos_amplificaciones() {
    let v3 = con(
        &base(),
        &json!({"/pisos/0/dimension_sistema_x_m": 13.5,
                                  "/conexiones_diafragma_25pct_verificadas": true}),
    );
    let casos = [
        (json!({}), INCOMPLETO),
        (
            json!({"/colectores_25pct_verificados": false}),
            ("NO CUMPLE", false),
        ),
        (
            json!({"/colectores_25pct_verificados": true}),
            ("CUMPLE", false),
        ),
        (
            json!({"/colectores_25pct_verificados": true, "/cds": "C"}),
            ("CUMPLE", false),
        ),
    ];
    comprobar(verificar, &v3, &casos);
    let r = verificar(&v3);
    let filas = r["chequeos"].as_array().expect("chequeos");
    let ultima = filas.last().expect("hay filas");
    assert_eq!(ultima["piso"], "colectores y sus conexiones");
    assert_eq!(ultima["demanda"], 1.25);
    // La dimensión mayor es la del piso de arriba y vuelve como llegó.
    let dimension = filas.iter().find(|f| f["tipo"] == "V-3").expect("hay V-3");
    assert_eq!(dimension["demanda"], 13.5);
    assert_eq!(dimension["comparacion"], "pisos adyacentes: P2");
    assert_eq!(r["irregularidades_presentes"], json!(["V-3"]));
}

#[test]
fn en_cds_c_solo_se_revisan_v3_y_v4() {
    let r = verificar(&con(
        &base(),
        &json!({"/cds": "C", "/pisos/1/rigidez_x_kn_m": 10}),
    ));
    let tipos: Vec<&Value> = r["chequeos"]
        .as_array()
        .expect("lista")
        .iter()
        .map(|c| &c["tipo"])
        .collect();
    assert_eq!(tipos, ["V-4", "V-3", "V-3", "V-4"]);
    assert_eq!(r["veredicto"], "CUMPLE");
}
