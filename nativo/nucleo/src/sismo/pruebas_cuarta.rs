//! Lo que halló la tercera revisión: una losa declarada flexible sin contraste, combinaciones
//! mal armadas que cumplían, una riostra que se quedaba con la columna y un CIT estimado
//! pegado a un límite. Sobre el edificio inventado, con las cuentas a mano.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, calcular_con_sismica, cerca};
use super::{Salida, CUMPLE, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Barra, Punto, Sismica};

fn con_mas_giro(veces: f64) -> impl Fn(&mut Sismica) {
    move |g| {
        for u in g.movimientos.de_caso.get_mut("MT").unwrap().values_mut() {
            *u = u.map(|x| x * veces);
        }
    }
}

fn giro<'a>(s: &'a Salida, direccion: &str) -> &'a super::Giro {
    let suyo = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == direccion);
    suyo.expect("hay giro")
}

#[test]
fn g1_una_losa_declarada_flexible_se_contrasta_con_la_ecuacion_13() {
    // N2 con el estático en Y: puntas 10 mm y núcleos 4 mm. δMD = 6 mm, ΔPD = 10 mm: 0.6, que
    // no pasa de 2. Declararla flexible no la saca del CIT: no cumple, con la cifra.
    let declarada = |p: &mut Value| {
        p["diafragmas"] = json!([{
            "pisos": ["N2"], "clase": "flexible", "motivo": "así se quiere"
        }]);
    };
    let s = calcular_con_sismica(declarada, |_| {}, con_mas_giro(5.0)).unwrap();
    let y = giro(&s, "Y");
    assert!(
        y.filas.iter().any(|f| f.nivel == "N2"),
        "N2 sigue en el giro"
    );
    // Con la torsión cinco veces mayor, N2 da 1 + 0.1 × 5 = 1.50.
    assert!(cerca(y.cit, 1.5, 1e-9), "{}", y.cit);
    let suya = s
        .comprobaciones
        .iter()
        .find(|c| c.que.contains("declarado de «N2» en Y"));
    let suya = suya.expect("comprobación de lo declarado");
    assert_eq!(suya.veredicto, NO_CUMPLE);
    assert!(
        suya.detalle.contains("0.6000") && suya.detalle.contains("2.10.3.2.1"),
        "{}",
        suya.detalle
    );
}

#[test]
fn g3_unas_combinaciones_sismicas_mal_armadas_no_cumplen() {
    let de = |s: &Salida| {
        let suya = s
            .comprobaciones
            .iter()
            .find(|c| c.que == "Combinaciones sísmicas");
        suya.expect("se comprueban").clone()
    };
    // Las del edificio inventado están bien.
    let bien = de(&calculado());
    assert_eq!(bien.veredicto, CUMPLE);
    assert!(bien.detalle.contains("4 combinaciones"), "{}", bien.detalle);
    // Las dos direcciones al 30 %: SX con 0.4875 y SY con 0.39.
    let s = calcular_con(
        |_| {},
        |e| e.combos.get_mut("U7 X").unwrap().terms[2].1 = 0.4875,
    )
    .unwrap();
    let mal = de(&s);
    assert_eq!(mal.veredicto, NO_CUMPLE);
    assert!(
        mal.detalle.contains("«U7 X»") && mal.detalle.contains("al 30 %"),
        "{}",
        mal.detalle
    );
    // Sin Ev: la carga muerta de la 6 con 1.2 a secas.
    let sin_ev = |e: &mut crate::etabs::Etabs| {
        let combo = e.combos.get_mut("U6 Y").unwrap();
        combo.terms[0].1 = 1.2;
        combo.terms[1].1 = 1.2;
    };
    let mal = de(&calcular_con(|_| {}, sin_ev).unwrap());
    assert_eq!(mal.veredicto, NO_CUMPLE);
    assert!(
        mal.detalle.contains("«U6 Y»") && mal.detalle.contains("sin Ev"),
        "{}",
        mal.detalle
    );
    // Sin la dirección ortogonal.
    let sin_y = |e: &mut crate::etabs::Etabs| {
        e.combos.get_mut("U6 X").unwrap().terms.pop();
    };
    let mal = de(&calcular_con(|_| {}, sin_y).unwrap());
    assert!(
        mal.detalle.contains("«U6 X»") && mal.detalle.contains("ortogonal"),
        "{}",
        mal.detalle
    );
    // Una combinación sin sismo no cuenta: «U1» no aparece.
    assert!(!mal.detalle.contains("«U1»"));
}

#[test]
fn una_riostra_que_sale_del_nudo_de_una_columna_no_se_queda_con_ella() {
    // Del nudo de la columna A en N1 sale un tubo inclinado hasta (1, 1, 8). La columna A sigue
    // entera y el tubo añade un tramo.
    let con_tubo = |g: &mut Sismica| {
        let cabeza = Punto {
            x: 1.0,
            y: 1.0,
            z: 8.0,
            piso: "N2".to_owned(),
        };
        g.puntos.insert("Q".to_owned(), cabeza);
        g.riostras.push(Barra {
            nombre: "tubo".to_owned(),
            piso: "N2".to_owned(),
            i: "A4".to_owned(),
            j: "Q".to_owned(),
            seccion: "HSS".to_owned(),
        });
    };
    let antes = calculado();
    let s = calcular_con_sismica(|_| {}, |_| {}, con_tubo).unwrap();
    let tramos = |s: &Salida| {
        s.giro_y_derivas
            .derivas
            .iter()
            .map(|d| d.tramos)
            .collect::<Vec<_>>()
    };
    assert_eq!(
        tramos(&s),
        tramos(&antes).iter().map(|n| n + 1).collect::<Vec<_>>()
    );
}

#[test]
fn un_cit_estimado_a_menos_del_5_por_ciento_de_un_limite_no_se_clasifica_en_firme() {
    // En X el caso de torsión se lleva al ancho con un factor de 0.40: es una estimación. Con
    // la torsión 4.2309 veces mayor, N2 da 1 + 0.040180 × 4.2309 = 1.1700, a un 2.5 % de 1.20.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_mas_giro(4.2309)).unwrap();
    let x = giro(&s, "X");
    assert!(cerca(x.cit, 1.17, 1e-4), "{}", x.cit);
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "giro de la planta en X")
        .expect("falta");
    assert!(
        falta.falta.contains("estimación") && falta.falta.contains("1.20"),
        "{falta:?}"
    );
    assert!(x.notas.iter().any(|n| n.contains("estimación")));
    // En Y el caso ya lleva el 5 % del largo: no es estimación, y no hay esa falta.
    assert!(!s.faltas.iter().any(|f| f.dato == "giro de la planta en Y"));
}
