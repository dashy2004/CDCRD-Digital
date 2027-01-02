//! Lo que deja el resultado INCOMPLETO, lo que se adopta con su motivo y lo que es un error.

use serde_json::{json, Value};

use super::edificio_pruebas::{calcular_con, cerca, igual, masa, proyecto};
use super::{Proyecto, COMPLETO, INCOMPLETO};
use crate::etabs::Etabs;

/// El mensaje del error que da un proyecto cambiado.
fn error_con(cambiar: impl FnOnce(&mut Value)) -> String {
    let resultado = calcular_con(cambiar, |_| {});
    let error = resultado.map(|s| s.estado).expect_err("debía ser un error");
    error.to_string()
}

/// Sitio clase B, en que Fa = Fv = 1: SD1 = 2/3 × S1.
fn a_clase_b(p: &mut Value, s1: f64) {
    p["sitio"]["clase"] = json!("B");
    p["sitio"]["s1"]["valor"] = json!(s1);
}

#[test]
fn por_debajo_de_la_tabla_15_no_hay_cu_y_queda_incompleto() {
    // SD1 = 2/3 × 0.25 = 0.1667 g, menor que 0.2 g: la Tabla 15 no da Cu.
    let s = calcular_con(|p| a_clase_b(p, 0.25), |_| {}).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "coeficiente Cu")
        .unwrap();
    assert!(falta.falta.contains("Tabla 15") && falta.lo_daria.contains("«cu»"));
    assert!(s.periodo.is_none());
    assert!(s
        .direcciones
        .iter()
        .all(|d| d.cortante.is_none() && d.escala.is_none()));
    // El peso no depende del período: sigue calculado.
    assert!(igual(s.peso.w_kn.unwrap(), 18_500.0));
    // Con Cu adoptado y su motivo, se completa y queda anotado que la tabla no daba valor.
    let con_cu = calcular_con(
        |p| {
            a_clase_b(p, 0.25);
            p["cu"] = json!({"valor": 1.5, "motivo": "el de la última fila, del lado seguro"});
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(con_cu.estado, COMPLETO, "{:?}", con_cu.faltas);
    let anotado = con_cu.adoptados.iter().find(|a| a.dato == "Cu").unwrap();
    assert_eq!((anotado.medido, anotado.adoptado), (None, 1.5));
}

#[test]
fn entre_las_filas_de_la_tabla_15_se_interpola_como_permite_su_nota() {
    // SD1 = 2/3 × 0.375 = 0.25 g. Cu = 1.5 + (0.25 − 0.2)/(0.3 − 0.2) × (1.4 − 1.5) = 1.45.
    let s = calcular_con(|p| a_clase_b(p, 0.375), |_| {}).unwrap();
    let t = s.periodo.unwrap();
    assert!(cerca(t.cu, 1.45, 1e-9), "{}", t.cu);
    assert!(
        t.origen_de_cu.contains("interpolación"),
        "{}",
        t.origen_de_cu
    );
}

#[test]
fn los_porticos_a_momento_piden_declarar_la_fila_de_la_tabla_16() {
    let s = calcular_con(|p| p["sistema"] = json!("P-4"), |_| {}).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s
        .faltas
        .iter()
        .any(|f| f.lo_daria.contains("porticos_concreto")));
    let declarado = calcular_con(
        |p| {
            p["sistema"] = json!("P-4");
            p["tabla_16"] = json!("porticos_concreto");
        },
        |_| {},
    )
    .unwrap();
    // Ta = 0.0466 × 16^0.9 = 0.0466 × 12.1257 = 0.56506 s.
    assert!(cerca(declarado.periodo.unwrap().ta_s, 0.565_06, 1e-5));
}

#[test]
fn sin_la_fila_de_la_base_falta_ese_peso_salvo_que_se_adopte() {
    let sin_base = |e: &mut Etabs| {
        e.mass_story.pop();
    };
    let s = calcular_con(|_| {}, sin_base).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s.faltas.iter().any(|f| f.dato == "peso en la base"));
    // El reparto no depende de ese dato y se hace igual.
    assert!(s.direcciones[0].reparto.is_some());
    let adoptado = calcular_con(
        |p| p["peso_en_la_base"] = json!({"valor": 500.0, "motivo": "zapatas y arranques"}),
        sin_base,
    )
    .unwrap();
    assert_eq!(adoptado.estado, COMPLETO, "{:?}", adoptado.faltas);
    assert_eq!(adoptado.peso.peso_en_la_base_kn, Some(500.0));
}

#[test]
fn sin_reaccion_de_una_muerta_o_de_un_espectral_queda_incompleto() {
    let sin_sdl = calcular_con(
        |_| {},
        |e| {
            e.base.shift_remove("SDL");
        },
    )
    .unwrap();
    assert_eq!(sin_sdl.estado, INCOMPLETO);
    assert!(sin_sdl.peso.w_kn.is_none());
    assert!(sin_sdl.faltas.iter().any(|f| f.falta.contains("«SDL»")));
    let sin_sy = calcular_con(
        |_| {},
        |e| {
            e.base.shift_remove("SY");
        },
    )
    .unwrap();
    assert_eq!(sin_sy.estado, INCOMPLETO);
    assert!(sin_sy.direcciones[0].escala.is_some() && sin_sy.direcciones[1].escala.is_none());
    assert_eq!(sin_sy.combinaciones.casos.len(), 1);
}

#[test]
fn la_altura_y_los_niveles_adoptados_llevan_el_valor_medido_al_lado() {
    let s = calcular_con(
        |p| {
            p["hn"] = json!({"valor": 14.5, "motivo": "los muros no llegan a la cubierta"});
            p["niveles"] = json!([
                {"nombre": "Techo", "pisos": ["Cubierta", "N3"], "altura_m": 15.0,
                 "motivo": "la losa parcial de N3 se cuelga de la cubierta"},
                {"nombre": "N2", "pisos": ["N2"]},
                {"nombre": "N1", "pisos": ["N1"]}
            ]);
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(s.periodo.as_ref().unwrap().hn_m, 14.5);
    let hn = s.adoptados.iter().find(|a| a.dato == "hn").unwrap();
    assert_eq!((hn.medido, hn.adoptado), (Some(16.0), 14.5));
    let techo = &s.peso.niveles[0];
    // 4 000 + 2 000 = 6 000 kN a 15 m; el libro pone la cubierta a 16 m.
    assert!(igual(techo.peso_kn[0], 6_000.0));
    assert_eq!((techo.nombre.as_str(), techo.altura_m), ("Techo", 15.0));
    let altura = s
        .adoptados
        .iter()
        .find(|a| a.dato.contains("«Techo»"))
        .unwrap();
    assert_eq!((altura.medido, altura.adoptado), (Some(16.0), 15.0));
    assert_eq!(s.peso.niveles[1].altura_m, 8.0);
}

#[test]
fn lo_adoptado_sin_motivo_o_fuera_de_rango_es_un_error() {
    for (clave, valor, parte) in [
        ("hn", json!({"valor": 12.0, "motivo": "  "}), "motivo"),
        (
            "hn",
            json!({"valor": -1.0, "motivo": "x"}),
            "mayor que cero",
        ),
        ("cu", json!({"valor": 0.0, "motivo": "x"}), "mayor que cero"),
        (
            "redundancia",
            json!({"valor": 1.2, "motivo": "x"}),
            "1.0 o 1.3",
        ),
        (
            "peso_en_la_base",
            json!({"valor": -5.0, "motivo": "x"}),
            "mayor o igual",
        ),
        (
            "hn",
            json!({"valor": "12", "motivo": "x"}),
            "no se entiende",
        ),
        ("hn", json!(12.0), "no se entiende"),
        ("altura", json!(12.0), "no se entiende"),
    ] {
        let e = error_con(|p| p[clave] = valor);
        assert!(e.contains(parte), "{clave}: {e}");
    }
    let e = error_con(|p| p["sitio"]["ss"] = json!({"valor": 0.9}));
    assert!(e.contains("motivo"), "{e}");
}

#[test]
fn los_niveles_mal_declarados_son_un_error() {
    let con_niveles = |niveles: Value| error_con(|p| p["niveles"] = niveles);
    let e =
        con_niveles(json!([{"nombre": "Techo", "pisos": ["Cubierta", "N3"], "altura_m": 15.0}]));
    assert!(e.contains("motivo"), "{e}");
    let e = con_niveles(json!([{"nombre": "Techo", "pisos": ["Cubierta", "N3"], "motivo": "x"}]));
    assert!(e.contains("altura_m"), "{e}");
    let e =
        con_niveles(json!([{"nombre": "A", "pisos": ["N1"]}, {"nombre": "B", "pisos": ["N1"]}]));
    assert!(e.contains("dos niveles"), "{e}");
    let e = con_niveles(json!([{"nombre": "A", "pisos": ["Sótano"]}]));
    assert!(e.contains("«Sótano»"), "{e}");
    // Dejar fuera un piso con masa perdería su peso.
    let e = con_niveles(json!([{"nombre": "N1", "pisos": ["N1"]}]));
    assert!(e.contains("tiene masa y no está en ningún nivel"), "{e}");
}

#[test]
fn los_casos_que_faltan_o_no_son_del_tipo_de_su_papel_son_un_error() {
    let e = error_con(|p| p["casos"]["ex"] = json!("EX"));
    assert!(e.contains("debe ser un caso espectral"), "{e}");
    let e = error_con(|p| p["casos"]["ey"] = json!("Sismo Y"));
    assert!(e.contains("no lo tiene"), "{e}");
    let e = error_con(|p| {
        p["casos"].as_object_mut().unwrap().remove("muerta");
    });
    assert!(e.contains("«muerta»"), "{e}");
    let e = error_con(|p| p["sistema"] = json!("M-99"));
    assert!(e.contains("Tabla 11"), "{e}");
    let e = error_con(|p| p["sitio"]["clase"] = json!("F"));
    assert!(e.contains("específica"), "{e}");
    let e = error_con(|p| p["sitio"]["lon"] = json!(69.90));
    assert!(e.contains("longitud"), "{e}");
}

#[test]
fn el_proyecto_de_ejemplo_se_lee_y_una_clave_desconocida_no() {
    assert!(Proyecto::de_json(proyecto()).is_ok());
    let mut con_errata = proyecto();
    con_errata["categoria_riesgo"] = json!("III");
    let e = Proyecto::de_json(con_errata).unwrap_err().to_string();
    assert!(e.contains("categoria_riesgo"), "{e}");
}

#[test]
fn en_la_rampa_del_espectro_sa_baja_salvo_que_se_pida_la_meseta() {
    let con_modo_corto = |e: &mut Etabs| e.modal[1].periodo = 0.05;
    let en_x = |s: &super::Salida| s.direcciones[0].cortante.clone().unwrap();
    // T = 0.05 s es la mitad de T0 = 0.1 s: Sa = 0.72 × (0.4 + 0.6 × 0.5) = 0.504 g.
    // Cs = 0.504 × 1.25 / 4.5 = 0.14.
    let rampa = calcular_con(|_| {}, con_modo_corto).unwrap();
    assert!(cerca(en_x(&rampa).sa_g, 0.504, 1e-9) && cerca(en_x(&rampa).cs, 0.14, 1e-9));
    // 2.10.8.1.2 permite Sa = SDS: Cs = 0.2.
    let meseta = calcular_con(|p| p["sa_igual_a_sds"] = json!(true), con_modo_corto).unwrap();
    assert!(igual(en_x(&meseta).cs, 0.2));
}

#[test]
fn si_las_masas_en_x_y_en_y_difieren_cada_direccion_reparte_con_la_suya() {
    let s = calcular_con(
        |_| {},
        |e| {
            e.mass_story[0] = ("Cubierta".to_owned(), masa(4_000.0), masa(2_000.0));
        },
    )
    .unwrap();
    assert!(igual(s.peso.niveles[0].peso_kn[0], 4_000.0));
    assert!(igual(s.peso.niveles[0].peso_kn[1], 2_000.0));
    let x = s.direcciones[0].reparto.as_ref().unwrap();
    assert!(igual(x.niveles[0].cvx, 0.40));
}

#[test]
fn en_las_categorias_a_y_b_el_codigo_no_fija_rho_y_hay_que_declararlo() {
    // Sitio clase A: Fa = Fv = 0.8. SDS = 2/3 × 0.8 × 0.5 = 0.267 g → B (Tabla 9) y
    // SD1 = 2/3 × 0.8 × 0.24 = 0.128 g → B (Tabla 10).
    let a_clase_a = |p: &mut Value| {
        p["sitio"]["clase"] = json!("A");
        p["sitio"]["ss"]["valor"] = json!(0.5);
        p["sitio"]["s1"]["valor"] = json!(0.24);
    };
    let s = calcular_con(a_clase_a, |_| {}).unwrap();
    assert_eq!(s.diseno.categoria_de_diseno_sismico.as_deref(), Some("B"));
    assert_eq!(s.diseno.rho, None);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato.contains("redundancia"))
        .unwrap();
    assert!(falta.falta.contains("A y B") && falta.lo_daria.contains("«redundancia»"));
    assert!(s.combinaciones.casos.is_empty());
    let declarado = calcular_con(
        |p| {
            a_clase_a(p);
            p["redundancia"] = json!({"valor": 1.0, "motivo": "criterio del proyectista"});
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(declarado.diseno.rho, Some(1.0));
    assert!(!declarado
        .faltas
        .iter()
        .any(|f| f.dato.contains("redundancia")));
}

#[test]
fn en_la_categoria_c_rho_vale_1_por_2_10_5_1_1() {
    // Clase B con Ss = 0.5 y S1 = 0.25: SDS = 0.333 g → C; SD1 = 0.167 g → C.
    let s = calcular_con(
        |p| {
            a_clase_b(p, 0.25);
            p["sitio"]["ss"]["valor"] = json!(0.5);
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(s.diseno.categoria_de_diseno_sismico.as_deref(), Some("C"));
    assert_eq!(s.diseno.rho, Some(1.0));
    assert!(s.diseno.rho_origen.contains("2.10.5.1.1"));
}

#[test]
fn un_libro_sin_masa_por_piso_deja_el_reparto_sin_hacer() {
    let s = calcular_con(|_| {}, |e| e.mass_story.clear()).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "peso de cada nivel")
        .unwrap();
    assert!(falta.lo_daria.contains("Mass Summary by Story"));
    assert!(s.peso.niveles.is_empty() && s.direcciones[0].reparto.is_none());
    // W sale de las reacciones y el cortante en la base se calcula igual.
    assert!(igual(
        s.direcciones[0].cortante.as_ref().unwrap().v_kn,
        3_700.0
    ));
}

#[test]
fn un_peso_sismico_nulo_no_da_cortante() {
    let s = calcular_con(
        |_| {},
        |e| {
            for caso in ["Dead", "SDL"] {
                e.base[caso][0].fz = 0.0;
            }
        },
    )
    .unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s.peso.w_kn.is_none());
    assert!(s
        .faltas
        .iter()
        .any(|f| f.falta.contains("no suman un peso mayor que cero")));
    assert!(s
        .direcciones
        .iter()
        .all(|d| d.cortante.is_none() && d.reparto.is_none()));
}

#[test]
fn un_periodo_nulo_no_se_toma_por_periodo_del_modelo() {
    let s = calcular_con(
        |_| {},
        |e| {
            for modo in &mut e.modal {
                modo.periodo = 0.0;
            }
        },
    )
    .unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s.faltas.iter().any(|f| f.dato == "período del modelo en X"));
    assert!(s
        .direcciones
        .iter()
        .all(|d| d.periodo.is_none() && d.cortante.is_none()));
}

#[test]
fn si_hn_se_adopta_y_no_coincide_con_el_nivel_mas_alto_se_avisa_con_las_cotas() {
    let s = calcular_con(
        |p| p["hn"] = json!({"valor": 17.2, "motivo": "se mide desde la cara de la zapata"}),
        |_| {},
    )
    .unwrap();
    let aviso = s.avisos.iter().find(|a| a.contains("orígenes")).unwrap();
    // hn adoptada, 17.2 m; la cubierta, del libro, a 16 m, que es también el tope del modelo.
    assert!(aviso.contains("hn = 17.2 m (adoptada)"), "{aviso}");
    assert!(
        aviso.contains("«Cubierta», está a 16 m (del libro)"),
        "{aviso}"
    );
    // Sin nada adoptado, las dos salen del libro y no hay aviso.
    let sin_adoptar = calcular_con(|_| {}, |_| {}).unwrap();
    assert!(!sin_adoptar.avisos.iter().any(|a| a.contains("orígenes")));
}
