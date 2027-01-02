//! Los fallos que encontró la revisión independiente de la primera etapa: cada prueba reproduce
//! uno con el edificio inventado.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, cerca, igual, masa, proyecto, reaccion};
use super::{Proyecto, Salida, COMPLETO, INCOMPLETO, NO_CUMPLE};
use crate::etabs::Etabs;

fn error_con(
    cambiar_proyecto: impl FnOnce(&mut Value),
    cambiar_modelo: impl FnOnce(&mut Etabs),
) -> String {
    let resultado = calcular_con(cambiar_proyecto, cambiar_modelo);
    resultado
        .map(|s| s.estado)
        .expect_err("debía ser un error")
        .to_string()
}

fn falta_que_dice<'a>(s: &'a Salida, texto: &str) -> Option<&'a str> {
    let suya = s.faltas.iter().find(|f| f.falta.contains(texto));
    suya.map(|f| f.falta.as_str())
}

// A1

#[test]
fn un_sd1_de_0_1999999_es_el_0_20_de_la_tabla_10() {
    // Clase B: Fv = 1 y SD1 = 2/3 × 0.30 = 0.19999999999999998. Es 0.20: categoría D y ρ = 1.3.
    let s = calcular_con(
        |p| {
            p["sitio"]["clase"] = json!("B");
            p["sitio"]["s1"]["valor"] = json!(0.30);
        },
        |_| {},
    )
    .unwrap();
    assert!(s.sitio.parametros.sd1 < 0.20);
    assert_eq!(s.diseno.categoria_de_diseno_sismico.as_deref(), Some("D"));
    assert_eq!(s.diseno.rho, Some(1.3));
}

// A2 y M5

#[test]
fn una_fila_de_masa_se_reconoce_sin_mirar_mayusculas_ni_espacios() {
    let s = calcular_con(|_| {}, |e| e.mass_story[0].0 = " cubierta ".to_owned()).unwrap();
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
    assert_eq!(s.peso.niveles.len(), 4);
    assert!(igual(s.peso.niveles[0].peso_kn[0], 4_000.0));
    assert!(igual(s.peso.peso_en_la_base_kn.unwrap(), 500.0));
}

#[test]
fn una_fila_de_masa_que_no_es_piso_ni_base_no_se_suma_a_la_base() {
    let s = calcular_con(|_| {}, |e| e.mass_story[1].0 = "Mezzanine".to_owned()).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(
        falta_que_dice(&s, "«Mezzanine»").is_some(),
        "{:?}",
        s.faltas
    );
    // Y el piso que se quedó sin fila también se dice.
    assert!(falta_que_dice(&s, "el piso «N3» no tiene fila").is_some());
    assert!(s.peso.niveles.is_empty());
}

#[test]
fn un_piso_sin_fila_de_masa_queda_incompleto_salvo_que_se_declare() {
    let sin_n3 = |e: &mut Etabs| {
        e.mass_story.remove(1);
    };
    let s = calcular_con(|_| {}, sin_n3).unwrap();
    assert!(falta_que_dice(&s, "el piso «N3» no tiene fila").is_some());
    let declarado = calcular_con(
        |p| p["pisos_sin_masa"] = json!({"nombres": ["n3"], "motivo": "es un nivel de referencia"}),
        sin_n3,
    )
    .unwrap();
    assert!(falta_que_dice(&declarado, "no tiene fila").is_none());
    assert_eq!(declarado.peso.pisos_sin_masa, ["N3"]);
    // Pero a las masas les faltan los 2 000 kN de N3 frente a W: 16 500 / 18 500 − 1 = −10.8 %.
    assert!(falta_que_dice(&declarado, "difieren un -10.8108 %").is_some());
}

#[test]
fn dos_pisos_con_el_mismo_nombre_son_mas_de_una_torre() {
    let s = calcular_con(|_| {}, |e| e.stories.push(("n1".to_owned(), 4.0))).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(
        falta_que_dice(&s, "más de una torre").is_some(),
        "{:?}",
        s.faltas
    );
}

// A5

#[test]
fn una_muerta_de_signo_contrario_no_resta_en_silencio() {
    let negativa = |e: &mut Etabs| {
        e.base
            .insert("SDL".to_owned(), reaccion("", 0.0, 0.0, -4_500.0));
    };
    let s = calcular_con(|_| {}, negativa).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s.peso.w_kn.is_none());
    let falta = falta_que_dice(&s, "«SDL»").unwrap();
    assert!(
        falta.contains("-4500 kN") && falta.contains("signo contrario"),
        "{falta}"
    );
    let aceptada = calcular_con(
        |p| p["muertas_que_restan"] = json!({"nombres": ["SDL"], "motivo": "es un empuje de agua"}),
        negativa,
    )
    .unwrap();
    // W = 14 000 − 4 500 = 9 500 kN, y se dice.
    assert!(igual(aceptada.peso.w_kn.unwrap(), 9_500.0));
    assert!(aceptada.avisos.iter().any(|a| a.contains("empuje de agua")));
}

// M2

#[test]
fn el_periodo_no_sale_de_un_empate_entre_modos() {
    // En Y, el modo 1 (T = 0.80 s) mueve 0.70 y el 2 (T = 0.30 s) pasa a mover 0.69. Con
    // Cu·Ta = 1.4 × 0.0488 × 16^0.75 = 0.5466 s, el primero daría Sa = 0.36/0.5466 = 0.6587 g y
    // el segundo, en la meseta, 0.72 g: se usa el segundo, que da más cortante, y se dice.
    let s = calcular_con(|_| {}, |e| e.modal[1].uy = 0.69).unwrap();
    let t = s.direcciones[1].periodo.as_ref().unwrap();
    assert_eq!((t.modo, t.t_modelo_s), (2, 0.30));
    assert_eq!(t.modos_parecidos.len(), 2);
    assert!(cerca(t.modos_parecidos[1].sa_g, 0.6587, 1e-4));
    assert!(
        s.avisos.iter().any(|a| a.contains("no sale de un empate")),
        "{:?}",
        s.avisos
    );
    // Sin empate no hay lista.
    assert!(calculado().direcciones[1]
        .periodo
        .as_ref()
        .unwrap()
        .modos_parecidos
        .is_empty());
}

#[test]
fn una_participacion_o_un_periodo_imposibles_son_errores() {
    for (cambio, dice) in [
        (
            (|e: &mut Etabs| e.modal[0].ux = -0.1) as fn(&mut Etabs),
            "participación UX del modo 1",
        ),
        (
            |e: &mut Etabs| e.modal[1].uy = 1.5,
            "participación UY del modo 2",
        ),
        (
            |e: &mut Etabs| e.modal[2].periodo = 1e300,
            "período del modo 3",
        ),
        (
            |e: &mut Etabs| e.modal[2].periodo = -0.2,
            "período del modo 3",
        ),
    ] {
        let e = error_con(|_| {}, cambio);
        assert!(e.contains(dice), "{e}");
    }
}

// M3

#[test]
fn una_masa_modal_menor_que_el_90_por_ciento_es_un_no_cumple_que_se_ve() {
    let s = calcular_con(|_| {}, |e| e.modal[2].suma_ux = 0.85).unwrap();
    let modal = s
        .comprobaciones
        .iter()
        .find(|c| c.que.starts_with("Masa modal"))
        .unwrap();
    assert_eq!(modal.veredicto, NO_CUMPLE);
    assert!(
        modal.detalle.contains("en X, 0.85 (mínimo 0.9)"),
        "{}",
        modal.detalle
    );
    assert!(s.no_cumple());
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("Masa modal") && a.contains("NO CUMPLE")));
    assert!(!calculado().no_cumple());
}

// M4

#[test]
fn un_cu_declarado_contra_la_tabla_se_avisa_con_su_efecto_en_el_cortante() {
    // La Tabla 15 da 1.4. Con 1.1, Cu·Ta = 1.1 × 0.3904 = 0.4294 s en vez de 0.5466 s. En Y el
    // modelo tiene 0.80 s: Sa pasa de 0.36/0.5466 = 0.6587 g a 0.72 g (meseta), y Vb de
    // 0.6587 × 1.25/4.5 × 18 500 = 3 384.8 kN a 3 700 kN. El aviso dice los dos.
    let s = calcular_con(
        |p| p["cu"] = json!({"valor": 1.1, "motivo": "prueba"}),
        |_| {},
    )
    .unwrap();
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.contains("no es lo de la tabla") && a.contains("en Y"));
    let aviso = aviso.expect("avisa del Cu declarado");
    assert!(
        aviso.contains("Cu = 1.4 de la Tabla 15 en vez del 1.1 declarado"),
        "{aviso}"
    );
    assert!(
        aviso.contains("3384.8") && aviso.contains("3700"),
        "{aviso}"
    );
}

// M6 y bajos

#[test]
fn los_numeros_imposibles_son_errores_con_el_nombre_del_dato() {
    let e = error_con(|p| p["hn"] = json!({"valor": 1e300, "motivo": "x"}), |_| {});
    assert!(
        e.contains("«hn»") && e.contains("no es un valor posible"),
        "{e}"
    );
    let e = error_con(|p| p["sitio"]["ss"]["valor"] = json!(1e300), |_| {});
    assert!(e.contains("«sitio.ss»"), "{e}");
    let e = error_con(|_| {}, |e| e.stories[1].1 = 0.0);
    assert!(e.contains("altura del piso «N3»"), "{e}");
    let e = error_con(|_| {}, |e| e.mass_story[0].1 = -masa(50.0));
    assert!(e.contains("masa UX de la fila «Cubierta»"), "{e}");
    let e = error_con(|_| {}, |e| e.mass_story[0].2 = f64::INFINITY);
    assert!(e.contains("masa UY de la fila «Cubierta»"), "{e}");
    let e = error_con(
        |p| p["peso_en_la_base"] = json!({"valor": 20_000.0, "motivo": "x"}),
        |_| {},
    );
    assert!(e.contains("es mayor que el peso sísmico W"), "{e}");
    let e = error_con(
        |p| {
            p["hn"] = json!({"valor": 10.0, "motivo": "x"});
            p["niveles"] = json!([
                {"nombre": "Techo", "pisos": ["Cubierta", "N3"], "altura_m": 15.0, "motivo": "x"},
                {"nombre": "N2", "pisos": ["N2"]},
                {"nombre": "N1", "pisos": ["N1"]}
            ]);
        },
        |_| {},
    );
    assert!(
        e.contains("por encima de la altura sísmica adoptada"),
        "{e}"
    );
}

#[test]
fn una_clave_repetida_en_el_proyecto_es_un_error() {
    let texto = serde_json::to_string(&proyecto()).unwrap();
    assert!(Proyecto::de_texto(&texto).is_ok());
    let repetida = texto.replacen(
        "\"categoria_de_riesgo\":\"III\"",
        "\"categoria_de_riesgo\":\"III\",\"categoria_de_riesgo\":\"II\"",
        1,
    );
    assert_ne!(texto, repetida);
    let e = Proyecto::de_texto(&repetida).unwrap_err().to_string();
    assert!(e.contains("duplicate field"), "{e}");
}

// Los tres arreglos pedidos con la segunda etapa

#[test]
fn los_casos_espectrales_cruzados_dejan_el_resultado_incompleto() {
    // «SX» da más cortante en Y que en X: no es el caso de X.
    let s = calcular_con(
        |_| {},
        |e| {
            e.base
                .insert("SX".to_owned(), reaccion("Max", 80.0, 2_960.0, 0.0));
        },
    )
    .unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(
        falta_que_dice(&s, "están cruzados").is_some(),
        "{:?}",
        s.faltas
    );
    assert!(s.direcciones[0].escala.is_none());
}

#[test]
fn el_peso_y_la_masa_que_no_concuerdan_se_avisan_o_dejan_el_resultado_incompleto() {
    let con_cubierta_de = |kn: f64| {
        calcular_con(
            |_| {},
            |e| e.mass_story[0] = ("Cubierta".to_owned(), masa(kn), masa(kn)),
        )
        .unwrap()
    };
    // 4 150 en vez de 4 000 kN: 18 650 / 18 500 − 1 = 0.81 %, entre 0.5 % y 2 %: aviso.
    let poco = con_cubierta_de(4_150.0);
    assert_eq!(poco.estado, COMPLETO, "{:?}", poco.faltas);
    assert!(
        poco.avisos
            .iter()
            .any(|a| a.contains("difieren un 0.8108 %")),
        "{:?}",
        poco.avisos
    );
    // 8 000 kN: 22 500 / 18 500 − 1 = 21.6 %: INCOMPLETO.
    let mucho = con_cubierta_de(8_000.0);
    assert_eq!(mucho.estado, INCOMPLETO);
    assert!(falta_que_dice(&mucho, "difieren un 21.6216 %").is_some());
    // El caso peligroso: se olvida el peso propio. W = 4 500 kN frente a 18 500 kN de masa.
    let sin_propio = calcular_con(|p| p["casos"]["muerta"] = json!("SDL"), |_| {}).unwrap();
    assert_eq!(sin_propio.estado, INCOMPLETO);
    assert!(falta_que_dice(&sin_propio, "el peso propio, lo primero").is_some());
}

#[test]
fn pasar_del_limite_de_altura_de_la_tabla_11_es_un_no_cumple() {
    // M-1 en la categoría D: la Tabla 11 limita hn. Con 16 m cumple.
    let s = calculado();
    let altura = s
        .comprobaciones
        .iter()
        .find(|c| c.que.starts_with("Altura sísmica"))
        .unwrap();
    assert_eq!(altura.veredicto, super::CUMPLE);
    let alto = calcular_con(
        |p| p["hn"] = json!({"valor": 200.0, "motivo": "prueba"}),
        |_| {},
    )
    .unwrap();
    let altura = alto
        .comprobaciones
        .iter()
        .find(|c| c.que.starts_with("Altura sísmica"))
        .unwrap();
    assert_eq!(altura.veredicto, NO_CUMPLE);
    assert!(
        altura.detalle.contains("hn = 200 m pasa del límite"),
        "{}",
        altura.detalle
    );
    assert!(alto.no_cumple());
}

#[test]
fn el_estatico_que_concuerda_sin_el_peso_de_la_base_se_explica() {
    let s = calculado();
    let ex = s.direcciones[0].estatico.as_ref().unwrap();
    assert_eq!(ex.concuerda_con, "Vb sin el peso del nivel de la base");
    assert!(ex.nota.contains("No es un fallo"), "{}", ex.nota);
    assert!(!s.avisos.iter().any(|a| a.contains("«EX»")));
}
