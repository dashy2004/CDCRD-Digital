//! Lo que comparten las pruebas de los capítulos propios.
#![allow(dead_code)]

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::Datos;
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use cdcrd_nucleo::Resultado;
use zip::ZipArchive;

pub fn ejemplo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../ejemplos/capitulos")
}

pub fn generar(cfg: &Memoria, datos: &Datos, carpeta: &Path) -> Resultado<Generada> {
    memoria::generar(Entrada {
        cfg,
        datos,
        verificaciones: &[],
        carpetas_imagenes: &[carpeta.to_path_buf()],
    })
}

pub fn del_ejemplo() -> Generada {
    let cfg = Memoria::leer(&ejemplo().join("memoria.json")).unwrap();
    generar(&cfg, &Datos::default(), &ejemplo()).unwrap()
}

pub fn parte(docx: &[u8], nombre: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(docx)).unwrap();
    let mut s = String::new();
    zip.by_name(nombre).unwrap().read_to_string(&mut s).unwrap();
    s
}

/// El texto de un XML de Word: párrafos en líneas y celdas separadas por «|».
pub fn texto_de(xml: &str) -> String {
    let xml = xml
        .replace("</w:p></w:tc>", "|")
        .replace("</w:p>", "\n")
        .replace("</w:tr>", "\n");
    let mut dentro = false;
    let sin_marcas: String = xml
        .chars()
        .filter(|c| match c {
            '<' => {
                dentro = true;
                false
            }
            '>' => {
                dentro = false;
                false
            }
            _ => !dentro,
        })
        .collect();
    sin_marcas
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&amp;", "&")
}

pub fn texto(g: &Generada) -> String {
    texto_de(&parte(&g.docx, "word/document.xml"))
}

/// Los títulos de primer nivel, en su orden.
pub fn capitulos(g: &Generada) -> Vec<String> {
    let xml = parte(&g.docx, "word/document.xml");
    xml.split("<w:p>")
        .filter(|p| p.contains(r#"<w:pStyle w:val="Heading1"/>"#))
        .map(|p| texto_de(p).trim().to_owned())
        .collect()
}
