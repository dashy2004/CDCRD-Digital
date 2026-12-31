//! Una memoria hecha solo de capítulos propios: todo texto visible pasa por el mismo lector,
//! nada queda sin interpretar, la descripción del proyecto puede ser propia y, sin capítulos del
//! programa entre medias, manda el número de cada capítulo.

mod capitulos_comun;

use std::path::PathBuf;

use capitulos_comun::{capitulos, generar, parte, texto, texto_de};
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::Datos;
use cdcrd_nucleo::memoria::Generada;
use cdcrd_nucleo::Resultado;
use serde_json::{json, Value};

/// Carpeta temporal, que se borra sola, con los capítulos y datos que se le escriban.
struct Proyecto(PathBuf);

impl Proyecto {
    fn nuevo(nombre: &str) -> Self {
        let carpeta =
            std::env::temp_dir().join(format!("cdcrd-orden-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        Self(carpeta)
    }

    fn escribir(&self, nombre: &str, contenido: &Value) -> String {
        std::fs::write(self.0.join(nombre), contenido.to_string()).unwrap();
        nombre.to_owned()
    }

    fn generar(&self, memoria: Value) -> Resultado<Generada> {
        let cfg = Memoria::desde_json(memoria).unwrap();
        generar(&cfg, &Datos::default(), &self.0)
    }
}

impl Drop for Proyecto {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn todo_texto_visible_interpreta_citas_datos_y_formulas() {
    let p = Proyecto::nuevo("texto");
    p.escribir("d.json", &json!({"caso": "A", "V": 1234.6}));
    let capitulo = json!({"titulo": "Sismo del caso {{d.caso}}", "contenido": [
        {"seccion": "Regla de [[ec-v]]"},
        {"subseccion": "Con $V_n$ y {{d.V|0}} kN"},
        {"ecuacion": "V = C_s W", "clave": "ec-v"},
        {"figura": {"ruta": "no-existe.png", "titulo": "Espectro del caso {{d.caso}}, $S_a$", "clave": "esp",
                    "fuente": "Base: [[fig:otra]]. V = {{d.V|1}} kN, $\\phi V_n$ y Vu."}},
        {"figura": {"ruta": "tampoco.png", "titulo": "Otra", "clave": "otra"}},
        {"tabla": {"titulo": "Pesos, ver [[fig:esp]]", "clave": "pesos", "encabezados": ["De dónde", "Vu (kN)"],
                   "filas": [["[[ec-v]]", "{{d.V|1}}"]], "nota": "Según [[tab:pesos]]."}},
        {"ejemplo": {"titulo": "caso {{d.caso}} con [[ec-v]]", "clausula": "ver [[fig:esp]]",
                     "datos": [["$V$", "{{d.V|0}}", "kN·m"]], "pasos": [{"texto": "Paso de [[ej:uno]]."}]},
         "clave": "uno"}
    ]});
    let g = p
        .generar(json!({
            "capitulos": [p.escribir("sismo.json", &capitulo)],
            "datos_capitulos": {"d": "d.json"},
            "simbolos": ["V_u"],
            "indices": {"figuras": true, "tablas": true},
            "portada": {"alcance": "Caso {{d.caso}}, con [[ec-v]]"},
            "proyecto": [["Cortante", "{{d.V|1}} kN, de [[ej:uno]]"]]
        }))
        .unwrap();
    let t = texto(&g);
    for esperado in [
        "Caso A, con la ecuación (2.1)",
        "Cortante|1,234.6 kN, del Ejemplo 2.1|",
        "2  Sismo del caso A",
        "2.1  Regla de la ecuación (2.1)",
        "2.1.1  Con Vn y 1,235 kN",
        "Figura 2.1  Espectro del caso A, Sa",
        "Fuente: Base: La Figura 2.2. V = 1,234.6 kN, ϕVn y Vu.",
        "Tabla 2.1  Pesos, ver la Figura 2.1",
        "De dónde|Vu (kN)|",
        "Ecuación (2.1)|1,234.6|",
        "Según la Tabla 2.1.",
        "Ejemplo 2.1. caso A con la ecuación (2.1)   ver la Figura 2.1",
        "V|1,235|kN·m|",
        "1. Paso del Ejemplo 2.1.",
        // En los índices, el rótulo va como texto corrido y con sus números ya puestos.
        " TC \"Figura 2.1  Espectro del caso A, Sa\" \\f F \\l 1 ",
        " TC \"Tabla 2.1  Pesos, ver la Figura 2.1\" \\f T \\l 1 ",
    ] {
        assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
    }
    assert!(
        !t.contains("[[") && !t.contains("{{") && !t.contains('\u{E000}'),
        "{t}"
    );
    // El subíndice del símbolo declarado llega también a la fuente y al encabezado de la tabla.
    let xml = parte(&g.docx, "word/document.xml");
    assert!(xml.matches(r#"<w:vertAlign w:val="subscript"/>"#).count() >= 2);
    // Las entradas ya escritas de los índices tampoco conservan marcas.
    let indice = texto_de(&xml);
    assert_eq!(
        indice
            .matches("Tabla 2.1  Pesos, ver la Figura 2.1")
            .count(),
        3
    );
}

#[test]
fn si_queda_texto_sin_interpretar_la_memoria_no_se_emite_y_dice_donde() {
    let p = Proyecto::nuevo("sobrantes");
    // Lo que viene de los datos no se interpreta: si trae marcas, llegarían impresas.
    p.escribir(
        "d.json",
        &json!({"nota": "ver [[fig:esp]] y {{d.caso}}", "pie": "[[x]]"}),
    );
    let capitulo = json!({"titulo": "Cap", "contenido": [
        {"parrafo": "Texto limpio."},
        {"parrafo": "{{d.nota}}"},
        {"tabla": {"titulo": "T", "encabezados": ["a"], "filas": [["{{d.pie}}"]]}}
    ]});
    let e = p
        .generar(json!({"capitulos": [p.escribir("c.json", &capitulo)], "datos_capitulos": {"d": "d.json"}}))
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("en el documento quedó texto sin interpretar ({{…}} o [[…]])"),
        "{e}"
    );
    assert!(
        e.contains("  1. en «2  Cap»: «ver [[fig:esp]] y {{d.caso}}»"),
        "{e}"
    );
    assert!(e.contains("  2. en «2  Cap»: «[[x]]»"), "{e}");
    assert_eq!(e.lines().count(), 3, "{e}");
}

#[test]
fn la_descripcion_del_proyecto_puede_ser_un_capitulo_propio() {
    let p = Proyecto::nuevo("descripcion");
    let capitulo = |titulo: &str, numero: u32| {
        let contenido = json!({"titulo": titulo, "numero": numero, "contenido": ["Texto."]});
        p.escribir(&format!("{numero}.json"), &contenido)
    };
    let archivos = [capitulo("Descripción propia", 1), capitulo("Cargas", 2)];
    let g = p
        .generar(json!({"capitulos": archivos, "omitir_descripcion": true}))
        .unwrap();
    assert_eq!(capitulos(&g), ["1  Descripción propia", "2  Cargas"]);
    assert!(!texto(&g).contains("Descripción del proyecto"));
    // Sin la opción, el número 1 está ocupado y el error dice por quién y cómo salir.
    let e = p
        .generar(json!({"capitulos": archivos}))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("«Descripción propia» (1.json) pide el número 1, que ya es el de «1  Descripción del proyecto»"),
        "{e}"
    );
    assert!(e.contains("\"omitir_descripcion\": true"), "{e}");
    // La opción sola, sin capítulos propios, dejaría la memoria sin descripción: es un error.
    let sola = p
        .generar(json!({"omitir_descripcion": true}))
        .unwrap_err()
        .to_string();
    assert!(sola.contains("solo vale con capítulos propios"), "{sola}");
}

#[test]
fn sin_capitulos_del_programa_manda_el_numero_y_no_el_lugar() {
    let p = Proyecto::nuevo("numero");
    let capitulo = |titulo: &str, numero: Option<u32>, lugar: &str| {
        let mut contenido = json!({"titulo": titulo, "lugar": lugar, "contenido": ["Texto."]});
        if let Some(n) = numero {
            contenido["numero"] = json!(n);
        }
        p.escribir(&format!("{titulo}.json"), &contenido)
    };
    let archivos = [
        capitulo("Sismo", Some(3), "antes_de_edificio"),
        capitulo("Cierre", Some(10), "al_final"),
        capitulo("Descripción", Some(1), "despues_de_edificio"),
        capitulo("Vigas", Some(8), "despues_de_edificio"),
        // Sin número, sigue al que tiene delante en su lugar.
        capitulo("Columnas", None, "despues_de_edificio"),
        capitulo("Criterios", Some(2), "despues_de_proyecto"),
    ];
    let g = p
        .generar(json!({"capitulos": archivos, "omitir_descripcion": true}))
        .unwrap();
    assert_eq!(
        capitulos(&g),
        [
            "1  Descripción",
            "2  Criterios",
            "3  Sismo",
            "8  Vigas",
            "9  Columnas",
            "10  Cierre"
        ]
    );
}

#[test]
fn las_filas_sin_comprobar_de_una_tabla_llegan_a_las_observaciones() {
    let p = Proyecto::nuevo("sin-comprobar");
    p.escribir(
        "v.json",
        &json!([{"viga": "V-1", "uso": 0.85}, {"viga": "V-2", "uso": null}]),
    );
    let capitulo = json!({"titulo": "Vigas", "contenido": [
        {"tabla": {"titulo": "Uso de las vigas", "datos": "v", "columnas": [
            ["viga", "Viga"], ["uso", "Uso", 2],
            {"titulo": "Estado", "comprobacion": {"valor": "uso", "operador": "<=", "limite": 1.0}}]}}
    ]});
    let g = p
        .generar(json!({"capitulos": [p.escribir("v-cap.json", &capitulo)], "datos_capitulos": {"v": "v.json"}}))
        .unwrap();
    let t = texto(&g);
    assert!(
        t.contains("V-1|0.85|CUMPLE|") && t.contains("V-2|—|sin comprobar|"),
        "{t}"
    );
    assert_eq!(
        g.observaciones,
        ["Capítulo «Vigas», Tabla 2.1 «Uso de las vigas»: 1 de sus 2 filas quedan sin comprobar porque les falta un dato."]
    );
}
