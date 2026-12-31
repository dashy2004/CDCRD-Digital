//! Lo que no trae dato en una tabla: rayas en las columnas de números y filas sin comprobar.

use serde_json::{json, Value};

use crate::capitulos::fuentes::Fuentes;
use crate::capitulos::lector::Lector;
use crate::capitulos::numeros::Formato;
use crate::capitulos::pruebas::plano;
use crate::capitulos::Tabla;

/// Vigas con huecos: un uso vacío, una resistencia con raya y un momento que no es un número.
fn fuentes() -> Fuentes {
    Fuentes::de_prueba(&[(
        "v",
        json!([
            {"viga": "V-1", "Mu": 185.0, "phiMn": 217.5, "uso": 0.851},
            {"viga": "V-2", "Mu": 230.0, "phiMn": 217.5, "uso": null},
            {"viga": "V-3", "Mu": 90.0, "phiMn": "—", "uso": ""},
            {"viga": "V-4", "Mu": null, "phiMn": 217.5, "uso": " - "},
            {"viga": "V-5", "Mu": 1.5, "phiMn": 1.4, "uso": 1.071}
        ]),
    )])
}

fn leer(tabla: Value) -> (Option<Tabla>, Vec<String>) {
    let f = fuentes();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("T");
    let t = l.tabla(tabla.as_object().unwrap());
    (t, l.errores)
}

fn celdas(t: &Tabla) -> Vec<Vec<String>> {
    let fila = |f: &crate::capitulos::FilaDeTabla| f.celdas.iter().map(|c| plano(c)).collect();
    t.filas.iter().map(fila).collect()
}

fn columna(t: &Tabla, i: usize) -> Vec<String> {
    celdas(t).into_iter().map(|f| f[i].clone()).collect()
}

#[test]
fn en_una_columna_con_decimales_lo_vacio_y_la_raya_salen_como_raya() {
    let (t, errores) = leer(json!({"titulo": "T", "datos": "v",
        "columnas": [["viga", "Viga"], ["Mu", "Mu", 1], ["phiMn", "φMn", 1], ["uso", "Uso", 3]]}));
    assert_eq!(errores, [] as [&str; 0]);
    let t = t.unwrap();
    assert_eq!(
        celdas(&t),
        [
            ["V-1", "185.0", "217.5", "0.851"],
            ["V-2", "230.0", "217.5", "—"],
            ["V-3", "90.0", "—", "—"],
            ["V-4", "—", "217.5", "—"],
            ["V-5", "1.5", "1.4", "1.071"]
        ]
    );
    // Lo mismo en una tabla escrita a mano, con una celda sin valor o con una marca vacía.
    let (t, errores) = leer(
        json!({"titulo": "T", "encabezados": ["Viga", "Uso"], "decimales": [null, 2],
        "filas": [["V-2", null], ["V-3", "{{v.V-3.uso}}"], ["V-9", "—"], ["V-1", "{{v.V-1.uso}}"]]}),
    );
    assert_eq!(errores, [] as [&str; 0]);
    assert_eq!(columna(&t.unwrap(), 1), ["—", "—", "—", "0.85"]);
}

#[test]
fn sin_decimales_un_dato_vacio_sigue_siendo_un_error_y_un_campo_que_no_existe_tambien() {
    let (_, errores) = leer(json!({"titulo": "T", "datos": "v",
        "columnas": [["viga", "Viga"], ["uso", "Uso"], ["no_hay", "X", 2]]}));
    // Dos usos vacíos y, en las cinco filas, el campo que no existe.
    assert_eq!(errores.len(), 2 + 5, "{errores:?}");
    assert!(errores[0].starts_with("T: fila 1 («V-1»), columna «X»: falta el dato"));
    assert!(errores[1].starts_with("T: fila 2 («V-2»), columna «Uso»: falta el dato"));
    // Con «vacio», la columna dice qué poner en sus huecos.
    let (t, errores) = leer(json!({"titulo": "T", "datos": "v",
        "columnas": [["viga", "Viga"], {"campo": "uso", "titulo": "Uso", "vacio": "s/d"}]}));
    assert_eq!(errores, [] as [&str; 0]);
    assert_eq!(
        columna(&t.unwrap(), 1),
        ["0.851", "s/d", "s/d", " - ", "1.071"]
    );
}

#[test]
fn una_fila_sin_uno_de_los_datos_queda_sin_comprobar_y_nunca_cumple() {
    let (t, errores) = leer(json!({"titulo": "T", "datos": "v", "columnas": [
        ["viga", "Viga"],
        {"titulo": "Estado", "comprobacion": {"valor": "Mu", "operador": "<=", "limite": "phiMn"}}]}));
    assert_eq!(errores, [] as [&str; 0]);
    let t = t.unwrap();
    assert_eq!(
        columna(&t, 1),
        [
            "CUMPLE",
            "NO CUMPLE",
            "sin comprobar",
            "sin comprobar",
            "NO CUMPLE"
        ]
    );
    assert_eq!((t.no_cumplen, t.sin_comprobar), (2, 2));
    // Lo que no cumple y lo que no se pudo comprobar se resaltan.
    let resaltadas: Vec<bool> = t.filas.iter().map(|f| f.resaltada).collect();
    assert_eq!(resaltadas, [false, true, true, true, true]);
}

#[test]
fn el_limite_o_el_valor_de_una_comprobacion_pueden_ser_un_numero_fijo() {
    let con = |comprobacion: Value| {
        let (t, errores) = leer(json!({"titulo": "T", "datos": "v", "columnas": [
            ["viga", "Viga"], {"titulo": "Estado", "comprobacion": comprobacion}]}));
        assert_eq!(errores, [] as [&str; 0]);
        columna(&t.unwrap(), 1)
    };
    assert_eq!(
        con(json!({"valor": "uso", "operador": "<=", "limite": 1.0})),
        [
            "CUMPLE",
            "sin comprobar",
            "sin comprobar",
            "sin comprobar",
            "NO CUMPLE"
        ]
    );
    assert_eq!(
        con(json!({"valor": 200, "operador": "<", "limite": "Mu"})),
        [
            "NO CUMPLE",
            "CUMPLE",
            "NO CUMPLE",
            "sin comprobar",
            "NO CUMPLE"
        ]
    );
}

#[test]
fn un_texto_o_un_campo_que_no_existe_en_una_comprobacion_son_errores() {
    let con = |comprobacion: Value| {
        leer(json!({"titulo": "T", "datos": "v", "columnas": [
            ["viga", "Viga"], {"titulo": "Estado", "comprobacion": comprobacion}]}))
        .1
    };
    let texto = con(json!({"valor": "viga", "operador": "<=", "limite": 1}));
    assert_eq!(texto.len(), 5);
    assert_eq!(
        texto[0],
        "T: fila 1 («V-1»), columna «Estado»: se pidieron decimales y «V-1» no es un número"
    );
    let ausente = con(json!({"valor": "Mu", "operador": "<=", "limite": "phiVn"}));
    assert_eq!(
        ausente[0],
        "T: fila 1 («V-1»), columna «Estado»: la fila no tiene el campo «phiVn»"
    );
    let sin_limite = con(json!({"valor": "Mu", "operador": "<=", "limite": true}));
    assert!(sin_limite[0].contains("cada uno un campo de la fila o un número fijo"));
}

#[test]
fn un_numero_entre_comillas_no_se_queda_sin_resaltar_en_silencio() {
    let con = |celda: Value| {
        leer(json!({"titulo": "T", "encabezados": ["Muro", "D/C"],
                    "filas": [["M-1", 0.81], ["M-2", celda]],
                    "resaltar": {"columna": "D/C", "mayor_que": 1.0}}))
    };
    // Escrito como texto no se compara: es un error, y dice cómo arreglarlo.
    assert_eq!(
        con(json!("1.07")).1,
        ["T: resaltar: fila 2, columna «D/C»: «1.07» no es un número y la condición lo necesita: está escrito \
          como texto; quítele las comillas, o escriba \"—\" si no hay valor"]
    );
    assert_eq!(
        con(json!("alto")).1,
        ["T: resaltar: fila 2, columna «D/C»: «alto» no es un número y la condición lo necesita"]
    );
    // Como número se resalta; una raya o una celda vacía dicen «no hay» y se saltan.
    let resaltadas = |celda: Value| {
        let (t, errores) = con(celda);
        assert_eq!(errores, [] as [&str; 0]);
        t.unwrap()
            .filas
            .iter()
            .map(|f| f.resaltada)
            .collect::<Vec<_>>()
    };
    assert_eq!(resaltadas(json!(1.07)), [false, true]);
    assert_eq!(resaltadas(json!("—")), [false, false]);
    assert_eq!(resaltadas(json!(" - ")), [false, false]);
    assert_eq!(resaltadas(json!("")), [false, false]);
    // Sin regla numérica, un texto en la celda no molesta a nadie.
    let (_, errores) = leer(json!({"titulo": "T", "encabezados": ["Muro", "D/C"],
                                   "filas": [["M-1", "1.07"]],
                                   "resaltar": {"columna": "D/C", "igual_a": "1.07"}}));
    assert_eq!(errores, [] as [&str; 0]);
}

#[test]
fn una_celda_escrita_a_mano_que_dice_que_cumple_queda_anotada_sin_detener_la_tabla() {
    let f = fuentes();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("T");
    let tabla = json!({"titulo": "T", "encabezados": ["Viga", "Estado"],
                       "filas": [["V-1", "CUMPLE"], ["V-2", "Por revisar"]]});
    assert!(l.tabla(tabla.as_object().unwrap()).is_some());
    assert_eq!(l.errores, [] as [&str; 0]);
    assert_eq!(
        l.avisos,
        ["T: el texto «CUMPLE» dice que cumple y el programa no lo comprobó; revise que siga siendo cierto."]
    );
    // Lo que decide el programa en una columna de comprobación no es un aviso.
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("T");
    let tabla = json!({"titulo": "T", "datos": "v", "columnas": [["viga", "Viga"],
        {"titulo": "Estado", "comprobacion": {"valor": "Mu", "operador": "<=", "limite": 500}}]});
    assert!(l.tabla(tabla.as_object().unwrap()).is_some());
    assert_eq!(l.avisos, [] as [&str; 0]);
}
