//! Irregularidades en planta (Tabla 12) y diafragma de los niveles con losa, sobre el edificio
//! inventado: planta de 60 m × 20 m, con las cuentas a mano a la vista.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, calcular_con_sismica, cerca};
use super::edificio_sismica::nudo;
use super::pruebas_tercera::pano;
use super::{
    Irregularidad, Salida, COMPLETO, CUMPLE, HAY, INCOMPLETO, NO_CUMPLE, NO_HAY, SIN_COMPROBAR,
};
use crate::etabs::{AreaAsignada, Machon, Punto, Sismica};

fn de<'a>(s: &'a Salida, id: &str) -> &'a Irregularidad {
    let todas = s
        .irregularidades
        .en_planta
        .iter()
        .chain(&s.irregularidades.verticales);
    todas
        .clone()
        .find(|i| i.id == id)
        .expect("está la irregularidad")
}

fn comprobada<'a>(s: &'a Salida, id: &str) -> &'a super::Comprobacion {
    let suya = s.comprobaciones.iter().find(|c| c.que.starts_with(id));
    suya.expect("tiene comprobación")
}

/// Quita del proyecto lo declarado de unas irregularidades, para que se midan.
fn sin_declarar(ids: &'static [&'static str]) -> impl Fn(&mut Value) {
    move |p| {
        let declaradas = p["irregularidades"].as_object_mut().unwrap();
        for id in ids {
            declaradas.remove(*id);
        }
    }
}

/// N2 en L: un paño de 40 × 20 y otro de 20 × 10, de x = 40 a x = 60 y de y = 0 a y = 10.
/// Falta la esquina de x = 40 a 60, y = 10 a 20.
pub(super) fn con_planta_en_l(g: &mut Sismica) {
    for (nombre, x) in [("J8", 60.0), ("K8", 40.0)] {
        let punto = Punto {
            x,
            y: 10.0,
            z: 8.0,
            piso: "N2".to_owned(),
        };
        g.puntos.insert(nombre.to_owned(), punto);
    }
    let completa = ["A", "C", "D", "B"];
    let mut losas = vec![
        pano("N1", 4.0, completa),
        pano("N2", 8.0, ["A", "G", "H", "B"]),
        pano("N3", 12.0, ["E", "G", "H", "F"]),
        pano("Cubierta", 16.0, completa),
    ];
    let mut brazo = pano("N2", 8.0, ["G", "C", "G", "G"]);
    brazo.puntos = vec![
        nudo("G", 8.0),
        nudo("C", 8.0),
        "J8".to_owned(),
        "K8".to_owned(),
    ];
    losas.push(brazo);
    g.losas = Some(losas);
}

#[test]
fn una_planta_en_l_tiene_esquina_reentrante() {
    // Desde la esquina (60, 20): Xp = 20 m de Dx = 60 m, 0.3333; Yp = 10 m de Dy = 20 m, 0.5.
    // Las dos pasan de 0.20.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_planta_en_l).unwrap();
    let h2 = de(&s, "H-2");
    assert_eq!((h2.estado, h2.nivel.as_deref()), (HAY, Some("N2")));
    assert!(cerca(h2.medido.unwrap(), 20.0 / 60.0, 1e-9) && h2.limite == Some(0.20));
    assert!(
        h2.detalle.starts_with("HAY esquina reentrante en «N2»"),
        "{}",
        h2.detalle
    );
    let (_, entrante) = s
        .irregularidades
        .entrantes
        .iter()
        .find(|(piso, _)| piso == "N2")
        .unwrap();
    assert_eq!(
        (entrante.proyeccion_x_m, entrante.proyeccion_y_m),
        (20.0, 10.0)
    );
    assert_eq!(entrante.esquina, "x máxima, y máxima");
    // En la categoría D se permite, y exige el 25 % de 2.10.4.1.1.
    let comprobacion = comprobada(&s, "H-2");
    assert_eq!(comprobacion.veredicto, CUMPLE);
    assert!(
        comprobacion.detalle.contains("25 %"),
        "{}",
        comprobacion.detalle
    );
    let exigencia = s
        .irregularidades
        .exigencias
        .iter()
        .find(|e| e.cita.numeral == "2.10.4.1.1");
    assert!(exigencia.expect("se exige").por.contains(&"H-2"));
    assert!(s.irregularidades.recuento.hay.contains(&"H-2"));
    // La planta rectangular no la tiene: hay un nudo en cada esquina.
    let regular = calculado();
    assert_eq!(de(&regular, "H-2").estado, NO_HAY);
    assert!(de(&regular, "H-2").detalle.starts_with("NO HAY"));
}

#[test]
fn sin_los_panos_la_discontinuidad_del_diafragma_no_se_puede_comprobar() {
    let s = calcular_con(sin_declarar(&["H-3"]), |_| {}).unwrap();
    let h3 = de(&s, "H-3");
    assert_eq!(h3.estado, SIN_COMPROBAR);
    assert!(h3.tablas_de_etabs.contains("Floor Object Connectivity"));
    assert!(
        h3.falta.as_ref().unwrap().contains("no trae los paños"),
        "{:?}",
        h3.falta
    );
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato.starts_with("H-3"))
        .expect("falta");
    assert!(falta.lo_daria.contains("Floor Object Connectivity"));
    assert!(s.irregularidades.recuento.sin_comprobar.contains(&"H-3"));
    assert!(!s.comprobaciones.iter().any(|c| c.que.starts_with("H-3")));
    // Declarada con su motivo, se aplica lo declarado y se dice.
    let declarada = calculado();
    let h3 = de(&declarada, "H-3");
    assert_eq!((h3.estado, declarada.estado), (NO_HAY, COMPLETO));
    assert!(h3.declarado.as_ref().unwrap().contains("losas macizas"));
}

fn muro(piso: &str, nombre: &str, x: f64) -> Machon {
    Machon {
        piso: piso.to_owned(),
        nombre: nombre.to_owned(),
        angulo: 90.0,
        ancho: [20.0; 2],
        espesor: [0.3; 2],
        centro: [[x, 10.0, 0.0]; 2],
    }
}

/// El muro «M2», en x = 40, en los cuatro pisos, y otros que se añaden.
fn con_muros(otros: Vec<Machon>) -> impl Fn(&mut Sismica) {
    move |g| {
        let mut machones: Vec<Machon> = ["Cubierta", "N3", "N2", "N1"]
            .iter()
            .map(|piso| muro(piso, "M2", 40.0))
            .collect();
        machones.extend(otros.clone());
        g.machones = Some(machones);
    }
}

#[test]
fn un_muro_que_no_baja_es_un_desfase_en_el_plano_y_no_se_permite() {
    // «M1», de 20 m, está en N2 y no en N1: sus 20 m quedan sin muro debajo.
    let medir = sin_declarar(&["H-4", "V-4", "H-5"]);
    let s = calcular_con_sismica(medir, |_| {}, con_muros(vec![muro("N2", "M1", 20.0)])).unwrap();
    let v4 = de(&s, "V-4");
    assert_eq!(
        (v4.estado, v4.nivel.as_deref(), v4.medido),
        (HAY, Some("N2"), Some(20.0))
    );
    assert!(
        v4.detalle.contains("no tienen ningún muro debajo"),
        "{}",
        v4.detalle
    );
    assert_eq!(s.irregularidades.muros_discontinuos[0].tipo, "no baja");
    let comprobacion = comprobada(&s, "V-4");
    assert_eq!(comprobacion.veredicto, NO_CUMPLE);
    assert!(
        comprobacion.detalle.contains("2.10.4.2.3"),
        "{}",
        comprobacion.detalle
    );
    assert!(s.no_cumple());
    // Fuera del plano no hay nada, y todos van en Y.
    assert_eq!(
        (de(&s, "H-4").estado, de(&s, "H-5").estado),
        (NO_HAY, NO_HAY)
    );
    let de_omega = s
        .irregularidades
        .exigencias
        .iter()
        .find(|e| e.cita.numeral == "2.10.6.4");
    assert!(de_omega.expect("se exige Ω0").que.contains("Ω0 = 2.5"));
}

#[test]
fn un_muro_corrido_fuera_de_su_plano_es_h_4_y_uno_girado_h_5() {
    // «M3» está en x = 20 en N2 y en x = 23 en N1: 3 m fuera de su plano. «M4» va a 75°.
    let girado = Machon {
        angulo: 75.0,
        ..muro("N1", "M4", 50.0)
    };
    let otros = vec![muro("N2", "M3", 20.0), muro("N1", "M3", 23.0), girado];
    let medir = sin_declarar(&["H-4", "V-4", "H-5"]);
    let s = calcular_con_sismica(medir, |_| {}, con_muros(otros)).unwrap();
    let h4 = de(&s, "H-4");
    assert_eq!(h4.estado, HAY);
    assert!(cerca(h4.medido.unwrap(), 3.0, 1e-9));
    assert_eq!(comprobada(&s, "H-4").veredicto, NO_CUMPLE);
    let h5 = de(&s, "H-5");
    assert_eq!(h5.estado, HAY);
    assert!(cerca(h5.medido.unwrap(), 15.0, 1e-9));
    // H-5 no tiene requisitos propios: se permite.
    assert_eq!(comprobada(&s, "H-5").veredicto, CUMPLE);
    // Sin la tabla de los muros, en un sistema de muros no se puede comprobar.
    let s = calcular_con(sin_declarar(&["H-4", "V-4", "H-5"]), |_| {}).unwrap();
    for id in ["H-4", "V-4", "H-5"] {
        assert_eq!(de(&s, id).estado, SIN_COMPROBAR, "{id}");
        assert!(
            de(&s, id)
                .falta
                .as_ref()
                .unwrap()
                .contains("Pier Section Properties"),
            "{id}"
        );
    }
}

fn con_losas_de_concreto(g: &mut Sismica) {
    for piso in ["N1", "N2", "N3", "Cubierta"] {
        g.areas.push(AreaAsignada {
            nombre: String::new(),
            piso: piso.to_owned(),
            seccion: "Losa 20".to_owned(),
            tipo: "Slab".to_owned(),
        });
    }
}

#[test]
fn el_diafragma_de_una_losa_alargada_queda_en_el_limite_de_la_relacion_de_aspecto() {
    // 60 m entre 20 m es 3.0000: no pasa de 3, pero está en el límite y se avisa. En N1, con el
    // estático en Y: puntas 4 mm y núcleos 2 mm; δMD = 2 mm, ΔPD = 4 mm, cociente 0.5.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_losas_de_concreto).unwrap();
    let de_losa = |s: &Salida, nivel: &str, direccion: &str| {
        let suyo = s.irregularidades.diafragmas.iter();
        suyo.clone()
            .find(|d| d.nivel == nivel && d.direccion == direccion)
            .unwrap()
            .clone()
    };
    let n1 = de_losa(&s, "N1", "Y");
    assert_eq!((n1.clase, n1.cita.numeral), ("rígido", "2.10.3.3"));
    assert_eq!(n1.relacion_de_aspecto, Some(3.0));
    assert!(cerca(
        n1.ecuacion_13.as_ref().unwrap().entre_extremos.cociente,
        0.5,
        1e-9
    ));
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("«N1»") && a.contains("relación de aspecto es 3.0000")));
    assert_eq!(
        s.irregularidades.diafragmas.len(),
        8,
        "cuatro losas por dos direcciones"
    );
    // Sin saber de qué es la losa no se puede dar por rígida: semirrígido, y se dice.
    let sin_areas = calculado();
    let n1 = de_losa(&sin_areas, "N1", "Y");
    assert_eq!(n1.clase, "semirrígido");
    assert!(n1.por_que.contains("de qué es la losa"), "{}", n1.por_que);
    // Con desfase fuera del plano declarado, tampoco.
    let con_h4 = |p: &mut Value| {
        p["irregularidades"]["H-4"] = json!({
            "hay": true, "motivo": "un muro se corre en planta",
            "el_elemento_discontinuo_es_columna": false
        });
    };
    let s = calcular_con_sismica(con_h4, |_| {}, con_losas_de_concreto).unwrap();
    let n1 = de_losa(&s, "N1", "Y");
    assert_eq!(n1.clase, "semirrígido");
    assert!(
        n1.por_que.contains("hay desfase fuera del plano (H-4)"),
        "{}",
        n1.por_que
    );
}

#[test]
fn sin_declarar_nada_lo_que_no_se_mide_se_cuenta_y_no_da_completo() {
    let vacio = |p: &mut Value| p["irregularidades"] = json!({});
    let s = calcular_con(vacio, |_| {}).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let recuento = &s.irregularidades.recuento;
    assert_eq!(
        recuento.sin_comprobar,
        ["H-1", "H-3", "H-4", "H-5", "V-3", "V-4", "V-5", "V-6"]
    );
    assert_eq!(recuento.no_hay, ["H-2"]);
    // H-1: el CIT no pasa de 1.20, pero falta la otra causa de la Tabla 12.
    let h1 = de(&s, "H-1");
    assert!(
        h1.falta.as_ref().unwrap().contains("75 %"),
        "{:?}",
        h1.falta
    );
    // Con todo declarado, como en el edificio de base, no queda nada por comprobar.
    let base = calculado();
    assert_eq!(base.estado, COMPLETO, "{:?}", base.faltas);
    assert!(base.irregularidades.recuento.sin_comprobar.is_empty());
}

/// N2 en C: el cuerpo de 40 × 20 y dos alas de 20 × 2 en x de 40 a 60, abajo y arriba. Entre
/// ellas queda un entrante de 20 × 16 en medio del lado de x = 60.
fn con_planta_en_c(g: &mut Sismica) {
    let nuevos = [
        ("P1", 60.0, 2.0),
        ("P2", 40.0, 2.0),
        ("P3", 40.0, 18.0),
        ("P4", 60.0, 18.0),
    ];
    for (nombre, x, y) in nuevos {
        let piso = "N2".to_owned();
        g.puntos
            .insert(nombre.to_owned(), Punto { x, y, z: 8.0, piso });
    }
    let completa = ["A", "C", "D", "B"];
    let mut losas = vec![
        pano("N1", 4.0, completa),
        pano("N2", 8.0, ["A", "G", "H", "B"]),
        pano("N3", 12.0, ["E", "G", "H", "F"]),
        pano("Cubierta", 16.0, completa),
    ];
    let ala = |puntos: [String; 4]| {
        let mut suya = pano("N2", 8.0, completa);
        suya.puntos = puntos.to_vec();
        suya
    };
    let de = |nombre: &str| nombre.to_owned();
    losas.push(ala([nudo("G", 8.0), nudo("C", 8.0), de("P1"), de("P2")]));
    losas.push(ala([de("P3"), de("P4"), nudo("D", 8.0), nudo("H", 8.0)]));
    g.losas = Some(losas);
}

#[test]
fn un_entrante_entre_alas_estrechas_queda_por_decidir_y_lo_cierra_lo_declarado() {
    // Alas de 2 m de 20, el 10 %: la esquina cóncava no pasa. El entrante mide 20 m de 60,
    // 0.3333, y 16 m de 20, 0.80: la envolvente sí. Ni «hay» ni «no hay».
    let s = calcular_con_sismica(sin_declarar(&["H-2"]), |_| {}, con_planta_en_c).unwrap();
    let h2 = de(&s, "H-2");
    assert_eq!(h2.estado, SIN_COMPROBAR);
    assert!(
        h2.detalle
            .starts_with("HAY QUE DECIDIR si hay esquina reentrante: en «N2»"),
        "{}",
        h2.detalle
    );
    assert!(
        h2.detalle.contains("0.3333") && h2.detalle.contains("0.8000"),
        "{}",
        h2.detalle
    );
    assert!(
        h2.detalle.contains("en el lado de x máxima"),
        "{}",
        h2.detalle
    );
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato.starts_with("H-2"))
        .expect("falta");
    assert!(falta.lo_daria.contains("irregularidades.H-2"), "{falta:?}");
    // Declarada, queda como se declara y las dos medidas siguen a la vista.
    let declarada = |p: &mut Value| {
        p["irregularidades"]["H-2"] = json!({"hay": false, "motivo": "se revisó el entrante"});
    };
    let s = calcular_con_sismica(declarada, |_| {}, con_planta_en_c).unwrap();
    let h2 = de(&s, "H-2");
    assert_eq!(h2.estado, NO_HAY);
    assert!(
        h2.detalle
            .contains("por lo declarado en lo que quedó por decidir"),
        "{}",
        h2.detalle
    );
    assert!(h2.detalle.contains("0.3333"), "{}", h2.detalle);
    assert!(!s.faltas.iter().any(|f| f.dato.starts_with("H-2")));
}
