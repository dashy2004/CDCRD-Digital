//! Piezas del documento. Cada una sabe escribirse en el orden que exige el esquema de Word.

use std::fmt::Write;

use super::{emu_de_cm, escapar, estilo, twips_de_cm, twips_de_pt};

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Alineacion {
    Izquierda,
    Centro,
    Derecha,
    Justificado,
}

impl Alineacion {
    fn valor(self) -> &'static str {
        match self {
            Self::Izquierda => "left",
            Self::Centro => "center",
            Self::Derecha => "right",
            Self::Justificado => "both",
        }
    }
}

/// Texto con una sola apariencia.
#[derive(Debug, Clone)]
pub struct Trazo<'a> {
    texto: &'a str,
    fuente: &'a str,
    puntos: f64,
    color: &'a str,
    cursiva: bool,
    negrita: bool,
    subindice: bool,
}

impl<'a> Trazo<'a> {
    pub fn nuevo(texto: &'a str, fuente: &'a str, puntos: f64, color: &'a str) -> Self {
        Self {
            texto,
            fuente,
            puntos,
            color,
            cursiva: false,
            negrita: false,
            subindice: false,
        }
    }

    /// Más pequeño y por debajo del renglón, como el subíndice de un símbolo.
    pub fn subindice(mut self) -> Self {
        self.subindice = true;
        self
    }

    pub fn cursiva(mut self) -> Self {
        self.cursiva = true;
        self
    }

    pub fn negrita(mut self) -> Self {
        self.negrita = true;
        self
    }

    fn propiedades(&self) -> String {
        let f = escapar(self.fuente);
        let b = if self.negrita { "<w:b/>" } else { "" };
        let i = if self.cursiva { "<w:i/>" } else { "" };
        let abajo = if self.subindice {
            r#"<w:vertAlign w:val="subscript"/>"#
        } else {
            ""
        };
        format!(
            r#"<w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/>{b}{i}<w:color w:val="{}"/><w:sz w:val="{}"/>{abajo}</w:rPr>"#,
            self.color,
            (self.puntos * 2.0).round() as i64
        )
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Borde {
    pub lado: &'static str,
    pub grosor: u8,
    pub espacio: u8,
    pub color: &'static str,
    pub trazo: &'static str,
}

impl Borde {
    pub fn nuevo(lado: &'static str, grosor: u8, color: &'static str) -> Self {
        Self {
            lado,
            grosor,
            espacio: 0,
            color,
            trazo: "single",
        }
    }

    pub fn a_puntos(mut self, espacio: u8) -> Self {
        self.espacio = espacio;
        self
    }

    pub fn discontinuo(mut self) -> Self {
        self.trazo = "dashed";
        self
    }

    fn xml(&self) -> String {
        format!(
            r#"<w:{} w:val="{}" w:sz="{}" w:space="{}" w:color="{}"/>"#,
            self.lado, self.trazo, self.grosor, self.espacio, self.color
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct Parrafo {
    estilo: Option<&'static str>,
    alineacion: Option<Alineacion>,
    antes: f64,
    despues: f64,
    interlineado: Option<(i64, &'static str)>,
    con_siguiente: bool,
    pagina_nueva: bool,
    borde: Option<Borde>,
    fondo: Option<&'static str>,
    tabulacion_cm: Option<f64>,
    contenido: String,
}

impl Parrafo {
    pub fn nuevo() -> Self {
        Self::default()
    }

    /// Párrafo de un estilo del documento, con el espaciado que define el estilo.
    pub fn con_estilo(estilo: &'static str) -> Self {
        Self {
            estilo: Some(estilo),
            ..Self::default()
        }
    }

    pub fn alinear(mut self, a: Alineacion) -> Self {
        self.alineacion = Some(a);
        self
    }

    pub fn espaciar(mut self, antes: f64, despues: f64) -> Self {
        self.antes = antes;
        self.despues = despues;
        self
    }

    pub fn interlineado(mut self, veces: f64) -> Self {
        self.interlineado = Some(((veces * 240.0).round() as i64, "auto"));
        self
    }

    pub fn alto_exacto(mut self, puntos: f64) -> Self {
        self.interlineado = Some((twips_de_pt(puntos), "exact"));
        self
    }

    pub fn con_siguiente(mut self, si: bool) -> Self {
        self.con_siguiente = si;
        self
    }

    pub fn en_pagina_nueva(mut self) -> Self {
        self.pagina_nueva = true;
        self
    }

    pub fn borde(mut self, b: Borde) -> Self {
        self.borde = Some(b);
        self
    }

    /// Color de fondo de todo el párrafo.
    pub fn fondo(mut self, color: &'static str) -> Self {
        self.fondo = Some(color);
        self
    }

    pub fn tabulacion_derecha(mut self, cm: f64) -> Self {
        self.tabulacion_cm = Some(cm);
        self
    }

    /// Entrada, que no se ve, para el índice de la lista `lista` (campo TC de Word).
    pub fn entrada_de_lista(mut self, lista: char, texto: &str) -> Self {
        let texto = texto.replace('\\', "\\\\").replace('"', "\\\"");
        let _ = write!(
            self.contenido,
            r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText xml:space="preserve"> TC "{}" \f {lista} \l 1 </w:instrText></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            escapar(&texto)
        );
        self
    }

    pub fn trazo(mut self, t: Trazo<'_>) -> Self {
        let _ = write!(
            self.contenido,
            r#"<w:r>{}<w:t xml:space="preserve">{}</w:t></w:r>"#,
            t.propiedades(),
            escapar(t.texto)
        );
        self
    }

    /// Texto con la apariencia del estilo del párrafo.
    pub fn texto(mut self, s: &str) -> Self {
        let _ = write!(
            self.contenido,
            r#"<w:r><w:t xml:space="preserve">{}</w:t></w:r>"#,
            escapar(s)
        );
        self
    }

    pub fn tabulador(self) -> Self {
        self.crudo("<w:r><w:tab/></w:r>")
    }

    pub fn salto_de_linea(self) -> Self {
        self.crudo("<w:r><w:br/></w:r>")
    }

    pub fn salto_de_pagina(self) -> Self {
        self.crudo(r#"<w:r><w:br w:type="page"/></w:r>"#)
    }

    /// Campo que Word calcula, como PAGE o NUMPAGES.
    pub fn campo(mut self, instruccion: &str, t: &Trazo<'_>) -> Self {
        let p = t.propiedades();
        let _ = write!(
            self.contenido,
            r#"<w:r>{p}<w:fldChar w:fldCharType="begin"/></w:r><w:r>{p}<w:instrText xml:space="preserve">{}</w:instrText></w:r><w:r>{p}<w:fldChar w:fldCharType="separate"/></w:r><w:r>{p}<w:t>{}</w:t></w:r><w:r>{p}<w:fldChar w:fldCharType="end"/></w:r>"#,
            escapar(instruccion),
            escapar(t.texto)
        );
        self
    }

    /// Imagen ya registrada en el documento. `descripcion` es su texto alternativo.
    pub fn imagen(
        mut self,
        relacion: &str,
        id: usize,
        ancho_cm: f64,
        alto_cm: f64,
        descripcion: &str,
    ) -> Self {
        let (cx, cy, d) = (
            emu_de_cm(ancho_cm),
            emu_de_cm(alto_cm),
            escapar(descripcion),
        );
        let _ = write!(
            self.contenido,
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{id}" name="Imagen {id}" descr="{d}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:pic xmlns:pic="http://schemas.openxmlformats.org/drawingml/2006/picture"><pic:nvPicPr><pic:cNvPr id="{id}" name="Imagen {id}"/><pic:cNvPicPr/></pic:nvPicPr><pic:blipFill><a:blip r:embed="{relacion}"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill><pic:spPr><a:xfrm><a:off x="0" y="0"/><a:ext cx="{cx}" cy="{cy}"/></a:xfrm><a:prstGeom prst="rect"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        );
        self
    }

    /// Gráfica ya registrada en el documento. `descripcion` es su texto alternativo.
    pub fn grafico(
        mut self,
        relacion: &str,
        id: usize,
        ancho_cm: f64,
        alto_cm: f64,
        descripcion: &str,
    ) -> Self {
        let (cx, cy, d) = (
            emu_de_cm(ancho_cm),
            emu_de_cm(alto_cm),
            escapar(descripcion),
        );
        let _ = write!(
            self.contenido,
            r#"<w:r><w:drawing><wp:inline distT="0" distB="0" distL="0" distR="0"><wp:extent cx="{cx}" cy="{cy}"/><wp:docPr id="{id}" name="Gráfica {id}" descr="{d}"/><a:graphic xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><a:graphicData uri="http://schemas.openxmlformats.org/drawingml/2006/chart"><c:chart xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" r:id="{relacion}"/></a:graphicData></a:graphic></wp:inline></w:drawing></w:r>"#
        );
        self
    }

    pub(super) fn crudo(mut self, xml: &str) -> Self {
        self.contenido.push_str(xml);
        self
    }

    pub fn xml(&self) -> String {
        let mut p = String::new();
        if let Some(e) = self.estilo {
            let _ = write!(p, r#"<w:pStyle w:val="{e}"/>"#);
        }
        if self.con_siguiente {
            p.push_str("<w:keepNext/>");
        }
        if self.pagina_nueva {
            p.push_str("<w:pageBreakBefore/>");
        }
        if let Some(b) = &self.borde {
            let _ = write!(p, "<w:pBdr>{}</w:pBdr>", b.xml());
        }
        if let Some(f) = self.fondo {
            let _ = write!(p, r#"<w:shd w:val="clear" w:color="auto" w:fill="{f}"/>"#);
        }
        if let Some(cm) = self.tabulacion_cm {
            let _ = write!(
                p,
                r#"<w:tabs><w:tab w:val="right" w:pos="{}"/></w:tabs>"#,
                twips_de_cm(cm)
            );
        }
        self.escribir_espaciado(&mut p);
        if let Some(a) = self.alineacion {
            let _ = write!(p, r#"<w:jc w:val="{}"/>"#, a.valor());
        }
        format!("<w:p><w:pPr>{p}</w:pPr>{}</w:p>", self.contenido)
    }

    fn escribir_espaciado(&self, p: &mut String) {
        if self.estilo.is_some() && self.interlineado.is_none() {
            return; // manda el estilo
        }
        let (linea, regla) = self.interlineado.unwrap_or((240, "auto"));
        let _ = write!(
            p,
            r#"<w:spacing w:before="{}" w:after="{}" w:line="{linea}" w:lineRule="{regla}"/>"#,
            twips_de_pt(self.antes),
            twips_de_pt(self.despues)
        );
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Vertical {
    Centro,
    Abajo,
}

#[derive(Debug, Clone)]
pub struct Celda {
    parrafo: Parrafo,
    ancho_cm: f64,
    fondo: Option<&'static str>,
    bordes: Vec<Borde>,
    vertical: Vertical,
}

impl Celda {
    pub fn nueva(parrafo: Parrafo, ancho_cm: f64) -> Self {
        Self {
            parrafo,
            ancho_cm,
            fondo: None,
            bordes: Vec::new(),
            vertical: Vertical::Centro,
        }
    }

    /// Celda de una sola línea de texto.
    pub fn de_texto(texto: &str, puntos: f64, alineacion: Alineacion, ancho_cm: f64) -> Self {
        let t = Trazo::nuevo(texto, estilo::INTERFAZ, puntos, estilo::TINTA);
        Self::nueva(Parrafo::nuevo().alinear(alineacion).trazo(t), ancho_cm)
    }

    pub fn fondo(mut self, color: &'static str) -> Self {
        self.fondo = Some(color);
        self
    }

    /// Los bordes se dan en el orden arriba, izquierda, abajo, derecha.
    pub fn bordes(mut self, bordes: Vec<Borde>) -> Self {
        self.bordes = bordes;
        self
    }

    pub fn vertical(mut self, v: Vertical) -> Self {
        self.vertical = v;
        self
    }

    fn xml(&self, con_siguiente: bool) -> String {
        let mut p = format!(
            r#"<w:tcW w:w="{}" w:type="dxa"/>"#,
            twips_de_cm(self.ancho_cm)
        );
        if !self.bordes.is_empty() {
            let bordes: String = self.bordes.iter().map(Borde::xml).collect();
            let _ = write!(p, "<w:tcBorders>{bordes}</w:tcBorders>");
        }
        if let Some(f) = self.fondo {
            let _ = write!(p, r#"<w:shd w:val="clear" w:color="auto" w:fill="{f}"/>"#);
        }
        let v = match self.vertical {
            Vertical::Centro => "center",
            Vertical::Abajo => "bottom",
        };
        let parrafo = self.parrafo.clone();
        let mantener = con_siguiente || parrafo.con_siguiente;
        format!(
            r#"<w:tc><w:tcPr>{p}<w:vAlign w:val="{v}"/></w:tcPr>{}</w:tc>"#,
            parrafo.con_siguiente(mantener).xml()
        )
    }
}

#[derive(Debug, Clone, Default)]
pub struct Fila {
    celdas: Vec<Celda>,
    encabezado: bool,
    alto_cm: Option<f64>,
}

impl Fila {
    pub fn nueva(celdas: Vec<Celda>) -> Self {
        Self {
            celdas,
            ..Self::default()
        }
    }

    /// El mismo color de fondo en todas las celdas.
    pub fn fondo(mut self, color: &'static str) -> Self {
        for c in &mut self.celdas {
            c.fondo = Some(color);
        }
        self
    }

    /// Se repite al comienzo de cada página.
    pub fn encabezado(mut self) -> Self {
        self.encabezado = true;
        self
    }

    pub fn alto(mut self, cm: f64) -> Self {
        self.alto_cm = Some(cm);
        self
    }

    fn xml(&self, con_siguiente: bool) -> String {
        let mut p = String::from("<w:cantSplit/>");
        if let Some(cm) = self.alto_cm {
            let _ = write!(
                p,
                r#"<w:trHeight w:val="{}" w:hRule="exact"/>"#,
                twips_de_cm(cm)
            );
        }
        if self.encabezado {
            p.push_str("<w:tblHeader/>");
        }
        let celdas: String = self.celdas.iter().map(|c| c.xml(con_siguiente)).collect();
        format!("<w:tr><w:trPr>{p}</w:trPr>{celdas}</w:tr>")
    }
}

#[cfg(test)]
mod pruebas;

/// Hasta esta cantidad de filas la tabla se mantiene entera en una página.
const FILAS_JUNTAS: usize = 14;

#[derive(Debug, Clone)]
pub struct Tabla {
    filas: Vec<Fila>,
    con_lineas: bool,
    margenes: (u16, u16),
    entera: bool,
    partible: bool,
}

/// Filas que una tabla partible mantiene juntas al comienzo: el encabezado y la primera.
const FILAS_DE_ARRANQUE: usize = 2;

impl Tabla {
    pub fn nueva(filas: Vec<Fila>) -> Self {
        Self {
            filas,
            con_lineas: true,
            margenes: (45, 70),
            entera: false,
            partible: false,
        }
    }

    /// La tabla puede partirse entre páginas aunque sea corta. Van juntos el encabezado y las
    /// dos primeras filas, para que el encabezado no quede solo al pie de una página, y las dos
    /// últimas, para que no pase una sola a la siguiente.
    pub fn partible(mut self) -> Self {
        self.partible = true;
        self
    }

    pub fn sin_lineas(mut self) -> Self {
        self.con_lineas = false;
        self
    }

    /// Márgenes de celda en veinteavos de punto: arriba y abajo, izquierda y derecha.
    pub fn margenes(mut self, vertical: u16, horizontal: u16) -> Self {
        self.margenes = (vertical, horizontal);
        self
    }

    pub fn entera(mut self) -> Self {
        self.entera = true;
        self
    }

    pub fn xml(&self) -> String {
        let Some(primera) = self.filas.first() else {
            return String::new();
        };
        let anchos: Vec<i64> = primera
            .celdas
            .iter()
            .map(|c| twips_de_cm(c.ancho_cm))
            .collect();
        let rejilla: String = anchos
            .iter()
            .map(|a| format!(r#"<w:gridCol w:w="{a}"/>"#))
            .collect();
        let (v, h) = self.margenes;
        let n = self.filas.len();
        let limite = if self.partible {
            FILAS_DE_ARRANQUE.min(n - 1)
        } else if self.entera || n <= FILAS_JUNTAS {
            n - 1
        } else {
            3
        };
        let filas: String = self
            .filas
            .iter()
            .enumerate()
            .map(|(i, f)| f.xml(i < limite || (self.partible && i + 2 == n)))
            .collect();
        format!(
            r#"<w:tbl><w:tblPr><w:tblW w:w="{}" w:type="dxa"/><w:jc w:val="center"/><w:tblBorders>{}</w:tblBorders><w:tblLayout w:type="fixed"/><w:tblCellMar><w:top w:w="{v}" w:type="dxa"/><w:left w:w="{h}" w:type="dxa"/><w:bottom w:w="{v}" w:type="dxa"/><w:right w:w="{h}" w:type="dxa"/></w:tblCellMar></w:tblPr><w:tblGrid>{rejilla}</w:tblGrid>{filas}</w:tbl>"#,
            anchos.iter().sum::<i64>(),
            self.bordes()
        )
    }

    fn bordes(&self) -> String {
        ["top", "left", "bottom", "right", "insideH", "insideV"]
            .into_iter()
            .map(|lado| match lado {
                "top" | "bottom" if self.con_lineas => Borde::nuevo(lado, 10, estilo::ACENTO).xml(),
                "insideH" if self.con_lineas => Borde::nuevo(lado, 2, estilo::LINEA).xml(),
                _ => format!(r#"<w:{lado} w:val="nil"/>"#),
            })
            .collect()
    }
}
