//! El capítulo de un edificio en el documento: orden, datos que faltan y gráfica. Datos inventados.

mod bloque_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;

use std::io::{Cursor, Read};

use bloque_comun::{escribir_fuentes, escribir_modelo, manifiesto, Carpeta};
use cdcrd_nucleo::bloques::Bloque;
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{armar, Datos};
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use etabs_comun::{modelo, tabla, Hojas};
use serde_json::{json, Value};
use zip::ZipArchive;

fn datos_de(nombre: &str, tablas: Option<&Hojas>) -> Datos {
    let c = Carpeta::nueva(nombre);
    escribir_fuentes(&c.0);
    if let Some(t) = tablas {
        escribir_modelo(&c.0, t);
    }
    armar(&manifiesto(&c.0)).unwrap()
}

fn generar(datos: &Datos) -> Generada {
    memoria::generar(Entrada {
        cfg: &Memoria::default(),
        datos,
        verificaciones: &[],
        carpetas_imagenes: &[],
    })
    .unwrap()
}

/// `datos` con su único bloque cambiado.
fn con(datos: &Datos, cambio: impl Fn(&mut Bloque)) -> Datos {
    let mut otro = datos.clone();
    cambio(&mut otro.bloques[0]);
    otro
}

fn parte(docx: &[u8], nombre: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(docx)).unwrap();
    let mut s = String::new();
    zip.by_name(nombre).unwrap().read_to_string(&mut s).unwrap();
    s
}

/// El texto del documento: párrafos en líneas y celdas separadas por «|».
fn texto(g: &Generada) -> String {
    let xml = parte(&g.docx, "word/document.xml")
        .replace("</w:p></w:tc>", "|")
        .replace("</w:p>", "\n")
        .replace("</w:tr>", "\n");
    let mut dentro = false;
    let sin_marcas = xml.chars().filter(|c| match c {
        '<' => {
            dentro = true;
            false
        }
        '>' => !std::mem::replace(&mut dentro, false),
        _ => !dentro,
    });
    let limpio: String = sin_marcas.collect();
    limpio
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn hay(donde: &str, textos: &[&str]) {
    for t in textos {
        assert!(donde.contains(t), "falta «{t}» en:\n{donde}");
    }
}

#[test]
fn escribe_el_capitulo_con_sus_secciones_en_orden() {
    let t = texto(&generar(&datos_de("orden", None)));
    let mut resto = &t[t.rfind("2  Bloque A").unwrap()..];
    for titulo in [
        "2.1  Parámetros sísmicos (R-001)",
        "2.2  Reducción de la constante de torsión en vigas",
        "2.3  Irregularidad torsional (Art. 38)",
        "2.4  Cortante basal cuasiestático y factor de escala",
        "2.5  Modelo de análisis (ETABS)",
        "2.5.1  Niveles y masa",
        "2.5.4  Casos y combinaciones",
        "2.6  Resultados del análisis",
        "2.6.1  Reacciones en la base",
        "2.7  Diseño de elementos (ACI 318-19)",
        "2.7.1  Columnas",
        "2.7.4  Muros",
        "3  Observaciones para revisión",
        "3.1  Bloque A",
    ] {
        let i = resto
            .find(titulo)
            .unwrap_or_else(|| panic!("falta «{titulo}» o está fuera de orden"));
        resto = &resto[i..];
    }
}

#[test]
fn transcribe_los_valores_en_las_unidades_de_la_memoria() {
    let t = texto(&generar(&datos_de("valores", None)));
    hay(
        &t,
        &[
            "N2|3.25|100.00|980.7|", // altura, masa y peso
            "C1|C280|40 × 40|1,600|0.80|0.80|1.00|",
            "Comun|0.18|0.40|",
            "Qx|0.100|1,000.00|100.00|",
            "N2|C1|2|1.270|DConS2|34.0|2.12|",
            "N2|V3070|1|15.00|6.00|9.00|",
            "N2|3|0.920|1|1.050|1|",
            "2|1.0200|1.1100|1.0200|1.1100|Ok|",
            "Carga viva de entrepisos|500.00|0.20|100.00|",
            "Ex (X-X)|100.00|123.50|OK|1.0000|",
            "Bloque A — espectro, Art. 38, cuasiestático|",
        ],
    );
}

#[test]
fn dice_lo_que_falta_en_vez_de_omitirlo_o_poner_ceros() {
    let datos = con(&datos_de("partes", None), |b| {
        b.espectro.clear();
        b.tabla_espectro.clear();
        b.cuasi.clear();
        b.art38.clear();
    });
    let g = generar(&datos);
    let t = texto(&g);
    hay(
        &t,
        &[
            "no incluyen la hoja de espectro",
            "no incluyen la hoja de cortante basal cuasiestático",
            "la irregularidad torsional no se comprueba aquí",
            "2.4  Cortante basal cuasiestático y factor de escala",
        ],
    );
    assert!(!t.contains("Máximo del bloque"), "{t}");
    assert!(!t.contains("Hoja de cálculo (Excel)"));
    for falta in [
        "hoja de espectro (",
        "tabla de período",
        "hojas del Art. 38;",
        "cortante basal cuasiestático (",
    ] {
        assert!(
            g.observaciones
                .iter()
                .any(|o| o.starts_with("Bloque A: falta") && o.contains(falta)),
            "{falta}"
        );
    }
}

/// Vacía una columna entera de una tabla de ETABS.
fn vaciar(tablas: &mut Hojas, nombre: &str, columna: &str) {
    let filas = tabla(tablas, nombre);
    let cabecera = filas[0].as_array().unwrap();
    let c = cabecera.iter().position(|x| x == columna).unwrap();
    for fila in filas.iter_mut().skip(2) {
        fila[c] = Value::Null;
    }
}

#[test]
fn una_columna_sin_datos_sale_con_raya_y_como_observacion() {
    const COLUMNAS: &str = "Concrete Column Design Summary - ACI 318-19";
    let mut tablas = modelo();
    vaciar(&mut tablas, COLUMNAS, "PMMRatio");
    vaciar(&mut tablas, COLUMNAS, "As");
    vaciar(
        &mut tablas,
        "Concrete Beam Design Summary - ACI 318-19",
        "AsTop",
    );
    let g = generar(&datos_de("columna", Some(&tablas)));
    hay(&texto(&g), &["N2|C1|2|—|—|—|—|", "N2|V3070|1|—|6.00|9.00|"]);
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "en 2 columna(s) ETABS no da la relación P-M-M",
            "en 2 columna(s) ETABS no da el acero",
            "en 1 viga(s) ETABS no da el acero superior",
        ],
    );
}

#[test]
fn las_columnas_excedidas_y_los_muros_llegan_a_las_observaciones() {
    let g = generar(&datos_de("excedidas", None));
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "relación P-M-M por encima de 1.00, por nivel y sección: N2 C1 (1.270)",
            "cortante excede el máximo permitido (pilas MH1)",
            "cuantía vertical requerida mayor que la colocada: MH2 (0.40 % frente a 0.35 %)",
            "1 área(s) de muro sin pila",
        ],
    );
    assert!(texto(&g).contains("filas sombreadas"));
    assert!(parte(&g.docx, "word/document.xml").contains("FBE9E7"));
}

#[test]
fn los_datos_en_milimetros_dan_el_mismo_documento() {
    let en_m = datos_de("unidades", None);
    let en_mm = con(&en_m, |b| {
        let e = &mut b.etabs;
        e.unidad_long = "mm".into();
        e.stories.iter_mut().for_each(|s| s.1 *= 1e3);
        e.mass_story.iter_mut().for_each(|m| m.1 /= 1e3);
        e.loadsets.iter_mut().for_each(|c| c.2 /= 1e6);
        for s in e.frame.values_mut() {
            s.area *= 1e6;
            s.i33 *= 1e12;
        }
        e.area.iter_mut().for_each(|a| a.t *= 1e3);
        e.col.values_mut().for_each(|c| c.area_acero *= 1e6);
        for v in e.beam.values_mut() {
            v.superior *= 1e6;
            v.inferior *= 1e6;
            v.cortante *= 1e3;
        }
        e.muros = None;
    });
    let sin_muros = con(&en_m, |b| b.etabs.muros = None);
    assert_eq!(texto(&generar(&en_mm)), texto(&generar(&sin_muros)));
}

#[test]
fn la_grafica_del_espectro_va_como_grafica_de_word_con_su_libro() {
    let g = generar(&datos_de("grafica", None));
    let grafica = parte(&g.docx, "word/charts/chart1.xml");
    hay(
        &grafica,
        &[
            "scatterChart",
            "Período T (s)",
            "Sa de diseño (m/s²)",
            "<c:ptCount val=\"4\"/>",
            "1.88",
        ],
    );
    hay(
        &parte(&g.docx, "[Content_Types].xml"),
        &["/word/charts/chart1.xml", "xlsx"],
    );
    hay(
        &parte(&g.docx, "word/_rels/document.xml.rels"),
        &["charts/chart1.xml"],
    );
    let relaciones = parte(&g.docx, "word/charts/_rels/chart1.xml.rels");
    let mut zip = ZipArchive::new(Cursor::new(&g.docx)).unwrap();
    let nombres: Vec<String> = zip.file_names().map(str::to_owned).collect();
    let libro = nombres.iter().find(|n| n.ends_with(".xlsx")).unwrap();
    assert!(relaciones.contains(libro.trim_start_matches("word/")));
    let mut contenido = Vec::new();
    zip.by_name(libro)
        .unwrap()
        .read_to_end(&mut contenido)
        .unwrap();
    assert!(ZipArchive::new(Cursor::new(contenido)).is_ok());
}

#[test]
fn varios_bloques_llevan_capitulos_y_resumen_propios() {
    let mut datos = datos_de("varios", None);
    let mut otro = datos.bloques[0].clone();
    otro.nombre = "Bloque <B> & C".into();
    otro.etabs.joint.clear();
    datos.bloques.push(otro);
    let g = generar(&datos);
    let t = texto(&g);
    hay(
        &t,
        &[
            "1.2  Resumen de resultados por bloque",
            "A|1|1,000|0.644|100.0|—|0.00340|—|1.270|2|",
            "<B> & C|1|1,000|0.644|100.0|—|0.00340|—|1.270|—|",
            "3  Bloque <B> & C",
            "4.2  Bloque <B> & C",
        ],
    );
    assert!(parte(&g.docx, "word/charts/chart2.xml").contains("scatterChart"));
}

#[test]
fn unos_datos_casi_vacios_no_rompen_el_documento() {
    let datos: Datos = serde_json::from_value(json!({
        "bloques": [{"nombre": "Torre", "etabs": {"modelo": "torre", "unidad_long": "m"}, "art38": null, "cuasi": {"total": "?"}}]
    }))
    .unwrap();
    let t = texto(&generar(&datos));
    hay(
        &t,
        &[
            "no traen diseño de columnas",
            "no traen los modos de vibración",
        ],
    );
    assert!(!t.contains("NaN"));
}
