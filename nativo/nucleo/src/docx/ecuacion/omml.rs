//! Del árbol de la fórmula al XML de las ecuaciones de Word (OMML).

use std::fmt::Write;

use super::sintaxis::Nodo;
use crate::docx::escapar;

const FUENTE: &str = "Cambria Math";

/// Tamaño y color con que se escribe una fórmula.
#[derive(Debug, Clone, Copy)]
pub(super) struct Apariencia<'a> {
    pub puntos: f64,
    pub color: &'a str,
}

impl Apariencia<'_> {
    fn letra(&self) -> String {
        format!(
            r#"<w:rPr><w:rFonts w:ascii="{FUENTE}" w:hAnsi="{FUENTE}"/><w:color w:val="{}"/><w:sz w:val="{}"/></w:rPr>"#,
            self.color,
            (self.puntos * 2.0).round() as i64
        )
    }

    /// Apariencia de los signos que dibuja Word: la raya de la fracción, la raíz, los paréntesis.
    fn control(&self) -> String {
        format!("<m:ctrlPr>{}</m:ctrlPr>", self.letra())
    }
}

/// Clase de texto de un tramo.
#[derive(Clone, Copy, PartialEq)]
enum Clase {
    /// Las letras en cursiva, como variables.
    Formula,
    /// Texto corriente: unidades y palabras.
    Normal,
    /// Derecho, pero con el espaciado de las fórmulas: nombres de funciones.
    Derecho,
}

fn tramo(s: &mut String, texto: &str, clase: Clase, a: &Apariencia) {
    if texto.is_empty() {
        return;
    }
    let propiedades = match clase {
        Clase::Formula => "",
        Clase::Normal => "<m:rPr><m:nor/></m:rPr>",
        Clase::Derecho => r#"<m:rPr><m:sty m:val="p"/></m:rPr>"#,
    };
    let _ = write!(
        s,
        r#"<m:r>{propiedades}{}<m:t xml:space="preserve">{}</m:t></m:r>"#,
        a.letra(),
        escapar(texto)
    );
}

/// Escribe los nodos uno tras otro; los tramos de texto seguidos se juntan en uno.
pub(super) fn escribir(nodos: &[Nodo], a: &Apariencia, s: &mut String) {
    let mut pendiente = String::new();
    for nodo in aplanar(nodos) {
        if let Nodo::Texto(t) = nodo {
            pendiente.push_str(t);
            continue;
        }
        tramo(s, &std::mem::take(&mut pendiente), Clase::Formula, a);
        nodo_xml(nodo, a, s);
    }
    tramo(s, &pendiente, Clase::Formula, a);
}

/// Los nodos con los grupos deshechos: las llaves solo agrupan.
fn aplanar(nodos: &[Nodo]) -> Vec<&Nodo> {
    nodos
        .iter()
        .flat_map(|n| match n {
            Nodo::Grupo(dentro) => aplanar(dentro),
            otro => vec![otro],
        })
        .collect()
}

fn dentro(etiqueta: &str, nodos: &[Nodo], a: &Apariencia) -> String {
    let mut s = String::new();
    escribir(nodos, a, &mut s);
    format!("<m:{etiqueta}>{s}</m:{etiqueta}>")
}

fn opcional(etiqueta: &str, nodos: Option<&Vec<Nodo>>, a: &Apariencia) -> String {
    dentro(etiqueta, nodos.map_or(&[], Vec::as_slice), a)
}

fn nodo_xml(nodo: &Nodo, a: &Apariencia, s: &mut String) {
    let c = a.control();
    match nodo {
        Nodo::Texto(t) => tramo(s, t, Clase::Formula, a),
        Nodo::Normal(t) => tramo(s, t, Clase::Normal, a),
        Nodo::Grupo(nodos) => escribir(nodos, a, s),
        Nodo::Fraccion(arriba, abajo) => {
            let _ = write!(
                s,
                "<m:f><m:fPr>{c}</m:fPr>{}{}</m:f>",
                dentro("num", arriba, a),
                dentro("den", abajo, a)
            );
        }
        Nodo::Raiz { indice, radicando } => {
            let oculto = if indice.is_some() {
                ""
            } else {
                r#"<m:degHide m:val="1"/>"#
            };
            let _ = write!(
                s,
                "<m:rad><m:radPr>{oculto}{c}</m:radPr>{}{}</m:rad>",
                opcional("deg", indice.as_ref(), a),
                dentro("e", radicando, a)
            );
        }
        Nodo::Indices { base, sub, sup } => {
            s.push_str(&indices(std::slice::from_ref(base), sub, sup, a));
        }
        Nodo::Delimitado {
            abre,
            cierra,
            dentro: contenido,
        } => {
            let _ = write!(
                s,
                r#"<m:d><m:dPr><m:begChr m:val="{}"/><m:endChr m:val="{}"/>{c}</m:dPr>{}</m:d>"#,
                escapar(abre),
                escapar(cierra),
                dentro("e", contenido, a)
            );
        }
        Nodo::Operador {
            simbolo,
            limites_encima,
            sub,
            sup,
            cuerpo,
        } => {
            let lugar = if *limites_encima { "undOvr" } else { "subSup" };
            let oculta = |etiqueta: &str, x: &Option<Vec<Nodo>>| match x {
                Some(_) => String::new(),
                None => format!(r#"<m:{etiqueta} m:val="1"/>"#),
            };
            let _ = write!(
                s,
                r#"<m:nary><m:naryPr><m:chr m:val="{simbolo}"/><m:limLoc m:val="{lugar}"/>{}{}{c}</m:naryPr>{}{}{}</m:nary>"#,
                oculta("subHide", sub),
                oculta("supHide", sup),
                opcional("sub", sub.as_ref(), a),
                opcional("sup", sup.as_ref(), a),
                dentro("e", cuerpo, a)
            );
        }
        Nodo::Funcion {
            nombre,
            sub,
            sup,
            argumento,
        } => {
            let _ = write!(
                s,
                "<m:func><m:funcPr>{c}</m:funcPr><m:fName>{}</m:fName>{}</m:func>",
                nombre_de_funcion(nombre, sub, sup, a),
                dentro("e", argumento, a)
            );
        }
        Nodo::Barra(debajo) => {
            let _ = write!(
                s,
                r#"<m:bar><m:barPr><m:pos m:val="top"/>{c}</m:barPr>{}</m:bar>"#,
                dentro("e", debajo, a)
            );
        }
    }
}

/// La base con su subíndice, su superíndice o los dos.
fn indices(
    base: &[Nodo],
    sub: &Option<Vec<Nodo>>,
    sup: &Option<Vec<Nodo>>,
    a: &Apariencia,
) -> String {
    let (c, e) = (a.control(), dentro("e", base, a));
    match (sub, sup) {
        (Some(sub), Some(sup)) => format!(
            "<m:sSubSup><m:sSubSupPr>{c}</m:sSubSupPr>{e}{}{}</m:sSubSup>",
            dentro("sub", sub, a),
            dentro("sup", sup, a)
        ),
        (Some(sub), None) => format!(
            "<m:sSub><m:sSubPr>{c}</m:sSubPr>{e}{}</m:sSub>",
            dentro("sub", sub, a)
        ),
        (None, Some(sup)) => format!(
            "<m:sSup><m:sSupPr>{c}</m:sSupPr>{e}{}</m:sSup>",
            dentro("sup", sup, a)
        ),
        (None, None) => e,
    }
}

/// El nombre derecho; el subíndice va debajo, como en «máx» sobre un conjunto.
fn nombre_de_funcion(
    nombre: &str,
    sub: &Option<Vec<Nodo>>,
    sup: &Option<Vec<Nodo>>,
    a: &Apariencia,
) -> String {
    let mut derecho = String::new();
    tramo(&mut derecho, nombre, Clase::Derecho, a);
    let con_limite = match sub {
        Some(sub) => format!(
            "<m:limLow><m:limLowPr>{}</m:limLowPr><m:e>{derecho}</m:e>{}</m:limLow>",
            a.control(),
            dentro("lim", sub, a)
        ),
        None => derecho,
    };
    match sup {
        Some(sup) => format!(
            "<m:sSup><m:sSupPr>{}</m:sSupPr><m:e>{con_limite}</m:e>{}</m:sSup>",
            a.control(),
            dentro("sup", sup, a)
        ),
        None => con_limite,
    }
}

/// La fórmula con su número a la derecha, como lo hace Word al escribir «#(1)» tras ella.
pub(super) fn numerada(formula: &str, numero: &str, a: &Apariencia) -> String {
    let mut etiqueta = String::new();
    tramo(&mut etiqueta, "#", Clase::Formula, a);
    tramo(&mut etiqueta, numero, Clase::Normal, a);
    format!(
        r#"<m:eqArr><m:eqArrPr><m:maxDist m:val="1"/>{}</m:eqArrPr><m:e>{formula}{etiqueta}</m:e></m:eqArr>"#,
        a.control()
    )
}
