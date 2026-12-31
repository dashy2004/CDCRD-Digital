use serde_json::json;

use super::*;
use crate::config::FormatoDeNumeros;

fn fuentes() -> Fuentes {
    Fuentes::de_ejemplo()
}

fn con<T>(prueba: impl FnOnce(&mut Lector) -> T) -> (T, Vec<String>) {
    let f = fuentes();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("cap.json, bloque 1");
    let r = prueba(&mut l);
    (r, l.errores)
}

#[test]
fn parte_el_texto_y_las_marcas() {
    use Parte::{Marca, Texto};
    assert_eq!(
        partir("Vu = {{m.M3.Vu|1}} kN").unwrap(),
        [Texto("Vu = "), Marca("m.M3.Vu|1"), Texto(" kN")]
    );
    assert_eq!(partir("{{a}}{{b}}").unwrap(), [Marca("a"), Marca("b")]);
    assert_eq!(partir("sin marcas").unwrap(), [Texto("sin marcas")]);
    assert_eq!(partir("").unwrap(), []);
    // Las llaves de la fórmula no son de la marca.
    assert_eq!(
        partir(r"\sqrt{{{m.M3.fc}}}").unwrap(),
        [Texto(r"\sqrt{"), Marca("m.M3.fc"), Texto("}")]
    );
    assert_eq!(
        partir(r"\frac{{{a}}}{{{b}}}").unwrap(),
        [
            Texto(r"\frac{"),
            Marca("a"),
            Texto("}{"),
            Marca("b"),
            Texto("}")
        ]
    );
    assert!(partir("{{m.M3.Vu").unwrap_err().contains("no se cierra"));
}

#[test]
fn cambia_cada_marca_por_su_dato_con_el_formato_del_documento() {
    let (texto, errores) = con(|l| {
        l.sustituir("{{m.M3.nombre}}: Vu = {{m.M3.Vu|1}} kN, {{ m.M3.phiVn }} y {{v.V-2.Mu|0}}; {{v.#1.nota}}")
    });
    assert_eq!(texto, "Muro norte: Vu = 1,180.0 kN, 1462.24 y 230; ø3/4\"");
    assert_eq!(errores, [] as [&str; 0]);
    let f = fuentes();
    let europeo = Formato::de(&FormatoDeNumeros {
        decimal: ",".into(),
        miles: ".".into(),
    })
    .unwrap();
    let mut l = Lector::nuevo(&f, europeo, Vec::new());
    assert_eq!(
        l.sustituir("{{m.M3.Vu|1}} y {{m.M3.phiVn}}"),
        "1.180,0 y 1462,24"
    );
}

#[test]
fn un_dato_que_falta_es_un_error_con_su_lugar_y_nunca_un_cero() {
    let (texto, errores) = con(|l| {
        l.sustituir(
            "a{{m.M9.Vu}}b{{m.M3.vacio}}c{{x.y}}d{{m.M3.nombre|2}}e{{m.M3}}f{{m.M3.ok}}g{{m.M3.Vu|x}}h{{}}i{{m.M3.Vu|11}}",
        )
    });
    assert_eq!(texto, "abcdefghi");
    let esperados = [
        "cap.json, bloque 1: {{m.M9.Vu}}: en m.json, no existe «M9»; hay: M3, M4",
        "cap.json, bloque 1: {{m.M3.vacio}}: el dato está vacío",
        "cap.json, bloque 1: {{x.y}}: no existe la fuente de datos «x» en datos_capitulos; las hay: m, v",
        "cap.json, bloque 1: {{m.M3.nombre}}: se pidieron decimales y «Muro norte» no es un número",
        "cap.json, bloque 1: {{m.M3}}: es un grupo de datos, no un valor; complete la ruta",
        "cap.json, bloque 1: {{m.M3.ok}}: es verdadero o falso, no un texto ni un número",
        "cap.json, bloque 1: {{m.M3.Vu|x}}: los decimales van de 0 a 10, no «x»",
        "cap.json, bloque 1: hay una marca {{}} vacía",
        "cap.json, bloque 1: {{m.M3.Vu|11}}: los decimales van de 0 a 10, no «11»",
    ];
    assert_eq!(errores, esperados);
}

#[test]
fn el_mismo_error_no_se_repite_y_una_marca_abierta_se_dice() {
    let (_, errores) = con(|l| {
        l.sustituir("{{m.M9.Vu}} {{m.M9.Vu}}");
        l.sustituir("{{m.M3.Vu")
    });
    assert_eq!(errores.len(), 2, "{errores:?}");
    assert!(errores[1].contains("la marca «{{m.M3.Vu» no se cierra"));
}

#[test]
fn sin_fuentes_declaradas_lo_dice() {
    let f = Fuentes::default();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.sustituir("{{m.x}}");
    assert!(
        l.errores[0].ends_with("no hay ninguna declarada"),
        "{:?}",
        l.errores
    );
}

#[test]
fn un_numero_es_un_numero_del_json_o_una_sola_marca() {
    let (numeros, errores) = con(|l| {
        [
            l.numero(&json!(0.75), "phi"),
            l.numero(&json!("{{m.M3.Vu|1}}"), "valor"),
            l.numero(&json!(" {{m.M3.phiVn}} "), "limite"),
            l.numero(&json!("0.90"), "limite"),
        ]
    });
    assert_eq!(errores, [] as [&str; 0]);
    let n: Vec<Numero> = numeros.into_iter().map(Option::unwrap).collect();
    // Un número entre comillas vale, y se escribe como está.
    assert_eq!((n[3].x, n[3].texto.as_str()), (0.9, "0.90"));
    assert_eq!(
        (n[0].x, n[0].texto.as_str(), n[0].decimales),
        (0.75, "0.75", None)
    );
    // El texto lleva los decimales pedidos; el número, todos.
    assert_eq!(
        (n[1].x, n[1].texto.as_str(), n[1].decimales),
        (1180.0, "1,180.0", Some(1))
    );
    assert_eq!((n[2].x, n[2].texto.as_str()), (1462.24, "1462.24"));
}

#[test]
fn donde_hace_falta_un_numero_no_vale_otra_cosa() {
    let (numeros, errores) = con(|l| {
        [
            l.numero(&json!("{{m.M3.nombre}}"), "valor"),
            l.numero(&json!("{{m.M3.vacio}}"), "valor"),
            l.numero(&json!("12,5"), "limite"),
            l.numero(&json!("{{m.M3.Vu}} kN"), "limite"),
            l.numero(&json!(true), "limite"),
            l.numero(&json!("{{m.M9.Vu}}"), "valor"),
            l.numero(&json!("{{m.M3.Vu"), "valor"),
        ]
    });
    assert!(numeros.iter().all(Option::is_none));
    let esperados = [
        "valor: hace falta un número, pero {{m.M3.nombre}}: vale «Muro norte»",
        "valor: hace falta un número, pero {{m.M3.vacio}}: el dato está vacío",
        "limite: hace falta un número o una sola marca {{…}}, y llegó «12,5»",
        "limite: hace falta un número o una sola marca {{…}}, y llegó «{{m.M3.Vu}} kN»",
        "limite: hace falta un número y llegó true",
        "{{m.M9.Vu}}: en m.json, no existe «M9»; hay: M3, M4",
        "valor: hace falta un número o una sola marca {{…}}, y llegó «{{m.M3.Vu»",
    ];
    let sin_lugar: Vec<&str> = errores
        .iter()
        .map(|e| e.trim_start_matches("cap.json, bloque 1: "))
        .collect();
    assert_eq!(sin_lugar, esperados);
}

#[test]
fn las_claves_no_se_repiten_y_las_citas_deben_existir() {
    let (_, errores) = con(|l| {
        l.declarar("ec-vn", Clase::Ecuacion);
        l.declarar("m3", Clase::Figura);
        // Cada clase tiene sus claves: una tabla puede llamarse como una ecuación.
        l.declarar("ec-vn", Clase::Tabla);
        l.declarar("ec-vn", Clase::Ecuacion);
        l.declarar("m3", Clase::Figura);
        l.declarar("doble", Clase::Figura);
        l.declarar("doble", Clase::Ejemplo);
        l.declarar("doble", Clase::Ejemplo);
        l.declarar(" ", Clase::Tabla);
        l.en("cap.json, bloque 7");
        for cita in [
            "ec-vn",
            "ec:ec-vn",
            "tab:ec-vn",
            "fig:m3",
            "m3",
            "ej:doble",
            "fig:doble",
            "tab:m3",
            "fig:nada",
            "otra",
            "x:m3",
            "doble",
        ] {
            l.citar(cita);
        }
        l.comprobar_citas();
    });
    let esperados = [
        "cap.json, bloque 1: la clave «ec-vn» ya la tiene otra ecuación",
        "cap.json, bloque 1: la clave «m3» ya la tiene otra figura",
        "cap.json, bloque 1: la clave «doble» ya la tiene otro ejemplo",
        "cap.json, bloque 1: la clave « » no puede estar vacía ni llevar corchetes",
        "cap.json, bloque 7: [[tab:m3]]: esa clave no es de una tabla",
        "cap.json, bloque 7: [[fig:nada]]: ningún bloque tiene esa clave",
        "cap.json, bloque 7: [[otra]]: ningún bloque tiene esa clave",
        "cap.json, bloque 7: [[x:m3]]: ningún bloque tiene esa clave",
        "cap.json, bloque 7: [[doble]]: hay más de un bloque con esa clave; diga cuál: [[fig:doble]] o [[ej:doble]]",
    ];
    assert_eq!(errores, esperados);
}

#[test]
fn una_cita_lleva_a_su_clave_y_a_su_clase() {
    let claves = [
        (Clase::Figura, "m3".to_owned()),
        (Clase::Ejemplo, "m3".to_owned()),
        (Clase::Ecuacion, "vn".to_owned()),
        (Clase::Tabla, "vn".to_owned()),
        (Clase::Ejemplo, "ej:raro".to_owned()),
    ];
    assert_eq!(destino(&claves, " fig: m3 "), Ok(("m3", Clase::Figura)));
    assert_eq!(destino(&claves, "ej:m3"), Ok(("m3", Clase::Ejemplo)));
    // Sin prefijo, una cita es de una ecuación si hay una con esa clave.
    assert_eq!(destino(&claves, "vn"), Ok(("vn", Clase::Ecuacion)));
    assert_eq!(destino(&claves, "tab:vn"), Ok(("vn", Clase::Tabla)));
    assert!(destino(&claves, "m3")
        .unwrap_err()
        .contains("más de un bloque"));
    // Una clave declarada con el prefijo dentro se cita tal cual.
    assert_eq!(destino(&claves, "ej:raro"), Ok(("ej:raro", Clase::Ejemplo)));
    assert!(destino(&claves, "tab:m3")
        .unwrap_err()
        .contains("no es de una tabla"));
}
