use serde_json::{json, Value};

use super::*;
use crate::capitulos::fuentes::Fuentes;
use crate::capitulos::numeros::Formato;
use crate::capitulos::pruebas::{en_linea, plano};
use crate::capitulos::Tramo;

fn leer(ejemplo: Value) -> (Option<Ejemplo>, Vec<String>) {
    let f = Fuentes::de_ejemplo();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("E");
    let e = l.ejemplo(ejemplo.as_object().unwrap());
    (e, l.errores)
}

fn bueno(ejemplo: Value) -> Ejemplo {
    let (e, errores) = leer(ejemplo);
    assert_eq!(errores, [] as [&str; 0]);
    e.unwrap()
}

fn errores_de(ejemplo: Value) -> Vec<String> {
    let errores = leer(ejemplo).1;
    let sin_lugar = |e: String| e.trim_start_matches("E: ").to_owned();
    errores.into_iter().map(sin_lugar).collect()
}

fn completo() -> Value {
    json!({
        "titulo": "Cortante del muro M3", "clausula": "5.11.12.6.3", "clave": "ej-m3",
        "datos": [["$V_u$, cortante último", "{{m.M3.Vu|1}}", "kN"], ["f'c", 28, "MPa"],
                  ["Tipo de muro", "{{m.M3.nombre}}"]],
        "pasos": [{"texto": "Resistencia con [[ec-vn]], donde $\\alpha_c = 0.17$.",
                   "formula": "\\phi V_n = \\phi (V_c + V_s)",
                   "sustitucion": "\\phi V_n = 0.75(899.6 + 1050.0)",
                   "resultado": "{{m.M3.phiVn|1}}", "unidad": "kN"},
                  {"texto": "Área de corte.", "resultado": 1.0, "unidad": "m²"},
                  {"formula": "A_{cv} = h\\,\\ell_w", "resultado": "1.00", "unidad": "m²"},
                  {"texto": "Solo se explica."}],
        "comprobacion": {"nombre": "Vu ≤ φVn", "valor": "{{m.M3.Vu|1}}", "operador": "<=",
                         "limite": "{{m.M3.phiVn|1}}", "unidad": "kN"},
        "comparar_con": {"valor": "{{m.M3.dc}}", "tolerancia": 0.01}
    })
}

#[test]
fn lee_los_datos_los_pasos_y_decide_el_veredicto() {
    let e = bueno(completo());
    assert_eq!(
        (e.titulo.as_str(), plano(&e.clausula)),
        ("Cortante del muro M3", "5.11.12.6.3".to_owned())
    );
    assert_eq!(en_linea(&e.titulo_escrito), "[Cortante del muro M3]");
    assert_eq!(e.clave.as_deref(), Some("ej-m3"));
    assert_eq!(e.datos.len(), 3);
    // El nombre de un dato admite el formato del texto.
    assert_eq!(en_linea(&e.datos[0].nombre), "[$V_u$][, cortante último]");
    assert_eq!(
        (plano(&e.datos[0].valor), plano(&e.datos[0].unidad)),
        ("1,180.0".to_owned(), "kN".to_owned())
    );
    assert_eq!(
        (plano(&e.datos[1].valor), plano(&e.datos[1].unidad)),
        ("28".to_owned(), "MPa".to_owned())
    );
    assert_eq!(
        (plano(&e.datos[2].nombre), plano(&e.datos[2].valor)),
        ("Tipo de muro".to_owned(), "Muro norte".to_owned())
    );
    assert!(e.datos[2].unidad.is_empty());
    // El resultado va al final del último renglón: tras la sustitución, tras la fórmula o solo.
    let renglones =
        |i: usize| -> Vec<&str> { e.pasos[i].renglones.iter().map(|r| r.fuente()).collect() };
    assert_eq!(
        renglones(0),
        [
            r"\phi V_n = \phi (V_c + V_s)",
            r"\phi V_n = 0.75(899.6 + 1050.0) = 1,462.2 kN"
        ]
    );
    assert_eq!(renglones(1), ["1.0 m²"]);
    assert_eq!(renglones(2), [r"A_{cv} = h\,\ell_w = 1.00 m²"]);
    assert!(renglones(3).is_empty());
    let texto = &e.pasos[0].texto;
    assert!(texto
        .iter()
        .any(|t| matches!(t, Tramo::Referencia(c) if c == "ec-vn")));
    assert!(texto.iter().any(|t| matches!(t, Tramo::Formula(_))));
    let c = e.comprobacion.unwrap();
    assert_eq!(
        (c.valor.as_str(), c.limite.as_str(), c.unidad.as_str()),
        ("1,180.0", "1,462.2", "kN")
    );
    assert_eq!((c.operador.signo(), c.cumple), ("≤", true));
    // Sin «calculado» se coteja valor entre límite; sin «nombre», se llama «Uso».
    let k = e.cotejo.unwrap();
    assert_eq!((plano(&k.nombre), k.coincide), ("Uso".to_owned(), true));
    assert_eq!(
        (k.calculado.as_str(), k.guardado.as_str()),
        ("0.807", "0.807")
    );
    assert_eq!(
        (k.diferencia.as_str(), k.tolerancia.as_str()),
        ("0.00", "1.0")
    );
}

#[test]
fn el_veredicto_sale_de_los_numeros_completos_y_no_de_los_redondeados() {
    let de = |comprobacion: Value| {
        bueno(json!({"titulo": "T", "comprobacion": comprobacion}))
            .comprobacion
            .unwrap()
    };
    // Redondeados a cero decimales los dos valen 100; sin redondear, no cumple.
    let c = de(
        json!({"nombre": "a ≤ b", "valor": 100.4, "operador": "<=", "limite": 100.3, "decimales": 0}),
    );
    assert_eq!(
        (c.valor.as_str(), c.limite.as_str(), c.cumple),
        ("100", "100", false)
    );
    // Sin decimales pedidos: tres por debajo de 10 y uno desde ahí.
    let c = de(
        json!({"nombre": "$A_s \\ge A_{s,min}$", "valor": 1136, "operador": ">=", "limite": 540,
                      "unidad": "mm²"}),
    );
    assert_eq!(
        (c.valor.as_str(), c.limite.as_str(), c.cumple),
        ("1,136.0", "540.0", true)
    );
    assert!(matches!(c.nombre.as_slice(), [Tramo::Formula(_)]));
    let c =
        de(json!({"nombre": "masa", "valor": "{{m.M3.dc}}", "operador": ">=", "limite": "0.90"}));
    assert_eq!(
        (c.valor.as_str(), c.limite.as_str(), c.cumple),
        ("0.807", "0.900", false)
    );
    // Los decimales de la marca mandan sobre los de la comprobación.
    let c = de(
        json!({"nombre": "x", "valor": "{{m.M4.Vu|2}}", "operador": "<", "limite": "{{m.M4.phiVn}}",
                      "decimales": 0}),
    );
    assert_eq!(
        (c.valor.as_str(), c.limite.as_str(), c.cumple),
        ("1,500.50", "1,462", false)
    );
}

#[test]
fn el_cotejo_que_no_coincide_no_es_un_error_pero_queda_dicho() {
    let con = |comparar: Value| {
        let mut e = completo();
        e["comparar_con"] = comparar;
        bueno(e).cotejo.unwrap()
    };
    // La tolerancia es relativa al valor guardado: 0.807 contra 0.85 difiere un 5.06 %.
    let lejos = con(json!({"valor": 0.85, "tolerancia": 0.01}));
    assert!(!lejos.coincide);
    assert_eq!(
        (lejos.calculado.as_str(), lejos.guardado.as_str()),
        ("0.807", "0.850")
    );
    assert_eq!(
        (lejos.diferencia.as_str(), lejos.tolerancia.as_str()),
        ("5.06", "1.0")
    );
    assert!(con(json!({"valor": 0.85, "tolerancia": 0.06})).coincide);
    assert!(con(json!({"valor": 0.81})).coincide, "por defecto, el 1 %");
    assert!(!con(json!({"valor": 0.82})).coincide);
    // Con «calculado» se coteja ese número, y «nombre» dice cuál es.
    let propio = con(
        json!({"nombre": "$\\phi V_n$ (kN)", "calculado": "{{m.M3.phiVn}}", "valor": 1462.0,
                            "tolerancia": 0.001}),
    );
    assert_eq!(en_linea(&propio.nombre), r"[$\phi V_n$][ (kN)]");
    assert_eq!(
        (
            propio.calculado.as_str(),
            propio.guardado.as_str(),
            propio.coincide
        ),
        ("1,462.2", "1,462.0", true)
    );
    assert_eq!(propio.diferencia, "0.02");
    // Justo en el borde coincide, pese al redondeo binario; contra cero, la diferencia es el valor.
    assert!(con(json!({"calculado": 101, "valor": 100, "tolerancia": 0.01})).coincide);
    assert!(!con(json!({"calculado": 0.5, "valor": 0, "tolerancia": 0.01})).coincide);
    assert!(con(json!({"calculado": 0, "valor": 0, "tolerancia": 0})).coincide);
}

#[test]
fn el_cotejo_vale_sin_comprobacion_si_dice_que_se_calculo() {
    let e = bueno(
        json!({"titulo": "T", "comparar_con": {"nombre": "V (kN)", "calculado": "{{m.M3.Vu}}",
                                                       "valor": 1180.0, "tolerancia": 0.001}}),
    );
    assert!(e.comprobacion.is_none() && e.pasos.is_empty());
    assert!(e.cotejo.unwrap().coincide);
}

#[test]
fn el_veredicto_no_se_escribe_a_mano() {
    let errores = errores_de(json!({
        "titulo": "El muro cumple",
        "datos": [["Cumple con holgura", 1, "kN"]],
        "pasos": [{"texto": "Se ve que no cumple."}, {"texto": "El incumplimiento se revisa; hay que cumplir."}],
        "comprobacion": {"nombre": "Vu ≤ φVn: CUMPLE", "valor": 1, "operador": "<=", "limite": 2},
        "comparar_con": {"nombre": "Los dos cumplen", "valor": 0.5}
    }));
    assert_eq!(errores.len(), 5, "{errores:?}");
    assert!(errores
        .iter()
        .all(|e| e.contains("el veredicto lo escribe el programa")));
    assert!(errores[0].starts_with("«El muro cumple» dice que cumple"));
}

#[test]
fn tampoco_en_la_clausula_ni_en_un_valor_un_resultado_o_una_unidad() {
    let errores = errores_de(json!({
        "titulo": "Muro", "clausula": "5.11, cumple",
        "datos": [["Estado", "Cumple", "kN"], ["Cortante", 1, "kN, cumple"]],
        "pasos": [{"texto": "Resistencia.", "resultado": "1.0 (cumple)", "unidad": "kN"},
                  {"texto": "Otra.", "resultado": "{{m.M3.phiVn|1}}", "unidad": "kN: CUMPLE"}],
        "comprobacion": {"nombre": "Vu ≤ φVn", "valor": 1, "operador": "<=", "limite": 2,
                         "unidad": "kN (CUMPLE)"}
    }));
    let escritos: Vec<&str> = errores
        .iter()
        .filter_map(|e| e.strip_suffix(
            " dice que cumple; en un ejemplo el veredicto lo escribe el programa con la «comprobacion»: \
             quítelo del texto",
        ))
        .collect();
    assert_eq!(
        escritos,
        [
            "«Cumple»",
            "«kN, cumple»",
            "«1.0 (cumple)»",
            "«kN: CUMPLE»",
            "«kN (CUMPLE)»",
            "«5.11, cumple»"
        ],
        "{errores:?}"
    );
    // «Incumplimiento» o «cumplir» no son un veredicto, y una unidad corriente tampoco.
    let limpio = json!({"titulo": "Muro", "clausula": "Requisitos por cumplir, 5.11",
                        "pasos": [{"texto": "Área.", "resultado": "1.00", "unidad": "m²"}]});
    assert_eq!(errores_de(limpio), [] as [&str; 0]);
}

#[test]
fn rechaza_los_ejemplos_mal_armados() {
    let con_paso = |extra: Value| {
        let mut e = json!({"titulo": "T", "pasos": [{"texto": "a"}]});
        for (k, v) in extra.as_object().unwrap() {
            e[k.as_str()] = v.clone();
        }
        e
    };
    let con_pasos = |pasos: Value| json!({"titulo": "T", "pasos": pasos});
    let con_comprobacion = |c: Value| json!({"titulo": "T", "comprobacion": c});
    for (ejemplo, parte) in [
        (
            json!({"pasos": [{"texto": "a"}]}),
            "falta «titulo» en el ejemplo",
        ),
        (
            json!({"titulo": "T"}),
            "no tiene «pasos», «comprobacion» ni «comparar_con»",
        ),
        (con_pasos(json!("x")), "«pasos» debe ser una lista"),
        (con_pasos(json!(["x"])), "el paso 1 debe ser un objeto"),
        (con_pasos(json!([{}])), "el paso 1 no dice nada"),
        (
            con_pasos(json!([{"texto": 5}])),
            "paso 1: «texto» debe ser un texto",
        ),
        (
            con_pasos(json!([{"formula": 5}])),
            "paso 1: «formula» debe ser un texto",
        ),
        (
            con_pasos(json!([{"texto": "a", "unidad": "kN"}])),
            "hay «unidad» pero no «resultado»",
        ),
        (
            con_pasos(json!([{"formula": "\\foo"}])),
            "orden desconocida «\\foo»",
        ),
        (
            con_pasos(json!([{"texto": "a", "formla": "x"}])),
            "el paso 1 no tiene «formla»",
        ),
        (
            con_pasos(json!([{"texto": "a", "resultado": "{{m.M9.x}}"}])),
            "no existe «M9»",
        ),
        (
            con_paso(json!({"datos": [["a"]]})),
            "el dato 1 debe ser [nombre, valor, unidad]",
        ),
        (
            con_paso(json!({"datos": [["a", 1, "kN", "sobra"]]})),
            "el dato 1 debe ser",
        ),
        (
            con_paso(json!({"datos": [["a", ""]]})),
            "dato 1: falta el valor",
        ),
        (
            con_paso(json!({"datos": [["a", [1]]]})),
            "dato 1: se esperaba un texto o un número",
        ),
        (
            con_paso(json!({"datos": [[5, 1]]})),
            "dato 1: el nombre debe ser un texto",
        ),
        (
            con_paso(json!({"datos": [["$\\foo$", 1]]})),
            "orden desconocida",
        ),
        (con_paso(json!({"nota": "x"})), "el ejemplo no tiene «nota»"),
        (
            con_paso(json!({"comparar_con": {"valor": 1}})),
            "diga qué se coteja con «calculado»",
        ),
        (
            con_paso(json!({"comparar_con": 5})),
            "«comparar_con» debe ser un objeto",
        ),
        (
            con_comprobacion(json!("x")),
            "«comprobacion» debe ser un objeto",
        ),
        (
            con_comprobacion(json!({"valor": 1, "limite": 2})),
            "«operador» es uno de <=, <, >= y >",
        ),
        (
            con_comprobacion(json!({"operador": "<=", "limite": 2})),
            "a la comprobación le falta «valor»",
        ),
        (
            con_comprobacion(json!({"operador": "<=", "valor": 2})),
            "a la comprobación le falta «limite»",
        ),
        (
            con_comprobacion(json!({"operador": "<=", "valor": "{{m.M3.nombre}}", "limite": 2})),
            "la comprobación, «valor»: hace falta un número",
        ),
        (
            con_comprobacion(json!({"operador": "<=", "valor": 1, "limite": 2, "decimales": -1})),
            "«decimales» va de 0 a 10",
        ),
        (
            con_comprobacion(json!({"operador": "<=", "valor": 1, "limite": 2, "limte": 3})),
            "la comprobación no tiene «limte»",
        ),
    ] {
        let errores = errores_de(ejemplo.clone());
        assert!(
            errores.iter().any(|e| e.contains(parte)),
            "{ejemplo}: {errores:?}"
        );
    }
    let con = |comparar: Value| {
        let mut e = completo();
        e["comparar_con"] = comparar;
        errores_de(e).join(" | ")
    };
    assert!(con(json!({"tolerancia": 0.1})).contains("a comparar_con le falta «valor»"));
    assert!(con(json!({"valor": 1, "tolerancia": -1}))
        .contains("«tolerancia» es la diferencia relativa"));
    assert!(con(json!({"valor": 1, "tolerancia": 5})).contains("0.01 es el 1 %"));
    assert!(con(json!({"valor": "uno"})).contains("comparar_con, «valor»: hace falta un número"));
    assert!(con(json!({"valor": 1, "calculado": "x"}))
        .contains("comparar_con, «calculado»: hace falta"));
    assert!(con(json!({"valor": 1, "nombre": 5})).contains("«nombre» debe ser un texto"));
    assert!(con(json!({"valor": 1, "de": "valor"})).contains("comparar_con no tiene «de»"));
    let limite_cero = json!({"titulo": "T", "comprobacion": {"valor": 1, "operador": "<=", "limite": 0},
                             "comparar_con": {"valor": 1}});
    assert!(errores_de(limite_cero)[0].contains("el límite es cero"));
}
