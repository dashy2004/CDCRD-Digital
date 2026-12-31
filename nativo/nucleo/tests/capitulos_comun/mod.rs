//! Lo que comparten las pruebas de los capítulos propios.
#![allow(dead_code)]

use std::io::{Cursor, Read};
use std::path::{Path, PathBuf};

use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::Datos;
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use cdcrd_nucleo::Resultado;
use serde_json::Value;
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

/// Carpeta temporal, que se borra sola, con los capítulos y datos que se le escriban.
pub struct Proyecto(pub PathBuf);

impl Proyecto {
    pub fn nuevo(nombre: &str) -> Self {
        let carpeta =
            std::env::temp_dir().join(format!("cdcrd-orden-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        Self(carpeta)
    }

    pub fn escribir(&self, nombre: &str, contenido: &Value) -> String {
        std::fs::write(self.0.join(nombre), contenido.to_string()).unwrap();
        nombre.to_owned()
    }

    pub fn generar(&self, memoria: Value) -> Resultado<Generada> {
        let cfg = Memoria::desde_json(memoria).unwrap();
        generar(&cfg, &Datos::default(), &self.0)
    }
}

impl Drop for Proyecto {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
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
