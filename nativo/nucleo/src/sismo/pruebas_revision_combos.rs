//! Los fallos de la revisión independiente en el espectro por debajo de T0 (A3) y en el contraste
//! de las combinaciones del libro (A4).

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, cerca, combo, igual};
use crate::etabs::Etabs;

/// El mensaje del error que da un proyecto cambiado.
fn error_con(cambiar: impl FnOnce(&mut Value)) -> String {
    let resultado = calcular_con(cambiar, |_| {});
    let error = resultado.map(|s| s.estado).expect_err("debía ser un error");
    error.to_string()
}

#[test]
fn por_debajo_de_t0_se_usa_la_meseta_salvo_que_se_declare_la_rampa() {
    let con_modo_corto = |e: &mut Etabs| e.modal[1].periodo = 0.05;
    let en_x = |s: &super::Salida| s.direcciones[0].cortante.clone().unwrap();
    // T = 0.05 s es la mitad de T0 = 0.1 s. La ecuación 11 da Sa = 0.72 × (0.4 + 0.6 × 0.5) =
    // 0.504 g; sin declarar nada se usa la meseta: Sa = SDS = 0.72 g y Cs = 0.72 × 1.25 / 4.5 =
    // 0.2. La salida lo dice, con el valor de la ecuación al lado: 0.72 / 0.504 − 1 = 42.857 %.
    let por_omision = calcular_con(|_| {}, con_modo_corto).unwrap();
    let c = en_x(&por_omision);
    assert!(igual(c.sa_g, 0.72) && igual(c.cs, 0.2));
    assert!(cerca(c.sa_de_la_ecuacion_g, 0.504, 1e-9));
    let nota = c.nota_de_sa.expect("dice por qué no usa la ecuación");
    assert!(
        nota.contains("0.504") && nota.contains("42.8571 %"),
        "{nota}"
    );
    assert!(nota.contains("no es una exigencia del Código"), "{nota}");
    assert!(por_omision
        .avisos
        .iter()
        .any(|a| a.contains("usar_la_rampa")));
    // Quien quiere la rama ascendente la declara con su motivo: Cs = 0.504 × 1.25 / 4.5 = 0.14.
    let con_rampa = |p: &mut Value| p["usar_la_rampa"] = json!({"motivo": "estructura rígida"});
    let rampa = calcular_con(con_rampa, con_modo_corto).unwrap();
    assert!(cerca(en_x(&rampa).sa_g, 0.504, 1e-9) && cerca(en_x(&rampa).cs, 0.14, 1e-9));
    assert!(en_x(&rampa).nota_de_sa.is_none());
    assert!(rampa.avisos.iter().any(|a| a.contains("estructura rígida")));
    // 2.10.8.1.2 permite Sa = SDS para cualquier período: Cs = 0.2.
    let meseta = calcular_con(|p| p["sa_igual_a_sds"] = json!(true), con_modo_corto).unwrap();
    assert!(igual(en_x(&meseta).cs, 0.2) && en_x(&meseta).nota_de_sa.is_none());
    // Las dos declaraciones juntas se contradicen, y la rampa sin motivo no vale.
    let e = error_con(|p: &mut Value| {
        p["sa_igual_a_sds"] = json!(true);
        p["usar_la_rampa"] = json!({"motivo": "x"});
    });
    assert!(e.contains("se contradicen"), "{e}");
    let e = error_con(|p: &mut Value| p["usar_la_rampa"] = json!({"motivo": " "}));
    assert!(e.contains("«usar_la_rampa»"), "{e}");
    // En la meseta y más allá nada cambia: el edificio de base no lleva nota.
    assert!(en_x(&calculado()).nota_de_sa.is_none());
}

#[test]
fn si_el_tope_cu_ta_cae_en_la_rampa_tambien_se_usa_la_meseta() {
    // hn = 2 m: Ta = 0.0488 × 2^0.75 = 0.0821 s y Cu·Ta = 1.4 × 0.0821 = 0.1149 s > T0.
    // hn = 1 m: Ta = 0.0488 s y Cu·Ta = 0.0683 s < T0 = 0.1 s: el tope cae en la rampa.
    let s = calcular_con(
        |p| p["hn"] = json!({"valor": 1.0, "motivo": "prueba del tope"}),
        |_| {},
    )
    .unwrap();
    let x = &s.direcciones[0];
    assert!(cerca(x.periodo.as_ref().unwrap().t_usado_s, 0.06832, 1e-5));
    let c = x.cortante.as_ref().unwrap();
    // Ecuación 11: 0.72 × (0.4 + 0.6 × 0.6832) = 0.5831 g. Se usa 0.72 g: Cs = 0.2.
    assert!(cerca(c.sa_de_la_ecuacion_g, 0.5831, 1e-4) && igual(c.sa_g, 0.72) && igual(c.cs, 0.2));
}

// A4

/// La combinación «U» del libro, sola, y lo que el cálculo dice de ella.
fn combinacion(terminos: &[(&str, f64)]) -> super::ComboDelLibro {
    let s = calcular_con(
        |_| {},
        |e| {
            e.combos.clear();
            e.combos.insert("U".to_owned(), combo(terminos));
        },
    )
    .unwrap();
    s.combinaciones.del_libro[0].clone()
}

#[test]
fn una_combinacion_concuerda_entera_o_no_concuerda() {
    // Calculado: D 1.344 y 0.756; SX 1.625 y 0.4875; SY 1.3 y 0.39.
    let bien = combinacion(&[
        ("Dead", 1.344),
        ("SDL", 1.344),
        ("Live", 1.0),
        ("SX", 1.625),
        ("SY", 0.39),
    ]);
    assert!(bien.concuerda, "{:?}", bien.desacuerdos);
    let casos: [(&[(&str, f64)], &str); 6] = [
        // Las dos direcciones al 30 %: cada factor, suelto, es uno de los calculados.
        (
            &[
                ("Dead", 1.344),
                ("SDL", 1.344),
                ("Live", 1.0),
                ("SX", 0.4875),
                ("SY", 0.39),
            ],
            "las dos direcciones van al 30 %",
        ),
        (
            &[
                ("Dead", 1.344),
                ("SDL", 1.344),
                ("Live", 1.0),
                ("SX", 1.625),
            ],
            "no lleva «SY»",
        ),
        // La carga muerta de la 7 en una combinación con L.
        (
            &[
                ("Dead", 0.756),
                ("SDL", 0.756),
                ("Live", 1.0),
                ("SX", 1.625),
                ("SY", 0.39),
            ],
            "que es de la 7",
        ),
        (
            &[("Dead", 1.344), ("Live", 1.0), ("SX", 1.625), ("SY", 0.39)],
            "no lleva la carga muerta «SDL»",
        ),
        (
            &[("Dead", 1.344), ("SDL", 0.756), ("SX", 1.625), ("SY", 0.39)],
            "no llevan el mismo factor",
        ),
        // Sin Ev en la 6: 2.10.6.3.1 solo lo permite en la 7 y en la 9.
        (
            &[
                ("Dead", 1.2),
                ("SDL", 1.2),
                ("Live", 1.0),
                ("SX", 1.625),
                ("SY", 0.39),
            ],
            "solo permite Ev = 0 en las combinaciones 7 y 9",
        ),
    ];
    for (terminos, razon) in casos {
        let leida = combinacion(terminos);
        assert!(!leida.concuerda && leida.lectura.is_none(), "{terminos:?}");
        assert!(
            leida.desacuerdos.iter().any(|d| d.contains(razon)),
            "{:?}",
            leida.desacuerdos
        );
    }
}

#[test]
fn las_dos_direcciones_al_100_por_ciento_cubren_de_mas_y_no_son_un_desacuerdo() {
    let terminos = [
        ("Dead", 1.344),
        ("SDL", 1.344),
        ("Live", 1.0),
        ("SX", 1.625),
        ("SY", 1.3),
    ];
    let leida = combinacion(&terminos);
    assert!(leida.concuerda, "{:?}", leida.desacuerdos);
    assert!(leida.lectura.unwrap().contains("cubre de más"));
}

#[test]
fn sin_ev_solo_vale_en_la_7_y_se_dice_para_que() {
    let sin_ev = combinacion(&[("Dead", 0.9), ("SDL", 0.9), ("SX", 0.4875), ("SY", 1.3)]);
    assert!(sin_ev.concuerda);
    let lectura = sin_ev.lectura.unwrap();
    assert!(
        lectura.starts_with("combinación 7, Y al 100 %, con Ev = 0"),
        "{lectura}"
    );
    assert!(lectura.contains("interfaz entre el suelo y la estructura"));
    // Con Ω0 es la 9: SX 2.5 × 1.25 = 3.125 y SY 0.3 × 2.5 = 0.75.
    let con_omega = combinacion(&[("Dead", 0.756), ("SDL", 0.756), ("SX", 3.125), ("SY", 0.75)]);
    assert_eq!(
        con_omega.lectura.as_deref(),
        Some("combinación 9, X al 100 %")
    );
}

#[test]
fn el_conjunto_tiene_que_cubrir_la_6_y_la_7_con_cada_direccion() {
    let s = calcular_con(
        |_| {},
        |e| {
            e.combos.shift_remove("U6 Y");
            e.combos.shift_remove("U7 X");
            // La 7 sin Ev no cubre la 7.
            e.combos.insert(
                "U7 X sin Ev".to_owned(),
                combo(&[("Dead", 0.9), ("SDL", 0.9), ("SX", 1.625), ("SY", 0.39)]),
            );
        },
    )
    .unwrap();
    let faltan = &s.combinaciones.sin_cubrir_en_el_libro;
    assert_eq!(faltan, &["la 6 con Y al 100 %", "la 7 con X al 100 %"]);
    assert!(
        s.avisos.iter().any(|a| a.contains("no cubren")),
        "{:?}",
        s.avisos
    );
}

#[test]
fn el_factor_declarado_del_caso_va_dentro_del_factor_del_libro() {
    // «SX» con factor 1.25: Vt = 1.25 × 2 960 = 3 700 kN, igual a Vb: escala 1 y ρ × escala =
    // 1.3. El libro multiplica el caso sin factor: le toca 1.3 × 1.25 = 1.625, no 1.3.
    let con_factor = |p: &mut Value| p["casos"]["ex"] = json!({"caso": "SX", "factor": 1.25});
    let s = calcular_con(con_factor, |_| {}).unwrap();
    assert!(igual(s.combinaciones.casos[0].al_100, 1.3));
    assert!(s.combinaciones.del_libro.iter().all(|c| c.concuerda));
    let sin_el = calcular_con(con_factor, |e| {
        let terminos = [
            ("Dead", 1.344),
            ("SDL", 1.344),
            ("Live", 1.0),
            ("SX", 1.3),
            ("SY", 0.39),
        ];
        e.combos.insert("U sin factor".to_owned(), combo(&terminos));
    })
    .unwrap();
    let ultima = sin_el.combinaciones.del_libro.last().unwrap();
    assert!(!ultima.concuerda && ultima.desacuerdos[0].contains("1.625 y 0.39"));
}
