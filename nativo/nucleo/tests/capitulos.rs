//! Capítulos propios en el documento: el orden y la numeración entre los capítulos del programa,
//! los veredictos, el formato de los números y los errores de contenido.

mod bloque_comun;
mod capitulos_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;

use std::path::Path;

use bloque_comun::{escribir_fuentes, manifiesto, Carpeta};
use capitulos_comun::{capitulos, generar, parte, texto};
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{armar, Datos};
use cdcrd_nucleo::memoria::Generada;
use cdcrd_nucleo::Resultado;
use serde_json::{json, Value};

/// Carpeta con un `memoria.json` implícito: los capítulos y datos que se le escriban.
struct Proyecto(Carpeta);

impl Proyecto {
    fn nuevo(nombre: &str) -> Self {
        Self(Carpeta::nueva(nombre))
    }

    fn capitulo(&self, nombre: &str, contenido: &Value) -> String {
        self.0.escribir(nombre, &contenido.to_string());
        nombre.to_owned()
    }

    fn generar(&self, memoria: Value, datos: &Datos) -> Resultado<Generada> {
        generar(&Memoria::desde_json(memoria).unwrap(), datos, &self.0 .0)
    }
}

#[test]
fn los_capitulos_propios_se_numeran_entre_los_del_programa() {
    let fuentes = Carpeta::nueva("cap-orden");
    escribir_fuentes(&fuentes.0);
    let datos = armar(&manifiesto(&fuentes.0)).unwrap();
    let edificio = datos.bloques[0].nombre.clone();
    let p = Proyecto::nuevo("cap-orden-p");
    let capitulo = |titulo: &str, lugar: &str| {
        let contenido = json!({"titulo": titulo, "lugar": lugar, "contenido": [
            {"ecuacion": "a = b", "clave": format!("ec-{lugar}")},
            {"tabla": {"titulo": "T", "encabezados": ["x"], "filas": [[1]]}},
            {"parrafo": "Ver [[ec-antes_de_edificio]] y [[ec-al_final]]."}
        ]});
        p.capitulo(&format!("{lugar}.json"), &contenido)
    };
    let lugares = [
        ("Final", "al_final"),
        ("Después", "despues_de_edificio"),
        ("Antes", "antes_de_edificio"),
        ("Criterios", "despues_de_proyecto"),
    ];
    let archivos: Vec<String> = lugares.iter().map(|(t, l)| capitulo(t, l)).collect();
    let g = p.generar(json!({"capitulos": archivos}), &datos).unwrap();
    assert_eq!(
        capitulos(&g),
        [
            "1  Descripción del proyecto".to_owned(),
            "2  Criterios".to_owned(),
            "3  Antes".to_owned(),
            format!("4  {edificio}"),
            "5  Después".to_owned(),
            "6  Final".to_owned(),
            "7  Observaciones para revisión".to_owned(),
        ]
    );
    let t = texto(&g);
    // Cada capítulo numera lo suyo, y una cita puede apuntar hacia delante.
    assert!(t.contains("Tabla 2.1  T") && t.contains("Tabla 6.1  T"));
    assert!(t.contains("#(5.1)"));
    assert_eq!(
        t.matches("Ver la ecuación (3.1) y la ecuación (6.1).")
            .count(),
        4
    );
    // Los capítulos de edificio siguen numerando sus tablas desde 1.
    assert!(t.contains("Tabla 4.1  "));
}

#[test]
fn un_capitulo_puede_pedir_su_numero_si_no_choca() {
    let p = Proyecto::nuevo("cap-numero");
    let capitulo = |numero: u32| {
        let contenido = json!({"titulo": format!("Cap {numero}"), "numero": numero,
                               "contenido": [{"ecuacion": "a", "numero": true}]});
        p.capitulo(&format!("{numero}.json"), &contenido)
    };
    let g = p
        .generar(
            json!({"capitulos": [capitulo(3), capitulo(8)]}),
            &Datos::default(),
        )
        .unwrap();
    assert_eq!(
        capitulos(&g),
        ["1  Descripción del proyecto", "3  Cap 3", "8  Cap 8"]
    );
    assert!(texto(&g).contains("#(8.1)"));
    // Sin capítulos del programa entre ellos, manda el número y no el orden en que se declaran.
    let al_reves = p
        .generar(
            json!({"capitulos": [capitulo(8), capitulo(3)]}),
            &Datos::default(),
        )
        .unwrap();
    assert_eq!(capitulos(&al_reves), capitulos(&g));
    // Un número repetido dice qué capítulo lo ocupa.
    let e = p
        .generar(
            json!({"capitulos": [capitulo(3), capitulo(3)]}),
            &Datos::default(),
        )
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("«Cap 3» (3.json) pide el número 3, que ya es el de «3  Cap 3»"),
        "{e}"
    );
}

#[test]
fn lo_que_no_cumple_o_no_coincide_llega_al_ejemplo_y_a_las_observaciones() {
    let p = Proyecto::nuevo("cap-veredictos");
    p.0.escribir("d.json", r#"{"Vu": 1500.5, "phiVn": 1462.2, "uso": 0.9}"#);
    let contenido = json!({"titulo": "Muros", "contenido": [
        {"ejemplo": {"titulo": "muro M-4", "pasos": [{"texto": "Se compara."}],
                     "comprobacion": {"nombre": "$V_u \\le \\phi V_n$", "valor": "{{d.Vu}}", "operador": "<=",
                                      "limite": "{{d.phiVn}}", "unidad": "kN"},
                     "comparar_con": {"valor": "{{d.uso}}", "tolerancia": 0.05}}},
        {"figura": {"ruta": "no-existe.png", "titulo": "Sin imagen"}}
    ]});
    let memoria = json!({"capitulos": [p.capitulo("m.json", &contenido)], "datos_capitulos": {"d": "d.json"}});
    let g = p.generar(memoria, &Datos::default()).unwrap();
    let t = texto(&g);
    assert!(
        t.contains("Comprobación|Vu≤ϕVn:  1,500.5 ≤ 1,462.2 kN|NO CUMPLE|"),
        "{t}"
    );
    assert!(t.contains("Cotejo|Uso: 1.026 a mano y 0.900 guardado. Diferencia, 14.02 %; tolerancia, 5.0 %|NO COINCIDE|"));
    assert!(t.contains("Insertar: Sin imagen") && t.contains("Figura 2.1  Sin imagen"));
    assert_eq!(
        g.observaciones,
        [
            "Capítulo «Muros», Ejemplo 2.1 «muro M-4»: la comprobación da NO CUMPLE (1,500.5 ≤ 1,462.2 kN no se verifica).",
            "Capítulo «Muros», Ejemplo 2.1 «muro M-4»: el cotejo NO COINCIDE: 1.026 a mano y 0.900 guardado; diferencia, 14.02 %; tolerancia, 5.0 %.",
            "Capítulo «Muros»: la imagen «no-existe.png» de m.json no se encontró.",
        ]
    );
    assert!(t.contains("3  Observaciones para revisión"));
}

#[test]
fn los_errores_de_contenido_detienen_la_memoria_todos_juntos() {
    let p = Proyecto::nuevo("cap-errores");
    let contenido = json!({"titulo": "Mal", "contenido": [
        {"parrafo": "Falta {{d.x}}."},
        {"ecuacion": "\\foo"},
        {"parrafo": "Ver [[nada]]."}
    ]});
    let e = p
        .generar(
            json!({"capitulos": [p.capitulo("mal.json", &contenido)]}),
            &Datos::default(),
        )
        .unwrap_err()
        .to_string();
    assert!(
        e.starts_with("los capítulos propios tienen 3 errores; la memoria no se generó:"),
        "{e}"
    );
    for parte in [
        "  1. mal.json, capítulo «Mal», bloque 1 (parrafo): {{d.x}}: no existe la fuente de datos «d»",
        "  2. mal.json, capítulo «Mal», bloque 2 (ecuacion): la fórmula «\\foo» no se entiende: orden desconocida «\\foo» (posición 1)",
        "  3. mal.json, capítulo «Mal», bloque 3 (parrafo): [[nada]]: ningún bloque tiene esa clave",
    ] {
        assert!(e.contains(parte), "falta «{parte}» en:\n{e}");
    }
    let tipo = p.generar(json!({"tipo_entrega": "informal"}), &Datos::default());
    assert!(tipo.unwrap_err().to_string().contains("«informal»"));
}

#[test]
fn el_formato_de_los_numeros_es_el_del_proyecto() {
    let p = Proyecto::nuevo("cap-formato");
    p.0.escribir("d.csv", "id;x\na;12345,678\n");
    let contenido = json!({"titulo": "N", "contenido": [
        {"parrafo": "x = {{d.a.x|1}} y {{d.a.x}}"},
        {"tabla": {"titulo": "T", "datos": "d", "columnas": [["id", "Id"], ["x", "x (kN/m²)", 2]]}},
        {"ejemplo": {"titulo": "e", "pasos": [{"formula": "q", "resultado": "{{d.a.x|1}}", "unidad": "kN/m²"}],
                     "comprobacion": {"nombre": "q", "valor": "{{d.a.x}}", "operador": "<=", "limite": 20000,
                                      "unidad": "kN·m"}}}
    ]});
    let archivo = p.capitulo("n.json", &contenido);
    let con = |formato: Value| {
        let memoria = json!({"capitulos": [archivo.as_str()], "datos_capitulos": {"d": "d.csv"},
                             "formato_numeros": formato});
        texto(&p.generar(memoria, &Datos::default()).unwrap())
    };
    let ingles = con(json!({}));
    for esperado in [
        "x = 12,345.7 y 12345.678",
        "a|12,345.68|",
        "x (kN/m²)|",
        "q=12,345.7\u{a0}kN/m²",
        "q:  12,345.7 ≤ 20,000.0 kN·m|CUMPLE|",
    ] {
        assert!(
            ingles.contains(esperado),
            "falta «{esperado}» en:\n{ingles}"
        );
    }
    let espanol = con(json!({"decimal": ",", "miles": "."}));
    for esperado in [
        "x = 12.345,7 y 12345,678",
        "a|12.345,68|",
        "q=12.345,7\u{a0}kN/m²",
        "q:  12.345,7 ≤ 20.000,0 kN·m|CUMPLE|",
    ] {
        assert!(
            espanol.contains(esperado),
            "falta «{esperado}» en:\n{espanol}"
        );
    }
}

#[test]
fn sin_capitulos_propios_el_documento_no_cambia() {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../calculo/memoria-diseno/ejemplo");
    let datos = armar(&raiz.join("fuentes.json")).unwrap();
    let g = generar(&Memoria::default(), &datos, &raiz).unwrap();
    let xml = parte(&g.docx, "word/document.xml");
    // Ni ecuaciones, ni campos de índice de figuras, ni subíndices: lo de siempre.
    for ajeno in ["<m:", " TC ", r"\f F", "vertAlign"] {
        assert!(!xml.contains(ajeno), "sobra «{ajeno}»");
    }
    assert_eq!(
        capitulos(&g),
        ["1  Descripción del proyecto", "2  Diseño de losas"]
    );
}
