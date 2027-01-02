//! La torsión accidental de un nivel sin losa y su diafragma. Al edificio inventado se le pone
//! encima un techo de correas, sin losa, a la cota 19: más largo que las losas, de x = −10 a
//! x = 70 (80 m), y del mismo ancho, 20 m.
//!
//! El techo recibe 300 kN en cada dirección, que se quitan a la cubierta: en Y quedan
//! 1 353.92 − 300 = 1 053.92 kN en la cubierta. El caso de torsión no cambia.
//!
//! Torsión accidental pedida al pie de la cubierta, con el sismo en Y (2.10.8.1.11):
//! - con el techo: 0.05 × 80 × 300 + 0.05 × 60 × 1 053.92 = 1 200 + 3 161.76 = 4 361.76 kN·m;
//! - sin el techo: 3 161.76 kN·m.
//!
//! El caso deja ahí 4 061.76 kN·m: factores 1.073860 y 0.778421.

use serde_json::{json, Value};

use super::edificio_pruebas::{calcular_con_sismica, cerca, G};
use super::{Salida, TorsionDeNivel};
use crate::etabs::{Barra, Etabs, FuerzaDePiso, Punto, Sismica};

const ESQUINAS: [(&str, f64, f64); 4] = [
    ("R1", -10.0, 0.0),
    ("R2", 70.0, 0.0),
    ("R3", -10.0, 20.0),
    ("R4", 70.0, 20.0),
];

fn barra(nombre: &str, i: &str, j: &str) -> Barra {
    Barra {
        nombre: nombre.to_owned(),
        piso: "Techo".to_owned(),
        i: i.to_owned(),
        j: j.to_owned(),
        seccion: "W12".to_owned(),
    }
}

fn con_piso_de_techo(e: &mut Etabs) {
    e.stories.insert(0, ("Techo".to_owned(), 3.0));
}

fn con_techo(g: &mut Sismica) {
    for (nombre, x, y) in ESQUINAS {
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
    for (caso, v) in [
        ("EX", [300.0, 0.0, 0.0]),
        ("EY", [0.0, 300.0, 0.0]),
        ("MT", [0.0; 3]),
    ] {
        g.fuerzas_de_piso.push(FuerzaDePiso {
            piso: "Techo".to_owned(),
            caso: caso.to_owned(),
            vx: v[0] / G,
            vy: v[1] / G,
            t: v[2] / G,
        });
    }
}

fn calcular(proyecto: impl FnOnce(&mut Value), sismica: impl FnOnce(&mut Sismica)) -> Salida {
    let con_todo = |g: &mut Sismica| {
        con_techo(g);
        sismica(g);
    };
    calcular_con_sismica(proyecto, con_piso_de_techo, con_todo).unwrap()
}

fn cubierta(s: &Salida) -> &TorsionDeNivel {
    let t = s
        .giro_y_derivas
        .torsion_accidental
        .as_ref()
        .expect("hay torsión");
    t.niveles.iter().find(|x| x.piso == "Cubierta").unwrap()
}

fn lamina(p: &mut Value) {
    p["diafragmas"] = json!([{
        "pisos": ["Techo"],
        "lamina_metalica": true,
        "motivo": "lámina acanalada sin concreto sobre correas"
    }]);
}

#[test]
fn la_fuerza_de_un_nivel_sin_losa_entra_con_su_propia_dimension() {
    let s = calcular(|_| {}, |_| {});
    let t = s.giro_y_derivas.torsion_accidental.as_ref().unwrap();
    let techo = t.por_piso.iter().find(|x| x.piso == "Techo").unwrap();
    // Perpendicular al sismo en Y mide 80 m; al sismo en X, 20 m.
    assert_eq!((techo.con_losa, techo.dimension_m), (false, [20.0, 80.0]));
    assert!(techo.origen_de_la_dimension.contains("vigas"));
    assert!(cerca(techo.fuerza_kn[1], 300.0, 1e-9) && cerca(techo.momento_knm[1], 1_200.0, 1e-9));
    let de_la_cubierta = t.por_piso.iter().find(|x| x.piso == "Cubierta").unwrap();
    assert!(cerca(de_la_cubierta.fuerza_kn[1], 1_053.92, 1e-9));
    assert!(cerca(
        de_la_cubierta.torsor_acumulado_pedido_knm[1],
        4_361.76,
        1e-6
    ));
    assert!(cerca(
        de_la_cubierta.torsor_acumulado_del_caso_knm,
        4_061.76,
        1e-6
    ));
    // Sin declarar el techo, rige la lectura con su torsión, la más desfavorable.
    let nivel = cubierta(&s);
    assert!(cerca(nivel.factor[1], 1.073_860, 1e-6));
    assert!(cerca(
        nivel.factor_con_la_fuerza_de_encima[1],
        1.073_860,
        1e-6
    ));
    assert!(cerca(
        nivel.factor_sin_la_fuerza_de_encima[1],
        0.778_421,
        1e-6
    ));
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert!(y
        .lectura_que_rige
        .contains("con la torsión accidental de «Techo»"));
    // En la cubierta, entre N2 y ella: estático 18 − 10 = 8 mm en las puntas; torsión
    // (1.8 − 1.0) = 0.8 mm. CIT con el techo: 1 + 0.8 × 1.073860 / 8 = 1.107386; sin él,
    // 1 + 0.8 × 0.778421 / 8 = 1.077842.
    let fila = y
        .filas
        .iter()
        .find(|f| f.nivel == "Cubierta" && f.signo == "+")
        .unwrap();
    assert!(cerca(fila.cit, 1.107_386, 1e-6), "{}", fila.cit);
    assert!(cerca(fila.cit_con_la_fuerza_de_encima, 1.107_386, 1e-6));
    assert!(cerca(fila.cit_sin_la_fuerza_de_encima, 1.077_842, 1e-6));
    // El techo queda sin clasificar: semirrígido, y se dice.
    let del_techo = s
        .giro_y_derivas
        .diafragmas
        .iter()
        .find(|d| d.nivel == "Techo")
        .unwrap();
    assert_eq!(del_techo.clase, "semirrígido");
    assert!(del_techo.por_que.contains("declárela en «diafragmas»"));
}

#[test]
fn una_cubierta_de_lamina_metalica_sobre_muros_es_flexible_y_su_torsion_no_se_suma() {
    let s = calcular(lamina, |_| {});
    let del_techo = s
        .giro_y_derivas
        .diafragmas
        .iter()
        .find(|d| d.nivel == "Techo")
        .unwrap();
    assert_eq!(
        (del_techo.clase, del_techo.cita.numeral),
        ("flexible", "2.10.3.2")
    );
    let nivel = cubierta(&s);
    assert!(cerca(nivel.factor[1], 0.778_421, 1e-6));
    // Las dos lecturas siguen a la vista.
    assert!(cerca(
        nivel.factor_con_la_fuerza_de_encima[1],
        1.073_860,
        1e-6
    ));
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert!(y
        .lectura_que_rige
        .contains("sin la torsión accidental de «Techo»"));
    assert!(y.lectura_que_rige.contains("2.10.8.1.9"));
    let fila = y
        .filas
        .iter()
        .find(|f| f.nivel == "Cubierta" && f.signo == "+")
        .unwrap();
    assert!(cerca(fila.cit, 1.077_842, 1e-6), "{}", fila.cit);
}

#[test]
fn con_riostras_en_su_plano_la_lamina_no_basta_y_decide_la_ecuacion_13() {
    // Una riostra horizontal de esquina a esquina: la cubierta trabaja como cercha.
    let con_riostra = |g: &mut Sismica| g.riostras.push(barra("riostra", "R1", "R4"));
    let s = calcular(lamina, con_riostra);
    let aviso = s.avisos.iter().find(|a| a.contains("cercha"));
    let aviso = aviso.expect("avisa de la cercha");
    assert!(
        aviso.contains("1 riostras") && aviso.contains("2.10.3.2.1"),
        "{aviso}"
    );
    // Los nudos del techo no traen desplazamientos: la ecuación 13 no se puede medir y no se
    // demuestra que sea flexible. Queda semirrígido y su torsión se suma.
    let del_techo = s
        .giro_y_derivas
        .diafragmas
        .iter()
        .find(|d| d.nivel == "Techo")
        .unwrap();
    assert_eq!(del_techo.clase, "semirrígido");
    assert!(cerca(cubierta(&s).factor[1], 1.073_860, 1e-6));
}

#[test]
fn con_la_ecuacion_13_por_encima_de_2_la_cubierta_arriostrada_es_flexible() {
    // Techo con una correa más en el centro, x = 30. Con el estático en Y los extremos se
    // mueven 10 mm y el centro 35 mm: δMD = 35 − 10 = 25 mm, ΔPD = 10 mm, cociente 2.5.
    let flexible = |g: &mut Sismica| {
        g.riostras.push(barra("riostra", "R1", "R4"));
        for (nombre, y) in [("R5", 0.0), ("R6", 20.0)] {
            let punto = Punto {
                x: 30.0,
                y,
                z: 19.0,
                piso: "Techo".to_owned(),
            };
            g.puntos.insert(nombre.to_owned(), punto);
        }
        g.vigas.push(barra("correa central", "R5", "R6"));
        let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
        for nudo in ["R1", "R2", "R3", "R4"] {
            de_y.insert(nudo.to_owned(), [0.0, 0.010]);
        }
        for nudo in ["R5", "R6"] {
            de_y.insert(nudo.to_owned(), [0.0, 0.035]);
        }
    };
    let s = calcular(lamina, flexible);
    let del_techo = s.giro_y_derivas.diafragmas.iter();
    let en_y = del_techo
        .clone()
        .find(|d| d.nivel == "Techo" && d.direccion == "Y")
        .unwrap();
    let e13 = en_y.ecuacion_13.as_ref().expect("se midió");
    assert!(cerca(e13.entre_extremos.cociente, 2.5, 1e-9));
    assert!(e13
        .entre_extremos
        .entre
        .contains("x = -10.00 m y x = 70.00 m"));
    assert_eq!((en_y.clase, en_y.cita.numeral), ("flexible", "2.10.3.2.1"));
    // En X no hay desplazamientos del techo: no se demuestra. El techo es flexible solo con el
    // sismo en Y, y su torsión deja de sumarse en esa dirección y no en la otra.
    let en_x = del_techo
        .clone()
        .find(|d| d.nivel == "Techo" && d.direccion == "X")
        .unwrap();
    assert_eq!(en_x.clase, "semirrígido");
    let nivel = cubierta(&s);
    assert!(
        cerca(nivel.factor[1], 0.778_421, 1e-6),
        "{}",
        nivel.factor[1]
    );
    assert_eq!(nivel.factor[0], nivel.factor_con_la_fuerza_de_encima[0]);
    assert!(nivel.factor[0] > nivel.factor_sin_la_fuerza_de_encima[0]);
    let t = s.giro_y_derivas.torsion_accidental.as_ref().unwrap();
    let techo = t.por_piso.iter().find(|x| x.piso == "Techo").unwrap();
    assert_eq!(techo.se_suma_en, [true, false]);
}

#[test]
fn la_dimension_de_un_nivel_sin_losa_se_puede_declarar_con_motivo() {
    let s = calcular(
        |p| {
            p["diafragmas"] = json!([{
                "pisos": ["Techo"], "dimension_x_m": 100.0, "dimension_y_m": 20.0,
                "motivo": "el alero llega más allá de las correas modeladas"
            }]);
        },
        |_| {},
    );
    let t = s.giro_y_derivas.torsion_accidental.as_ref().unwrap();
    let techo = t.por_piso.iter().find(|x| x.piso == "Techo").unwrap();
    assert!(cerca(techo.momento_knm[1], 0.05 * 100.0 * 300.0, 1e-9));
    assert!(techo.origen_de_la_dimension.contains("alero"));
}

#[test]
fn si_story_forces_no_trae_el_nivel_sin_losa_su_fuerza_se_separa_con_el_reparto() {
    use super::edificio_pruebas::{masa, reaccion};
    // El techo pesa 1 000 kN y el libro no da su cortante: ETABS solo lo da en los pisos con
    // diafragma. En X, con k = 1, el reparto da al techo 1 000 × 19 = 19 000 y a la cubierta
    // 4 000 × 16 = 64 000: el techo se lleva 19 000 / 83 000 = 22.8916 % de los 1 440 kN que
    // el estático deja al pie de la cubierta, 329.6386 kN. Con sus 20 m de ancho,
    // 0.05 × 20 × 329.6386 = 329.6386 kN·m.
    let con_peso = |e: &mut Etabs| {
        con_piso_de_techo(e);
        e.mass_story
            .insert(0, ("Techo".to_owned(), masa(1_000.0), masa(1_000.0)));
        e.base
            .insert("Dead".to_owned(), reaccion("", 0.0, 0.0, 15_000.0));
    };
    let sin_filas = |g: &mut Sismica| {
        con_techo(g);
        g.fuerzas_de_piso.retain(|f| f.piso != "Techo");
    };
    let s = calcular_con_sismica(|_| {}, con_peso, sin_filas).unwrap();
    let t = s.giro_y_derivas.torsion_accidental.as_ref().unwrap();
    let techo = t
        .por_piso
        .iter()
        .find(|x| x.piso == "Techo")
        .expect("se separa");
    assert!(
        cerca(techo.fuerza_kn[0], 329.638_6, 1e-3),
        "{:?}",
        techo.fuerza_kn
    );
    assert!(cerca(techo.momento_knm[0], 329.638_6, 1e-3));
    assert!(techo.origen_de_la_fuerza.contains("reparto calculado"));
    let de_la_cubierta = t.por_piso.iter().find(|x| x.piso == "Cubierta").unwrap();
    assert!(cerca(
        de_la_cubierta.fuerza_kn[0],
        1_440.0 - 329.638_6,
        1e-3
    ));
    // En X las dos dimensiones son iguales, 20 m, y el acumulado no cambia: 1 440 kN·m.
    assert!(cerca(
        de_la_cubierta.torsor_acumulado_pedido_knm[0],
        1_440.0,
        1e-6
    ));
    // En Y el techo mide 80 m y la losa 60: el acumulado crece.
    assert!(de_la_cubierta.torsor_acumulado_pedido_knm[1] > 0.05 * 60.0 * 1_353.92 + 1.0);
}

#[test]
fn sin_declararlo_un_techo_que_pasa_la_ecuacion_13_sigue_sumando_su_torsion() {
    // El mismo techo que se comba 2.5 veces, sin nada en «diafragmas»: el programa dice que se
    // puede idealizar como flexible, pero sin declaración rige la lectura más desfavorable.
    let se_comba = |g: &mut Sismica| {
        for (nombre, y) in [("R5", 0.0), ("R6", 20.0)] {
            let punto = Punto {
                x: 30.0,
                y,
                z: 19.0,
                piso: "Techo".to_owned(),
            };
            g.puntos.insert(nombre.to_owned(), punto);
        }
        g.vigas.push(barra("correa central", "R5", "R6"));
        let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
        for (nudo, movido) in [
            ("R1", 0.010),
            ("R2", 0.010),
            ("R3", 0.010),
            ("R4", 0.010),
            ("R5", 0.035),
            ("R6", 0.035),
        ] {
            de_y.insert(nudo.to_owned(), [0.0, movido]);
        }
    };
    let s = calcular(|_| {}, se_comba);
    let mut del_techo = s.giro_y_derivas.diafragmas.iter();
    let en_y = del_techo
        .find(|d| d.nivel == "Techo" && d.direccion == "Y")
        .unwrap();
    assert_eq!(en_y.clase, "flexible");
    assert!(cerca(cubierta(&s).factor[1], 1.073_860, 1e-6));
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.contains("«Techo»") && a.contains("no está declarado"));
    assert!(aviso.is_some(), "{:?}", s.avisos);
}
