//! Gráfica nativa de Word: una curva sobre dos ejes, con sus datos dentro del documento.
//!
//! Los valores van en la propia gráfica y en un libro de Excel incrustado, que es el que abre
//! Word con «Editar datos».

use std::fmt::Write;

use super::paquete::{comprimir, relaciones_xml, DECLARACION};
use super::{escapar, estilo};
use crate::Resultado;

const DIBUJO: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const GRAFICA: &str = "http://schemas.openxmlformats.org/drawingml/2006/chart";
const RELACIONES: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const HOJA: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const PAQUETE: &str = "http://schemas.openxmlformats.org/package/2006";
const TIPO_DE_HOJA: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml";
const NOMBRE_DE_HOJA: &str = "Datos";
/// Centésimas de punto.
const LETRA_DE_EJE: u32 = 800;
const LETRA_DE_ESCALA: u32 = 700;
/// Unidades de dibujo: 12 700 por punto.
const GROSOR_DE_CURVA: u32 = 22_860;
const GROSOR_DE_LINEA: u32 = 6_350;
const EJE_X: u32 = 111_111_111;
const EJE_Y: u32 = 222_222_222;

/// Una curva: los puntos se unen con rectas en el orden en que vienen.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Grafico {
    /// Nombre de la curva, que no se dibuja pero sale al editar los datos.
    pub serie: String,
    pub eje_x: String,
    pub eje_y: String,
    pub puntos: Vec<(f64, f64)>,
}

impl Grafico {
    /// La parte `word/charts/chartN.xml`; su libro es la relación `rId1`.
    pub(super) fn xml(&self) -> String {
        let n = self.puntos.len() + 1;
        let columna = |letra: char, valores: &mut dyn Iterator<Item = f64>| {
            let puntos: String = valores
                .enumerate()
                .map(|(i, v)| format!(r#"<c:pt idx="{i}"><c:v>{v}</c:v></c:pt>"#))
                .collect();
            format!(
                r#"<c:numRef><c:f>{NOMBRE_DE_HOJA}!${letra}$2:${letra}${n}</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{}"/>{puntos}</c:numCache></c:numRef>"#,
                self.puntos.len()
            )
        };
        let x = columna('A', &mut self.puntos.iter().map(|p| p.0));
        let y = columna('B', &mut self.puntos.iter().map(|p| p.1));
        let serie = escapar(&self.serie);
        let curva = linea(estilo::ACENTO, GROSOR_DE_CURVA);
        let ejes = [
            eje(EJE_X, EJE_Y, 'b', &self.eje_x, maximo_de_x(&self.puntos)),
            eje(EJE_Y, EJE_X, 'l', &self.eje_y, None),
        ]
        .concat();
        format!(
            r#"{DECLARACION}<c:chartSpace xmlns:c="{GRAFICA}" xmlns:a="{DIBUJO}" xmlns:r="{RELACIONES}"><c:roundedCorners val="0"/><c:chart><c:autoTitleDeleted val="1"/><c:plotArea><c:layout/><c:scatterChart><c:scatterStyle val="lineMarker"/><c:varyColors val="0"/><c:ser><c:idx val="0"/><c:order val="0"/><c:tx><c:strRef><c:f>{NOMBRE_DE_HOJA}!$B$1</c:f><c:strCache><c:ptCount val="1"/><c:pt idx="0"><c:v>{serie}</c:v></c:pt></c:strCache></c:strRef></c:tx><c:spPr>{curva}</c:spPr><c:marker><c:symbol val="none"/></c:marker><c:xVal>{x}</c:xVal><c:yVal>{y}</c:yVal><c:smooth val="0"/></c:ser><c:axId val="{EJE_X}"/><c:axId val="{EJE_Y}"/></c:scatterChart>{ejes}</c:plotArea><c:plotVisOnly val="1"/><c:dispBlanksAs val="gap"/></c:chart><c:spPr><a:noFill/><a:ln><a:noFill/></a:ln></c:spPr><c:externalData r:id="rId1"><c:autoUpdate val="0"/></c:externalData></c:chartSpace>"#
        )
    }

    /// El libro de Excel con los mismos datos.
    pub(super) fn libro(&self) -> Resultado<Vec<u8>> {
        let texto = |referencia: &str, s: &str| {
            format!(
                r#"<c r="{referencia}" t="inlineStr"><is><t>{}</t></is></c>"#,
                escapar(s)
            )
        };
        let mut filas = format!(
            r#"<row r="1">{}{}</row>"#,
            texto("A1", &self.eje_x),
            texto("B1", &self.serie)
        );
        for (i, (x, y)) in self.puntos.iter().enumerate() {
            let r = i + 2;
            let _ = write!(
                filas,
                r#"<row r="{r}"><c r="A{r}"><v>{x}</v></c><c r="B{r}"><v>{y}</v></c></row>"#
            );
        }
        let relacion = |tipo: &str, destino: &str| {
            relaciones_xml(&format!(
                r#"<Relationship Id="rId1" Type="{RELACIONES}/{tipo}" Target="{destino}"/>"#
            ))
        };
        let partes = [
            (
                "[Content_Types].xml",
                format!(
                    r#"{DECLARACION}<Types xmlns="{PAQUETE}/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="{TIPO_DE_HOJA}.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="{TIPO_DE_HOJA}.worksheet+xml"/></Types>"#
                ),
            ),
            ("_rels/.rels", relacion("officeDocument", "xl/workbook.xml")),
            (
                "xl/workbook.xml",
                format!(
                    r#"{DECLARACION}<workbook xmlns="{HOJA}" xmlns:r="{RELACIONES}"><sheets><sheet name="{NOMBRE_DE_HOJA}" sheetId="1" r:id="rId1"/></sheets></workbook>"#
                ),
            ),
            (
                "xl/_rels/workbook.xml.rels",
                relacion("worksheet", "worksheets/sheet1.xml"),
            ),
            (
                "xl/worksheets/sheet1.xml",
                format!(
                    r#"{DECLARACION}<worksheet xmlns="{HOJA}"><sheetData>{filas}</sheetData></worksheet>"#
                ),
            ),
        ];
        comprimir(partes.map(|(n, c)| (n.to_owned(), c.into_bytes())))
    }
}

/// La curva llega al borde derecho; con un solo punto en cero la escala la pone Word.
fn maximo_de_x(puntos: &[(f64, f64)]) -> Option<f64> {
    let mayor = puntos.iter().map(|p| p.0).reduce(f64::max);
    mayor.filter(|m| *m > 0.0)
}

fn linea(color: &str, grosor: u32) -> String {
    format!(
        r#"<a:ln w="{grosor}" cap="rnd"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:round/></a:ln>"#
    )
}

fn letra(etiqueta: &str, puntos: u32, color: &str) -> String {
    let f = estilo::INTERFAZ;
    format!(
        r#"<a:{etiqueta} sz="{puntos}" b="0"><a:solidFill><a:srgbClr val="{color}"/></a:solidFill><a:latin typeface="{f}"/><a:cs typeface="{f}"/></a:{etiqueta}>"#
    )
}

/// Eje de valores desde cero, con su rótulo. `posicion`: `b` abajo, `l` a la izquierda.
fn eje(id: u32, cruza: u32, posicion: char, rotulo: &str, maximo: Option<f64>) -> String {
    let maximo = maximo.map_or_else(String::new, |m| format!(r#"<c:max val="{m}"/>"#));
    let giro = if posicion == 'l' {
        r#" rot="-5400000" vert="horz""#
    } else {
        ""
    };
    let rejilla = linea(estilo::REJILLA, GROSOR_DE_LINEA);
    let recta = linea(estilo::RESERVA, GROSOR_DE_LINEA);
    let del_rotulo = letra("defRPr", LETRA_DE_EJE, estilo::TINTA);
    let del_texto = letra("rPr", LETRA_DE_EJE, estilo::TINTA);
    let de_escala = letra("defRPr", LETRA_DE_ESCALA, estilo::GRIS);
    let rotulo = escapar(rotulo);
    format!(
        r#"<c:valAx><c:axId val="{id}"/><c:scaling><c:orientation val="minMax"/>{maximo}<c:min val="0"/></c:scaling><c:delete val="0"/><c:axPos val="{posicion}"/><c:majorGridlines><c:spPr>{rejilla}</c:spPr></c:majorGridlines><c:title><c:tx><c:rich><a:bodyPr{giro}/><a:p><a:pPr>{del_rotulo}</a:pPr><a:r>{del_texto}<a:t>{rotulo}</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title><c:numFmt formatCode="General" sourceLinked="0"/><c:majorTickMark val="out"/><c:minorTickMark val="none"/><c:tickLblPos val="nextTo"/><c:spPr>{recta}</c:spPr><c:txPr><a:bodyPr/><a:p><a:pPr>{de_escala}</a:pPr><a:endParaRPr/></a:p></c:txPr><c:crossAx val="{cruza}"/><c:crosses val="autoZero"/><c:crossBetween val="midCat"/></c:valAx>"#
    )
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lleva_los_datos_y_los_ejes() {
        let g = Grafico {
            serie: "Sa".into(),
            eje_x: "T (s)".into(),
            eje_y: "Sa <m/s²>".into(),
            puntos: vec![(0.0, 1.5), (0.25, 3.0)],
        };
        let xml = g.xml();
        for x in [
            "<c:f>Datos!$A$2:$A$3</c:f>",
            r#"<c:pt idx="1"><c:v>0.25</c:v></c:pt>"#,
            r#"<c:max val="0.25"/>"#,
            "<a:t>T (s)</a:t>",
            "Sa &lt;m/s²&gt;",
        ] {
            assert!(xml.contains(x), "falta {x}");
        }
        assert!(g.libro().unwrap().starts_with(b"PK"));
    }

    #[test]
    fn sin_un_periodo_mayor_que_cero_no_fija_la_escala() {
        assert_eq!(maximo_de_x(&[(0.0, 1.0)]), None);
        assert_eq!(maximo_de_x(&[]), None);
    }
}
