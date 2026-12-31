use serde_json::{json, Value};

use crate::capitulos::fuentes::Fuentes;
use crate::capitulos::lector::Lector;
use crate::capitulos::numeros::Formato;
use crate::capitulos::pruebas::{en_linea, plano};
use crate::capitulos::{Lado, Tabla, Tramo};

fn leer_con(fuentes: &Fuentes, tabla: Value) -> (Option<Tabla>, Vec<String>) {
    let mut l = Lector::nuevo(fuentes, Formato::default(), Vec::new());
    l.en("T");
    let t = l.tabla(tabla.as_object().unwrap());
    (t, l.errores)
}

fn leer(tabla: Value) -> (Option<Tabla>, Vec<String>) {
    leer_con(&Fuentes::de_ejemplo(), tabla)
}

fn buena(tabla: Value) -> Tabla {
    let (t, errores) = leer(tabla);
    assert_eq!(errores, [] as [&str; 0]);
    t.unwrap()
}

fn celdas(t: &Tabla) -> Vec<Vec<String>> {
    let fila = |f: &crate::capitulos::FilaDeTabla| f.celdas.iter().map(|c| plano(c)).collect();
    t.filas.iter().map(fila).collect()
}

fn titulos(t: &Tabla) -> Vec<String> {
    t.columnas.iter().map(|c| plano(&c.titulo)).collect()
}

fn resaltadas(t: &Tabla) -> Vec<bool> {
    t.filas.iter().map(|f| f.resaltada).collect()
}

fn errores_de(tabla: Value) -> Vec<String> {
    let errores = leer(tabla).1;
    let sin_lugar = |e: String| e.trim_start_matches("T: ").to_owned();
    errores.into_iter().map(sin_lugar).collect()
}

#[test]
fn escribe_una_tabla_fila_por_fila_con_decimales_por_columna() {
    let t = buena(json!({
        "titulo": "Cortante de {{m.M3.nombre}}", "clave": "t1",
        "encabezados": ["Muro", "Vu (kN)", "D/C", "Nota"],
        "filas": [["M-1", 1180.456, 0.8071, "—"], ["M-2", "{{m.M4.Vu}}", "{{m.M3.dc|2}}", 7]],
        "decimales": [null, 1, 3, null], "anchos": [3, 2, 2, 4], "alineacion": ["l", "r", "c", "I"],
        "nota": "Valores de **ETABS**.", "letra": 7.5
    }));
    assert_eq!(t.titulo, "Cortante de Muro norte");
    assert_eq!(t.clave.as_deref(), Some("t1"));
    assert_eq!(
        celdas(&t),
        [
            ["M-1", "1,180.5", "0.807", "—"],
            ["M-2", "1,500.5", "0.81", "7"]
        ]
    );
    assert_eq!(titulos(&t), ["Muro", "Vu (kN)", "D/C", "Nota"]);
    let lados: Vec<Lado> = t.columnas.iter().map(|c| c.lado).collect();
    assert_eq!(
        lados,
        [
            Lado::Izquierda,
            Lado::Derecha,
            Lado::Centro,
            Lado::Izquierda
        ]
    );
    assert_eq!(t.columnas[3].ancho, 4.0);
    assert_eq!((t.letra, t.en_anexo, t.nota.len()), (7.5, false, 3));
    assert!(matches!(&t.nota[1], Tramo::Texto { negrita: true, .. }));
}

#[test]
fn por_defecto_la_primera_columna_va_a_la_izquierda_y_las_demas_centradas() {
    let t = buena(json!({"titulo": "T", "encabezados": ["a", "b", 3], "filas": [["x", 1, 2.50]]}));
    let lados: Vec<Lado> = t.columnas.iter().map(|c| c.lado).collect();
    assert_eq!(lados, [Lado::Izquierda, Lado::Centro, Lado::Centro]);
    assert_eq!(titulos(&t), ["a", "b", "3"]);
    assert_eq!(celdas(&t), [["x", "1", "2.5"]]);
    assert_eq!((t.letra, t.no_cumplen), (8.5, 0));
}

#[test]
fn los_encabezados_y_las_celdas_admiten_formulas_y_simbolos() {
    let f = Fuentes::de_ejemplo();
    let mut errores = Vec::new();
    let simbolos = crate::capitulos::simbolos::declarados(&["V_u".to_owned()], &mut errores);
    let mut l = Lector::nuevo(&f, Formato::default(), simbolos);
    let escrita = json!({"titulo": "T", "encabezados": ["Muro", "$\\phi V_n$ (kN)", "Vu (kN)"],
                         "filas": [["**M-1**", "$\\sqrt{2}$", "ver [[ec-1]]"]]});
    let t = l.tabla(escrita.as_object().unwrap()).unwrap();
    assert_eq!(en_linea(&t.columnas[1].titulo), r"[$\phi V_n$][ (kN)]");
    assert_eq!(en_linea(&t.columnas[2].titulo), "[V][_:u][ (kN)]");
    assert_eq!(en_linea(&t.filas[0].celdas[0]), "[n:M-1]");
    assert_eq!(en_linea(&t.filas[0].celdas[1]), r"[$\sqrt{2}$]");
    assert_eq!(en_linea(&t.filas[0].celdas[2]), "[ver ][→ec-1]");
    // En una tabla de datos, los títulos igual; lo que viene del archivo no es formato.
    let de_datos = json!({"titulo": "T", "datos": "v",
                          "columnas": [["viga", "Viga"], ["Mu", "$M_u$ (kN·m)", 0],
                                       {"campo": "nota", "titulo": "Vu", "vacio": "—"}]});
    let t = l.tabla(de_datos.as_object().unwrap()).unwrap();
    assert_eq!(en_linea(&t.columnas[1].titulo), "[$M_u$][ (kN·m)]");
    assert_eq!(en_linea(&t.columnas[2].titulo), "[V][_:u]");
    assert_eq!(en_linea(&t.filas[0].celdas[2]), "[ø3/4\"]");
    assert_eq!(en_linea(&t.filas[1].celdas[2]), "[—]");
    assert_eq!(l.errores, [] as [&str; 0]);
}

#[test]
fn saca_las_filas_de_un_archivo_de_datos() {
    let t = buena(json!({
        "titulo": "Vigas", "datos": "v",
        "columnas": [["viga", "Viga"], ["Mu", "Mu (kN·m)", 1], ["phiMn", "φMn (kN·m)", 0],
                     {"campo": "nota", "titulo": "Acero", "vacio": "—", "ancho": 2, "alineacion": "l"},
                     {"titulo": "Estado", "comprobacion": {"valor": "Mu", "operador": "<=", "limite": "phiMn"}},
                     "#"]
    }));
    assert_eq!(
        celdas(&t),
        [
            ["V-1", "185.0", "218", "ø3/4\"", "CUMPLE", "1"],
            // 230.25 con un decimal es un empate exacto, y se redondea al par como en el resto
            // de la memoria y en el motor en Python.
            ["V-2", "230.2", "218", "—", "NO CUMPLE", "2"]
        ]
    );
    assert_eq!(
        resaltadas(&t),
        [false, true],
        "lo que no cumple se resalta solo"
    );
    assert_eq!(t.no_cumplen, 1);
    assert_eq!(
        titulos(&t),
        ["Viga", "Mu (kN·m)", "φMn (kN·m)", "Acero", "Estado", "#"]
    );
    assert_eq!(
        (t.columnas[3].ancho, t.columnas[3].lado),
        (2.0, Lado::Izquierda)
    );
}

#[test]
fn un_grupo_de_grupos_tambien_es_una_tabla_y_sin_columnas_salen_todas() {
    let muros = json!({"muros": {"M1": {"Vu": 10.5, "ok": "sí"}, "M2": {"Vu": 20, "ok": "no"}}});
    let f = Fuentes::de_prueba(&[("r", muros)]);
    let todas = json!({"titulo": "T", "datos": "r.muros", "decimales": [2, null]});
    let (t, errores) = leer_con(&f, todas);
    assert_eq!(errores, [] as [&str; 0]);
    assert_eq!(celdas(&t.unwrap()), [["10.50", "sí"], ["20.00", "no"]]);
    let con_nombre = json!({"titulo": "T", "datos": "r.muros", "columnas": ["#", "Vu"]});
    let (t, _) = leer_con(&f, con_nombre);
    assert_eq!(celdas(&t.unwrap()), [["M1", "10.5"], ["M2", "20"]]);
}

#[test]
fn resalta_las_filas_que_cumplen_la_condicion() {
    let base = |resaltar: Value| {
        buena(
            json!({"titulo": "T", "encabezados": ["Muro", "D/C", "Estado"],
                     "filas": [["M-1", 0.81, "bien"], ["M-2", 1.0, "justo"], ["M-3", 1.07, "mal"],
                               ["M-4", "—", "mal"]],
                     "resaltar": resaltar}),
        )
    };
    let con = |resaltar: Value| resaltadas(&base(resaltar));
    // El número de la columna se cuenta desde 0; su título no deja dudas.
    assert_eq!(
        con(json!({"columna": 1, "mayor_que": 1.0})),
        [false, false, true, false]
    );
    assert_eq!(
        con(json!({"columna": "D/C", "mayor_o_igual": 1})),
        [false, true, true, false]
    );
    assert_eq!(
        con(json!({"columna": 1, "menor_que": 1})),
        [true, false, false, false]
    );
    assert_eq!(
        con(json!({"columna": 1, "menor_o_igual": "{{m.M3.dc}}"})),
        [false; 4]
    );
    assert_eq!(
        con(json!({"columna": 1, "igual_a": 1})),
        [false, true, false, false]
    );
    assert_eq!(
        con(json!({"columna": 2, "igual_a": "mal"})),
        [false, false, true, true]
    );
    let dos = json!([{"columna": 1, "menor_que": 0.9}, {"columna": "Estado", "igual_a": "justo"}]);
    assert_eq!(con(dos), [true, true, false, false]);
    // En una tabla de datos la columna también se nombra por su campo.
    let t = buena(
        json!({"titulo": "T", "datos": "v", "columnas": [["viga", "Viga"], ["Mu", "Mu (kN·m)", 0]],
                         "resaltar": {"columna": "Mu", "mayor_que": 200}}),
    );
    assert_eq!(resaltadas(&t), [false, true]);
}

#[test]
fn una_tabla_larga_pasa_al_anexo_salvo_que_se_diga_otra_cosa() {
    let con = |filas: usize, anexo: Option<Value>| {
        let filas: Vec<Value> = (0..filas).map(|i| json!([i, i * 2])).collect();
        let mut tabla = json!({"titulo": "T", "encabezados": ["a", "b"], "filas": filas});
        if let Some(a) = anexo {
            tabla["anexo"] = a;
        }
        buena(tabla).en_anexo
    };
    assert!(!con(120, None), "tres páginas justas se quedan");
    assert!(con(121, None));
    assert!(con(121, Some(json!("auto"))));
    assert!(!con(121, Some(json!(false))));
    assert!(con(2, Some(json!(true))));
}

#[test]
fn lo_que_falta_o_no_es_un_numero_se_dice_con_su_fila_y_su_columna() {
    let errores = errores_de(json!({
        "titulo": "T", "datos": "v",
        "columnas": [["viga", "Viga", 1], ["nota", "Acero"], ["no_hay", "X"],
                     {"titulo": "Estado", "comprobacion": {"valor": "nota", "operador": "<=", "limite": "phiMn"}}]
    }));
    let falta =
        "falta el dato; si es correcto que falte, dé a la columna «vacio», por ejemplo \"—\"";
    let esperados = [
        "fila 1 («V-1»), columna «Viga»: se pidieron decimales y «V-1» no es un número".to_owned(),
        format!("fila 1 («V-1»), columna «X»: {falta}"),
        "fila 1 («V-1»), columna «Estado»: se pidieron decimales y «ø3/4\"» no es un número"
            .to_owned(),
        "fila 2 («V-2»), columna «Viga»: se pidieron decimales y «V-2» no es un número".to_owned(),
        format!("fila 2 («V-2»), columna «Acero»: {falta}"),
        // En «Estado», a la fila 2 le falta un dato: queda sin comprobar, que no es un error.
        format!("fila 2 («V-2»), columna «X»: {falta}"),
    ];
    assert_eq!(errores, esperados);
    let escrita = errores_de(json!({"titulo": "T", "encabezados": ["a", "b"],
        "filas": [[null, true], ["{{m.M9.x}}", "{{m.M3.nombre|1}}"], [1], "x"]}));
    let esperados = [
        "fila 1, columna «a»: la celda está vacía; escriba lo que debe salir, por ejemplo \"—\"",
        "fila 1, columna «b»: una celda es un texto o un número y llegó true",
        "{{m.M9.x}}: en m.json, no existe «M9»; hay: M3, M4",
        "fila 2, columna «b»: se pidieron decimales y «Muro norte» no es un número",
        "la fila 3 debe ser una lista de 2 celdas, como los encabezados",
        "la fila 4 debe ser una lista de 2 celdas, como los encabezados",
    ];
    assert_eq!(escrita, esperados);
}

#[test]
fn resaltar_no_adivina_la_columna_ni_compara_textos_como_numeros() {
    let con = |resaltar: Value| {
        errores_de(json!({"titulo": "T", "datos": "v",
                          "columnas": [["viga", "Viga"], {"campo": "nota", "titulo": "Acero", "vacio": "—"}],
                          "resaltar": resaltar}))
    };
    let sin_columna = con(json!({"columna": 2, "mayor_que": 1}));
    assert_eq!(sin_columna.len(), 1);
    assert!(sin_columna[0].contains("contado desde 0; la tabla tiene: 0 «Viga», 1 «Acero»"));
    assert!(con(json!({"columna": -1, "mayor_que": 1}))[0].contains("contado desde 0"));
    assert!(con(json!({"columna": "Otra", "mayor_que": 1}))[0].contains("contado desde 0"));
    assert!(con(json!({"mayor_que": 1}))[0].contains("contado desde 0"));
    assert!(con(json!({"columna": 1}))[0].contains("una sola condición"));
    let dos = con(json!({"columna": 1, "mayor_que": 1, "menor_que": 2}));
    assert!(dos[0].contains("una sola condición"));
    let texto = con(json!({"columna": 1, "mayor_que": "uno"}));
    assert!(texto[0].contains("resaltar, «mayor_que»: hace falta un número"));
    assert!(
        con(json!({"columna": 1, "igual_a": [1]}))[0].contains("hace falta un texto o un número")
    );
    assert!(con(json!({"columna": 1, "mayor": 1}))[0].contains("resaltar no tiene «mayor»"));
    assert!(con(json!("columna 2"))[0].contains("«resaltar» es"));
    // Un texto que viene de los datos no se compara como número; un hueco declarado se salta.
    assert_eq!(
        con(json!({"columna": 1, "mayor_que": 1})),
        ["resaltar: fila 1 («V-1»), columna «Acero»: «ø3/4\"» no es un número y la condición lo necesita"]
    );
}

#[test]
fn rechaza_las_tablas_mal_armadas() {
    let escrita = |extra: Value| {
        let mut t = json!({"titulo": "T", "encabezados": ["a"], "filas": [[1]]});
        for (k, v) in extra.as_object().unwrap() {
            t[k.as_str()] = v.clone();
        }
        t
    };
    let de_datos = |columnas: Value| json!({"titulo": "T", "datos": "v", "columnas": columnas});
    let operador_malo =
        json!([{"comprobacion": {"valor": "Mu", "operador": "=", "limite": "phiMn"}}]);
    for (tabla, parte) in [
        (
            json!({"encabezados": ["a"], "filas": [[1]]}),
            "falta «titulo» en la tabla",
        ),
        (json!({"titulo": "T"}), "le faltan «encabezados», o «datos»"),
        (
            json!({"titulo": "T", "encabezados": []}),
            "le faltan «encabezados»",
        ),
        (
            json!({"titulo": "T", "encabezados": ["a"]}),
            "le faltan sus «filas»",
        ),
        (
            json!({"titulo": "T", "encabezados": ["a"], "filas": []}),
            "no tiene ninguna fila",
        ),
        (escrita(json!({"datos": "v"})), "no las dos cosas"),
        (escrita(json!({"columnas": ["a"]})), "«columnas» solo vale"),
        (escrita(json!({"titlo": 1})), "la tabla no tiene «titlo»"),
        (
            escrita(json!({"decimales": [1, 2]})),
            "«decimales» lleva un valor por columna y la tabla tiene 1 columna",
        ),
        (
            escrita(json!({"decimales": [11]})),
            "los decimales van de 0 a 10",
        ),
        (
            escrita(json!({"anchos": [0]})),
            "un ancho es un número mayor que cero",
        ),
        (escrita(json!({"alineacion": ["x"]})), "la alineación es"),
        (escrita(json!({"anexo": "si"})), "«anexo» es"),
        (escrita(json!({"letra": 20})), "«letra» va de 6 a 11"),
        (escrita(json!({"nota": 5})), "«nota» debe ser un texto"),
        (
            json!({"titulo": "T", "datos": 5}),
            "«datos» es el nombre de una fuente",
        ),
        (
            json!({"titulo": "T", "datos": "m.M3.Vu"}),
            "«m.M3.Vu» no es una tabla",
        ),
        (
            json!({"titulo": "T", "datos": "v.#1"}),
            "«v.#1» no es una tabla",
        ),
        (
            json!({"titulo": "T", "datos": "zz"}),
            "no existe la fuente de datos «zz»",
        ),
        (
            json!({"titulo": "T", "datos": "v", "filas": [[1]]}),
            "«filas» sobra",
        ),
        (
            de_datos(json!([])),
            "«columnas» es una lista con al menos una",
        ),
        (
            de_datos(json!([5])),
            "una columna es un campo, una lista o un objeto",
        ),
        (de_datos(json!([[1, "a"]])), "una columna es [\"campo\""),
        (
            de_datos(json!([["Mu", "a", 1, 2]])),
            "una columna es [\"campo\"",
        ),
        (
            de_datos(json!([{"titulo": "a"}])),
            "lleva «campo» o «comprobacion»",
        ),
        (
            de_datos(json!([{"campo": "Mu", "ancho": -1}])),
            "un ancho es",
        ),
        (
            de_datos(json!([{"campo": "Mu", "decimal": 1}])),
            "la columna no tiene «decimal»",
        ),
        (
            de_datos(operador_malo),
            "un «operador» de entre <=, <, >= y >",
        ),
    ] {
        let errores = errores_de(tabla.clone());
        assert!(
            errores.iter().any(|e| e.contains(parte)),
            "{tabla}: {errores:?}"
        );
    }
    // Una fuente con filas que no son grupos no deja deducir las columnas.
    let f = Fuentes::de_prueba(&[("n", json!([1, 2]))]);
    let (_, errores) = leer_con(&f, json!({"titulo": "T", "datos": "n"}));
    assert!(errores[0].contains("diga qué «columnas»"), "{errores:?}");
}
