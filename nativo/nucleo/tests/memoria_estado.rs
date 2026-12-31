//! Lo que la memoria dice cuando el diseño de ETABS no es utilizable, cuando el viento va en
//! patrones de otro tipo y cuando el sismo estático no cuadra con el espectral. Datos inventados.

mod bloque_comun;
mod documento_comun;
mod estado_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;
mod nave_comun;

use bloque_comun::{escribir_modelo, Carpeta};
use cdcrd_nucleo::datos::{armar, fuentes_del_manifiesto, Datos};
use cdcrd_nucleo::proyecto::Contenido;
use documento_comun::{generar, hay, texto};
use estado_comun::{
    con_columnas_en_diseno, con_licencia, con_nudos_sin_revisar, con_tipo_de_patron, LICENCIA,
};
use etabs_comun::Hojas;
use nave_comun::{asignados, datos, manifiesto, nave, veces};
use serde_json::{json, Value};

const SIN_VIENTO: &str = "no define ningún patrón de carga de viento";
const NO_CUADRA: &str = "la reacción en la base del sismo estático";

fn observaciones(tablas: &Hojas, casos: &Value, nombre: &str) -> String {
    generar(&datos(nombre, tablas, casos))
        .observaciones
        .join("\n")
}

#[test]
fn una_tabla_de_nudos_sin_revisar_no_se_imprime() {
    let mut tablas = nave();
    con_nudos_sin_revisar(&mut tablas);
    let g = generar(&datos("nudos-sin-revisar", &tablas, &asignados()));
    let t = texto(&g);
    hay(
        &t,
        &["No se imprime la tabla de nudos de ETABS: ETABS no revisó ninguno de sus 2 elementos."],
    );
    assert!(!t.contains("Verificación de nudos por nivel"), "{t}");
    // En el resumen no sale «0 nudos por encima»: no se sabe.
    let resumen = t.lines().find(|l| l.starts_with("Nave|1|")).unwrap();
    assert!(resumen.ends_with("|—|"), "{resumen}");
    let todas = g.observaciones.join("\n");
    assert_eq!(
        veces(&todas, "nudos de ETABS no es utilizable"),
        1,
        "{todas}"
    );
}

#[test]
fn las_columnas_en_modo_de_diseno_se_explican_una_vez() {
    let mut tablas = nave();
    con_columnas_en_diseno(&mut tablas, ["No Message", "See Errors"]);
    let g = generar(&datos("columnas-diseno", &tablas, &asignados()));
    let t = texto(&g);
    hay(
        &t,
        &[
            "Verificación de columnas por nivel y sección",
            "Columnas en modo de diseño",
            "N2|C1|2|—|—|34.0|",
        ],
    );
    assert!(!t.contains("Columnas en modo de verificación"), "{t}");
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "2 de 2 columnas están en modo «Design»",
            "1 de 2 columnas terminan con error de diseño",
        ],
    );
    assert_eq!(veces(&todas, "modo «Design»"), 1, "{todas}");
}

#[test]
fn una_tabla_de_columnas_toda_en_error_no_se_imprime() {
    let mut tablas = nave();
    con_columnas_en_diseno(&mut tablas, ["See Errors", "Error: See Message"]);
    let g = generar(&datos("columnas-error", &tablas, &asignados()));
    let t = texto(&g);
    hay(
        &t,
        &["No se imprime la tabla de columnas de ETABS: sus 2 elementos terminan con error de diseño."],
    );
    assert!(!t.contains("Verificación de columnas por nivel"), "{t}");
    let todas = g.observaciones.join("\n");
    assert!(!todas.contains("2 de 2 columnas terminan"), "{todas}");
}

#[test]
fn el_viento_en_patrones_de_otro_tipo_no_se_da_por_ausente() {
    let mut sin_viento = asignados();
    sin_viento.as_object_mut().unwrap().remove("viento");
    // Con patrones «Other» no se sabe: no se afirma que falte.
    let mut tablas = nave();
    con_tipo_de_patron(&mut tablas, "Wind", "Other");
    let todas = observaciones(&tablas, &sin_viento, "viento-other");
    assert!(!todas.contains(SIN_VIENTO), "{todas}");
    // Sin ninguno que pueda serlo, falta; salvo que el papel de viento esté declarado.
    let mut tablas = nave();
    con_tipo_de_patron(&mut tablas, "Wind", "Live");
    hay(
        &observaciones(&tablas, &sin_viento, "viento-falta"),
        &[SIN_VIENTO],
    );
    let todas = observaciones(&tablas, &asignados(), "viento-declarado");
    assert!(!todas.contains(SIN_VIENTO), "{todas}");
}

#[test]
fn el_estatico_que_no_cuadra_con_el_espectral_se_avisa_sin_culpar_a_ninguno() {
    // En X cuadran: 80 × 1.25 = 100. En Y no: 70 × 1.1 = 77 frente a 100.
    let todas = observaciones(&nave(), &asignados(), "no-cuadra");
    hay(
        &todas,
        &[
            "en Y, la reacción en la base del sismo estático EY (100.00 ton) y la del espectral SY con su factor \
             (77.00 ton) difieren 29.9 %",
            "no dice cuál de las dos hay que corregir",
            "«peso_en_la_base»",
        ],
    );
    assert_eq!(veces(&todas, NO_CUADRA), 1, "{todas}");
}

fn con_peso_en_la_base(nombre: &str, peso: Option<f64>) -> Datos {
    let mut casos = asignados();
    casos["ex"] = json!({"caso": "SX", "factor": 1.5625});
    casos["ey"] = json!({"caso": "SY", "factor": 1.25});
    let mut tablas = nave();
    // El espectral escalado da 125 en X y 87.5 en Y; el estático, 100 y 70.
    let reacciones = etabs_comun::tabla(&mut tablas, nave_comun::REACCIONES);
    reacciones.retain(|f| f[0] != "EY");
    reacciones.push(json!(["EY", null, 0, -70, 0]));
    let c = Carpeta::nueva(nombre);
    escribir_modelo(&c.0, &tablas);
    let mut bloque = json!({"nombre": "Nave", "etabs_xlsx": "etabs.xlsx", "casos": casos});
    if let Some(peso) = peso {
        bloque["peso_en_la_base"] = json!(peso);
    }
    let ruta = c.escribir("fuentes.json", &json!({ "bloques": [bloque] }).to_string());
    armar(&ruta).unwrap()
}

#[test]
fn con_el_peso_en_la_base_declarado_cuadra_y_no_se_avisa() {
    // W = 1000 ton y 200 caen en la base: el estático es el 80 % del espectral escalado.
    let g = generar(&con_peso_en_la_base("peso-base", Some(200.0)));
    let todas = g.observaciones.join("\n");
    assert!(!todas.contains(NO_CUADRA), "{todas}");
    hay(
        &texto(&g),
        &["En X, el sismo estático da 100.00 ton en la base y el espectral con su factor, 125.00 ton"],
    );
    // Sin declararlo se avisa en las dos direcciones; y con uno que no lo explica, también.
    let g = generar(&con_peso_en_la_base("sin-peso-base", None));
    assert_eq!(veces(&g.observaciones.join("\n"), NO_CUADRA), 2);
    let g = generar(&con_peso_en_la_base("otro-peso-base", Some(50.0)));
    let todas = g.observaciones.join("\n");
    assert_eq!(veces(&todas, NO_CUADRA), 2, "{todas}");
    hay(
        &todas,
        &["Con el peso declarado en la base (50.00 ton) se esperaban 118.75 ton"],
    );
    // Declarado, pero sin el peso sísmico en el reporte: no se vuelve a pedir lo que ya está.
    let mut datos = con_peso_en_la_base("sin-peso-sismico", Some(200.0));
    datos.bloques[0].etabs.auto_seis.clear();
    let todas = generar(&datos).observaciones.join("\n");
    hay(
        &todas,
        &["El peso declarado en la base no se pudo comprobar"],
    );
    assert!(!todas.contains("declare «peso_en_la_base»"), "{todas}");
}

#[test]
fn el_numero_de_licencia_no_llega_al_proyecto_ni_al_documento() {
    let mut tablas = nave();
    con_licencia(&mut tablas);
    let c = Carpeta::nueva("licencia");
    let fuentes = fuentes_del_manifiesto(&manifiesto(&c, &tablas, &asignados())).unwrap();
    let p = Contenido {
        fuentes,
        ..Contenido::default()
    };
    let p = Contenido {
        lectura: p.leer().unwrap(),
        ..p
    };
    let ruta = c.0.join("a.cdcrd");
    p.guardar(&ruta).unwrap();
    let guardado = std::fs::read_to_string(&ruta).unwrap();
    assert!(!guardado.contains(LICENCIA) && guardado.contains("ETABS v23.3.0"));
    let g = generar(&datos("licencia-doc", &tablas, &asignados()));
    let escrito = format!("{}{}", texto(&g), g.observaciones.join("\n"));
    assert!(!escrito.contains(LICENCIA), "{escrito}");
}
