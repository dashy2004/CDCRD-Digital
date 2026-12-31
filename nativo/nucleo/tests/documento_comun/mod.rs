//! El documento generado como texto, para buscar en él lo que escribe un capítulo.
#![allow(dead_code)]

use std::io::{Cursor, Read};

use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::Datos;
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use zip::ZipArchive;

pub fn generar(datos: &Datos) -> Generada {
    memoria::generar(Entrada {
        cfg: &Memoria::default(),
        datos,
        verificaciones: &[],
        carpetas_imagenes: &[],
    })
    .unwrap()
}

pub fn parte(docx: &[u8], nombre: &str) -> String {
    let mut zip = ZipArchive::new(Cursor::new(docx)).unwrap();
    let mut s = String::new();
    zip.by_name(nombre).unwrap().read_to_string(&mut s).unwrap();
    s
}

/// El texto del documento: párrafos en líneas y celdas separadas por «|».
pub fn texto(g: &Generada) -> String {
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

pub fn hay(donde: &str, textos: &[&str]) {
    for t in textos {
        assert!(donde.contains(t), "falta «{t}» en:\n{donde}");
    }
}
