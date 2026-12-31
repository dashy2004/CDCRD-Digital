//! Hojas de un bloque (espectro, cuasiestático, Art. 38): casos portados de
//! `test_fuentes_directas.py`, más el lector de archivos. Datos sintéticos.

mod hojas_comun;

use std::path::Path;

use cdcrd_nucleo::hojas::{
    abrir, art38_de, cuasi_de, espectro_de, tabla_espectro_de, Celda, Hoja, Libro,
};
use hojas_comun::libros::escribir_libro;
use hojas_comun::{escribir_xlsx, hoja_de, libro_de};
use serde_json::{json, Value};

/// Hoja de 12 x 12 vacía con las celdas dadas.
fn hoja(celdas: &[(usize, usize, Value)]) -> Hoja {
    let mut h = vec![vec![Celda::Vacia; 12]; 12];
    for (r, c, v) in celdas {
        h[*r][*c] = hoja_de(&json!([[v]]))[0][0].clone();
    }
    h
}

fn libro(hojas: Vec<(&str, Hoja)>) -> Libro {
    hojas.into_iter().map(|(n, h)| (n.to_owned(), h)).collect()
}

fn libro_espectro() -> Libro {
    libro(vec![
        (
            "Datos",
            hoja(&[(0, 0, json!("   Uso:")), (0, 1, json!("Otro"))]),
        ),
        (
            "Imprimir (1)",
            hoja(&[
                (0, 3, json!("   Proyecto:")),
                (0, 4, json!("Edificio de prueba")),
                (1, 2, json!("   Uso:")),
                (1, 4, json!("Apartamentos")),
                (2, 2, json!("   Ubicación :")),
                (2, 4, json!(" Ciudad X")),
                (3, 2, json!("   No. De Pisos :")),
                (3, 4, json!(5.0)),
                (4, 2, json!("Dirección x-x")),
                (4, 4, json!(40.0)),
                (5, 1, json!("I=")),
                (5, 2, json!("IV")),
                (5, 3, json!("Categoría Ocupacional")),
                (6, 1, json!("Z=")),
                (6, 2, json!(2.0)),
                (6, 3, json!("Zonificación Sísmica")),
                (7, 1, json!("Rd (final)=")),
                (7, 2, json!(4.0)),
                (7, 3, json!("No se le aplicó reducciones")),
                (8, 1, json!("Fa =")),
                (8, 2, json!(1.0)),
                (9, 1, json!("Fv =")),
                (9, 2, json!(1.3)),
                (10, 1, json!("SDS")),
                (10, 2, json!(7.521)),
                (10, 3, json!("Sds= Fa x 2/3 Ss x g")),
                (11, 1, json!("SD1")),
                (11, 2, json!(5.271)),
            ]),
        ),
        (
            "Imprimir (3)",
            hoja(&[
                (0, 0, json!("Período")),
                (0, 1, json!("Aceleración")),
                (0, 3, json!("Período")),
                (0, 4, json!("Aceleración")),
                (1, 0, json!(0.0)),
                (1, 1, json!(0.75)),
                (1, 3, json!(0.5)),
                (1, 4, json!(1.88)),
                (2, 0, json!(0.01)),
                (2, 1, json!(0.83)),
                (2, 3, json!(0.51)),
                (2, 4, json!(1.87)),
                (3, 0, json!("fin")),
                (4, 0, json!(9.0)),
                (4, 1, json!(9.0)),
            ]),
        ),
    ])
}

#[test]
fn espectro_se_lee_por_rotulos_y_no_por_posicion() {
    let e = espectro_de(&libro_espectro()).unwrap();
    assert_eq!(e["proyecto"], "Edificio de prueba");
    assert_eq!(e["uso"], "Apartamentos"); // de la hoja que rotula SDS, no de «Datos»
    assert_eq!(e["ubicacion"], "Ciudad X");
    for (clave, valor) in [
        ("pisos", 5.0),
        ("dx", 40.0),
        ("SDS", 7.521),
        ("SD1", 5.271),
        ("Fa", 1.0),
        ("Fv", 1.3),
    ] {
        assert_eq!(e[clave], valor, "{clave}");
    }
    assert_eq!(e["I"], "IV");
    assert_eq!(e["Z"], "2"); // los enteros no salen como «2.0»
    assert_eq!(e["Rd_final"], 4.0);
    assert_eq!(e["Rd_nota"], "No se le aplicó reducciones");
    assert!(e["Ss"].is_null()); // rótulo ausente: null, no un error
    assert_eq!(
        e.as_object().unwrap().keys().collect::<Vec<_>>(),
        [
            "proyecto",
            "uso",
            "ubicacion",
            "pisos",
            "h1",
            "hotros",
            "htotal",
            "dx",
            "dy",
            "I",
            "Z",
            "U",
            "S",
            "sistema",
            "Rd",
            "Rd_final",
            "Rd_nota",
            "Ss",
            "S1",
            "Fa",
            "Fv",
            "SDS",
            "SD1",
            "To",
            "Ts"
        ]
    );
}

#[test]
fn tabla_del_espectro_junta_las_columnas_y_se_detiene_en_la_primera_fila_no_numerica() {
    assert_eq!(
        tabla_espectro_de(&libro_espectro()),
        [(0.0, 0.75), (0.01, 0.83), (0.5, 1.88), (0.51, 1.87)]
    );
}

#[test]
fn espectro_sin_la_hoja_esperada_falla_con_mensaje_claro() {
    let error = espectro_de(&libro(vec![("Hoja1", hoja(&[(0, 0, json!("nada"))]))]))
        .unwrap_err()
        .to_string();
    assert!(error.contains("SDS"), "{error}");
}

#[test]
fn cuasiestatico_lee_pares_y_la_fila_de_escalado() {
    let l = libro(vec![(
        "Cuasiestatico",
        hoja(&[
            (0, 0, json!("CORTANTE BASAL")),
            (1, 0, json!("Carga Muerta:")),
            (1, 2, json!(3524.47)),
            (2, 0, json!("Entrepisos:")),
            (2, 1, json!(0.15)),
            (2, 2, json!(570.65)),
            (3, 0, json!("Carga Total de Edificio:")),
            (3, 2, json!(3618.13)),
            (4, 0, json!("Ta =")),
            (4, 1, json!(0.57)),
            (4, 3, json!("Ta =")),
            (4, 4, json!(0.58)),
            (5, 0, json!("V x-x =")),
            (5, 1, json!(693.47)),
            (5, 3, json!("V y-y =")),
            (5, 4, json!(700.0)),
            (6, 0, json!("V x-x (65%) =")),
            (6, 1, json!(450.76)),
            (7, 0, json!("Ex-x")),
            (7, 1, json!(504.99)),
            (7, 2, json!("OK")),
            (7, 3, json!(0.8926)),
            (8, 2, json!("Ct=")),
            (8, 3, json!(0.046)),
        ]),
    )]);
    let c = cuasi_de(&l).unwrap();
    assert_eq!(c["muerta"], 3524.47);
    assert_eq!(c["total"], 3618.13);
    assert_eq!(c["phi_entrepiso"], 0.15);
    assert_eq!(c["viva_entrepiso"], 570.65);
    assert_eq!(c["Ta"], json!([0.57, 0.58]));
    assert_eq!(c["Vx"], 693.47);
    assert_eq!(c["Vy"], 700.0);
    assert_eq!(c["Vx65"], 450.76);
    assert_eq!(c["Ct"], 0.046);
    assert_eq!(c["Ex"], json!([504.99, "OK", 0.8926]));
    assert!(c.get("Ey").is_none() && c["Vy65"].is_null());
    assert!(c["sistema"].is_null());
    assert_eq!(c["texto_cargas"], json!([]));
}

fn libro_art38() -> Libro {
    let mut celdas = vec![
        (1, 0, json!("Story")),
        (1, 1, json!("Point")),
        (1, 4, json!("Ratio X-X")),
        (1, 7, json!("Ratio Y-Y")),
    ];
    for (r, c, v) in [
        (2, 0, json!(2.0)),
        (2, 1, json!("A")),
        (2, 4, json!(1.01)),
        (2, 5, json!(1.02)),
        (2, 7, json!(1.10)),
        (2, 8, json!(1.11)),
        (2, 9, json!("Ok")),
        (2, 10, json!("Ok")),
        (3, 1, json!("B")),
        (3, 4, json!(9.0)),
        (4, 0, json!(1.0)),
        (4, 1, json!("A")),
        (4, 4, json!(1.04)),
        (4, 5, json!(1.04)),
        (4, 7, json!(1.05)),
        (4, 8, json!(1.06)),
        (4, 9, json!("Ok")),
        (5, 0, json!(0.0)), // nivel 0: celdas con error en la hoja real
        (5, 1, json!("A")),
    ] {
        celdas.push((r, c, v));
    }
    libro(vec![
        ("Point Drift ", hoja(&[])),
        ("Art.38(2)", hoja(&celdas)),
        ("Art.38(1)", hoja(&celdas)),
    ])
}

#[test]
fn art38_toma_una_fila_por_nivel_y_ordena_los_casos() {
    let casos = art38_de(&libro_art38()).unwrap();
    assert_eq!(casos[0]["caso"], "1");
    assert_eq!(casos[1]["caso"], "2");
    assert_eq!(casos[0]["hoja"], "Art.38(1)");
    let filas = casos[0]["filas"].as_array().unwrap();
    assert_eq!(filas.len(), 2);
    assert_eq!(
        filas[0],
        json!({"story": 2, "rx1": 1.01, "rx2": 1.02, "ry1": 1.10, "ry2": 1.11, "ok": ["Ok", "Ok"]})
    );
    assert_eq!(filas[1]["story"], 1);
}

#[test]
fn art38_sin_hojas_o_sin_encabezado_falla() {
    let error = art38_de(&libro_de(&[("Otra", json!([[]]))]))
        .unwrap_err()
        .to_string();
    assert!(error.contains("Art.38"), "{error}");
    let error = art38_de(&libro_de(&[("Art.38(1)", json!([["sin encabezado"]]))]))
        .unwrap_err()
        .to_string();
    assert!(error.contains("encabezado"), "{error}");
}

// ------------------------------------------------------------------ lector de archivos
#[test]
fn abrir_rechaza_archivo_inexistente_y_formato_desconocido() {
    let error = abrir(Path::new("no-existe.xls")).unwrap_err().to_string();
    assert!(error.contains("no existe"), "{error}");
    let raro = hojas_comun::escribir_zip("hoja.ods", &[("x", "x")]);
    let error = abrir(&raro).unwrap_err().to_string();
    assert!(error.contains("no admitido: .ods"), "{error}");
}

#[test]
fn abrir_un_archivo_danado_da_error_y_no_panico() {
    let carpeta = Path::new(env!("CARGO_TARGET_TMPDIR"));
    for nombre in ["danado.xlsx", "danado.xls"] {
        let ruta = carpeta.join(format!("{}-{nombre}", std::process::id()));
        std::fs::write(&ruta, b"esto no es una hoja de calculo").unwrap();
        let error = abrir(&ruta).unwrap_err().to_string();
        assert!(error.contains(nombre), "{error}");
    }
    let cortado = escribir_xlsx("cortado.xlsx", r#"<row r="1"><c r="A1""#, "");
    assert!(abrir(&cortado).is_err());
}

#[test]
fn xlsx_respeta_tipos_huecos_y_errores_de_celda() {
    let filas = concat!(
        r#"<row r="2"><c r="B2" t="s"><v>0</v></c><c r="C2"><v>5</v></c><c r="D2"><v>5.0</v></c>"#,
        r#"<c r="E2" t="b"><v>1</v></c><c r="F2" t="e"><v>#REF!</v></c>"#,
        r#"<c r="G2" t="str"><f>A1</f><v>texto</v></c><c r="H2"><f>A1</f></c>"#,
        r#"<c r="I2" t="inlineStr"><is><t>en linea</t></is></c></row>"#,
        r#"<row r="4"><c r="A4" s="1"><v>45904</v></c><c r="B4" s="2"><v>45904.5</v></c>"#,
        r#"<c r="C4" s="1" /></row>"#,
    );
    let compartidas = r#"<si><r><t>Uno &amp; </t></r><r><t>dos</t></r><rPh><t>no</t></rPh></si>"#;
    let libro = abrir(&escribir_xlsx("tipos.xlsx", filas, compartidas)).unwrap();
    let hoja = libro.hoja("Hoja Uno").unwrap();
    assert_eq!(hoja.len(), 4);
    assert!(hoja[0].is_empty() && hoja[2].is_empty());
    assert_eq!(
        hoja[1],
        [
            Celda::Vacia,
            Celda::from("Uno & dos"),
            Celda::Entero(5),
            Celda::Real(5.0),
            Celda::Logico(true),
            Celda::Error, // #REF!: sin valor, pero no en blanco
            Celda::from("texto"),
            Celda::Vacia,
            Celda::from("en linea"),
        ]
    );
    assert_eq!(
        hoja[3],
        [Celda::fecha(45904.0), Celda::fecha(45904.5), Celda::Vacia]
    );
}

#[test]
fn art38_conserva_el_nivel_con_una_relacion_que_no_es_un_numero() {
    let celdas = vec![
        (1, 0, json!("Story")),
        (1, 1, json!("Point")),
        (1, 4, json!("Ratio X-X")),
        (1, 7, json!("Ratio Y-Y")),
        (2, 0, json!(2.0)),
        (2, 1, json!("A")),
        (2, 4, json!("sin dato")),
        (2, 5, json!(1.02)),
        (2, 7, json!(1.10)),
        (2, 8, json!(1.11)),
        (2, 9, json!("Ok")),
        // Sin ninguna relación sigue siendo un nivel: sale sin valores.
        (3, 0, json!(1.0)),
        (3, 1, json!("A")),
        (3, 9, json!("Ok")),
    ];
    let casos = art38_de(&libro(vec![("Art.38(1)", hoja(&celdas))])).unwrap();
    let filas = casos[0]["filas"].as_array().unwrap();
    assert_eq!(filas.len(), 2);
    assert_eq!(
        filas[0],
        json!({"story": 2, "rx1": null, "rx2": 1.02, "ry1": 1.10, "ry2": 1.11, "ok": ["Ok"]})
    );
    assert_eq!(
        filas[1],
        json!({"story": 1, "rx1": null, "rx2": null, "ry1": null, "ry2": null, "ok": ["Ok"]})
    );
}

/// Hoja de espectro mínima con `fila` delante: su «Fa =» es el primero que se encuentra.
fn espectro_con(fila: Value) -> Value {
    json!([fila, ["SDS", 7.5], ["SD1", 5.2], ["Fa ="], [null, "Fv ="]])
}

#[test]
fn un_rotulo_sin_su_numero_no_toma_el_del_vecino() {
    let leer = |fila: Value| espectro_de(&libro_de(&[("E", espectro_con(fila))])).unwrap();
    // Fa = | #N/A | Fv = | 1.5: el 1.5 es de Fv.
    let e = leer(json!(["Fa =", {"error": "#N/A"}, "Fv =", 1.5]));
    assert!(e["Fa"].is_null(), "{e}");
    assert_eq!(e["Fv"], 1.5);
    // En blanco y luego otro rótulo: tampoco.
    assert!(leer(json!(["Fa =", null, "Fv =", 1.5]))["Fa"].is_null());
    // Un valor lógico no es el número, ni deja seguir.
    assert!(leer(json!(["Fa =", true, 1.5]))["Fa"].is_null());
    // Una celda en blanco, un «=» o una unidad no cortan la búsqueda.
    assert_eq!(leer(json!(["Fa =", null, "=", 1.2, "g"]))["Fa"], 1.2);
}

#[test]
fn el_error_de_formula_de_un_libro_tampoco_deja_tomar_el_numero_vecino() {
    let ruta =
        Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("{}-fa.xlsx", std::process::id()));
    let fila = json!(["Fa =", {"error": "#N/A"}, "Fv =", 1.5]);
    escribir_libro(&ruta, &[("E", espectro_con(fila))]);
    let libro = abrir(&ruta).unwrap();
    assert_eq!(libro.hoja("E").unwrap()[0][1], Celda::Error);
    let e = espectro_de(&libro).unwrap();
    assert!(e["Fa"].is_null(), "{e}");
    assert_eq!(e["Fv"], 1.5);
}

#[test]
fn el_segundo_numero_de_un_rotulo_tampoco_es_del_vecino() {
    let leer = |fila: Value| {
        let hoja = json!([
            ["CORTANTE BASAL"],
            fila,
            ["Carga Total de Edificio:", null, 3618.13],
            ["V x-x =", 693.47, null, "V y-y =", 700.0]
        ]);
        cuasi_de(&libro_de(&[("C", hoja)])).unwrap()
    };
    let c = leer(json!(["Techo", 0.1, "ton", 45.5]));
    assert_eq!(
        (&c["phi_techo"], &c["viva_techo"]),
        (&json!(0.1), &json!(45.5))
    );
    let c = leer(json!(["Techo", 0.1, "X=", 0.75]));
    assert!(c["viva_techo"].is_null(), "{c}");
    assert_eq!(c["X"], 0.75);
    let c = leer(json!(["Techo", 0.1, {"error": "#DIV/0!"}, 45.5]));
    assert_eq!(c["phi_techo"], 0.1);
    assert!(c["viva_techo"].is_null(), "{c}");
}

#[test]
fn art38_conserva_el_nivel_cuya_ultima_relacion_esta_vacia() {
    // La fila acaba en su última celda escrita: sin la segunda relación en Y es más corta.
    let hoja = json!([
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
        [2.0, "A", null, null, 1.01, 1.02, null, 1.10],
        [1.0, "A", null, null, 1.04, 1.04, null, 1.05, 1.06, "Ok"],
        ["nota suelta"]
    ]);
    let casos = art38_de(&libro_de(&[("Art.38(1)", hoja)])).unwrap();
    let filas = casos[0]["filas"].as_array().unwrap();
    assert_eq!(filas.len(), 2, "{filas:?}");
    assert_eq!(
        filas[0],
        json!({"story": 2, "rx1": 1.01, "rx2": 1.02, "ry1": 1.10, "ry2": null, "ok": []})
    );
    assert_eq!(filas[1]["ry2"], 1.06);
}
