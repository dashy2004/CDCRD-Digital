//! Lectura completa de unos capítulos desde archivos, y lo que comparten las demás pruebas.

use std::path::PathBuf;

use serde_json::{json, Value};

use super::*;

/// Los tramos en una línea: `[texto]`, `[n:negrita]`, `[c:cursiva]`, `[_:subíndice]`,
/// `[$fórmula$]` y `[→clave]`.
pub(super) fn en_linea(tramos: &[Tramo]) -> String {
    let uno = |t: &Tramo| match t {
        Tramo::Texto {
            texto,
            negrita,
            cursiva,
            subindice,
        } => {
            let n = if *negrita { "n" } else { "" };
            let c = if *cursiva { "c" } else { "" };
            let s = if *subindice { "_" } else { "" };
            let marca = match format!("{n}{c}{s}") {
                m if m.is_empty() => m,
                m => m + ":",
            };
            format!("[{marca}{texto}]")
        }
        Tramo::Formula(e) => format!("[${}$]", e.fuente()),
        Tramo::Referencia(clave) => format!("[→{clave}]"),
    };
    tramos.iter().map(uno).collect()
}

/// El texto de los tramos, sin formato.
pub(super) fn plano(tramos: &[Tramo]) -> String {
    let uno = |t: &Tramo| match t {
        Tramo::Texto { texto, .. } => texto.clone(),
        Tramo::Formula(e) => e.fuente().to_owned(),
        Tramo::Referencia(clave) => format!("[[{clave}]]"),
    };
    tramos.iter().map(uno).collect()
}

/// Carpeta temporal que se borra sola.
struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str) -> Self {
        let c = std::env::temp_dir().join(format!("cdcrd-cap-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(c.join("capitulos")).unwrap();
        Self(c)
    }

    fn escribir(&self, nombre: &str, texto: &str) {
        std::fs::write(self.0.join(nombre), texto).unwrap();
    }

    fn leer(&self, memoria: Value) -> Resultado<Propios> {
        let cfg = Memoria::desde_json(memoria).unwrap();
        leer(&cfg, std::slice::from_ref(&self.0))
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn muros() -> Value {
    json!({"M3": {"Vu": 1180.0, "phiVn": 1462.24, "dc": 0.807}})
}

#[test]
fn lee_los_capitulos_con_sus_datos_en_json_y_en_csv() {
    let c = Carpeta::nueva("bien");
    c.escribir("muros.json", &muros().to_string());
    c.escribir(
        "vigas.csv",
        "viga;Mu;phiMn\nV-1;185,25;217,5\nV-2;230,0;217,5\n",
    );
    let capitulo = json!({
        "titulo": "Muros y vigas", "lugar": "antes_de_edificio", "estado": "provisional", "numero": 3,
        "contenido": [
            {"seccion": "Cortante según [[ec-vn]]"},
            {"subseccion": "Regla"},
            "Un texto suelto también es un párrafo, con Vu = {{m.M3.Vu|1}} kN.",
            {"parrafo": "Según [[ec-vn]], la [[fig:muro]], [[tab:vigas]] y [[ej:m3]]."},
            {"lista": ["uno", "dos **fuerte**"]},
            {"nota": "nota"},
            {"aviso": "aviso"},
            {"ecuacion": "\\phi V_n \\ge V_u", "numero": true, "clave": "ec-vn"},
            {"ecuacion": "a = b"},
            {"figura": {"ruta": "img/muro.png", "titulo": "Muro", "ancho_cm": 12,
                        "fuente": "Propia, con [[tab:vigas]] y $V_u$"},
             "clave": "muro"},
            {"tabla": {"titulo": "Vigas", "clave": "vigas", "datos": "v",
                       "columnas": [["viga", "Viga"], ["Mu", "$M_u$", 1]]}},
            {"ejemplo": {"titulo": "Muro M3", "clave": "m3", "pasos": [{"texto": "paso"}],
                         "comprobacion": {"nombre": "V", "valor": "{{m.M3.Vu}}", "operador": "<=",
                                          "limite": "{{m.M3.phiVn}}", "unidad": "kN"}}}
        ]
    });
    c.escribir("capitulos/muros.json", &capitulo.to_string());
    let propios = c
        .leer(json!({
            "capitulos": ["capitulos/muros.json"],
            "datos_capitulos": {"m": "muros.json", "v": "vigas.csv"},
            "portada": {"alcance": "Hasta {{m.M3.Vu|0}} kN"}
        }))
        .unwrap();
    assert_eq!(
        propios.fuentes,
        [
            ("m".to_owned(), "muros.json".to_owned()),
            ("v".to_owned(), "vigas.csv".to_owned())
        ]
    );
    assert_eq!(
        propios.memoria.as_ref().unwrap().portada.alcance,
        "Hasta 1,180 kN"
    );
    let cap = &propios.capitulos[0];
    assert_eq!(
        (cap.titulo.as_str(), cap.numero),
        ("Muros y vigas", Some(3))
    );
    assert_eq!((cap.lugar, cap.provisional), (Lugar::AntesDeEdificio, true));
    assert_eq!(cap.archivo, "muros.json");
    assert!(cap.carpeta.ends_with("capitulos"));
    assert_eq!(cap.bloques.len(), 12);
    assert!(
        matches!(&cap.bloques[2], Bloque::Parrafo(t) if plano(t).ends_with("Vu = 1,180.0 kN."))
    );
    assert!(
        matches!(&cap.bloques[7], Bloque::Ecuacion { numerada: true, clave: Some(k), .. } if k == "ec-vn")
    );
    assert!(matches!(
        &cap.bloques[8],
        Bloque::Ecuacion {
            numerada: false,
            clave: None,
            ..
        }
    ));
    let Bloque::Figura(f) = &cap.bloques[9] else {
        panic!("{:?}", cap.bloques[9]);
    };
    assert_eq!(
        (f.clave.as_deref(), f.ancho_cm, f.titulo.as_str()),
        (Some("muro"), 12.0, "Muro")
    );
    // La fuente y los títulos pasan por el mismo lector que los párrafos.
    assert_eq!(
        en_linea(&f.fuente),
        "[Propia, con ][→tab:vigas][ y ][$V_u$]"
    );
    assert_eq!(en_linea(&f.titulo_escrito), "[Muro]");
    assert!(
        matches!(&cap.bloques[0], Bloque::Seccion(t) if en_linea(t) == "[Cortante según ][→ec-vn]")
    );
    let Bloque::Tabla(t) = &cap.bloques[10] else {
        panic!("{:?}", cap.bloques[10]);
    };
    assert_eq!(plano(&t.filas[1].celdas[1]), "230.0");
    // Las citas llevan a su clave, con prefijo o sin él.
    assert_eq!(
        lector::destino(propios.claves(), "ec-vn").ok(),
        Some(("ec-vn", Clase::Ecuacion))
    );
    assert_eq!(
        lector::destino(propios.claves(), "fig:muro").ok(),
        Some(("muro", Clase::Figura))
    );
    assert_eq!(
        lector::destino(propios.claves(), "ej:m3").ok(),
        Some(("m3", Clase::Ejemplo))
    );
    assert_eq!(lector::destino(propios.claves(), "tab:m3").ok(), None);
}

#[test]
fn sin_capitulos_no_hay_nada_que_leer_ni_que_fallar() {
    let c = Carpeta::nueva("vacio");
    assert_eq!(c.leer(json!({})).unwrap(), Propios::default());
}

#[test]
fn reune_todos_los_errores_en_uno_solo() {
    let c = Carpeta::nueva("mal");
    c.escribir("muros.json", &muros().to_string());
    c.escribir("roto.json", "{");
    c.escribir("ambiguo.csv", "id;x\na;1,250\n");
    c.escribir("datos.xlsx", "");
    let uno = json!({
        "titulo": "Uno", "lugar": "arriba", "estado": "listo", "numero": 0, "autor": "x",
        "contenido": [
            {"parrafo": "Falta {{m.M9.Vu}} y {{z.x}}; ver [[nada]]."},
            {"parafo": "errata"},
            {"parrafo": "a", "nota": "b"},
            {"parrafo": 5},
            {"subseccion": "Sin sección"},
            {"ecuacion": "\\frac{a}{", "clave": "e1"},
            {"ecuacion": "a = b", "numero": false, "clave": "e2"},
            {"ecuacion": "a", "numero": "sí"},
            {"ecuacion": "x = y", "clave": "e2"},
            {"figura": {"titulo": "Sin ruta", "ancho_cm": 30, "alto": 5}},
            {"figura": "img.png"},
            {"lista": []},
            {"lista": ["a", 5]},
            {"tabla": {"titulo": "T", "encabezados": ["a"], "filas": [[null]]}, "clave": "t", "otra": 1},
            {"tabla": {"titulo": "T2", "clave": "t", "encabezados": ["a"], "filas": [[1]]}, "clave": "t"},
            {"ejemplo": {"titulo": "E", "pasos": [{"texto": "cumple"}]}},
            7
        ]
    });
    c.escribir("capitulos/uno.json", &uno.to_string());
    c.escribir("capitulos/dos.json", "[1, 2]");
    c.escribir("capitulos/tres.json", r#"{"contenido": "texto"}"#);
    let e = c
        .leer(json!({
            "capitulos": ["capitulos/uno.json", "capitulos/dos.json", "capitulos/tres.json",
                          "capitulos/no-existe.json", "roto.json"],
            "datos_capitulos": {"m": "muros.json", "r": "roto.json", "a": "ambiguo.csv", "x": "datos.xlsx",
                                "n": "no-existe.json", "con.punto": "muros.json", "mal": 5,
                                "d": {"ruta": "muros.json", "decimal": ";"}},
            "formato_numeros": {"decimal": ";"},
            "formato_datos": {"miles": "."},
            "simbolos": ["SDS"],
            "control": {"estado": "caso {{m.M9.caso}}"}
        }))
        .unwrap_err()
        .to_string();
    let esperados = [
        "los capítulos propios tienen ",
        "memoria.json, formato_numeros: el decimal es «.» o «,», no «;»",
        "memoria.json, formato_datos: si declara el separador de miles, declare también el decimal",
        "datos_capitulos «r»: ",
        "datos_capitulos «a»: ambiguo.csv: «1,250» (línea 2, columna «x») puede ser 1250 o 1.250",
        "datos_capitulos «x»: «datos.xlsx» no es un archivo .json ni .csv",
        "datos_capitulos «n»: no se encontró el archivo «no-existe.json»",
        "datos_capitulos «con.punto»: el nombre no puede estar vacío ni llevar puntos",
        "datos_capitulos «mal»: se esperaba una ruta y llegó 5",
        "datos_capitulos «d»: el decimal de los datos es «.» o «,», no «;»",
        "memoria.json, simbolos: «SDS» debe llevar un solo guion bajo",
        "uno.json: el capítulo no tiene «autor»; admite: titulo, numero, lugar, estado, contenido",
        "uno.json: «numero» es el número del capítulo, un entero desde 1, y llegó 0",
        "uno.json: «lugar» es despues_de_proyecto, antes_de_edificio, despues_de_edificio o al_final",
        "uno.json: «estado» es provisional o definitivo",
        "uno.json, capítulo «Uno», bloque 1 (parrafo): {{m.M9.Vu}}: en muros.json, no existe «M9»; hay: M3",
        "bloque 1 (parrafo): {{z.x}}: no existe la fuente de datos «z» en datos_capitulos; las hay: m, r, a, x, n, con.punto, mal, d",
        "bloque 2: no se sabe qué bloque es el que lleva «parafo»; cada bloque lleva una sola de estas claves: seccion, subseccion, parrafo, lista, nota, aviso, ecuacion, figura, tabla, ejemplo",
        "bloque 3 (parrafo): no se sabe qué bloque es el que lleva «parrafo», «nota»",
        "bloque 4 (parrafo): «parrafo» debe ser un texto y llegó 5",
        "bloque 5 (subseccion): una subsección necesita antes una sección en el mismo capítulo",
        "bloque 6 (ecuacion): la fórmula «\\frac{a}{» no se entiende: esta llave no se cierra (posición 9)",
        "bloque 7 (ecuacion): una ecuación con clave se cita por su número",
        "bloque 8 (ecuacion): «numero» es true o false y llegó \"sí\"",
        "bloque 9 (ecuacion): la clave «e2» ya la tiene otra ecuación",
        "bloque 10 (figura «Sin ruta»): la figura no tiene «alto»; admite: ruta, titulo, ancho_cm, fuente, clave",
        "bloque 10 (figura «Sin ruta»): «ancho_cm» va de más de 0 a 17.2",
        "bloque 10 (figura «Sin ruta»): falta «ruta» en la figura",
        "bloque 11 (figura): «figura» debe ser un objeto y llegó \"img.png\"",
        "bloque 12 (lista): «lista» debe ser una lista de textos con al menos uno",
        "bloque 13 (lista): cada elemento de la lista es un texto y llegó 5",
        "bloque 14 (tabla «T»): el bloque «tabla» no tiene «otra»; admite: tabla, clave",
        "bloque 14 (tabla «T»): fila 1, columna «a»: la celda está vacía",
        "bloque 15 (tabla «T2»): la clave está escrita dos veces, dentro y fuera del bloque",
        "bloque 15 (tabla «T2»): la clave «t» ya la tiene otra tabla",
        "bloque 16 (ejemplo «E»): «cumple» dice que cumple",
        "bloque 17: un bloque es un objeto como {\"parrafo\": \"…\"} y llegó 7",
        "dos.json: el capítulo debe ser un objeto con «titulo» y «contenido»",
        "tres.json: falta «titulo» en el capítulo",
        "tres.json: al capítulo le falta «contenido», la lista de sus bloques",
        "no se encontró el capítulo «capitulos/no-existe.json»",
        "roto.json no tiene el formato esperado",
        // Los textos de memoria.json se leen después: pueden citar lo que declaran los capítulos.
        "memoria.json: {{m.M9.caso}}: en muros.json, no existe «M9»; hay: M3",
        "bloque 1 (parrafo): [[nada]]: ningún bloque tiene esa clave",
    ];
    let mut desde = 0;
    for parte in esperados {
        match e[desde..].find(parte) {
            Some(i) => desde += i + parte.len(),
            None => panic!("falta, o está fuera de su orden, «{parte}» en:\n{e}"),
        }
    }
    // Numerados, y ninguno suelto que no se esperase.
    let ultimo = e.lines().last().unwrap();
    assert!(
        ultimo
            .trim_start()
            .starts_with(&format!("{}. ", e.lines().count() - 1)),
        "{ultimo}"
    );
    assert_eq!(e.lines().count() - 1, esperados.len() - 1, "{e}");
}

#[test]
fn omitir_la_descripcion_solo_vale_con_capitulos_propios() {
    let c = Carpeta::nueva("omitir");
    let e = c
        .leer(json!({"omitir_descripcion": true}))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("«omitir_descripcion» solo vale con capítulos propios"),
        "{e}"
    );
    c.escribir(
        "capitulos/c.json",
        &json!({"titulo": "C", "contenido": ["x"]}).to_string(),
    );
    let con_capitulo = json!({"omitir_descripcion": true, "capitulos": ["capitulos/c.json"]});
    assert_eq!(c.leer(con_capitulo).unwrap().capitulos.len(), 1);
}

#[test]
fn un_solo_error_se_dice_en_singular() {
    let c = Carpeta::nueva("uno");
    let e = c
        .leer(json!({"capitulos": ["falta.json"]}))
        .unwrap_err()
        .to_string();
    assert_eq!(
        e,
        "los capítulos propios tienen un error; la memoria no se generó:\n  1. no se encontró el capítulo «falta.json»"
    );
}

#[test]
fn un_csv_ambiguo_se_lee_si_el_proyecto_declara_su_formato() {
    let c = Carpeta::nueva("formato");
    c.escribir("a.csv", "id;x\na;1,250\n");
    c.escribir("b.csv", "id;x\nb;1.234,5\n");
    c.escribir(
        "capitulos/c.json",
        &json!({"titulo": "C", "contenido": ["{{a.a.x|1}} y {{b.b.x|1}}"]}).to_string(),
    );
    // El formato del proyecto vale para todos; el de un archivo, solo para él.
    let propios = c
        .leer(json!({"capitulos": ["capitulos/c.json"],
                     "datos_capitulos": {"a": {"ruta": "a.csv", "decimal": ".", "miles": ","}, "b": "b.csv"},
                     "formato_datos": {"decimal": ",", "miles": "."},
                     "formato_numeros": {"decimal": ",", "miles": ""}}))
        .unwrap();
    assert!(
        matches!(&propios.capitulos[0].bloques[0], Bloque::Parrafo(t) if plano(t) == "1250,0 y 1234,5")
    );
}
