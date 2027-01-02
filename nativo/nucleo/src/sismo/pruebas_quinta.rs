//! Casos de torsión por nivel, números que no pueden ser y la deriva de un nudo local. Sobre
//! el edificio inventado, con las cuentas a mano.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, calcular_con_sismica, cerca, reaccion, G};
use super::pruebas_alero::{barra, con_alero, con_piso_de_techo, lamina};
use super::{Salida, HAY_QUE_DECIDIR, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Barra, Etabs, FuerzaDePiso, Punto, Sismica};

pub(super) fn giro<'a>(s: &'a Salida, direccion: &str) -> &'a super::Giro {
    let suyo = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == direccion);
    suyo.expect("hay giro")
}

/// Un techo sin losa a la cota 19, de 80 m × 20 m, que recibe 300 kN en cada dirección. La
/// torsión de las losas va en «MT», ya con la fuerza que queda en la cubierta: al pie de cada
/// piso, 0.05 × 60 × 1 053.92 = 3 161.76; + 507.72 = 3 669.48; + 3 046.32 = 6 715.80; y
/// luego + 1 523.16 = 8 238.96 kN·m. La del techo, 0.05 × 80 × 300 = 1 200 kN·m, va en su propio
/// caso, «MC», aplicada en el techo: deja 1 200 kN·m al pie de todos los pisos.
pub(super) fn con_torsion_del_techo_aparte(g: &mut Sismica) {
    for (nombre, x, y) in [
        ("R1", -10.0, 0.0),
        ("R2", 70.0, 0.0),
        ("R3", -10.0, 20.0),
        ("R4", 70.0, 20.0),
    ] {
        let punto = Punto {
            x,
            y,
            z: 19.0,
            piso: "Techo".to_owned(),
        };
        g.puntos.insert(nombre.to_owned(), punto);
    }
    for (i, j) in [("R1", "R2"), ("R3", "R4"), ("R1", "R3"), ("R2", "R4")] {
        g.vigas.push(barra(&format!("correa {i}{j}"), i, j));
    }
    let fila = |piso: &str, caso: &str, v: [f64; 3]| FuerzaDePiso {
        piso: piso.to_owned(),
        caso: caso.to_owned(),
        vx: v[0] / G,
        vy: v[1] / G,
        t: v[2] / G,
    };
    g.fuerzas_de_piso
        .push(fila("Techo", "EX", [300.0, 0.0, 0.0]));
    g.fuerzas_de_piso
        .push(fila("Techo", "EY", [0.0, 300.0, 0.0]));
    let de_las_losas = [
        ("Cubierta", 3_161.76),
        ("N3", 3_669.48),
        ("N2", 6_715.80),
        ("N1", 8_238.96),
    ];
    for (piso, torsor) in de_las_losas {
        let suya = g
            .fuerzas_de_piso
            .iter_mut()
            .find(|f| f.piso == piso && f.caso == "MT");
        suya.unwrap().t = torsor / G;
        g.fuerzas_de_piso
            .push(fila(piso, "MC", [0.0, 0.0, 1_200.0]));
    }
    g.fuerzas_de_piso
        .push(fila("Techo", "MC", [0.0, 0.0, 1_200.0]));
    // «MC» gira cada nivel la cuarta parte que «MT».
    let de_mt = g.movimientos.de_caso["MT"].clone();
    let de_mc = de_mt
        .into_iter()
        .map(|(nudo, u)| (nudo, u.map(|x| x / 4.0)))
        .collect();
    g.movimientos.de_caso.insert("MC".to_owned(), de_mc);
}

pub(super) fn con_el_caso_mc(e: &mut Etabs) {
    con_piso_de_techo(e);
    e.cases.push(("MC".to_owned(), "Linear Static".to_owned()));
    e.base.insert("MC".to_owned(), reaccion("", 0.0, 0.0, 0.0));
}

pub(super) fn dos_casos(p: &mut Value) {
    p["casos"]["torsion_accidental"] = json!(["MT", "MC"]);
    p["torsion_por_niveles"] = json!([
        {"caso": "MT", "pisos": ["N1", "N2", "N3", "Cubierta"]},
        {"caso": "MC", "pisos": ["Techo"]}
    ]);
}

#[test]
fn la_torsion_de_cada_nivel_en_su_caso_deja_de_ser_una_estimacion() {
    let s = calcular_con_sismica(dos_casos, con_el_caso_mc, con_torsion_del_techo_aparte).unwrap();
    let t = s
        .giro_y_derivas
        .torsion_accidental
        .as_ref()
        .expect("hay torsión");
    // Cada caso lleva lo que se le pide: factor 1 en los dos.
    let de_mc = t
        .otros
        .iter()
        .find(|o| o.caso == "MC")
        .expect("está el caso de la cubierta");
    assert!(cerca(de_mc.momento_pedido_knm[1], 1_200.0, 1e-9) && cerca(de_mc.factor[1], 1.0, 1e-9));
    assert!(
        t.niveles.iter().all(|x| cerca(x.factor[1], 1.0, 1e-6)),
        "{:?}",
        t.niveles
    );
    // En la cubierta, entre N2 y ella, con la torsión +: el estático deriva 8 mm; «MT», 0.8 mm;
    // «MC», la cuarta parte, 0.2 mm. CIT = (8 + 0.8 + 0.2) / 8 = 1.125.
    let y = giro(&s, "Y");
    let fila = y
        .filas
        .iter()
        .find(|f| f.nivel == "Cubierta" && f.signo == "+")
        .unwrap();
    assert!(cerca(fila.cit, 1.125, 1e-9), "{}", fila.cit);
    assert!(
        !y.notas.iter().any(|n| n.contains("estimación")),
        "{:?}",
        y.notas
    );
    // Con un solo caso, la torsión del techo se estima llevándola a la losa, y se dice.
    let con_uno = |g: &mut Sismica| {
        con_torsion_del_techo_aparte(g);
        g.fuerzas_de_piso.retain(|f| f.caso != "MC");
    };
    let s = calcular_con_sismica(|_| {}, con_piso_de_techo, con_uno).unwrap();
    let y = giro(&s, "Y");
    let nota = y
        .notas
        .iter()
        .find(|n| n.contains("estimación"))
        .expect("se dice");
    assert!(
        nota.contains("«Techo»") && nota.contains("puede quedar corto"),
        "{nota}"
    );
}

#[test]
fn dos_casos_de_torsion_sin_decir_que_niveles_cubre_cada_uno_es_una_falta() {
    let sin_niveles = |p: &mut Value| p["casos"]["torsion_accidental"] = json!(["MT", "MC"]);
    let s =
        calcular_con_sismica(sin_niveles, con_el_caso_mc, con_torsion_del_techo_aparte).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "torsión accidental")
        .expect("falta");
    assert!(falta.lo_daria.contains("torsion_por_niveles"), "{falta:?}");
}

#[test]
fn una_combinacion_que_suma_valores_absolutos_no_es_una_del_codigo() {
    let absoluta =
        |e: &mut Etabs| e.combos.get_mut("U7 X").unwrap().tipo = "Absolute Add".to_owned();
    let s = calcular_con(|_| {}, absoluta).unwrap();
    let suya = s
        .comprobaciones
        .iter()
        .find(|c| c.que == "Combinaciones sísmicas")
        .unwrap();
    assert_eq!(suya.veredicto, NO_CUMPLE);
    assert!(
        suya.detalle.contains("«U7 X»") && suya.detalle.contains("Absolute Add"),
        "{}",
        suya.detalle
    );
}

#[test]
fn un_factor_o_una_altura_que_no_pueden_ser_son_errores() {
    let e = calcular_con(
        |p| p["casos"]["ex"] = json!({"caso": "SX", "factor": 1e6}),
        |_| {},
    );
    let e = e.unwrap_err().to_string();
    assert!(e.contains("«SX»") && e.contains("factor"), "{e}");
    let de_un_milimetro = |p: &mut Value| {
        p["niveles"] = json!([
            {"nombre": "Cubierta", "pisos": ["Cubierta"], "altura_m": 0.001, "motivo": "x"},
            {"nombre": "N3", "pisos": ["N3"]},
            {"nombre": "N2", "pisos": ["N2"]},
            {"nombre": "N1", "pisos": ["N1"]}
        ]);
    };
    let e = calcular_con(de_un_milimetro, |_| {})
        .unwrap_err()
        .to_string();
    assert!(e.contains("«Cubierta»") && e.contains("0.001"), "{e}");
}

#[test]
fn una_altura_sismica_adoptada_menor_que_el_nivel_mas_alto_es_una_falta() {
    // El libro pone la cubierta a 16 m; hn adoptada, 10 m.
    let s = calcular_con(
        |p| p["hn"] = json!({"valor": 10.0, "motivo": "prueba"}),
        |_| {},
    )
    .unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "altura sísmica hn")
        .expect("falta");
    assert!(
        falta.falta.contains("16") && falta.falta.contains("10"),
        "{falta:?}"
    );
    assert!(calculado().faltas.is_empty());
}

/// El techo con alero y, en el alero, la cabeza de un tubo que sube desde el suelo: el nudo
/// (30, −5, 19), que se mueve 60 mm con el estático y en el modo 1, con todo el techo en 10 a
/// 12 mm. Su pie, en (30, −5, 0.2), no se mueve.
fn con_tubo_en_el_alero(g: &mut Sismica) {
    con_alero([10.0, 10.0, 12.0, 10.0, 10.0])(g);
    let pie = Punto {
        x: 30.0,
        y: -5.0,
        z: 0.2,
        piso: "N1".to_owned(),
    };
    let cabeza = Punto {
        x: 30.0,
        y: -5.0,
        z: 19.0,
        piso: "Techo".to_owned(),
    };
    g.puntos.insert("PIE".to_owned(), pie);
    g.puntos.insert("CABEZA".to_owned(), cabeza);
    g.vigas.push(barra("correa del alero", "V2-0", "CABEZA"));
    g.riostras.push(Barra {
        nombre: "tubo".to_owned(),
        ..barra("tubo", "PIE", "CABEZA")
    });
    for (caso, nudos) in g.movimientos.de_caso.iter_mut() {
        let de_la_cabeza = if matches!(caso.as_str(), "EY" | "SY") {
            [0.0, 0.060]
        } else {
            [0.0; 2]
        };
        nudos.insert("PIE".to_owned(), [0.0; 2]);
        nudos.insert("CABEZA".to_owned(), de_la_cabeza);
    }
    let modales = g.movimientos.modales.get_mut("Modal").unwrap();
    modales.insert("PIE".to_owned(), vec![[0.0; 2]; 3]);
    // 60 mm en el modo 1: 0.060 / 0.02 de amplitud / 1000 del libro.
    modales.insert("CABEZA".to_owned(), vec![[0.0, 0.003], [0.0; 2], [0.0; 2]]);
}

#[test]
fn la_deriva_de_un_nudo_que_la_salida_llama_local_queda_por_decidir() {
    let s = calcular_con_sismica(lamina, con_piso_de_techo, con_tubo_en_el_alero).unwrap();
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("movimiento local") && a.contains("y = -5")));
    let y = s
        .giro_y_derivas
        .derivas
        .iter()
        .find(|d| d.direccion == "Y")
        .unwrap();
    // En el tubo: 60 mm en 18.8 m, 3.19 mm/m; la mayor de lo demás es 1.25 mm/m.
    let mayor = y.mayor.as_ref().unwrap();
    assert_eq!((mayor.x, mayor.y), (30.0, -5.0));
    assert!(y.mayor_es_local);
    let no_local = y.mayor_no_local.as_ref().expect("se da la mayor no local");
    assert!(no_local.la_que_rige() < mayor.la_que_rige());
    assert_eq!((no_local.x, no_local.y), (60.0, 20.0));
    // La local pasa del límite y la no local no: ni cumple ni incumple.
    assert!(mayor.la_que_rige() > y.limite.fraccion && no_local.la_que_rige() <= y.limite.fraccion);
    assert_eq!(y.veredicto, HAY_QUE_DECIDIR);
    let suya = s
        .comprobaciones
        .iter()
        .find(|c| c.que == "Deriva de diseño en Y")
        .unwrap();
    assert_eq!(suya.veredicto, HAY_QUE_DECIDIR);
    assert!(
        suya.detalle.contains("local") && suya.detalle.contains("x = 60"),
        "{}",
        suya.detalle
    );
    assert_eq!(s.estado, INCOMPLETO);
}
