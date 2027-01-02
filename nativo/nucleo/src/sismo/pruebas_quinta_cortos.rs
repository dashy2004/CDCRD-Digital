//! Combinaciones del libro que no se juzgan mal, y lo declarado dicho en su detalle. Sobre el
//! edificio inventado, con las cuentas a mano.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con};
use super::Salida;
use crate::etabs::Etabs;

fn combinaciones(s: &Salida) -> super::Comprobacion {
    let suya = s
        .comprobaciones
        .iter()
        .find(|c| c.que == "Combinaciones sísmicas");
    suya.expect("se comprueban").clone()
}

#[test]
fn una_pieza_que_solo_sirve_dentro_de_otra_combinacion_no_se_juzga_sola() {
    // «SISMO X» junta los dos casos espectrales y «U6 X» la nombra con 1.0: lo que se juzga es
    // «U6 X» ya abierta, que es la 6 con X al 100 %.
    let anidada = |e: &mut Etabs| {
        e.combos.insert(
            "SISMO X".to_owned(),
            super::edificio_pruebas::combo(&[("SX", 1.625), ("SY", 0.39)]),
        );
        let u6 = e.combos.get_mut("U6 X").unwrap();
        u6.terms.truncate(3);
        u6.terms.push(("SISMO X".to_owned(), 1.0));
    };
    let suya = combinaciones(&calcular_con(|_| {}, anidada).unwrap());
    assert_eq!(suya.veredicto, super::CUMPLE, "{}", suya.detalle);
    assert!(!suya.detalle.contains("«SISMO X»"));
}

#[test]
fn las_combinaciones_de_esfuerzos_admisibles_tienen_su_forma() {
    // La 8 de 2.4.3.1.2: 1.0·D + 0.7·Ev + 0.7·Eh. Con Ev = 0.144·D, la muerta va con
    // 1 + 0.7 × 0.144 = 1.1008; SX al 100 %, 0.7 × 1.625 = 1.1375; SY al 30 %, 0.7 × 0.39 = 0.273.
    let con_asd = |e: &mut Etabs| {
        let terminos = [
            ("Dead", 1.1008),
            ("SDL", 1.1008),
            ("SX", 1.1375),
            ("SY", 0.273),
        ];
        e.combos
            .insert("A8 X".to_owned(), super::edificio_pruebas::combo(&terminos));
    };
    let s = calcular_con(|_| {}, con_asd).unwrap();
    let suya = combinaciones(&s);
    assert_eq!(suya.veredicto, super::CUMPLE, "{}", suya.detalle);
    let leida = s
        .combinaciones
        .del_libro
        .iter()
        .find(|c| c.nombre == "A8 X")
        .unwrap();
    assert!(
        leida.lectura.as_ref().unwrap().contains("combinación 8"),
        "{:?}",
        leida.lectura
    );
}

#[test]
fn si_falta_la_7_o_una_direccion_las_combinaciones_no_cumplen_del_todo() {
    use super::HAY_QUE_APLICAR;
    let sin_la_7 = |e: &mut Etabs| {
        e.combos.shift_remove("U7 X");
        e.combos.shift_remove("U7 Y");
    };
    let suya = combinaciones(&calcular_con(|_| {}, sin_la_7).unwrap());
    assert_eq!(suya.veredicto, HAY_QUE_APLICAR);
    assert!(
        suya.detalle.contains("la 7 con X al 100 %"),
        "{}",
        suya.detalle
    );
    // Las dos direcciones al 100 % cubren de más: no es un incumplimiento, se avisa.
    let al_100 = |e: &mut Etabs| e.combos.get_mut("U7 X").unwrap().terms[3].1 = 1.3;
    let s = calcular_con(|_| {}, al_100).unwrap();
    assert_eq!(
        combinaciones(&s).veredicto,
        super::CUMPLE,
        "{}",
        combinaciones(&s).detalle
    );
    assert!(combinaciones(&s).detalle.contains("cubre de más"));
}

#[test]
fn lo_declarado_de_una_irregularidad_se_dice_en_su_detalle() {
    let s = calculado();
    let todas = s
        .irregularidades
        .verticales
        .iter()
        .chain(&s.irregularidades.en_planta);
    for id in ["V-3", "V-5", "V-6", "H-5"] {
        let suya = todas.clone().find(|i| i.id == id).unwrap();
        assert!(
            suya.detalle.starts_with("NO HAY") && suya.detalle.contains("declarado"),
            "{id}: {}",
            suya.detalle
        );
    }
    // Un diafragma declarado rígido se acepta, con el aviso de que no se contrastó.
    let rigido = |p: &mut Value| {
        p["diafragmas"] = json!([{"pisos": ["N1"], "clase": "rigido", "motivo": "losa maciza"}]);
    };
    let s = calcular_con(rigido, |_| {}).unwrap();
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("«N1»") && a.contains("2.10.3.3") && a.contains("no se contrastó")));
}
