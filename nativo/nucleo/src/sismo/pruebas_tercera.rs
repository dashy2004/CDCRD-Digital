//! Lo que todavía podía dar COMPLETO en silencio tras la segunda revisión. Todo sobre el
//! edificio inventado de `edificio_sismica`, con las cuentas a mano a la vista.

use serde_json::json;

use super::edificio_pruebas::{calculado, calcular_con, calcular_con_sismica, cerca};
use super::edificio_sismica::{cqc_de_dos, nudo, RHO_13};
use super::{Salida, COMPLETO, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Barra, Etabs, Losa, Punto, Sismica};

fn falta_de<'a>(s: &'a Salida, parte: &str) -> Option<&'a super::Falta> {
    s.faltas.iter().find(|f| f.dato.contains(parte))
}

#[test]
fn una_columna_que_cruza_un_nivel_con_losa_sin_viga_pide_los_panos() {
    // En N3 las cuatro columnas de punta pasan por la cota 12 sin viga. Con vigas solas no se
    // sabe si allí hay losa plana o no hay piso: sin los paños, falta.
    let s = calcular_con(
        |p| {
            p.as_object_mut().unwrap().remove("planta_por_vigas");
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = falta_de(&s, "planta del nivel «N3»").expect("falta de la planta de N3");
    assert!(falta.falta.contains("4 nudos de columna"), "{falta:?}");
    assert!(
        falta.lo_daria.contains("Floor Object Connectivity"),
        "{falta:?}"
    );
    assert!(falta.lo_daria.contains("planta_por_vigas"), "{falta:?}");
    // Declarado con su motivo, se acepta lo deducido; y se rechaza sin motivo.
    assert_eq!(calculado().estado, COMPLETO);
    let e = calcular_con(|p| p["planta_por_vigas"] = json!({"motivo": " "}), |_| {}).unwrap_err();
    assert!(e.to_string().contains("planta_por_vigas"));
    // Con los paños no hace falta declarar nada.
    let con_panos = |g: &mut Sismica| {
        let pano = |piso: &str, z: f64, columnas: [&str; 4]| Losa {
            nombre: String::new(),
            piso: piso.to_owned(),
            puntos: columnas.iter().map(|c| nudo(c, z)).collect(),
        };
        let completa = ["A", "C", "D", "B"];
        g.losas = Some(vec![
            pano("N1", 4.0, completa),
            pano("N2", 8.0, completa),
            pano("N3", 12.0, ["E", "G", "H", "F"]),
            pano("Cubierta", 16.0, completa),
        ]);
    };
    let s = calcular_con_sismica(
        |p| {
            p.as_object_mut().unwrap().remove("planta_por_vigas");
        },
        |_| {},
        con_panos,
    )
    .unwrap();
    assert!(falta_de(&s, "planta del nivel").is_none(), "{:?}", s.faltas);
}

pub(super) fn pano(piso: &str, z: f64, columnas: [&str; 4]) -> Losa {
    Losa {
        nombre: String::new(),
        piso: piso.to_owned(),
        puntos: columnas.iter().map(|c| nudo(c, z)).collect(),
    }
}

#[test]
fn dos_losas_separadas_en_un_nivel_dan_un_cit_por_losa() {
    // Con los paños: en N2 hay dos losas sin ningún nudo en común, una de x = 0 a x = 20 y
    // otra de x = 40 a x = 60. En la primera, con el sismo en Y y la torsión +: las puntas
    // (x = 0) derivan 6 mm y la torsión les quita 0.6 mm; los núcleos (x = 20), 2 mm menos
    // 0.2 mm. CIT = 5.4 / ((5.4 + 1.8) / 2) = 1.5. Con toda la planta junta era 1.10.
    let con_panos = |g: &mut Sismica| {
        let completa = ["A", "C", "D", "B"];
        g.losas = Some(vec![
            pano("N1", 4.0, completa),
            pano("N2", 8.0, ["A", "E", "F", "B"]),
            pano("N2", 8.0, ["G", "C", "D", "H"]),
            pano("N3", 12.0, ["E", "G", "H", "F"]),
            pano("Cubierta", 16.0, completa),
        ]);
    };
    let s = calcular_con_sismica(|_| {}, |_| {}, con_panos).unwrap();
    let n2 = s
        .giro_y_derivas
        .plantas
        .iter()
        .find(|p| p.piso == "N2")
        .unwrap();
    assert_eq!(n2.losas_separadas, 2);
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    let de_n2: Vec<_> = y
        .filas
        .iter()
        .filter(|f| f.nivel.starts_with("N2"))
        .collect();
    assert_eq!(de_n2.len(), 4, "dos losas por dos signos");
    let primera = de_n2
        .iter()
        .find(|f| f.nivel.contains("losa 1 de 2") && f.signo == "+");
    let primera = primera.expect("fila de la losa 1");
    assert!(cerca(primera.cit, 1.5, 1e-9), "{}", primera.cit);
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("«N2»") && a.contains("2 losas separadas")));
}

#[test]
fn sin_panos_unas_vigas_que_no_unen_todo_el_nivel_no_dicen_si_es_una_losa_o_varias() {
    // Sin las vigas E–G y F–H de N2, las vigas forman dos grupos. Puede ser una losa sin viga
    // entre ellos o dos losas: sin paños no se sabe, y falta.
    let sin_union = |g: &mut Sismica| {
        g.vigas
            .retain(|v| !matches!(v.nombre.as_str(), "viga EG 8" | "viga FH 8"));
    };
    let sin_declarar = |p: &mut serde_json::Value| {
        p.as_object_mut().unwrap().remove("planta_por_vigas");
    };
    let s = calcular_con_sismica(sin_declarar, |_| {}, sin_union).unwrap();
    let de_n2 = s
        .faltas
        .iter()
        .find(|f| f.dato == "planta del nivel «N2»")
        .expect("falta");
    assert!(de_n2.falta.contains("2 grupos"), "{de_n2:?}");
    assert!(de_n2.lo_daria.contains("Floor Object Connectivity"));
    // Declarada la planta por vigas, el nivel es una sola losa.
    let s = calcular_con_sismica(|_| {}, |_| {}, sin_union).unwrap();
    assert!(falta_de(&s, "planta del nivel").is_none());
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert_eq!(y.filas.iter().filter(|f| f.nivel == "N2").count(), 2);
}

#[test]
fn una_fila_de_la_tabla_16_que_no_es_la_del_sistema_pide_su_motivo() {
    // M-1 va en la fila de «los demás», Ct = 0.0488 y x = 0.75. La de pórticos de concreto da
    // un período mayor y un cortante menor: sin motivo, falta.
    let s = calcular_con(|p| p["tabla_16"] = json!("porticos_concreto"), |_| {}).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = falta_de(&s, "fila de la Tabla 16").expect("falta");
    assert!(falta.lo_daria.contains("tabla_16_motivo"), "{falta:?}");
    let s = calcular_con(
        |p| {
            p["tabla_16"] = json!("porticos_concreto");
            p["tabla_16_motivo"] = json!("los pórticos aportan toda la rigidez lateral");
        },
        |_| {},
    )
    .unwrap();
    assert!(falta_de(&s, "fila de la Tabla 16").is_none());
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("los pórticos aportan toda la rigidez")));
}

#[test]
fn un_cu_mayor_que_el_de_la_tabla_15_no_cumple() {
    // SD1 = 0.36 g: la Tabla 15 da Cu = 1.4. Adoptar 2.0 alarga el período límite.
    let s = calcular_con(
        |p| p["cu"] = json!({"valor": 2.0, "motivo": "prueba"}),
        |_| {},
    )
    .unwrap();
    let del_cu = s
        .comprobaciones
        .iter()
        .find(|c| c.que.starts_with("Coeficiente Cu"));
    let del_cu = del_cu.expect("se comprueba");
    assert_eq!(del_cu.veredicto, NO_CUMPLE);
    assert!(
        del_cu.detalle.contains("2") && del_cu.detalle.contains("1.4"),
        "{}",
        del_cu.detalle
    );
    // Uno menor es del lado seguro y no se comprueba.
    let s = calcular_con(
        |p| p["cu"] = json!({"valor": 1.2, "motivo": "prueba"}),
        |_| {},
    )
    .unwrap();
    assert!(!s
        .comprobaciones
        .iter()
        .any(|c| c.que.starts_with("Coeficiente Cu")));
}

#[test]
fn si_el_caso_espectral_corrio_con_otro_caso_modal_que_el_declarado_es_una_falta() {
    // El proyecto declara «Modal» y los casos espectrales del libro corrieron con «Otro».
    let con_otro = |g: &mut Sismica| {
        for caso in &mut g.espectrales {
            caso.caso_modal = "Otro".to_owned();
        }
        let formas = g.movimientos.modales["Modal"].clone();
        g.movimientos.modales.insert("Otro".to_owned(), formas);
    };
    let con_reacciones = |e: &mut Etabs| {
        let filas = e.base["Modal"].clone();
        e.base.insert("Otro".to_owned(), filas);
    };
    let s = calcular_con_sismica(|_| {}, con_reacciones, con_otro).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = falta_de(&s, "respuesta espectral modo a modo en Y").expect("falta");
    assert!(
        falta.falta.contains("«Otro»") && falta.falta.contains("«Modal»"),
        "{falta:?}"
    );
    assert!(s.giro_y_derivas.derivas.is_empty());
}

#[test]
fn sin_h_1_se_da_tambien_la_deriva_entre_centros_de_masa() {
    // En Y no hay H-1 (CIT 1.10). Lo que se mueve el centro de cada losa se toma como el
    // promedio de sus dos bordes extremos. De N3 (bordes en los núcleos: modo 1, 4.5 mm; modo
    // 3, 0) a la cubierta (bordes en las puntas: modo 1, 15 mm; modo 3, −1 mm): 10.5 y −1.0 mm
    // en 4 m.
    let s = calculado();
    let y = s
        .giro_y_derivas
        .derivas
        .iter()
        .find(|d| d.direccion == "Y")
        .unwrap();
    let fila = y
        .entre_centros_de_masa
        .iter()
        .find(|f| f.piso == "N3 a Cubierta");
    let fila = fila.expect("fila de N3 a la cubierta");
    let elastica = cqc_de_dos(10.5, -1.0, RHO_13);
    assert!(
        cerca(fila.elastica_mm, elastica, 1e-9),
        "{}",
        fila.elastica_mm
    );
    assert!(cerca(
        fila.deriva,
        y.cd_sobre_ie * elastica / 1000.0 / 4.0,
        1e-12
    ));
    assert_eq!(y.entre_centros_de_masa.len(), 4);
    assert!(
        y.donde_se_mide.contains("2.10.8.1.18")
            && y.donde_se_mide.contains("entre centros de masa")
    );
}

/// Un techo sin losa a la cota 19, con sus cuatro esquinas sobre las columnas de punta.
pub(super) fn con_techo_sobre_las_puntas(g: &mut Sismica) {
    let esquinas = ["A", "B", "C", "D"];
    for columna in esquinas {
        let de_abajo = g.puntos[&nudo(columna, 16.0)].clone();
        let nuevo = format!("T{columna}");
        g.puntos.insert(
            nuevo.clone(),
            Punto {
                z: 19.0,
                piso: "Techo".to_owned(),
                ..de_abajo
            },
        );
        // Estático en Y: 20 mm (la cubierta, 18). Torsión: 2.0 mm en x = 60 (la cubierta, 1.8).
        let giro = 2.0 / 30.0 / 1000.0;
        let (x, y) = (g.puntos[&nuevo].x, g.puntos[&nuevo].y);
        let casos = [
            ("EX", [0.008, 0.0]),
            ("EY", [0.0, 0.020]),
            ("MT", [-giro * (y - 10.0), giro * (x - 30.0)]),
        ];
        for (caso, u) in casos {
            g.movimientos
                .de_caso
                .get_mut(caso)
                .unwrap()
                .insert(nuevo.clone(), u);
        }
    }
    for (i, j) in [("TA", "TC"), ("TB", "TD"), ("TA", "TB"), ("TC", "TD")] {
        g.vigas.push(Barra {
            nombre: format!("correa {i}{j}"),
            piso: "Techo".to_owned(),
            i: i.to_owned(),
            j: j.to_owned(),
            seccion: "W12".to_owned(),
        });
    }
}

#[test]
fn una_cubierta_sin_losa_que_no_es_flexible_tiene_su_propio_cit() {
    let con_piso = |e: &mut Etabs| e.stories.insert(0, ("Techo".to_owned(), 3.0));
    let s = calcular_con_sismica(|_| {}, con_piso, con_techo_sobre_las_puntas).unwrap();
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    // Va aparte del giro de las losas: no entra en el CIT de la dirección ni en su Ax.
    assert!(!y.filas.iter().any(|f| f.nivel == "Techo"));
    let fila = y
        .de_cubierta
        .iter()
        .find(|f| f.nivel == "Techo" && f.signo == "+");
    let fila = fila.expect("el techo tiene su fila");
    // Entre la cubierta y el techo: estático 20 − 18 = 2 mm en las cuatro esquinas; torsión
    // 2.0 − 1.8 = 0.2 mm por el factor de la losa de abajo. CIT = 1 + 0.2·f / 2.
    assert_eq!(fila.desde, "Cubierta");
    assert!(
        cerca(fila.cit, 1.0 + 0.2 * fila.factor_de_torsion / 2.0, 1e-9),
        "{}",
        fila.cit
    );
    // Si sus esquinas no traen desplazamiento, se dice y no entra.
    let sin_datos = |g: &mut Sismica| {
        con_techo_sobre_las_puntas(g);
        for caso in ["EX", "EY", "MT"] {
            g.movimientos
                .de_caso
                .get_mut(caso)
                .unwrap()
                .retain(|n, _| !n.starts_with('T'));
        }
    };
    let s = calcular_con_sismica(|_| {}, con_piso, sin_datos).unwrap();
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert!(!y.de_cubierta.iter().any(|f| f.nivel == "Techo"));
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.contains("«Techo»") && a.contains("CIT propio"));
    assert!(aviso.is_some(), "{:?}", s.avisos);
}

#[test]
fn sin_la_tabla_de_maximos_la_unidad_se_contrasta_con_story_drifts() {
    // Las columnas de punta derivan de N1 a N2, con el estático en Y, (10 − 4) mm en 4 m:
    // 0.0015. Si «Story Drifts» dice eso, la unidad declarada vale.
    let declarada = |g: &mut Sismica| g.unidad_declarada = Some("mm".to_owned());
    let con_deriva = |valor: f64| {
        move |e: &mut Etabs| {
            e.drift.insert("N2|EY|Y".to_owned(), valor);
        }
    };
    let s = calcular_con_sismica(|_| {}, con_deriva(0.0015), declarada).unwrap();
    assert!(falta_de(&s, "unidad").is_none(), "{:?}", s.faltas);
    // Si dice 1.5, los archivos están en otra unidad.
    let e = calcular_con_sismica(|_| {}, con_deriva(1.5), declarada)
        .unwrap_err()
        .to_string();
    assert!(e.contains("Story Drifts") && e.contains("0.0010"), "{e}");
    // Sin ninguna de las dos tablas, falta.
    let s = calcular_con_sismica(|_| {}, |_| {}, declarada).unwrap();
    let falta = falta_de(&s, "unidad de los desplazamientos").expect("falta");
    assert!(falta.lo_daria.contains("Story Drifts"), "{falta:?}");
}
