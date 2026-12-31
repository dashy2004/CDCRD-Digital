//! Libro de cargas y espesores: casos portados de `test_fuentes_cargas.py`. Datos sintéticos.

mod hojas_comun;

use cdcrd_nucleo::hojas::{
    cargas_de, diferencias_de_luces, encabezado_de, espesores_de, hoja_del_nivel, sobrecarga_de,
    Celda,
};
use hojas_comun::{hoja_de, libro_de};
use serde_json::json;

fn hoja_cargas() -> serde_json::Value {
    json!([
        [
            null,
            "INGENIERO",
            null,
            "   Proyecto:",
            null,
            "Otro proyecto"
        ],
        [null, null, null, "   Fecha :", null, "04/09/2025"],
        [null, "Cuantificación de Sobre Carga"],
        [null, "ENTREPISO"],
        [
            null,
            "  Carga Muerta",
            "h (m)",
            "d [ton/m³]",
            "w [ton/m²]",
            "qd (ton/m²)"
        ],
        [null, "Losa de 12", 0.12, 2.4, 0.288, 0.469],
        [null, "Losa de 15", 0.15, 2.4, 0.36, 0.541],
        [],
        [null, "Pesos Propios"],
        [null, "     Mosaicos", 0.03, 2.3, 0.069],
        [null, "     Pañete ", 0.02, 2, 0.04],
        [null, "  Carga Viva"],
        [null, "     Entrepiso", null, "ql =", 0.2, "ton/m²"],
        [null, "qu= 1.2qd + 1.6ql", "ACI-318-05"],
        [
            null,
            "Descripción",
            "qd[ton/m²]",
            "ql[ton/m²]",
            "qu[ton/m²]"
        ],
        [null, "Interior (h=0.12)", 0.469, 0.2, 0.8828],
        [],
        [null, "nota suelta", 1, 2, 3],
        [null, "Cuantificación de Sobre Carga"],
        [null, "TECHO"],
        [null, "Losa de 12", 0.12, 2.4, 0.288, 0.472],
        [null, "Pesos Propios"],
        [null, "     Fino", 0.08, 1.8, 0.144],
        [null, "  Carga Viva"],
        [null, "     Techo Plano", null, "ql =", 0.1],
        [null, "Descripción", "qd", "ql", "qu"],
        [null, "Techo (h=0.12)", 0.472, 0.1, 0.7264]
    ])
}

fn hoja_espesor() -> serde_json::Value {
    json!([
        ["Cant. de Losas:", null, "Fy =", 4200, "Kg/cm²"],
        ["LOSA", "Lx", "Ly", "Cond.", "K", "Ln", "b", "h [cm]", null, null, null, "bw"],
        [1, 6.85, 5.2, "2D", "N.A.", 6.85, 1.3, 0.1551, "Usar h =", 0.2, null, 0.3],
        [2, 2.3, 5.2, "1D", 10, 2.3, 2.2, 0.23, "Usar h =", 0.15, null, 0.3],
        [3, 0, 0, null, null, null, null, null, null, null, null, null],
        ["total", null]
    ])
}

fn hoja_carga() -> serde_json::Value {
    json!([
        ["Cant. de Losas:", 3, "Fy =", 4200],
        [
            "LOSA",
            "Lx                (m)",
            "Ly                (m)",
            "Espesor (m)",
            "Espesor Eq. (m)",
            "Area      (m2)",
            "Q mamp    (Ton)",
            "Qmap     (Ton/m2)",
            "Q muerta     (Ton/m2)",
            "Q viva     (Ton/m2)",
            "Q ultima     (Ton/m2)"
        ],
        [1, 6.85, 5.2, 0.2, 0.13, 35.62, 4.212, 0.1182, 0.6112, 0.2, 1.0535],
        [2, 2.3, 5.2, 0.15, 0.15, 11.96, 5.996, 0.5013, 1.0423, 0.2, 1.5709]
    ])
}

#[test]
fn sobrecarga_separa_los_bloques_y_sus_secciones() {
    let libro = libro_de(&[("Portada", json!([["nada"]])), ("Cargas", hoja_cargas())]);
    let bloques = sobrecarga_de(&libro).unwrap();
    let [entrepiso, techo] = bloques.as_slice() else {
        panic!("se esperaban dos bloques: {bloques:?}");
    };
    assert_eq!(entrepiso["titulo"], "ENTREPISO");
    assert_eq!(techo["titulo"], "TECHO");
    assert_eq!(
        entrepiso["espesores"],
        json!([[0.12, 2.4, 0.288, 0.469], [0.15, 2.4, 0.36, 0.541]])
    );
    assert_eq!(
        entrepiso["pesos"],
        json!([["Mosaicos", 0.03, 2.3, 0.069], ["Pañete", 0.02, 2.0, 0.04]])
    );
    assert_eq!(entrepiso["vivas"], json!([["Entrepiso", 0.2]]));
    // la «nota suelta» queda fuera
    assert_eq!(
        entrepiso["resumen"],
        json!([["Interior (h=0.12)", 0.469, 0.2, 0.8828]])
    );
    assert_eq!(techo["vivas"], json!([["Techo Plano", 0.1]]));
    assert_eq!(
        techo["resumen"],
        json!([["Techo (h=0.12)", 0.472, 0.1, 0.7264]])
    );
}

#[test]
fn sobrecarga_sin_bloques_falla() {
    let error = sobrecarga_de(&libro_de(&[("Hoja1", json!([["nada"]]))])).unwrap_err();
    assert!(error.to_string().contains("Sobre Carga"), "{error}");
}

#[test]
fn encabezado_trae_el_proyecto_y_la_fecha_que_declara_el_libro() {
    let libro = libro_de(&[("Cargas", hoja_cargas())]);
    assert_eq!(
        encabezado_de(&libro),
        json!({"proyecto": "Otro proyecto", "fecha": "04/09/2025"})
    );
    assert_eq!(
        encabezado_de(&libro_de(&[("Hoja1", json!([["nada"]]))])),
        json!({"proyecto": null, "fecha": null})
    );
}

#[test]
fn encabezado_formatea_una_celda_de_fecha() {
    let hoja = vec![
        vec![Celda::from("Proyecto"), Celda::from(7.0)],
        vec![Celda::from("Fecha"), Celda::fecha(45904.0)],
    ];
    let libro = [("H".to_owned(), hoja)].into_iter().collect();
    assert_eq!(
        encabezado_de(&libro),
        json!({"proyecto": "7.0", "fecha": "04/09/2025"})
    );
}

#[test]
fn espesores_lee_una_fila_por_losa_y_no_confunde_fy_con_la_cantidad() {
    let e = espesores_de(&hoja_de(&hoja_espesor()), "Espesor N").unwrap();
    assert!(e["declaradas"].is_null()); // la celda está vacía; 4200 es Fy
    let losas = e["losas"].as_object().unwrap();
    // la fila de luces cero y el total se descartan
    assert_eq!(losas.keys().collect::<Vec<_>>(), ["1", "2"]);
    assert_eq!(
        losas["1"],
        json!({"Lx": "6.85", "Ly": "5.20", "cond": "2D", "K": "N.A.", "Ln": "6.85",
               "hcalc": "0.16", "h": "0.20"})
    );
    assert_eq!(losas["2"]["K"], "10.00");
    assert_eq!(losas["2"]["h"], "0.15");
}

#[test]
fn cargas_lee_por_encabezado_aunque_traiga_espacios_repetidos() {
    let c = cargas_de(&hoja_de(&hoja_carga()), "Carga N").unwrap();
    assert_eq!(c["declaradas"], 3);
    assert_eq!(
        c["losas"].as_object().unwrap().keys().collect::<Vec<_>>(),
        ["1", "2"]
    );
    assert_eq!(
        c["losas"]["2"],
        json!({"Lx": "2.30", "Ly": "5.20", "h": "0.15", "area": "11.96", "qmamp_ton": "6.00",
               "qmamp": "0.50", "qd": "1.04", "ql": "0.20", "qu": "1.57"})
    );
}

#[test]
fn hoja_sin_encabezado_o_sin_columnas_falla_con_su_nombre() {
    let error = cargas_de(&hoja_de(&json!([["sin", "encabezado"]])), "Carga N")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("«Carga N»") && error.contains("LOSA"),
        "{error}"
    );
    let corta = json!([["LOSA", "Lx", "Ly"], [1, 2.0, 3.0]]);
    let error = cargas_de(&hoja_de(&corta), "Carga N")
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("qd") && error.contains("«Carga N»"),
        "{error}"
    );
}

#[test]
fn fila_mas_corta_que_el_encabezado_da_error_y_no_panico() {
    // «LOSA» queda a la derecha de «h [cm]» y la fila termina antes de llegar a ella.
    let hoja = hoja_de(&json!([["h [cm]", "Lx", "Ly", "LOSA"], [0.2, 2.0, 3.0]]));
    let error = espesores_de(&hoja, "Espesor N").unwrap_err().to_string();
    assert!(error.contains("«Espesor N»"), "{error}");
}

#[test]
fn hoja_del_nivel_no_distingue_mayusculas_y_respeta_la_indicada() {
    let libro = libro_de(&[("Carga TECHO", json!([[1]])), ("Carga T", json!([[2]]))]);
    assert_eq!(
        hoja_del_nivel(&libro, "Carga", "Techo", None).unwrap().0,
        "Carga TECHO"
    );
    assert_eq!(
        hoja_del_nivel(&libro, "Carga", "Techo", Some("Carga T"))
            .unwrap()
            .0,
        "Carga T"
    );
    let error = hoja_del_nivel(&libro, "Carga", "E9", None)
        .unwrap_err()
        .to_string();
    assert!(error.contains("«Carga E9»"), "{error}");
}

#[test]
fn diferencias_de_luces_entre_la_hoja_y_el_listado() {
    let hoja = json!({"1": {"Lx": "6.85", "Ly": "5.20"}, "2": {"Lx": "2.30", "Ly": "5.00"},
                      "9": {"Lx": "1.00", "Ly": "1.00"}});
    let listado = json!({"1": {"Lx": "6.850", "Ly": "5.200"}, "2": {"Lx": "2.300", "Ly": "5.200"},
                         "4": {"Lx": "3", "Ly": "3"}});
    assert_eq!(
        diferencias_de_luces(&hoja, &listado).unwrap(),
        json!({"distintas": ["2"], "solo_hoja": ["9"], "solo_listado": ["4"]})
    );
}

#[test]
fn las_claves_que_no_son_numeros_dan_error() {
    let hoja = json!({"a": {"Lx": "1", "Ly": "1"}});
    assert!(diferencias_de_luces(&hoja, &json!({})).is_err());
}
