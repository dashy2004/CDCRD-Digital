//! El papel de cada caso cuando su nombre engaña: se comprueba el tipo, ningún caso hace dos
//! papeles, las cargas de gravedad se suman y lo que queda sin asignar se avisa. Datos inventados.

mod bloque_comun;
mod documento_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;
mod nave_comun;

use documento_comun::{generar, hay, texto};
use etabs_comun::tabla;
use nave_comun::{asignados, con_caso, datos, falla, nave, veces, CASOS, REACCIONES};
use serde_json::{json, Value};

const SIN_PAPEL: &str = "no tienen papel asignado";

#[test]
fn la_nave_sale_completa_con_cada_caso_en_su_papel() {
    let g = generar(&datos("nave", &nave(), &asignados()));
    let t = texto(&g);
    hay(
        &t,
        &[
            "Dead|Linear Static|0.00|0.00|900.00|",
            "V18|Linear Static|0.00|0.00|10.00|",
            "W1|Linear Static|12.00|0.00|0.00|",
            "W6|Linear Static|8.00|8.00|0.00|",
            // El estático conserva lo leído; el espectral lleva su factor.
            "EX|Linear Static|100.00|0.00|0.00|",
            "SX|Response Spectrum|100.00|7.50|0.00|",
            "SY|Response Spectrum|5.50|77.00|0.00|",
            "EX|0.100|1,000.00|100.00|",
            "Vx por SX (ton)|Vy por SY (ton)|",
            "N2|62.50|44.00|0.002500|0.003300|",
            "V base SX (ton)|V base SY (ton)|",
            "Nave|1|1,000|0.710|100.0|77.0|0.00250|0.00330|",
            "viento, W1, W2, W3, W4, W5 y W6",
        ],
    );
    let todas = g.observaciones.join("\n");
    for ajeno in [SIN_PAPEL, "reacción nula", "no trae el tipo", "(«Ex»)"] {
        assert!(!todas.contains(ajeno), "sobra «{ajeno}» en:\n{todas}");
    }
}

#[test]
fn las_cargas_de_gravedad_se_suman_y_las_demas_no() {
    let t = texto(&generar(&datos("sumas", &nave(), &asignados())));
    hay(
        &t,
        &[
            "Total carga muerta|Suma con signo|0.00|0.00|1,000.00|",
            "Total carga viva|Suma con signo|0.00|0.00|180.00|",
        ],
    );
    for ajeno in ["Total viento", "Total sismo", "Total carga viva de techo"] {
        assert!(!t.contains(ajeno), "sobra «{ajeno}» en:\n{t}");
    }
}

#[test]
fn una_envolvente_no_se_suma() {
    let mut tablas = nave();
    // El paño 1 llega con máximo y mínimo: ya no tiene signo.
    let reacciones = tabla(&mut tablas, REACCIONES);
    reacciones.retain(|f| f[0] != "V01");
    reacciones.push(json!(["V01", "Max", 0, 0, 10]));
    reacciones.push(json!(["V01", "Min", 0, 0, 2]));
    let t = texto(&generar(&datos("envolvente", &tablas, &asignados())));
    hay(
        &t,
        &["Total carga muerta|", "No se suma la carga viva", "V01"],
    );
    assert!(!t.contains("Total carga viva|"), "{t}");
}

#[test]
fn por_costumbre_no_se_toma_un_caso_de_otro_tipo() {
    let g = generar(&datos("costumbre", &nave(), &Value::Null));
    let t = texto(&g);
    // «EX» lleva el nombre de costumbre del espectral, pero es estático.
    assert!(!t.contains("Vx por EX") && !t.contains("V base EX"), "{t}");
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "sismo espectral en X («Ex»)",
            "«EX» es de tipo «Linear Static»",
            "«EY» es de tipo «Linear Static»",
        ],
    );
}

#[test]
fn declarar_un_caso_de_otro_tipo_es_un_error() {
    let mut casos = asignados();
    casos["ex"] = json!("EX");
    casos["qx"] = json!("SX");
    let e = falla("tipo-ex", &nave(), &casos);
    for parte in ["«Nave»", "«EX»", "«ex»", "Linear Static", "espectral"] {
        assert!(e.contains(parte), "falta «{parte}»: {e}");
    }
    let mut casos = asignados();
    casos["qx"] = json!("SY");
    let e = falla("tipo-qx", &nave(), &casos);
    assert!(e.contains("«qx»") && e.contains("Response Spectrum"), "{e}");
    let mut casos = asignados();
    casos["muerta"] = json!(["Dead", "SX"]);
    casos["ex"] = Value::Null;
    let e = falla("tipo-muerta", &nave(), &casos);
    assert!(e.contains("«muerta»") && e.contains("«SX»"), "{e}");
}

#[test]
fn un_caso_en_dos_papeles_es_un_error() {
    let mut casos = asignados();
    casos["viva_techo"] = json!("v18");
    let e = falla("dos-papeles", &nave(), &casos);
    for parte in ["«Nave»", "«V18»", "«viva»", "«viva_techo»"] {
        assert!(e.contains(parte), "falta «{parte}»: {e}");
    }
}

#[test]
fn lo_declarado_no_se_repite_por_costumbre() {
    // «Live» y «LiveT» son nombres de costumbre de dos papeles; aquí los dos son carga viva.
    let mut tablas = nave();
    con_caso(&mut tablas, "Live", "Linear Static", [0.0, 0.0, 30.0]);
    con_caso(&mut tablas, "LiveT", "Linear Static", [0.0, 0.0, 20.0]);
    let mut casos = asignados();
    casos["viva"] = json!(["Live", "LiveT"]);
    let g = generar(&datos("costumbre-tomada", &tablas, &casos));
    let t = texto(&g);
    hay(&t, &["Total carga viva|Suma con signo|0.00|0.00|50.00|"]);
    assert_eq!(veces(&t, "LiveT|Linear Static|"), 1, "{t}");
}

#[test]
fn si_el_libro_no_trae_el_tipo_se_avisa() {
    let mut tablas = nave();
    tabla(&mut tablas, CASOS).retain(|f| f[0] != "SX" && f[0] != "SY");
    let g = generar(&datos("sin-tipo", &tablas, &asignados()));
    hay(&texto(&g), &["SX||100.00|7.50|0.00|"]);
    let todas = g.observaciones.join("\n");
    hay(&todas, &["no trae el tipo", "SX y SY"]);
    assert_eq!(veces(&todas, "no trae el tipo"), 1, "{todas}");
}

#[test]
fn los_casos_con_reaccion_y_sin_papel_van_en_una_sola_observacion() {
    let mut tablas = nave();
    con_caso(&mut tablas, "TEMP", "Linear Static", [0.0, -3.0, 5.0]);
    con_caso(&mut tablas, "NADA", "Linear Static", [0.0, 0.0, 0.001]);
    let g = generar(&datos("sin-papel", &tablas, &asignados()));
    let todas = g.observaciones.join("\n");
    hay(&todas, &[SIN_PAPEL, "TEMP (5.00 ton en FZ)"]);
    assert_eq!(veces(&todas, SIN_PAPEL), 1, "{todas}");
    // Ni el que no carga la base, ni las combinaciones, ni el caso modal, ni los asignados.
    let aviso = todas.lines().find(|o| o.contains(SIN_PAPEL)).unwrap();
    for ajeno in ["NADA", "DCon", "MODAL", "Dead", "V01", "SX"] {
        assert!(!aviso.contains(ajeno), "sobra «{ajeno}» en:\n{aviso}");
    }

    // Sin declarar nada, todos los que cargan la base salen juntos.
    let g = generar(&datos("sin-papel-todos", &nave(), &Value::Null));
    let todas = g.observaciones.join("\n");
    assert_eq!(veces(&todas, SIN_PAPEL), 1, "{todas}");
    hay(
        &todas,
        &[
            "CM (100.00 ton en FZ)",
            "V01 (10.00 ton en FZ)",
            "W4 (15.00 ton en FY)",
            "SX (80.00 ton en FX)",
        ],
    );
}

#[test]
fn un_caso_asignado_que_no_carga_la_base_se_avisa() {
    let mut tablas = nave();
    let reacciones = tabla(&mut tablas, REACCIONES);
    reacciones.retain(|f| f[0] != "V18");
    reacciones.push(json!(["V18", null, 0, 0, 0]));
    con_caso(&mut tablas, "TX", "Linear Static", [0.0, 0.0, 0.0]);
    let mut casos = asignados();
    casos["torsion_accidental"] = json!("TX");
    let g = generar(&datos("nula", &tablas, &casos));
    let todas = g.observaciones.join("\n");
    hay(&todas, &["reacción nula", "V18"]);
    assert_eq!(veces(&todas, "reacción nula"), 1, "{todas}");
    // La torsión accidental es un momento: no da fuerza en la base, y está asignada.
    let aviso = todas.lines().find(|o| o.contains("reacción nula"));
    assert!(aviso.is_some_and(|o| !o.contains("TX")), "{todas}");
    assert!(!todas.contains(SIN_PAPEL), "{todas}");
    hay(&texto(&g), &["torsión accidental, TX"]);
}

#[test]
fn lo_que_no_se_comprueba_se_dice_sin_citar_la_norma() {
    let g = generar(&datos("no-comprobado", &nave(), &asignados()));
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "no comprobado",
            "irregularidad torsional",
            "mínimo del cortante dinámico",
        ],
    );
    assert_eq!(veces(&todas, "no comprobado"), 1, "{todas}");
    let t = texto(&g);
    for ajeno in ["R-001", "Art. 38", "Art.38"] {
        assert!(!t.contains(ajeno), "sobra «{ajeno}» en:\n{t}");
    }
}
