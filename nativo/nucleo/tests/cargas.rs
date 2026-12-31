//! El libro de cargas unido a los niveles, guardado en el proyecto y escrito en la memoria.

mod hojas_comun;

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use cdcrd_nucleo::cargas::Sobrecarga;
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{armar, Datos, FuenteNivel, Fuentes};
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use cdcrd_nucleo::proyecto::Contenido;
use hojas_comun::libros::{escribir_libro, hoja_de_sobrecarga, hojas_del_nivel, libro_del_nivel};
use serde_json::{json, Value};

struct Temporal(PathBuf);

impl Temporal {
    fn nueva(nombre: &str) -> Self {
        let c = std::env::temp_dir().join(format!("cdcrd-c-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&c).unwrap();
        std::fs::copy(ejemplo("sistema_demo_27_losas.TXT"), c.join("n1.TXT")).unwrap();
        Self(c)
    }

    /// Manifiesto con el nivel N1 del ejemplo y el libro `cargas.xlsx`.
    fn manifiesto(&self, extra: Value) -> PathBuf {
        let mut nivel = json!({"nombre": "N1", "txt": "n1.TXT"});
        for (k, v) in extra.as_object().unwrap() {
            nivel[k] = v.clone();
        }
        let ruta = self.0.join("fuentes.json");
        let man = json!({"niveles": [nivel], "cargas": {"libro": "cargas.xlsx"}});
        std::fs::write(&ruta, man.to_string()).unwrap();
        ruta
    }

    fn libro(&self) -> PathBuf {
        self.0.join("cargas.xlsx")
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn ejemplo(archivo: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../calculo/memoria-diseno/ejemplo")
        .join(archivo)
}

fn demo() -> Datos {
    armar(&ejemplo("fuentes.json")).unwrap()
}

/// Libro que coincide con el listado del nivel N1.
fn con_libro(nombre: &str) -> Temporal {
    let t = Temporal::nueva(nombre);
    libro_del_nivel(&t.libro(), "N1", &demo().niveles[0]);
    t
}

fn generar(cfg: &Memoria, datos: &Datos) -> Generada {
    let entrada = Entrada {
        cfg,
        datos,
        verificaciones: &[],
        carpetas_imagenes: &[],
    };
    memoria::generar(entrada).unwrap()
}

fn documento(g: &Generada) -> String {
    let mut zip = zip::ZipArchive::new(Cursor::new(&g.docx)).unwrap();
    let mut s = String::new();
    let mut parte = zip.by_name("word/document.xml").unwrap();
    parte.read_to_string(&mut s).unwrap();
    s
}

#[test]
fn une_las_hojas_al_nivel_y_no_avisa_si_todo_cuadra() {
    let t = con_libro("une");
    let datos = armar(&t.manifiesto(json!({}))).unwrap();
    assert!(datos.avisos.is_empty(), "{:?}", datos.avisos);
    assert_eq!(datos.sobrecarga.len(), 2);
    assert_eq!(datos.sobrecarga[0].titulo.as_deref(), Some("ENTREPISO"));
    let meta = datos.cargas_meta.as_ref().unwrap();
    assert_eq!(meta.archivo.as_deref(), Some("cargas.xlsx"));
    assert_eq!(meta.proyecto.as_deref(), Some("Edificio de ejemplo"));
    let nv = &datos.niveles[0];
    assert_eq!(nv.hojas.as_ref().unwrap().espesor, "Espesor N1");
    assert_eq!(nv.esp[&1].hcalc.as_deref(), Some("0.23"));
    assert_eq!(nv.carga[&1].qu, "1.55");
    assert_eq!(nv.carga[&1].detalle.as_ref().unwrap().ql, "0.25");
    // Los datos ya leídos se vuelven a leer igual.
    let texto = serde_json::to_string(&datos).unwrap();
    assert!(texto.contains(r#""qmamp_ton":"1.50""#));
    assert_eq!(serde_json::from_str::<Datos>(&texto).unwrap(), datos);
}

#[test]
fn dice_en_que_losas_no_cuadran_el_libro_y_el_listado() {
    let t = Temporal::nueva("difiere");
    // La 1 cambia de luz, la 2 de carga y la 3 de espesor; la 99 no existe en el listado.
    let losas = [
        (1, 4.5, 7.8, 0.25, 1.55),
        (2, 7.2, 7.8, 0.25, 1.70),
        (3, 4.2, 3.0, 0.20, 1.43),
        (99, 1.0, 1.0, 0.25, 1.0),
    ];
    let (mut espesor, carga) = hojas_del_nivel(&losas);
    espesor[0][1] = json!(9);
    espesor[3][6] = json!(0.27);
    let hojas = [
        ("Cargas", hoja_de_sobrecarga()),
        ("Espesor N1", espesor),
        ("Carga N1", carga),
    ];
    escribir_libro(&t.libro(), &hojas);
    let avisos = armar(&t.manifiesto(json!({}))).unwrap().avisos;
    let esperados = [
        "la hoja «Espesor N1» declara 9 losas y trae 4.",
        "1 losa(s) tienen luces distintas en la hoja «Espesor N1» y en el listado de diseño: 1.",
        "1 losa(s) están en la hoja «Espesor N1» y no en el listado de diseño: 99.",
        "24 losa(s) están en el listado de diseño y no en la hoja «Espesor N1»: 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15….",
        "1 losa(s) tienen una carga última distinta en la hoja «Carga N1» y en el listado de diseño (la memoria usa la del listado): 2.",
        "1 losa(s) tienen un espesor distinto en la hoja «Espesor N1» y en el listado de diseño (la memoria usa el del listado): 3.",
        "1 losa(s) llevan un espesor menor que el calculado en la hoja «Espesor N1»: 2.",
    ];
    assert_eq!(avisos, esperados.map(|a| format!("Cargas, nivel N1: {a}")));
}

#[test]
fn si_falta_la_hoja_de_un_nivel_el_manifiesto_falla_y_lo_dice() {
    let t = Temporal::nueva("falta");
    let (espesor, carga) = hojas_del_nivel(&[(1, 4.0, 7.8, 0.25, 1.55)]);
    let hojas = [
        ("Cargas", hoja_de_sobrecarga()),
        ("Espesor N1", espesor),
        ("Carga PB", carga),
        ("Carga Rota", json!([["sin", "tabla"]])),
    ];
    escribir_libro(&t.libro(), &hojas);
    let error = |extra: Value| armar(&t.manifiesto(extra)).unwrap_err().to_string();
    assert_eq!(
        error(json!({})),
        "libro de cargas: el libro no tiene la hoja «Carga N1»"
    );
    assert!(error(json!({"hoja_carga": "Carga Rota"})).contains("LOSA / Lx"));
    let datos = armar(&t.manifiesto(json!({"hoja_carga": "carga pb"}))).unwrap();
    assert_eq!(datos.niveles[0].hojas.as_ref().unwrap().carga, "Carga PB");
    let sin = armar(&t.manifiesto(json!({"sin_hojas": true}))).unwrap();
    assert!(sin.niveles[0].hojas.is_none() && sin.avisos.is_empty());
}

#[test]
fn el_libro_que_falta_o_no_es_un_libro_se_dice() {
    let t = Temporal::nueva("no-es");
    let error = || armar(&t.manifiesto(json!({}))).unwrap_err().to_string();
    assert!(
        error().starts_with("libro de cargas: no existe"),
        "{}",
        error()
    );
    std::fs::write(t.libro(), "esto no es un libro").unwrap();
    assert!(error().starts_with("libro de cargas: "), "{}", error());
    for mal in [
        r#""cargas.xlsx""#,
        r#"{"libro": 5}"#,
        r#"{"Libro": "cargas.xlsx"}"#,
        r#"["cargas.xlsx"]"#,
    ] {
        let man = t.0.join("fuentes.json");
        let nivel = r#"{"nombre": "N1", "txt": "n1.TXT"}"#;
        std::fs::write(
            &man,
            format!(r#"{{"niveles": [{nivel}], "cargas": {mal}}}"#),
        )
        .unwrap();
        let e = armar(&man).unwrap_err().to_string();
        assert!(e.contains("debe traer la ruta"), "{mal}: {e}");
    }
}

#[test]
fn el_espesor_minimo_se_mira_sin_redondear_y_la_hoja_de_cargas_se_cruza() {
    let t = Temporal::nueva("minimo");
    let losas = [
        (1, 4.0, 7.8, 0.25, 1.55),
        (2, 7.2, 7.8, 0.25, 1.47),
        (3, 4.2, 3.0, 0.25, 1.43),
    ];
    let (mut espesor, mut carga) = hojas_del_nivel(&losas);
    espesor[2][6] = json!(0.2546); // al centímetro es 0.25, como el adoptado
    espesor[3][8] = json!(0.254);
    espesor[4][8] = json!(null);
    espesor[4][6] = json!(0.26);
    carga[4][0] = json!(98);
    let hojas = [
        ("Cargas", hoja_de_sobrecarga()),
        ("Espesor N1", espesor),
        ("Carga N1", carga),
    ];
    escribir_libro(&t.libro(), &hojas);
    let datos = armar(&t.manifiesto(json!({}))).unwrap();
    let avisos = datos.avisos.join("\n");
    for texto in [
        "2 losa(s) llevan un espesor menor que el calculado en la hoja «Espesor N1»: 1, 3.",
        "1 losa(s) tienen un espesor distinto en la hoja «Espesor N1» y en el listado de diseño (la memoria usa el del listado): 2.",
        "25 losa(s) están en el listado de diseño y no en la hoja de cargas «Carga N1»: 3, 4,",
        "1 losa(s) están en la hoja de cargas «Carga N1» y no en el listado de diseño: 98.",
    ] {
        assert!(avisos.contains(texto), "falta «{texto}» en\n{avisos}");
    }
    assert!(!serde_json::to_string(&datos).unwrap().contains("exactos"));
}

#[test]
fn dos_losas_del_mismo_espesor_conservan_cada_una_su_carga() {
    let con = |filas: &[[f64; 4]]| Sobrecarga {
        espesores: filas.to_vec(),
        ..Sobrecarga::default()
    };
    let datos = Datos {
        sobrecarga: vec![
            con(&[[0.25, 2.4, 0.6, 0.71], [0.25, 2.4, 0.35, 0.46]]),
            con(&[[0.25, 2.4, 0.6, 0.82], [0.25, 2.4, 0.35, 0.57]]),
        ],
        ..Datos::default()
    };
    let doc = documento(&generar(&Memoria::default(), &datos));
    assert_eq!(
        celdas_de_muerta(&doc)[4..],
        ["25", "0.60", "0.71", "0.82", "25", "0.35", "0.46", "0.57"]
    );
}

/// Celdas de la tabla de carga muerta, con sus títulos.
fn celdas_de_muerta(doc: &str) -> Vec<&str> {
    let desde = doc.find("Carga muerta total").unwrap();
    let hasta = desde + doc[desde..].find("</w:tbl>").unwrap();
    doc[desde..hasta]
        .split("</w:t>")
        .skip(1)
        .filter_map(|x| Some(x.rsplit_once('>')?.1))
        .filter(|x| !x.is_empty())
        .collect()
}

fn proyecto(t: &Temporal, nombre: &str) -> Contenido {
    let sin_leer = Contenido {
        fuentes: Fuentes {
            niveles: vec![FuenteNivel {
                nombre: nombre.into(),
                txt: Some(t.0.join("n1.TXT")),
                ..FuenteNivel::default()
            }],
            cargas: Some(t.libro()),
            ..Fuentes::default()
        },
        ..Contenido::default()
    };
    Contenido {
        lectura: sin_leer.leer().unwrap(),
        ..sin_leer
    }
}

#[test]
fn el_proyecto_guarda_el_libro_y_abre_sin_el() {
    let t = con_libro("respaldo");
    let p = proyecto(&t, "N1");
    let ruta = t.0.join("a.cdcrd");
    p.guardar(&ruta).unwrap();
    let texto = std::fs::read_to_string(&ruta).unwrap();
    assert!(texto.contains(r#""cargas": "cargas.xlsx""#) && texto.contains(r#""version": 2"#));
    let abierto = Contenido::abrir(&ruta).unwrap();
    assert_eq!(abierto, p);
    let antes = abierto.datos().unwrap().unwrap();
    assert!(antes.avisos.is_empty());

    std::fs::remove_file(t.libro()).unwrap();
    let sin_libro = abierto.leer().unwrap();
    assert_eq!(sin_libro.cambios(&abierto.lectura), None);
    let datos = abierto.datos().unwrap().unwrap();
    assert_eq!(datos.niveles, antes.niveles);
    assert_eq!(
        datos.avisos,
        ["Cargas: no se encontró el libro; se usa la última lectura guardada en el proyecto."]
    );
    // Guardar esa lectura no repite el aviso.
    let otra = Contenido {
        lectura: sin_libro,
        ..abierto
    };
    assert_eq!(otra.datos().unwrap().unwrap(), datos);
}

#[test]
fn se_nota_que_el_libro_cambio() {
    let t = con_libro("cambia");
    let p = proyecto(&t, "N1");
    let mut hoja = hoja_de_sobrecarga();
    hoja[9][4] = json!(0.3);
    escribir_libro(&t.libro(), &[("Cargas", hoja)]);
    let nueva = p.leer().unwrap();
    assert_eq!(
        nueva.cambios(&p.lectura).as_deref(),
        Some("el libro de cargas")
    );
}

#[test]
fn en_un_proyecto_el_nivel_sin_hojas_queda_en_los_avisos() {
    let t = con_libro("sin-hojas");
    let p = proyecto(&t, "Techo");
    assert_eq!(p.lectura.cargas.as_ref().unwrap().niveles(), ["N1"]);
    let datos = p.datos().unwrap().unwrap();
    assert!(datos.niveles[0].hojas.is_none());
    assert_eq!(
        datos.avisos,
        ["Cargas, nivel Techo: el libro no tiene la hoja «Espesor Techo»; se dejan los datos del listado."]
    );
}

#[test]
fn la_memoria_lleva_el_capitulo_de_cargas() {
    let t = con_libro("capitulo");
    let datos = armar(&t.manifiesto(json!({}))).unwrap();
    let mut cfg = Memoria::default();
    cfg.portada.titulo = "Torre Norte".into();
    let g = generar(&cfg, &datos);
    let doc = documento(&g);
    for texto in [
        "2  Cuantificación de cargas",
        "2.1  Terminaciones y carga viva",
        "Techo (TECHO PLANO)",
        "2.2  Carga muerta según espesor de losa",
        "2.3  Cargas de diseño",
        "Fuente: libro de cargas y espesores «cargas.xlsx».",
        "Cargas y espesores de losas",
        "3  Diseño de losas",
        "El espesor mínimo se verifica según ACI 318-08",
        ">12.5<",
    ] {
        assert!(doc.contains(texto), "falta «{texto}»");
    }
    assert_eq!(
        g.observaciones,
        ["Cargas: el libro de cargas y espesores lleva como proyecto «Edificio de ejemplo» y fecha 01/02/2026."]
    );
    cfg.portada.subtitulo = "Edificio A".into();
    assert!(generar(&cfg, &datos).observaciones.is_empty());
}

#[test]
fn los_espesores_de_los_dos_bloques_se_emparejan_por_su_valor() {
    let t = con_libro("espesores");
    let doc = documento(&generar(
        &Memoria::default(),
        &armar(&t.manifiesto(json!({}))).unwrap(),
    ));
    assert_eq!(
        celdas_de_muerta(&doc)[4..],
        ["12", "0.29", "0.47", "—", "12.5", "0.30", "—", "0.48", "15", "0.36", "0.54", "0.54"]
    );
}

#[test]
fn un_solo_bloque_o_una_qu_que_no_sale_quedan_como_observacion() {
    let bloque = |qu: f64| Sobrecarga {
        resumen: vec![("Interior".into(), 0.5, 0.2, qu)],
        ..Sobrecarga::default()
    };
    let con = |sobrecarga: Vec<Sobrecarga>| {
        let datos = Datos {
            sobrecarga,
            ..Datos::default()
        };
        let g = generar(&Memoria::default(), &datos);
        (documento(&g), g.observaciones)
    };
    let (doc, observaciones) = con(vec![bloque(0.92)]);
    assert!(!doc.contains("Cuantificación de cargas"));
    assert_eq!(
        observaciones,
        ["Cargas: se esperaban dos hojas de sobrecarga (entrepiso y techo) y llegaron 1; el capítulo se omitió."]
    );
    let ligero = Sobrecarga {
        espesores: vec![[0.12, 1.9, 0.228, 0.4]],
        ..bloque(0.92)
    };
    let (_, observaciones) = con(vec![ligero, bloque(0.92)]);
    assert_eq!(
        observaciones,
        ["Cargas, entrepiso: el libro usa un peso unitario del hormigón de 1.90 ton/m³, no de 2.40."]
    );
    let (_, observaciones) = con(vec![bloque(0.92), bloque(1.04)]);
    assert_eq!(
        observaciones,
        ["Cargas, techo: el libro da qu = 1.04 ton/m² para «Interior» y con 1.2·qd + 1.6·ql resulta 0.92."]
    );
}
