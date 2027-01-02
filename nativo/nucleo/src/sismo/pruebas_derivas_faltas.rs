//! Derivas del edificio inventado: lo que falta en el libro, las columnas que quedan fuera de la
//! cuenta y el límite de la Tabla 19.

use serde_json::json;

use super::edificio_pruebas::{calcular_con_sismica, cerca};
use super::{Derivas, Salida, COMPLETO, INCOMPLETO};
use crate::etabs::{Barra, Punto, Sismica};

fn derivas<'a>(s: &'a Salida, direccion: &str) -> &'a Derivas {
    let todas = s.giro_y_derivas.derivas.iter();
    let mut suyas = todas.filter(|d| d.direccion == direccion);
    suyas.next().expect("hay derivas en esa dirección")
}

#[test]
fn lo_que_falta_deja_incompleta_solo_la_parte_que_depende_de_ello() {
    // Sin los modos en los nudos no hay derivas, pero sí giro.
    let s = calcular_con_sismica(|_| {}, |_| {}, |g| g.movimientos.modales.clear()).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s.giro_y_derivas.derivas.is_empty() && s.giro_y_derivas.giro.len() == 2);
    assert!(s
        .faltas
        .iter()
        .any(|f| f.lo_daria.contains("«Joint Displacements»")));
    // Sin el caso de torsión no hay giro, y la deriva queda sin torsión: INCOMPLETA, no CUMPLE.
    let sin_torsion = calcular_con_sismica(
        |p| {
            p["casos"]
                .as_object_mut()
                .unwrap()
                .remove("torsion_accidental");
        },
        |_| {},
        |_| {},
    )
    .unwrap();
    let y = derivas(&sin_torsion, "Y");
    assert_eq!(y.veredicto, INCOMPLETO);
    let m = y.mayor.as_ref().unwrap();
    assert!(m.con_ax.is_none() && cerca(m.sin_torsion, 0.004_556_51, 1e-8));
    assert!(!sin_torsion
        .comprobaciones
        .iter()
        .any(|c| c.que.starts_with("Deriva")));
    // Sin la sección de cada columna no se sabe dónde acaba la de hormigón.
    let sin_secciones = calcular_con_sismica(
        |_| {},
        |_| {},
        |g| g.columnas.iter_mut().for_each(|c| c.seccion.clear()),
    )
    .unwrap();
    assert!(sin_secciones
        .faltas
        .iter()
        .any(|f| f.falta.contains("dónde acaba la de hormigón")));
    // Sin las tablas de los casos espectrales.
    for (quitar, dice) in [
        (
            (|g: &mut Sismica| g.espectrales.clear()) as fn(&mut Sismica),
            "cómo corrió el caso",
        ),
        (|g: &mut Sismica| g.modos.clear(), "amplitud de cada modo"),
        (
            |g: &mut Sismica| g.fuerzas_de_piso.clear(),
            "cortante o el torsor",
        ),
        (
            |g: &mut Sismica| g.puntos.clear(),
            "coordenadas de los nudos",
        ),
    ] {
        let s = calcular_con_sismica(|_| {}, |_| {}, quitar).unwrap();
        assert_eq!(s.estado, INCOMPLETO);
        assert!(
            s.faltas.iter().any(|f| f.falta.contains(dice)),
            "{dice}: {:?}",
            s.faltas
        );
        // La primera etapa no depende de nada de esto.
        assert!(s.direcciones[1].escala.is_some());
    }
}

#[test]
fn un_poste_que_no_arranca_en_un_piso_queda_fuera_de_la_cuenta_y_se_dice() {
    let s = calcular_con_sismica(
        |_| {},
        |_| {},
        |g| {
            // Un poste sobre una viga, de la cota 17 a la 19: su pie no es base ni losa.
            for (nombre, z) in [("P17", 17.0), ("P19", 19.0)] {
                let punto = Punto {
                    x: 30.0,
                    y: 10.0,
                    z,
                    piso: "Cubierta".to_owned(),
                };
                g.puntos.insert(nombre.to_owned(), punto);
            }
            g.columnas.push(Barra {
                nombre: "poste".to_owned(),
                piso: "Cubierta".to_owned(),
                i: "P17".to_owned(),
                j: "P19".to_owned(),
                seccion: "HSS 200".to_owned(),
            });
        },
    )
    .unwrap();
    let y = derivas(&s, "Y");
    assert_eq!(
        (y.columnas, y.tramos, y.columnas_sin_piso_al_pie),
        (9, 29, 1)
    );
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
}

#[test]
fn el_limite_sale_de_la_tabla_19_y_lo_que_no_sale_del_libro_se_pide() {
    // Riesgo II: la fila general da 0.016·h, y 2.10.11.2 lo baja a 0.010 con dos líneas de
    // resistencia. Eso no sale del libro: hay que declararlo.
    let de_riesgo_ii = |dos_lineas: Option<bool>| {
        calcular_con_sismica(
            |p| {
                p["categoria_de_riesgo"] = json!("II");
                if let Some(valor) = dos_lineas {
                    p["dos_lineas_de_resistencia"] = json!(valor);
                }
            },
            |_| {},
            |_| {},
        )
        .unwrap()
    };
    let sin_decir = de_riesgo_ii(None);
    assert!(sin_decir
        .faltas
        .iter()
        .any(|f| f.lo_daria.contains("dos_lineas_de_resistencia")));
    assert!(sin_decir.giro_y_derivas.derivas.is_empty());
    assert!(cerca(
        derivas(&de_riesgo_ii(Some(true)), "Y").limite.fraccion,
        0.010,
        1e-12
    ));
    assert!(cerca(
        derivas(&de_riesgo_ii(Some(false)), "Y").limite.fraccion,
        0.016,
        1e-12
    ));
    let e = calcular_con_sismica(|p| p["tabla_19"] = json!("otra"), |_| {}, |_| {});
    assert!(e.unwrap_err().to_string().contains("«tabla_19»"));
}
