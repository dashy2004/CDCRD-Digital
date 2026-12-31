//! Recorre un XML elemento por elemento, con la misma exigencia que Python: un archivo
//! cortado o mal formado es un error, no una lectura a medias.

use quick_xml::escape::resolve_predefined_entity;
use quick_xml::events::{BytesStart, Event};
use quick_xml::{Reader, XmlVersion};

/// Anidamiento máximo dentro de un elemento buscado.
const PROFUNDIDAD_MAXIMA: usize = 64;
/// Elementos como máximo dentro de uno buscado (una fila llena son unos 80 000).
const NODOS_MAXIMOS: usize = 500_000;
const ATRIBUTOS_MAXIMOS: usize = 1_000;

#[derive(Debug, Default)]
pub(super) struct Nodo {
    /// Nombre sin el prefijo de espacio de nombres.
    pub nombre: String,
    atributos: Vec<(String, String)>,
    /// Texto anterior al primer hijo.
    pub texto: String,
    pub hijos: Vec<Nodo>,
}

impl Nodo {
    pub fn atributo(&self, nombre: &str) -> Option<&str> {
        self.atributos
            .iter()
            .find(|(n, _)| n == nombre)
            .map(|(_, v)| v.as_str())
    }

    /// El primer hijo directo con ese nombre.
    pub fn hijo(&self, nombre: &str) -> Option<&Nodo> {
        self.hijos.iter().find(|h| h.nombre == nombre)
    }
}

fn caracter_valido(c: char) -> bool {
    matches!(c, '\t' | '\n' | '\r') || (c >= ' ' && c != '\u{FFFE}' && c != '\u{FFFF}')
}

fn nodo(etiqueta: &BytesStart<'_>) -> Result<Nodo, String> {
    let mut atributos = Vec::new();
    for atributo in etiqueta.attributes() {
        if atributos.len() >= ATRIBUTOS_MAXIMOS {
            return Err("el XML trae demasiados atributos".into());
        }
        let atributo = atributo.map_err(|e| format!("atributo mal formado: {e}"))?;
        let clave = atributo.key.into_inner();
        // Se quita el prefijo («r:id»), pero no en las declaraciones «xmlns:…».
        let clave = match clave.split_once(':') {
            Some((prefijo, resto)) if prefijo != "xmlns" => resto,
            _ => clave,
        };
        let valor = atributo
            .normalized_value(XmlVersion::Implicit1_0)
            .map_err(|e| format!("atributo mal formado: {e}"))?;
        atributos.push((clave.to_owned(), valor.into_owned()));
    }
    Ok(Nodo {
        nombre: etiqueta.local_name().into_inner().to_owned(),
        atributos,
        ..Nodo::default()
    })
}

/// Espacio de nombres que declara el elemento raíz para su propio prefijo.
fn espacio_de(raiz: &BytesStart<'_>) -> Result<String, String> {
    let declaracion = match raiz.name().into_inner().split_once(':') {
        Some((prefijo, _)) => format!("xmlns:{prefijo}"),
        None => "xmlns".to_owned(),
    };
    Ok(nodo(raiz)?
        .atributo(&declaracion)
        .unwrap_or_default()
        .to_owned())
}

fn prefijo_de<'a>(etiqueta: &'a BytesStart<'_>) -> Option<&'a str> {
    etiqueta.name().into_inner().split_once(':').map(|(p, _)| p)
}

/// Si el elemento es del mismo espacio de nombres que la raíz (su prefijo y sin redeclararlo).
fn es_del_documento(
    etiqueta: &BytesStart<'_>,
    prefijo: Option<&str>,
    espacio: &str,
) -> Result<bool, String> {
    if prefijo_de(etiqueta) != prefijo {
        return Ok(false);
    }
    let declaracion = prefijo.map_or_else(|| "xmlns".to_owned(), |p| format!("xmlns:{p}"));
    Ok(nodo(etiqueta)?
        .atributo(&declaracion)
        .is_none_or(|declarado| declarado == espacio))
}

#[derive(Default)]
struct Arbol {
    pila: Vec<Nodo>,
    /// Elementos del árbol en construcción.
    nodos: usize,
}

impl Arbol {
    fn texto(&mut self, t: &str) {
        if let Some(n) = self.pila.last_mut() {
            if n.hijos.is_empty() {
                n.texto.push_str(t);
            }
        }
    }

    /// Cierra el elemento actual; si era el buscado, lo devuelve.
    fn cerrar(&mut self) -> Option<Nodo> {
        let nodo = self.pila.pop()?;
        match self.pila.last_mut() {
            Some(padre) => {
                padre.hijos.push(nodo);
                None
            }
            None => Some(nodo),
        }
    }
}

/// Llama a `usar` con cada elemento cuyo nombre esté en `buscados`, ya completo. Si se pide
/// un `espacio` de nombres, el elemento raíz debe declararlo.
pub(super) fn recorrer(
    xml: &str,
    espacio: Option<&str>,
    buscados: &[&str],
    mut usar: impl FnMut(Nodo) -> Result<(), String>,
) -> Result<(), String> {
    let xml = xml.trim_start_matches('\u{FEFF}');
    if !xml.chars().all(caracter_valido) {
        return Err("el XML trae caracteres no admitidos".into());
    }
    let mut lector = Reader::from_str(xml);
    let mut arbol = Arbol::default();
    let (mut abiertos, mut raices) = (0usize, 0usize);
    let mut prefijo: Option<String> = None;
    loop {
        let evento = lector
            .read_event()
            .map_err(|e| format!("XML mal formado: {e}"))?;
        match evento {
            Event::Start(ref etiqueta) | Event::Empty(ref etiqueta) => {
                if abiertos == 0 {
                    raices += 1;
                    if raices > 1 {
                        return Err("XML mal formado: más de un elemento raíz".into());
                    }
                    prefijo = prefijo_de(etiqueta).map(str::to_owned);
                    if let Some(esperado) = espacio {
                        if espacio_de(etiqueta)? != esperado {
                            return Err(format!(
                                "formato de hoja no admitido (se esperaba {esperado}); \
                                 guárdelo como .xlsx normal, no como Strict Open XML"
                            ));
                        }
                    }
                }
                let vacio = matches!(evento, Event::Empty(_));
                let nombre = etiqueta.local_name().into_inner();
                let buscado = arbol.pila.is_empty()
                    && buscados.contains(&nombre)
                    && match espacio {
                        Some(e) => es_del_documento(etiqueta, prefijo.as_deref(), e)?,
                        None => true,
                    };
                if buscado {
                    arbol.nodos = 0;
                }
                if buscado || !arbol.pila.is_empty() {
                    if arbol.pila.len() >= PROFUNDIDAD_MAXIMA {
                        return Err("el XML está anidado de más".into());
                    }
                    arbol.nodos += 1;
                    if arbol.nodos > NODOS_MAXIMOS {
                        return Err("el XML trae un elemento demasiado grande".into());
                    }
                    arbol.pila.push(nodo(etiqueta)?);
                    if vacio {
                        if let Some(n) = arbol.cerrar() {
                            usar(n)?;
                        }
                    }
                }
                abiertos += usize::from(!vacio);
            }
            Event::End(_) => {
                abiertos = abiertos.saturating_sub(1);
                if let Some(n) = arbol.cerrar() {
                    usar(n)?;
                }
            }
            Event::Text(t) => {
                let t = t.xml_content(XmlVersion::Implicit1_0);
                if abiertos == 0 && !t.trim().is_empty() {
                    return Err("XML mal formado: texto fuera del elemento raíz".into());
                }
                arbol.texto(&t);
            }
            Event::CData(t) => arbol.texto(&t.xml_content(XmlVersion::Implicit1_0)),
            Event::GeneralRef(referencia) => {
                let letra = referencia
                    .resolve_char_ref()
                    .map_err(|e| format!("XML mal formado: {e}"))?;
                match letra {
                    Some(c) if caracter_valido(c) => arbol.texto(c.encode_utf8(&mut [0; 4])),
                    Some(_) => return Err("el XML trae caracteres no admitidos".into()),
                    None => {
                        let nombre = referencia.xml_content(XmlVersion::Implicit1_0);
                        let texto = resolve_predefined_entity(&nombre)
                            .ok_or_else(|| format!("entidad XML desconocida: &{nombre};"))?;
                        arbol.texto(texto);
                    }
                }
            }
            Event::Eof => break,
            Event::Decl(_) | Event::Comment(_) | Event::PI(_) | Event::DocType(_) => {}
        }
    }
    if abiertos != 0 || raices == 0 {
        return Err("XML mal formado: el archivo está incompleto".into());
    }
    Ok(())
}
