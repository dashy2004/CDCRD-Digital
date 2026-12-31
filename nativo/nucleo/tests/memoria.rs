//! El documento generado: contenido, estructura del paquete y casos que deben detenerlo.

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use cdcrd_nucleo::config::{Figura, Fundaciones, Memoria, Par};
use cdcrd_nucleo::datos::{armar, Datos};
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use cdcrd_nucleo::verificaciones::{ejemplo, Verificacion};
use cdcrd_nucleo::Resultado;
use serde_json::json;
use zip::ZipArchive;

fn demo() -> Datos {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../calculo/memoria-diseno/ejemplo");
    armar(&raiz.join("fuentes.json")).unwrap()
}

fn generar(cfg: &Memoria, datos: &Datos, carpetas_imagenes: &[PathBuf]) -> Resultado<Generada> {
    con_verificaciones(cfg, datos, carpetas_imagenes, &[])
}

fn con_verificaciones(
    cfg: &Memoria,
    datos: &Datos,
    carpetas_imagenes: &[PathBuf],
    verificaciones: &[Verificacion],
) -> Resultado<Generada> {
    memoria::generar(Entrada {
        cfg,
        datos,
        verificaciones,
        carpetas_imagenes,
    })
}

fn parte(docx: &[u8], nombre: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(docx)).unwrap();
    let mut s = String::new();
    zip.by_name(nombre).unwrap().read_to_string(&mut s).unwrap();
    s
}

#[test]
fn escribe_capitulos_y_transcribe_valores() {
    let cfg = Memoria {
        proyecto: vec![Par("Uso".into(), "Oficinas <A&B>".into())],
        materiales: vec![Par("Concreto".into(), "f'c = 210 kg/cm²".into())],
        normas: vec!["R-033".into()],
        ..Memoria::default()
    };
    let g = generar(&cfg, &demo(), &[]).unwrap();
    let doc = parte(&g.docx, "word/document.xml");
    for texto in [
        "1  Descripción del proyecto",
        "1.1  Materiales",
        "1.2  Normas y reglamentos",
        "1.3  Herramientas y trazabilidad",
        "2  Diseño de losas",
        "Oficinas &lt;A&amp;B&gt;",
        "4.413",
        "Losas.exe v5.20 (F. Perdomo)",
    ] {
        assert!(doc.contains(texto), "falta «{texto}»");
    }
    assert!(g.observaciones.is_empty());
    assert!(!doc.contains("Observaciones para revisión"));
}

#[test]
fn las_mismas_entradas_dan_los_mismos_bytes() {
    let (cfg, datos) = (Memoria::default(), demo());
    assert_eq!(
        generar(&cfg, &datos, &[]).unwrap().docx,
        generar(&cfg, &datos, &[]).unwrap().docx
    );
}

#[test]
fn la_marca_de_agua_se_quita_al_emitir() {
    let mut cfg = Memoria::default();
    let borrador = generar(&cfg, &demo(), &[]).unwrap().docx;
    assert!(parte(&borrador, "word/header1.xml").contains("BORRADOR"));
    assert!(parte(&borrador, "word/header2.xml").contains("BORRADOR"));
    cfg.control.marca_de_agua.clear();
    let emitida = generar(&cfg, &demo(), &[]).unwrap().docx;
    assert!(!parte(&emitida, "word/header1.xml").contains("w:pict"));
}

#[test]
fn lo_que_no_cuadra_llega_al_documento() {
    let datos = Datos {
        avisos: vec![
            "aviso uno".into(),
            "aviso uno".into(),
            "ruido conocido".into(),
        ],
        ..demo()
    };
    let mut cfg = Memoria {
        observaciones_omitir: vec!["ruido".into()],
        anexo_figuras: vec![Figura {
            titulo: "Planta".into(),
            ruta: "no-existe.png".into(),
        }],
        ..Memoria::default()
    };
    cfg.portada.logo = "tampoco.png".into();
    let g = generar(&cfg, &datos, &[]).unwrap();
    assert_eq!(g.observaciones.len(), 3, "{:?}", g.observaciones);
    let doc = parte(&g.docx, "word/document.xml");
    assert!(doc.contains("3  Observaciones para revisión"));
    assert!(doc.contains("Aviso uno"));
    assert!(doc.contains("no-existe.png"));
    assert!(doc.contains("Espacio reservado"));
}

#[test]
fn no_emite_un_documento_al_que_le_falta_un_capitulo() {
    let datos = Datos {
        bloques: vec![json!({"nombre": "Bloque A"})],
        ..demo()
    };
    let e = generar(&Memoria::default(), &datos, &[])
        .unwrap_err()
        .to_string();
    assert!(e.contains("bloques de ETABS"), "{e}");
}

#[test]
fn incrusta_las_imagenes_y_sus_relaciones() {
    let carpeta = std::env::temp_dir().join(format!("cdcrd-img-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let mut png = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
    png.extend(400u32.to_be_bytes());
    png.extend(100u32.to_be_bytes());
    std::fs::write(carpeta.join("logo.png"), &png).unwrap();
    let mut cfg = Memoria::default();
    cfg.portada.logo = "logo.png".into();
    let g = generar(&cfg, &demo(), std::slice::from_ref(&carpeta)).unwrap();
    std::fs::remove_dir_all(&carpeta).unwrap();
    assert!(parte(&g.docx, "word/_rels/document.xml.rels").contains("media/1.png"));
    assert!(parte(&g.docx, "word/_rels/header1.xml.rels").contains("media/logo.png"));
    assert!(parte(&g.docx, "word/document.xml").contains("rIdImg1"));
}

#[test]
fn las_fundaciones_escritas_a_mano_tienen_su_capitulo() {
    let cfg = Memoria {
        fundaciones: Fundaciones {
            texto: "Zapatas aisladas.".into(),
            figuras: vec![Figura {
                titulo: "Presiones".into(),
                ruta: "falta.png".into(),
            }],
            ..Fundaciones::default()
        },
        ..Memoria::default()
    };
    let g = generar(&cfg, &demo(), &[]).unwrap();
    let doc = parte(&g.docx, "word/document.xml");
    for texto in [
        "3  Fundaciones",
        "Zapatas aisladas.",
        "Insertar: Presiones",
        "4  Observaciones para revisión",
    ] {
        assert!(doc.contains(texto), "falta «{texto}»");
    }
    assert_eq!(g.observaciones.len(), 1);
}

#[test]
fn transcribe_el_listado_aunque_el_archivo_de_datos_diga_otra_cosa() {
    let mut datos = demo();
    let nivel = &mut datos.niveles[0];
    nivel.carga.get_mut(&1).unwrap().qu = "2.00".into();
    nivel.mom.get_mut(&1).unwrap().h_cm = "12.5".into();
    nivel.mom.remove(&5);
    nivel.esp.remove(&5);
    let doc = parte(
        &generar(&Memoria::default(), &datos, &[]).unwrap().docx,
        "word/document.xml",
    );
    assert!(doc.contains(">1.550<") && !doc.contains(">2.00<"));
    assert!(doc.contains(">0.125<"));
    assert_eq!(
        doc.matches(">5</w:t>").count(),
        1,
        "la losa 5 conserva su fila por tener armadura"
    );
}

#[test]
fn un_anexo_que_no_sabe_escribir_la_detiene() {
    let cfg = Memoria::desde_json(json!({"checklist_mivhed": "lista.json"})).unwrap();
    let e = generar(&cfg, &demo(), &[]).unwrap_err().to_string();
    assert!(e.contains("MIVHED"), "{e}");
    let vacia = Memoria::desde_json(json!({"checklist_mivhed": ""})).unwrap();
    assert!(generar(&vacia, &demo(), &[]).is_ok());
}

#[test]
fn las_verificaciones_llevan_sus_datos_y_su_resultado() {
    let una = |tipo: &str, nombre: &str, en_memoria| Verificacion {
        tipo: tipo.into(),
        nombre: nombre.into(),
        en_memoria,
        entrada: ejemplo(tipo).unwrap(),
    };
    let lista = [
        una("cortante-dinamico", "Bloque A", true),
        una("deriva", "Bloque A", true),
        una("masa-modal", "Oculta", false),
    ];
    // Sin losas también hay memoria.
    let g = con_verificaciones(&Memoria::default(), &Datos::default(), &[], &lista).unwrap();
    let doc = parte(&g.docx, "word/document.xml");
    for texto in [
        "2  Verificaciones normativas",
        "2.1  Escalado del cortante dinámico — Bloque A",
        "Vb estático (kN)",
        "500.0 kN",
        "Multiplicar las fuerzas del análisis modal por 1.250.",
        "2.2  Derivas de piso — Bloque A",
        "Categoría de riesgo",
        "I o II",
        "3  Observaciones para revisión",
    ] {
        assert!(doc.contains(texto), "falta «{texto}»");
    }
    assert!(!doc.contains("Oculta"));
    assert_eq!(
        g.observaciones,
        ["Verificación «Escalado del cortante dinámico — Bloque A»: NO CUMPLE. No cumple: dirección X."]
    );
}

#[test]
fn lo_que_no_aplica_pide_confirmarlo_en_vez_de_decir_que_no_cumple() {
    let piso = |d: &str| {
        json!({"piso": "1", "caso": format!("E{}", d.to_lowercase()), "direccion": d,
               "d_max": 1.7, "d_prom": 1.0})
    };
    let v = Verificacion {
        tipo: "irregularidad-torsional".into(),
        nombre: "Bloque A".into(),
        en_memoria: true,
        entrada: json!({"cds": "D", "ecc_accidental": true, "diafragma_flexible": true,
                        "derivas": [piso("X"), piso("Y")]}),
    };
    let g = con_verificaciones(&Memoria::default(), &Datos::default(), &[], &[v]).unwrap();
    let o = g.observaciones.join(" ");
    assert!(o.contains("NO APLICA. Confirme que no aplica"), "{o}");
    assert!(!o.contains("No cumple:"), "{o}");
}
