//! Un modelo que no llama a sus casos como de costumbre: qué hace cada uno se declara por bloque.
//! Datos inventados.

mod bloque_comun;
mod documento_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;

use bloque_comun::{escribir_modelo, Carpeta};
use cdcrd_nucleo::bloques::{Casos, Papel};
use cdcrd_nucleo::datos::{armar, fuentes_del_manifiesto, Datos};
use cdcrd_nucleo::proyecto::Contenido;
use documento_comun::{generar, hay, texto};
use etabs_comun::{modelo, tabla, Hojas};
use serde_json::{json, Value};

const SISMO_AUTO: &str = "Load Pattern Definitions - Auto Seismic - User Coefficient";
const MODAL: &str = "Modal Participating Mass Ratios";

/// Solo sismo espectral, y ningún nombre de costumbre salvo «Dead».
fn torre() -> Hojas {
    let mut t = modelo();
    t.retain(|(n, _)| *n != SISMO_AUTO && !n.starts_with("Concrete Joint"));
    *tabla(&mut t, "Load Pattern Definitions") = filas(json!([
        [
            "Name",
            "Is Auto Load",
            "Type",
            "Self Weight Multiplier",
            "Auto Load"
        ],
        [],
        ["Dead", "No", "Dead", 1],
        ["ACAB", "No", "Super Dead", 0],
        ["CV", "No", "Live", 0]
    ]));
    *tabla(&mut t, "Load Case Definitions - Summary") = filas(json!([
        ["Name", "Type"],
        [],
        ["MODOS", "Modal - Eigen"],
        ["Dead", "Linear Static"],
        ["ACAB", "Linear Static"],
        ["CV", "Linear Static"],
        ["SISX", "Response Spectrum"],
        ["SISY", "Response Spectrum"]
    ]));
    *tabla(&mut t, "Base Reactions") = filas(json!([
        ["Output Case", "Step Type", "FX", "FY", "FZ"],
        [null, null, "tonf", "tonf", "tonf"],
        ["Dead", null, 0, 0, 900],
        ["ACAB", null, 0, 0, 150],
        ["CV", null, 0, 0, 210],
        ["SISX", "Max", 81, 7, 0],
        ["SISY", "Max", 6, 72, 0]
    ]));
    *tabla(&mut t, "Story Drifts") = filas(json!([
        ["Story", "Output Case", "Direction", "Drift"],
        [],
        ["N2", "SISX", "X", 0.0031],
        ["N2", "SISY", "Y", 0.0042]
    ]));
    *tabla(&mut t, "Story Forces") = filas(json!([
        ["Story", "Output Case", "Location", "VX", "VY"],
        [null, null, null, "tonf", "tonf"],
        ["N2", "SISX", "Bottom", 55, 5],
        ["N2", "SISY", "Bottom", 4, 44]
    ]));
    *tabla(&mut t, MODAL) = modos(&[("MODOS", 0.71)]);
    t
}

fn filas(v: Value) -> Vec<Value> {
    v.as_array().unwrap().clone()
}

fn modos(casos: &[(&str, f64)]) -> Vec<Value> {
    let cabecera = json!([
        ["Case", "Mode", "Period", "UX", "UY", "UZ", "SumUX", "SumUY", "SumUZ", "RX", "RY", "RZ"],
        [null, null, "sec"]
    ]);
    let modo = |(caso, t): &(&str, f64)| json!([caso, 1, t, 0.95, 0.94, 0, 0.95, 0.94, 0, 0, 0, 0]);
    filas(cabecera)
        .into_iter()
        .chain(casos.iter().map(modo))
        .collect()
}

fn asignados() -> Value {
    json!({
        "muerta": ["Dead", "ACAB"], "viva": "CV", "ex": "SISX", "ey": "SISY", "modal": "MODOS"
    })
}

fn manifiesto(c: &Carpeta, tablas: &Hojas, casos: &Value) -> std::path::PathBuf {
    escribir_modelo(&c.0, tablas);
    let mut bloque = json!({"nombre": "Torre", "etabs_xlsx": "etabs.xlsx"});
    if !casos.is_null() {
        bloque["casos"] = casos.clone();
    }
    c.escribir("fuentes.json", &json!({ "bloques": [bloque] }).to_string())
}

fn datos(nombre: &str, tablas: &Hojas, casos: &Value) -> Datos {
    let c = Carpeta::nueva(nombre);
    armar(&manifiesto(&c, tablas, casos)).unwrap()
}

fn falla(nombre: &str, tablas: &Hojas, casos: &Value) -> String {
    let c = Carpeta::nueva(nombre);
    armar(&manifiesto(&c, tablas, casos))
        .unwrap_err()
        .to_string()
}

#[test]
fn el_capitulo_sale_completo_con_los_nombres_del_modelo() {
    let g = generar(&datos("propios", &torre(), &asignados()));
    let t = texto(&g);
    hay(
        &t,
        &[
            "Dead|Linear Static|0.00|0.00|900.00|",
            "ACAB|Linear Static|0.00|0.00|150.00|",
            "CV|Linear Static|0.00|0.00|210.00|",
            "SISX|Response Spectrum|81.00|7.00|0.00|",
            "Vx por SISX (ton)|Vy por SISY (ton)|Deriva X por SISX|Deriva Y por SISY|",
            "N2|55.00|44.00|0.003100|0.004200|",
            "V base SISX (ton)|V base SISY (ton)|",
            "Torre|1|—|0.710|81.0|72.0|0.00310|0.00420|1.270|—|",
            "1|0.710|0.9500|",
            "carga muerta, Dead y ACAB",
            "2.1  Reducción de la constante de torsión en vigas",
            "2.4  Diseño de elementos",
        ],
    );
    let todas = g.observaciones.join("\n");
    for ajeno in [
        "R-001",
        "Art. 38",
        "Sismo estático",
        "«Ex»",
        "«Qx»",
        "Auto Seismic",
        "cuasiest",
    ] {
        assert!(!t.contains(ajeno), "sobra «{ajeno}» en:\n{t}");
    }
    // El modelo no tiene viva de techo: es lo único que no se encuentra.
    hay(&todas, &["carga viva de techo («LiveT»)"]);
    assert!(
        !todas.contains("(«Dead»)") && !todas.contains("espectral en X («"),
        "{todas}"
    );
}

#[test]
fn sin_declararlos_se_proponen_los_casos_del_modelo() {
    let g = generar(&datos("sin-declarar", &torre(), &Value::Null));
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "carga viva («Live»)",
            "sismo espectral en X («Ex»)",
            "sismo espectral en Y («Ey»)",
            "Dead, ACAB, CV, SISX, SISY",
            "\"casos\": {\"viva\": \"…\"",
        ],
    );
    assert!(!todas.contains("«Qx»"), "{todas}"); // sin sismo estático es un modelo normal
    let t = texto(&g);
    hay(
        &t,
        &[
            "Dead|Linear Static|",
            "que la tabla no muestra: ACAB, CV, SISX, SISY",
            "1|0.710|",
        ],
    );
}

#[test]
fn un_caso_asignado_que_no_esta_es_un_error_con_los_que_hay() {
    let casos = json!({"ex": "SX", "ey": "SISY"});
    let e = falla("no-esta", &torre(), &casos);
    for parte in ["«Torre»", "«SX»", "«ex»", "Dead, ACAB, CV, SISX, SISY"] {
        assert!(e.contains(parte), "falta «{parte}»: {e}");
    }
    let e = falla("modal-no-esta", &torre(), &json!({"modal": "Modal"}));
    assert!(
        e.contains("«Modal»") && e.contains("MODOS") && !e.contains("SISX"),
        "{e}"
    );
    let e = falla("papel-ajeno", &torre(), &json!({"sismo_x": "SISX"}));
    assert!(e.contains("sismo_x") && e.contains("fuentes.json"), "{e}");
}

#[test]
fn los_nombres_se_buscan_sin_distinguir_mayusculas() {
    let mut t = modelo();
    for (_, filas) in &mut t {
        let otro = filas
            .to_string()
            .replace("\"Ex\"", "\"EX\"")
            .replace("\"Dead\"", "\"DEAD\"");
        *filas = serde_json::from_str(&otro).unwrap();
    }
    let g = generar(&datos("mayusculas", &t, &Value::Null));
    hay(
        &texto(&g),
        &[
            "DEAD||0.00|0.00|1,000.00|",
            "EX|Response Spectrum|100.00|",
            "Vx por EX (ton)",
        ],
    );
    assert!(!g.observaciones.join("\n").contains("(«Ex»)"));
}

#[test]
fn varios_casos_por_direccion_dan_su_envolvente() {
    let mut t = torre();
    tabla(&mut t, "Load Case Definitions - Summary").push(json!(["SISX2", "Response Spectrum"]));
    tabla(&mut t, "Base Reactions").push(json!(["SISX2", "Max", 95, 3, 0]));
    tabla(&mut t, "Story Drifts").push(json!(["N2", "SISX2", "X", 0.0029]));
    tabla(&mut t, "Story Forces").push(json!(["N2", "SISX2", "Bottom", 60, 5]));
    let mut casos = asignados();
    casos["ex"] = json!(["SISX", "SISX2"]);
    let doc = texto(&generar(&datos("varios-casos", &t, &casos)));
    hay(
        &doc,
        &[
            "SISX2|Response Spectrum|95.00|",
            "Vx por sismo X (ton)",
            "N2|60.00|44.00|0.003100|0.004200|",
            "el mayor de SISX y SISX2",
            "Torre|1|—|0.710|95.0|72.0|0.00310|",
        ],
    );
}

#[test]
fn el_sismo_estatico_se_asigna_por_su_patron() {
    let mut t = torre();
    t.push((
        SISMO_AUTO,
        json!([
            ["Name", "C", "Weight Used", "Base Shear"],
            [null, null, "tonf", "tonf"],
            ["SEX", 0.1, 1000, 100]
        ]),
    ));
    let mut casos = asignados();
    casos["qx"] = json!("SEX");
    let g = generar(&datos("estatico", &t, &casos));
    hay(
        &texto(&g),
        &["SEX|0.100|1,000.00|100.00|", "Torre|1|1,000|"],
    );
    // Sin asignarlo, se dice cuáles hay.
    let g = generar(&datos("estatico-sin", &t, &asignados()));
    hay(
        &g.observaciones.join("\n"),
        &["sismo estático en X («Qx»)", "SEX", "\"qx\": \"…\""],
    );
}

#[test]
fn de_varios_casos_modales_se_usa_el_asignado() {
    let mut t = torre();
    tabla(&mut t, "Load Case Definitions - Summary").push(json!(["RITZ", "Modal - Ritz"]));
    *tabla(&mut t, MODAL) = modos(&[("MODOS", 0.71), ("RITZ", 0.69)]);
    let mut casos = asignados();
    casos["modal"] = json!("RITZ");
    let doc = texto(&generar(&datos("ritz", &t, &casos)));
    hay(&doc, &["1|0.690|", "Torre|1|—|0.690|", "1 de 1 modos"]);
    assert!(!doc.contains("1|0.710|"), "{doc}");
    // Sin asignar no se mezclan: vale el primero, y se dice.
    casos.as_object_mut().unwrap().remove("modal");
    let g = generar(&datos("dos-modales", &t, &casos));
    let doc = texto(&g);
    assert!(
        doc.contains("1|0.710|") && !doc.contains("1|0.690|"),
        "{doc}"
    );
    hay(
        &g.observaciones.join("\n"),
        &["2 casos modales", "MODOS, RITZ", "\"modal\": \"…\""],
    );
}

#[test]
fn el_proyecto_guarda_los_casos_y_los_anteriores_siguen_abriendo() {
    let c = Carpeta::nueva("proyecto-casos");
    let fuentes = fuentes_del_manifiesto(&manifiesto(&c, &torre(), &asignados())).unwrap();
    let casos = &fuentes.bloques[0].casos;
    assert_eq!(casos.de(Papel::Muerta), ["Dead", "ACAB"]);
    assert_eq!(casos.de(Papel::EspectralX), ["SISX"]);
    assert!(casos.de(Papel::VivaTecho).is_empty());

    let ruta = c.0.join("a.cdcrd");
    let p = Contenido {
        fuentes,
        ..Contenido::default()
    };
    let p = Contenido {
        lectura: p.leer().unwrap(),
        ..p
    };
    p.guardar(&ruta).unwrap();
    assert_eq!(Contenido::abrir(&ruta).unwrap(), p);
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(v["version"], 4);
    assert_eq!(v["bloques"][0]["casos"]["viva"], json!(["CV"]));

    // Uno de antes no trae la clave; y reasignar un caso no es que cambiara la lectura.
    v["version"] = json!(3);
    v["bloques"][0].as_object_mut().unwrap().remove("casos");
    std::fs::write(&ruta, v.to_string()).unwrap();
    let viejo = Contenido::abrir(&ruta).unwrap();
    assert_eq!(viejo.fuentes.bloques[0].casos, Casos::default());
    let leido = viejo.leer().unwrap();
    assert!(leido.bloques[0].casos.es_vacio());
    assert_eq!(leido.cambios(&viejo.lectura), None);
    viejo.guardar(&ruta).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(v["version"], 3);
}

#[test]
fn un_bloque_en_json_lleva_sus_casos() {
    let datos = datos("json-casos", &torre(), &asignados());
    let v = serde_json::to_value(&datos).unwrap();
    assert_eq!(v["bloques"][0]["casos"]["ex"], json!(["SISX"]));
    let vuelta: Datos = serde_json::from_value(v).unwrap();
    assert_eq!(texto(&generar(&vuelta)), texto(&generar(&datos)));
}
