//! Partes fijas del paquete: estilos, viñetas y marca de agua.

use super::{escapar, estilo, twips_de_pt};

const TIPOS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Default Extension="png" ContentType="image/png"/><Default Extension="jpeg" ContentType="image/jpeg"/><Override PartName="/word/document.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml"/><Override PartName="/word/styles.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.styles+xml"/><Override PartName="/word/numbering.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.numbering+xml"/><Override PartName="/word/settings.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.settings+xml"/><Override PartName="/word/header1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/header2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.header+xml"/><Override PartName="/word/footer1.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/><Override PartName="/word/footer2.xml" ContentType="application/vnd.openxmlformats-officedocument.wordprocessingml.footer+xml"/>"#;

/// Tipo de cada parte del paquete, con las gráficas que lleve.
pub fn tipos(graficas: usize) -> String {
    let propios: String = (1..=graficas)
        .map(|n| {
            format!(
                r#"<Override PartName="/word/charts/chart{n}.xml" ContentType="application/vnd.openxmlformats-officedocument.drawingml.chart+xml"/>"#
            )
        })
        .collect();
    let libro = if graficas > 0 {
        r#"<Default Extension="xlsx" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"/>"#
    } else {
        ""
    };
    format!("{TIPOS}{libro}{propios}</Types>")
}

pub const RELACIONES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="word/document.xml"/></Relationships>"#;

pub const AJUSTES: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:defaultTabStop w:val="720"/><w:characterSpacingControl w:val="doNotCompress"/><w:compat><w:compatSetting w:name="compatibilityMode" w:uri="http://schemas.microsoft.com/office/word" w:val="15"/></w:compat></w:settings>"#;

pub const VINETAS: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:numbering xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:abstractNum w:abstractNumId="0"><w:multiLevelType w:val="hybridMultilevel"/><w:lvl w:ilvl="0"><w:start w:val="1"/><w:numFmt w:val="bullet"/><w:lvlText w:val="•"/><w:lvlJc w:val="left"/><w:pPr><w:ind w:left="360" w:hanging="360"/></w:pPr></w:lvl></w:abstractNum><w:num w:numId="1"><w:abstractNumId w:val="0"/></w:num></w:numbering>"#;

struct Titulo {
    nivel: u8,
    puntos: f64,
    antes: f64,
    despues: f64,
    color: &'static str,
}

const TITULOS: [Titulo; 3] = [
    Titulo {
        nivel: 1,
        puntos: 19.0,
        antes: 0.0,
        despues: 14.0,
        color: estilo::ACENTO,
    },
    Titulo {
        nivel: 2,
        puntos: 13.0,
        antes: 16.0,
        despues: 6.0,
        color: estilo::ACENTO,
    },
    Titulo {
        nivel: 3,
        puntos: 10.5,
        antes: 10.0,
        despues: 4.0,
        color: estilo::TINTA,
    },
];

pub fn estilos() -> String {
    let c = estilo::CUERPO;
    let titulos: String = TITULOS.iter().map(titulo).collect();
    let indice: String = [(1, 0), (2, 220)]
        .iter()
        .map(|(n, sangria)| {
            format!(
                r#"<w:style w:type="paragraph" w:styleId="TOC{n}"><w:name w:val="toc {n}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="39"/><w:pPr><w:tabs><w:tab w:val="right" w:leader="dot" w:pos="9751"/></w:tabs><w:spacing w:after="100"/><w:ind w:left="{sangria}"/></w:pPr></w:style>"#
            )
        })
        .collect();
    format!(
        r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<w:styles xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:docDefaults><w:rPrDefault><w:rPr><w:rFonts w:ascii="{c}" w:hAnsi="{c}" w:eastAsia="{c}" w:cs="{c}"/><w:sz w:val="22"/><w:szCs w:val="22"/><w:lang w:val="es-DO"/></w:rPr></w:rPrDefault><w:pPrDefault/></w:docDefaults><w:style w:type="paragraph" w:default="1" w:styleId="Normal"><w:name w:val="Normal"/><w:qFormat/></w:style>{titulos}<w:style w:type="paragraph" w:styleId="ListBullet"><w:name w:val="List Bullet"/><w:basedOn w:val="Normal"/><w:pPr><w:numPr><w:numId w:val="1"/></w:numPr></w:pPr></w:style>{indice}</w:styles>"#
    )
}

fn titulo(t: &Titulo) -> String {
    let (n, f) = (t.nivel, estilo::INTERFAZ_FUERTE);
    let borde = if n == 1 {
        format!(
            r#"<w:pBdr><w:bottom w:val="single" w:sz="8" w:space="6" w:color="{}"/></w:pBdr>"#,
            estilo::ACENTO
        )
    } else {
        String::new()
    };
    format!(
        r#"<w:style w:type="paragraph" w:styleId="Heading{n}"><w:name w:val="heading {n}"/><w:basedOn w:val="Normal"/><w:next w:val="Normal"/><w:uiPriority w:val="9"/><w:qFormat/><w:pPr><w:keepNext/><w:keepLines/>{borde}<w:spacing w:before="{}" w:after="{}"/><w:outlineLvl w:val="{}"/></w:pPr><w:rPr><w:rFonts w:ascii="{f}" w:hAnsi="{f}" w:eastAsia="{f}" w:cs="{f}"/><w:color w:val="{}"/><w:sz w:val="{}"/></w:rPr></w:style>"#,
        twips_de_pt(t.antes),
        twips_de_pt(t.despues),
        n - 1,
        t.color,
        (t.puntos * 2.0) as i64
    )
}

/// Marca de agua de texto en diagonal, igual a la de Diseño > Marca de agua de Word.
pub fn marca_de_agua(texto: &str, n: u8) -> String {
    format!(
        r##"<w:r><w:rPr><w:noProof/></w:rPr><w:pict><v:shapetype id="_x0000_t136" coordsize="21600,21600" o:spt="136" adj="10800" path="m@7,l@8,m@5,21600l@6,21600e"><v:formulas><v:f eqn="sum #0 0 10800"/><v:f eqn="prod #0 2 1"/><v:f eqn="sum 21600 0 @1"/><v:f eqn="sum 0 0 @2"/><v:f eqn="sum 21600 0 @3"/><v:f eqn="if @0 @3 0"/><v:f eqn="if @0 21600 @1"/><v:f eqn="if @0 0 @2"/><v:f eqn="if @0 @4 21600"/><v:f eqn="mid @5 @6"/><v:f eqn="mid @8 @5"/><v:f eqn="mid @7 @8"/><v:f eqn="mid @6 @7"/><v:f eqn="sum @6 0 @5"/></v:formulas><v:path textpathok="t" o:connecttype="custom" o:connectlocs="@9,0;@10,10800;@11,21600;@12,10800" o:connectangles="270,180,90,0"/><v:textpath on="t" fitshape="t"/><o:lock v:ext="edit" text="t" shapetype="t"/></v:shapetype><v:shape id="PowerPlusWaterMarkObject{n}" o:spid="_x0000_s20{n}" type="#_x0000_t136" style="position:absolute;margin-left:0;margin-top:0;width:430pt;height:120pt;rotation:315;z-index:-251656192;mso-position-horizontal:center;mso-position-horizontal-relative:margin;mso-position-vertical:center;mso-position-vertical-relative:margin" o:allowincell="f" fillcolor="#c9d3d6" stroked="f"><v:fill opacity=".45"/><v:textpath style="font-family:&quot;Segoe UI Semibold&quot;;font-size:1pt" string="{}"/></v:shape></w:pict></w:r>"##,
        escapar(texto)
    )
}
