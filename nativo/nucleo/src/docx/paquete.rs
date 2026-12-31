//! Reúne el cuerpo, los encabezados y las imágenes en el archivo `.docx`.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::elementos::{Parrafo, Tabla, Trazo};
use super::{escapar, estilo, partes, twips_de_cm};
use crate::imagenes::Imagen;
use crate::{ErrorNucleo, Resultado};

const ESPACIOS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office""#;
const DECLARACION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
const TIPO_RELACION: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Textos que se repiten en todas las páginas menos la portada.
#[derive(Debug, Clone, Default)]
pub struct Pagina {
    pub ancho_texto_cm: f64,
    pub encabezado_fuerte: String,
    pub encabezado: String,
    pub pie: String,
    pub logo: Option<Imagen>,
    pub marca_de_agua: String,
}

#[derive(Debug, Default)]
pub struct Documento {
    cuerpo: String,
    imagenes: Vec<Imagen>,
    titulos: Vec<(u8, String)>,
    posicion_indice: Option<usize>,
}

impl Documento {
    pub fn nuevo() -> Self {
        Self::default()
    }

    pub fn parrafo(&mut self, p: &Parrafo) {
        self.cuerpo.push_str(&p.xml());
    }

    pub fn tabla(&mut self, t: &Tabla) {
        self.cuerpo.push_str(&t.xml());
    }

    pub fn titulo(&mut self, nivel: u8, texto: &str) {
        let estilo = match nivel {
            1 => "Heading1",
            2 => "Heading2",
            _ => "Heading3",
        };
        let p = Parrafo::con_estilo(estilo).texto(texto);
        self.parrafo(&if nivel == 1 { p.en_pagina_nueva() } else { p });
        self.titulos.push((nivel, texto.to_owned()));
    }

    /// Reserva el sitio del índice; se llena al guardar, cuando ya se conocen los títulos.
    pub fn indice(&mut self) {
        self.posicion_indice = Some(self.cuerpo.len());
    }

    /// Registra una imagen y devuelve su relación y su número.
    pub fn registrar(&mut self, imagen: Imagen) -> (String, usize) {
        self.imagenes.push(imagen);
        let n = self.imagenes.len();
        (format!("rIdImg{n}"), n)
    }

    /// Bytes del `.docx`. Las mismas entradas dan los mismos bytes.
    pub fn empaquetar(&self, pagina: &Pagina) -> Resultado<Vec<u8>> {
        let fallo = |e: &dyn std::fmt::Display| {
            ErrorNucleo::Entrada(format!("no se pudo armar el documento: {e}"))
        };
        let opciones = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
        for (nombre, contenido) in self.partes(pagina) {
            zip.start_file(nombre, opciones).map_err(|e| fallo(&e))?;
            zip.write_all(&contenido).map_err(|e| fallo(&e))?;
        }
        Ok(zip.finish().map_err(|e| fallo(&e))?.into_inner())
    }

    fn partes(&self, pagina: &Pagina) -> Vec<(String, Vec<u8>)> {
        let vacio = |etiqueta: &str, contenido: &str| {
            format!("{DECLARACION}<w:{etiqueta} {ESPACIOS}><w:p>{contenido}</w:p></w:{etiqueta}>")
        };
        let marca = |n: u8| match pagina.marca_de_agua.trim() {
            "" => String::new(),
            texto => partes::marca_de_agua(texto, n),
        };
        let mut partes: Vec<(String, Vec<u8>)> = [
            ("[Content_Types].xml", partes::TIPOS.to_owned()),
            ("_rels/.rels", partes::RELACIONES.to_owned()),
            ("word/document.xml", self.documento()),
            ("word/_rels/document.xml.rels", self.relaciones()),
            ("word/styles.xml", partes::estilos()),
            ("word/numbering.xml", partes::VINETAS.to_owned()),
            ("word/settings.xml", partes::AJUSTES.to_owned()),
            ("word/header1.xml", encabezado(pagina, &marca(1))),
            ("word/header2.xml", vacio("hdr", &marca(2))),
            ("word/footer1.xml", pie(pagina)),
            ("word/footer2.xml", vacio("ftr", "")),
        ]
        .into_iter()
        .map(|(n, c)| (n.to_owned(), c.into_bytes()))
        .collect();
        for (i, imagen) in self.imagenes.iter().enumerate() {
            partes.push((
                ruta_imagen(&(i + 1).to_string(), imagen),
                imagen.datos.clone(),
            ));
        }
        if let Some(logo) = &pagina.logo {
            let ruta = ruta_imagen("logo", logo);
            let destino = ruta.trim_start_matches("word/").to_owned();
            let rel = relaciones_xml(&relacion("rIdLogo", "image", &destino));
            partes.push((ruta, logo.datos.clone()));
            partes.push(("word/_rels/header1.xml.rels".to_owned(), rel.into_bytes()));
        }
        partes
    }

    fn documento(&self) -> String {
        let corte = self.posicion_indice.unwrap_or(0);
        let (antes, despues) = self.cuerpo.split_at(corte);
        let indice = if self.posicion_indice.is_some() {
            self.indice_xml()
        } else {
            String::new()
        };
        let c = twips_de_cm;
        format!(
            r#"{DECLARACION}<w:document {ESPACIOS}><w:body>{antes}{indice}{despues}<w:sectPr><w:headerReference w:type="default" r:id="rIdEnc"/><w:headerReference w:type="first" r:id="rIdEncPortada"/><w:footerReference w:type="default" r:id="rIdPie"/><w:footerReference w:type="first" r:id="rIdPiePortada"/><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/><w:titlePg/></w:sectPr></w:body></w:document>"#,
            c(21.59),
            c(27.94),
            c(2.6),
            c(1.99),
            c(2.2),
            c(2.4),
            c(1.0),
            c(1.0)
        )
    }

    /// Índice con los títulos ya escritos; Word añade las páginas al actualizar el campo.
    fn indice_xml(&self) -> String {
        let entradas: Vec<&(u8, String)> = self.titulos.iter().filter(|(n, _)| *n <= 2).collect();
        let abre = r#"<w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve">TOC \o "1-2" \h \z \u</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#;
        let mut xml = String::new();
        for (i, (nivel, texto)) in entradas.iter().enumerate() {
            let inicio = if i == 0 { abre } else { "" };
            xml.push_str(&format!(
                r#"<w:p><w:pPr><w:pStyle w:val="TOC{nivel}"/></w:pPr>{inicio}<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
                escapar(texto)
            ));
        }
        let inicio = if entradas.is_empty() { abre } else { "" };
        xml + &format!(r#"<w:p>{inicio}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#)
    }

    fn relaciones(&self) -> String {
        let mut r: String = [
            ("rIdEstilos", "styles", "styles.xml"),
            ("rIdVinetas", "numbering", "numbering.xml"),
            ("rIdAjustes", "settings", "settings.xml"),
            ("rIdEnc", "header", "header1.xml"),
            ("rIdEncPortada", "header", "header2.xml"),
            ("rIdPie", "footer", "footer1.xml"),
            ("rIdPiePortada", "footer", "footer2.xml"),
        ]
        .iter()
        .map(|(id, tipo, destino)| relacion(id, tipo, destino))
        .collect();
        for (i, imagen) in self.imagenes.iter().enumerate() {
            let n = i + 1;
            r.push_str(&relacion(
                &format!("rIdImg{n}"),
                "image",
                &format!("media/{n}.{}", imagen.extension),
            ));
        }
        relaciones_xml(&r)
    }
}

fn ruta_imagen(nombre: &str, imagen: &Imagen) -> String {
    format!("word/media/{nombre}.{}", imagen.extension)
}

fn relacion(id: &str, tipo: &str, destino: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{TIPO_RELACION}/{tipo}" Target="{destino}"/>"#)
}

fn relaciones_xml(contenido: &str) -> String {
    format!(
        r#"{DECLARACION}<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{contenido}</Relationships>"#
    )
}

const ALTO_LOGO_CM: f64 = 0.95;
/// Lejos de la numeración de las imágenes del cuerpo.
const ID_LOGO: usize = 9000;

fn encabezado(p: &Pagina, marca: &str) -> String {
    use super::elementos::Borde;
    let mut parrafo = Parrafo::nuevo()
        .borde(Borde::nuevo("bottom", 4, estilo::LINEA).a_puntos(4))
        .tabulacion_derecha(p.ancho_texto_cm);
    if let Some(logo) = &p.logo {
        parrafo = parrafo.imagen(
            "rIdLogo",
            ID_LOGO,
            logo.ancho_para(ALTO_LOGO_CM),
            ALTO_LOGO_CM,
            "Logotipo",
        );
    }
    let xml = parrafo
        .tabulador()
        .trazo(Trazo::nuevo(
            &p.encabezado_fuerte,
            estilo::INTERFAZ_FUERTE,
            8.5,
            estilo::ACENTO,
        ))
        .trazo(Trazo::nuevo(
            &p.encabezado,
            estilo::INTERFAZ,
            8.0,
            estilo::GRIS,
        ))
        .crudo(marca)
        .xml();
    format!("{DECLARACION}<w:hdr {ESPACIOS}>{xml}</w:hdr>")
}

fn pie(p: &Pagina) -> String {
    use super::elementos::Borde;
    let gris = |t| Trazo::nuevo(t, estilo::INTERFAZ, 8.0, estilo::GRIS);
    let xml = Parrafo::nuevo()
        .borde(Borde::nuevo("top", 4, estilo::LINEA).a_puntos(4))
        .tabulacion_derecha(p.ancho_texto_cm)
        .trazo(gris(&p.pie))
        .tabulador()
        .trazo(gris("Página "))
        .campo("PAGE", &gris("1"))
        .trazo(gris(" de "))
        .campo("NUMPAGES", &gris("1"))
        .xml();
    format!("{DECLARACION}<w:ftr {ESPACIOS}>{xml}</w:ftr>")
}
