//! Auditoría de las piezas de un modelo, con tablas inventadas.

use std::path::Path;

use cdcrd_nucleo::piezas::{auditar, leer, repetidas, Pieza, COLUMNAS};
use cdcrd_nucleo::Resultado;

const NIVELES: [f64; 3] = [0.0, 4.0, 7.5];

fn tabla(nombre: &str, filas: &[&str]) -> Resultado<Vec<Pieza>> {
    let texto = format!("{}\r\n{}\r\n", COLUMNAS.join(";"), filas.join("\r\n"));
    cruda(nombre, texto.as_bytes())
}

fn cruda(nombre: &str, bytes: &[u8]) -> Resultado<Vec<Pieza>> {
    let ruta = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("piezas-{nombre}.csv"));
    std::fs::write(&ruta, bytes).unwrap();
    leer(&ruta)
}

#[test]
fn una_tabla_correcta_no_trae_hallazgos() {
    let p = tabla(
        "limpia",
        &[
            "1;Structural Columns;C;C40;N1;C-1;;0.64;0;0;0;0.4;0.4;4",
            "2;Structural Columns;C;C40;N2;C-1;;0.56;0;0;4;0.4;0.4;7.5",
            "3;Floors;L;L15;N2;L-1;;9;0;0;3.85;8;8;4",
        ],
    )
    .unwrap();
    let a = auditar(&p, &NIVELES, &["Level 1"]).unwrap();
    assert!(a.limpia(), "{a:?}");
    assert_eq!((a.piezas, a.verticales), (3, 2));
    assert_eq!(a.otras_categorias["Floors"], 1);
}

#[test]
fn encuentra_cada_clase_de_fallo() {
    let p = tabla(
        "fallos",
        &[
            "1;Structural Columns;C;C40;N1;C-1;;1,2;0;0;0;0,4;0,4;7,5",
            "2;Muros;M;Genérico - 20 cm;Level 1;M-1;;1;0;0;0;5;0.2;4.3",
            "3;Walls;M;;N1;;;1;0;0;0;5;0.2;4",
            "4;Walls;M;M20;N1;M-2;\"hecho con mcp; revisar\";0;;;;;;",
            "4;Floors;L;CDX_L15;N2;L-1;;1;0;0;0;5;5;9",
        ],
    )
    .unwrap();
    let a = auditar(&p, &NIVELES, &["level 1"]).unwrap();
    // La 2 sobresale justo la holgura, y la losa 4 no es una pieza vertical.
    let cruces: Vec<_> = a
        .cruzan_niveles
        .iter()
        .map(|c| (c.id.as_str(), &c.niveles[..]))
        .collect();
    assert_eq!(cruces, [("1", &[4.0][..])]);
    assert_eq!(a.verticales_sin_cotas, ["4"]);
    assert_eq!(a.sin_tipo, ["3"]);
    assert_eq!(a.tipo_generico["Genérico - 20 cm"], 1);
    assert_eq!(a.nivel_ajeno, ["2"]);
    assert_eq!(a.sin_marca, ["3"]);
    assert_eq!(a.marcas_internas, ["4", "4"]);
    assert_eq!(a.sin_volumen, ["4"]);
    assert_eq!(a.id_repetido, ["4"]);
    assert!(!a.limpia());
}

#[test]
fn sin_columnas_ni_muros_no_da_el_modelo_por_bueno() {
    let p = tabla("sin-verticales", &["1;Stützen;C;C40;N1;C-1;;1;0;0;0;1;1;9"]).unwrap();
    assert!(!auditar(&p, &NIVELES, &[]).unwrap().limpia());
    assert!(auditar(&p, &[], &[]).is_err());
    assert!(auditar(&p, &[f64::NAN], &[]).is_err());
}

#[test]
fn las_marcas_internas_no_se_confunden_con_palabras_corrientes() {
    let casos = [
        ("CDX_L15", true),
        ("MCP-Muro", true),
        ("frente 3", true),
        ("FRENTE3", true),
        ("Muro frente al andén", false),
        ("Bloque cdxi", false),
        ("Agentes químicos", false),
    ];
    for (tipo, interna) in casos {
        let p = tabla(
            "marcas",
            &[&format!("1;Walls;M;{tipo};N1;M;;1;0;0;0;5;5;4")],
        )
        .unwrap();
        let a = auditar(&p, &NIVELES, &[]).unwrap();
        assert_eq!(!a.marcas_internas.is_empty(), interna, "{tipo}");
    }
}

#[test]
fn reconoce_las_columnas_en_espanol_y_dice_que_categorias_no_mira() {
    let p = tabla(
        "categorias",
        &[
            "1;Columnas estructurales;C;C40;N1;C;;1;0;0;0;1;1;7.5",
            "2;Muros;M;M20;N1;M;;1;0;0;0;1;1;4",
            "3;Barandillas;B;B1;N1;B;;1;0;0;0;1;1;7.5",
        ],
    )
    .unwrap();
    let a = auditar(&p, &NIVELES, &[]).unwrap();
    assert_eq!((a.verticales, a.cruzan_niveles.len()), (2, 1));
    assert_eq!(a.otras_categorias["Barandillas"], 1);
    let ingles = tabla("ingles", &["2;Walls;M;M20;N1;M;;1;0;0;0;1;1;4"]).unwrap();
    assert_eq!(repetidas(&p, &ingles).mismo_id, ["2"]);
}

#[test]
fn un_nivel_en_otro_origen_es_un_hallazgo() {
    let p = tabla("origen", &["1;Walls;M;M20;N1;M;;1;0;0;0;5;5;4"]).unwrap();
    let a = auditar(&p, &[0.0, 4.0, 45.0], &[]).unwrap();
    assert_eq!(a.niveles_fuera, [45.0]);
    assert!(!a.limpia());
}

#[test]
fn la_marca_de_utf8_en_cada_fila_no_esconde_las_repetidas() {
    let fila = "1;Walls;M;M20;N1;M;;1;0;0;0;5;5;4";
    let marcada = format!("\u{FEFF}{}\n\u{FEFF}{fila}\n", COLUMNAS.join(";"));
    let a = cruda("feff", marcada.as_bytes()).unwrap();
    let b = tabla("sin-feff", &[fila]).unwrap();
    assert_eq!(repetidas(&a, &b).mismo_id, ["1"]);
}

#[test]
fn encuentra_las_piezas_repetidas_entre_dos_modelos() {
    let a = tabla(
        "modelo-a",
        &[
            "1;Walls;M;M20;N1;M;;1;0;0;0;5;0.2;4",
            "2;Walls;M;M20;N1;M;;1;10;0;0;15;0.2;4",
            "3;Walls;M;M20;N1;M;;1;20;0;0;25;0.2;4",
            "4;Walls;M;M20;N1;M;;1;;;;;;",
            "5;Walls;M;M20;N1;M;;1;30;0;0;35;0.2;4",
        ],
    )
    .unwrap();
    let b = tabla(
        "modelo-b",
        &[
            "1;Walls;M;M20;N1;M;;1;0.01;0;0;5;0.2;4",
            "2;Walls;M;M20;N1;M;;1;11;0;0;16;0.2;4",
            "93;Walls;M;M20;N1;M;;1;19.99;0;0;25;0.2;4",
            "94;Floors;M;M20;N1;M;;1;30;0;0;35;0.2;4",
            "4;Walls;M;M20;N1;M;;1;0;0;0;5;5;4",
            "5;Floors;M;M20;N1;M;;1;50;0;0;55;0.2;4",
        ],
    )
    .unwrap();
    let r = repetidas(&a, &b);
    assert_eq!(r.mismo_id, ["1"]);
    assert_eq!(r.mismo_id_en_otro_sitio, ["2"]);
    assert_eq!(r.mismo_id_sin_cotas, ["4"]);
    assert_eq!(r.mismo_sitio, [["3".to_owned(), "93".to_owned()]]);
    assert!(repetidas(&a, &[]).ninguna());
}

#[test]
fn una_tabla_mal_formada_se_rechaza_con_su_linea() {
    let buena = "1;Walls;M;M20;N1;M;;1;0;0;0;5;5;4";
    for (fila, texto) in [
        (
            "2;Walls;M;M20;N1;M;;1;0;0;0;5;5",
            "la línea 3 tiene 13 celdas",
        ),
        (
            "2;Walls;M;M20;N1;M;;1;0;0;0;5;5;alto",
            "línea 3: «alto» no es un número (z_max)",
        ),
        (
            "2;Walls;M;M20;N1;M;;1;0;0;0;5;5;",
            "línea 3: faltan algunas de las seis cotas",
        ),
        (
            "2;Walls;M;M20;N1;M;;1;0;0;9;5;5;4",
            "línea 3: una cota mínima",
        ),
        (
            ";Walls;M;M20;N1;M;;1;0;0;0;5;5;4",
            "línea 3: la pieza no tiene id",
        ),
        (
            "2;Walls;\"M;M20;N1;M;;1;0;0;0;5;5;4",
            "la línea 3 abre unas comillas",
        ),
        (
            "2;Walls;M;M20;N1;M;\"suelto;1;0;0;0;5;5;4\r\n3;Walls;M;M20;N1;M;\"otro;1;0;0;0;5;5;4",
            "la línea 3 trae unas comillas sueltas",
        ),
    ] {
        let e = tabla("mala", &[buena, fila]).unwrap_err().to_string();
        assert!(e.contains(texto), "{e}");
    }
    let e = cruda("coma", b"id,categoria\n1,Walls\n")
        .unwrap_err()
        .to_string();
    assert!(e.contains("falta la columna «id»"), "{e}");
    assert!(cruda("vacia", b"").is_err());
    assert!(tabla("sin-piezas", &[]).is_err());
}

#[test]
fn admite_marca_de_utf8_comillas_y_saltos_dentro_de_una_celda() {
    let texto = format!(
        "\u{FEFF}{}\n\n1;Walls;\"dice \"\"alto\"\"\";M20;N1;M;\"uno\ndos\";1;0;0;0;5;5;4\n2;Walls;;x;;;;;;;;;;mal\n",
        COLUMNAS.join(";")
    );
    let e = cruda("comillas", texto.as_bytes()).unwrap_err().to_string();
    assert!(e.contains("línea 5"), "{e}");
    let bien = texto.split("2;Walls").next().unwrap();
    let p = cruda("comillas-bien", bien.as_bytes()).unwrap();
    assert_eq!(
        (p[0].familia.as_str(), p[0].comentarios.as_str()),
        ("dice \"alto\"", "uno\ndos")
    );
}
