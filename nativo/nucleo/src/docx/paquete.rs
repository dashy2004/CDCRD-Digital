//! Reúne el cuerpo, los encabezados, las imágenes y las gráficas en el archivo `.docx`.

use std::io::{Cursor, Write};

use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipWriter};

use super::elementos::{Parrafo, Tabla, Trazo};
use super::grafico::Grafico;
use super::remisiones::{
    con_numeros, texto_de, tiene_sobrantes, ABRE_REMISION, CIERRA_REMISION, LARGO_DE_UNA_CITA,
};
use super::{escapar, estilo, partes, twips_de_cm};
use crate::imagenes::Imagen;
use crate::{ErrorNucleo, Resultado};

const ESPACIOS: &str = r#"xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:wp="http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing" xmlns:v="urn:schemas-microsoft-com:vml" xmlns:o="urn:schemas-microsoft-com:office:office""#;
pub(super) const DECLARACION: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#;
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
    graficos: Vec<Grafico>,
    titulos: Vec<(u8, String)>,
    posicion_indice: Option<usize>,
    /// Listas de rótulos pedidas: dónde van, su letra y el título que las encabeza.
    listas: Vec<(usize, char, String)>,
    /// Rótulos anotados, con la letra de su lista.
    rotulos: Vec<(char, String)>,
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

    /// Reserva el sitio de la lista de los rótulos anotados con esa letra. `titulo` es el XML
    /// del párrafo que la encabeza; si al final no hay ninguno, no se escribe nada.
    pub fn lista_de_rotulos(&mut self, lista: char, titulo: &Parrafo) {
        self.listas.push((self.cuerpo.len(), lista, titulo.xml()));
    }

    /// Anota un rótulo para la lista de su letra.
    pub fn anotar_rotulo(&mut self, lista: char, texto: &str) {
        self.rotulos.push((lista, texto.to_owned()));
    }

    /// Cambia cada remisión por lo que diga `numero`. Falla si alguna no tiene destino.
    pub fn resolver(&mut self, numero: impl Fn(&str) -> Option<String>) -> Resultado<()> {
        let mut nuevo = String::with_capacity(self.cuerpo.len());
        let mut resto = self.cuerpo.as_str();
        // Cuánto se ha corrido el texto hasta cada punto del cuerpo original.
        let mut corrimientos: Vec<(usize, isize)> = Vec::new();
        let (mut leido, mut corrido) = (0_usize, 0_isize);
        while let Some(abre) = resto.find(ABRE_REMISION) {
            let dentro = &resto[abre + ABRE_REMISION.len_utf8()..];
            let Some(largo) = dentro.find(CIERRA_REMISION) else {
                break;
            };
            let clave = &dentro[..largo];
            let texto = numero(clave).ok_or_else(|| {
                ErrorNucleo::Entrada(format!("la remisión [[{clave}]] no tiene destino"))
            })?;
            let ocupaba = ABRE_REMISION.len_utf8() + largo + CIERRA_REMISION.len_utf8();
            nuevo.push_str(&resto[..abre]);
            nuevo.push_str(&escapar(&texto));
            leido += abre + ocupaba;
            corrido += escapar(&texto).len() as isize - ocupaba as isize;
            corrimientos.push((leido, corrido));
            resto = &resto[abre + ocupaba..];
        }
        nuevo.push_str(resto);
        let mover = |posicion: usize| {
            let antes = corrimientos
                .iter()
                .rev()
                .find(|(hasta, _)| *hasta <= posicion);
            posicion.saturating_add_signed(antes.map_or(0, |c| c.1))
        };
        self.posicion_indice = self.posicion_indice.map(mover);
        for lista in &mut self.listas {
            lista.0 = mover(lista.0);
        }
        self.cuerpo = nuevo;
        // Los títulos y los rótulos se vuelven a escribir en el índice y en las listas.
        let titulos = self.titulos.iter_mut().map(|t| &mut t.1);
        for texto in titulos.chain(self.rotulos.iter_mut().map(|r| &mut r.1)) {
            *texto = con_numeros(texto, &numero)?;
        }
        Ok(())
    }

    /// Los párrafos donde quedó sin cambiar una marca `{{…}}`, una cita `[[…]]` o una remisión,
    /// cada uno con el capítulo en que está. En un documento bien generado no hay ninguno.
    pub fn sin_cambiar(&self) -> Vec<String> {
        let mut hallados: Vec<String> = Vec::new();
        let mut capitulo = String::new();
        for parrafo in self.cuerpo.split("<w:p>").skip(1) {
            let texto = texto_de(parrafo.split("</w:p>").next().unwrap_or(parrafo));
            if parrafo.contains(r#"<w:pStyle w:val="Heading1"/>"#) {
                capitulo.clone_from(&texto);
            }
            if !tiene_sobrantes(&texto) {
                continue;
            }
            let donde = match capitulo.as_str() {
                "" => "antes del primer capítulo".to_owned(),
                c => format!("en «{c}»"),
            };
            let recortado: String = texto.chars().take(LARGO_DE_UNA_CITA).collect();
            let aviso = format!("{donde}: «{recortado}»");
            if !hallados.contains(&aviso) {
                hallados.push(aviso);
            }
        }
        hallados
    }

    /// Registra una imagen y devuelve su relación y su número.
    pub fn registrar(&mut self, imagen: Imagen) -> (String, usize) {
        self.imagenes.push(imagen);
        let n = self.imagenes.len();
        (format!("rIdImg{n}"), n)
    }

    /// Registra una gráfica y devuelve su relación y su número.
    pub fn registrar_grafico(&mut self, grafico: Grafico) -> (String, usize) {
        self.graficos.push(grafico);
        let n = self.graficos.len();
        (format!("rIdGraf{n}"), PRIMER_ID_DE_GRAFICA + n)
    }

    /// Bytes del `.docx`. Las mismas entradas dan los mismos bytes.
    pub fn empaquetar(&self, pagina: &Pagina) -> Resultado<Vec<u8>> {
        comprimir(self.partes(pagina)?)
    }

    fn partes(&self, pagina: &Pagina) -> Resultado<Vec<(String, Vec<u8>)>> {
        let vacio = |etiqueta: &str, contenido: &str| {
            format!("{DECLARACION}<w:{etiqueta} {ESPACIOS}><w:p>{contenido}</w:p></w:{etiqueta}>")
        };
        let marca = |n: u8| match pagina.marca_de_agua.trim() {
            "" => String::new(),
            texto => partes::marca_de_agua(texto, n),
        };
        let mut partes: Vec<(String, Vec<u8>)> = [
            ("[Content_Types].xml", partes::tipos(self.graficos.len())),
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
        for (i, grafico) in self.graficos.iter().enumerate() {
            partes.extend(partes_de_grafica(i + 1, grafico)?);
        }
        if let Some(logo) = &pagina.logo {
            let ruta = ruta_imagen("logo", logo);
            let destino = ruta.trim_start_matches("word/").to_owned();
            let rel = relaciones_xml(&relacion("rIdLogo", "image", &destino));
            partes.push((ruta, logo.datos.clone()));
            partes.push(("word/_rels/header1.xml.rels".to_owned(), rel.into_bytes()));
        }
        Ok(partes)
    }

    /// El cuerpo con el índice y las listas de rótulos en los sitios reservados.
    fn cuerpo_con_indices(&self) -> String {
        let indice = self.posicion_indice.map(|p| (p, self.indice_xml()));
        let listas = self.listas.iter().map(|(p, letra, titulo)| {
            let entradas: Vec<(u8, &str)> = self
                .rotulos
                .iter()
                .filter(|r| r.0 == *letra)
                .map(|r| (1, r.1.as_str()))
                .collect();
            let xml = if entradas.is_empty() {
                String::new()
            } else {
                titulo.clone() + &campo_de_indice(&format!(r"TOC \h \z \f {letra}"), &entradas)
            };
            (*p, xml)
        });
        let mut insertos: Vec<(usize, String)> = indice.into_iter().chain(listas).collect();
        // Estable: en un mismo sitio, el índice va antes que las listas.
        insertos.sort_by_key(|i| i.0);
        let (mut cuerpo, mut escrito) = (String::with_capacity(self.cuerpo.len()), 0);
        for (posicion, xml) in insertos {
            cuerpo.push_str(&self.cuerpo[escrito..posicion]);
            cuerpo.push_str(&xml);
            escrito = posicion;
        }
        cuerpo + &self.cuerpo[escrito..]
    }

    fn documento(&self) -> String {
        let cuerpo = self.cuerpo_con_indices();
        let c = twips_de_cm;
        format!(
            r#"{DECLARACION}<w:document {ESPACIOS}><w:body>{cuerpo}<w:sectPr><w:headerReference w:type="default" r:id="rIdEnc"/><w:headerReference w:type="first" r:id="rIdEncPortada"/><w:footerReference w:type="default" r:id="rIdPie"/><w:footerReference w:type="first" r:id="rIdPiePortada"/><w:pgSz w:w="{}" w:h="{}"/><w:pgMar w:top="{}" w:right="{}" w:bottom="{}" w:left="{}" w:header="{}" w:footer="{}" w:gutter="0"/><w:titlePg/></w:sectPr></w:body></w:document>"#,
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
        let titulos = self.titulos.iter().filter(|(n, _)| *n <= 2);
        let entradas: Vec<(u8, &str)> = titulos.map(|(n, t)| (*n, t.as_str())).collect();
        campo_de_indice(r#"TOC \o "1-2" \h \z \u"#, &entradas)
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
        for n in 1..=self.graficos.len() {
            let destino = format!("charts/chart{n}.xml");
            r.push_str(&relacion(&format!("rIdGraf{n}"), "chart", &destino));
        }
        relaciones_xml(&r)
    }
}

/// Un campo de índice con sus entradas ya escritas: nivel y texto de cada una. Word añade las
/// páginas al actualizarlo.
fn campo_de_indice(instruccion: &str, entradas: &[(u8, &str)]) -> String {
    let abre = format!(
        r#"<w:r><w:fldChar w:fldCharType="begin" w:dirty="true"/></w:r><w:r><w:instrText xml:space="preserve">{instruccion}</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r>"#
    );
    let mut xml = String::new();
    for (i, (nivel, texto)) in entradas.iter().enumerate() {
        let inicio = if i == 0 { abre.as_str() } else { "" };
        xml.push_str(&format!(
            r#"<w:p><w:pPr><w:pStyle w:val="TOC{nivel}"/></w:pPr>{inicio}<w:r><w:t xml:space="preserve">{}</w:t></w:r></w:p>"#,
            escapar(texto)
        ));
    }
    let inicio = if entradas.is_empty() {
        abre.as_str()
    } else {
        ""
    };
    xml + &format!(r#"<w:p>{inicio}<w:r><w:fldChar w:fldCharType="end"/></w:r></w:p>"#)
}

/// Lejos de la numeración de las imágenes: Word no admite dos dibujos con el mismo número.
const PRIMER_ID_DE_GRAFICA: usize = 5000;

/// La gráfica `n`, su libro y la relación que los une.
fn partes_de_grafica(n: usize, grafico: &Grafico) -> Resultado<[(String, Vec<u8>); 3]> {
    let libro = format!("embeddings/libro{n}.xlsx");
    let rel = relaciones_xml(&relacion("rId1", "package", &format!("../{libro}")));
    Ok([
        (
            format!("word/charts/chart{n}.xml"),
            grafico.xml().into_bytes(),
        ),
        (
            format!("word/charts/_rels/chart{n}.xml.rels"),
            rel.into_bytes(),
        ),
        (format!("word/{libro}"), grafico.libro()?),
    ])
}

/// Un paquete zip con las partes dadas, en su orden.
pub(super) fn comprimir(partes: impl IntoIterator<Item = (String, Vec<u8>)>) -> Resultado<Vec<u8>> {
    let fallo = |e: &dyn std::fmt::Display| {
        ErrorNucleo::Entrada(format!("no se pudo armar el documento: {e}"))
    };
    let opciones = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
    let mut zip = ZipWriter::new(Cursor::new(Vec::new()));
    for (nombre, contenido) in partes {
        zip.start_file(nombre, opciones).map_err(|e| fallo(&e))?;
        zip.write_all(&contenido).map_err(|e| fallo(&e))?;
    }
    Ok(zip.finish().map_err(|e| fallo(&e))?.into_inner())
}

fn ruta_imagen(nombre: &str, imagen: &Imagen) -> String {
    format!("word/media/{nombre}.{}", imagen.extension)
}

fn relacion(id: &str, tipo: &str, destino: &str) -> String {
    format!(r#"<Relationship Id="{id}" Type="{TIPO_RELACION}/{tipo}" Target="{destino}"/>"#)
}

pub(super) fn relaciones_xml(contenido: &str) -> String {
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
