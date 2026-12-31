//! Lo que acompaña a la lectura de un capítulo: los datos, el lugar por el que va, los errores
//! reunidos y las marcas `{{ruta|decimales}}`.

use serde_json::Value;

use super::comprobar::afirma_que_cumple;
use super::fuentes::Fuentes;
use super::numeros::{Formato, DECIMALES_MAXIMOS};
use super::simbolos::Simbolo;
use super::valor::Valor;
use super::Clase;

/// Letras de un texto que se citan en un aviso.
const LARGO_DEL_EXTRACTO: usize = 60;

pub(super) struct Lector<'a> {
    fuentes: &'a Fuentes,
    pub formato: Formato,
    /// Símbolos cuyo subíndice se escribe como tal en el texto corriente.
    pub simbolos: Vec<Simbolo>,
    /// Archivo, capítulo y bloque que se está leyendo.
    lugar: String,
    pub errores: Vec<String>,
    /// Lo que no detiene la memoria pero debe revisarse: llega a las observaciones.
    pub avisos: Vec<String>,
    /// Claves declaradas, con su clase.
    claves: Vec<(Clase, String)>,
    /// Claves citadas con `[[…]]`, con el lugar de la cita.
    citas: Vec<(String, String)>,
}

/// Un número con el texto con que se escribe en el documento.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Numero {
    pub x: f64,
    pub texto: String,
    /// Los decimales pedidos en la marca, si los había.
    pub decimales: Option<usize>,
}

/// Un trozo de una plantilla: texto corriente o el contenido de una marca.
#[derive(Debug, PartialEq)]
pub(super) enum Parte<'t> {
    Texto(&'t str),
    Marca(&'t str),
}

/// Parte la plantilla en texto y marcas. Con tres llaves seguidas, como en `\sqrt{{{m.fc}}}`,
/// la marca empieza en las dos últimas: las demás son de la fórmula.
pub(super) fn partir(plantilla: &str) -> Result<Vec<Parte<'_>>, String> {
    let (mut partes, mut resto) = (Vec::new(), plantilla);
    while let Some(i) = resto.find("{{") {
        let sobrantes = resto[i + 2..].bytes().take_while(|b| *b == b'{').count();
        let abre = i + sobrantes;
        let Some(largo) = resto[abre + 2..].find("}}") else {
            return Err(format!(
                "la marca «{}» no se cierra con «}}}}»",
                resto[abre..].chars().take(30).collect::<String>()
            ));
        };
        if abre > 0 {
            partes.push(Parte::Texto(&resto[..abre]));
        }
        partes.push(Parte::Marca(&resto[abre + 2..abre + 2 + largo]));
        resto = &resto[abre + 2 + largo + 2..];
    }
    if !resto.is_empty() {
        partes.push(Parte::Texto(resto));
    }
    Ok(partes)
}

impl<'a> Lector<'a> {
    pub fn nuevo(fuentes: &'a Fuentes, formato: Formato, simbolos: Vec<Simbolo>) -> Self {
        Self {
            fuentes,
            formato,
            simbolos,
            lugar: String::new(),
            errores: Vec::new(),
            avisos: Vec::new(),
            claves: Vec::new(),
            citas: Vec::new(),
        }
    }

    /// Fija el lugar que llevarán los errores que sigan.
    pub fn en(&mut self, lugar: impl Into<String>) {
        self.lugar = lugar.into();
    }

    /// Anota un error con el lugar; el mismo no se repite.
    pub fn error(&mut self, mensaje: impl std::fmt::Display) {
        let completo = format!("{}: {mensaje}", self.lugar);
        if !self.errores.contains(&completo) {
            self.errores.push(completo);
        }
    }

    /// Un párrafo o una celda escritos a mano pueden hablar de lo que cumple, pero el programa
    /// no lo comprobó: no detiene la memoria y queda anotado para que se revise.
    pub fn avisar_si_afirma_que_cumple(&mut self, texto: &str) {
        if !afirma_que_cumple(texto) {
            return;
        }
        let mut extracto: String = texto.chars().take(LARGO_DEL_EXTRACTO).collect();
        if texto.chars().count() > LARGO_DEL_EXTRACTO {
            extracto.push('…');
        }
        let aviso = format!(
            "{}: el texto «{extracto}» dice que cumple y el programa no lo comprobó; revise que siga siendo \
             cierto.",
            self.lugar
        );
        if !self.avisos.contains(&aviso) {
            self.avisos.push(aviso);
        }
    }

    /// El valor al que apunta una marca y los decimales que pide. `None` si no existe; el
    /// motivo queda anotado, salvo que el archivo entero ya hubiera fallado.
    pub fn valor(&mut self, marca: &str) -> Option<(&'a Valor, Option<usize>)> {
        let (ruta, decimales) = match marca.rsplit_once('|') {
            Some((ruta, d)) => match d.trim().parse::<usize>() {
                Ok(n) if n <= DECIMALES_MAXIMOS => (ruta.trim(), Some(n)),
                _ => {
                    self.error(format!(
                        "{{{{{marca}}}}}: los decimales van de 0 a {DECIMALES_MAXIMOS}, no «{}»",
                        d.trim()
                    ));
                    return None;
                }
            },
            None => (marca.trim(), None),
        };
        if ruta.is_empty() {
            self.error("hay una marca {{}} vacía");
            return None;
        }
        let tramos: Vec<&str> = ruta.split('.').map(str::trim).collect();
        let fuentes = self.fuentes;
        let Some(fuente) = fuentes.de(tramos[0]) else {
            let hay = match fuentes.nombres() {
                n if n.is_empty() => "no hay ninguna declarada".to_owned(),
                n => format!("las hay: {}", n.join(", ")),
            };
            self.error(format!(
                "{{{{{ruta}}}}}: no existe la fuente de datos «{}» en datos_capitulos; {hay}",
                tramos[0]
            ));
            return None;
        };
        match fuente.valor.as_ref()?.buscar(&tramos[1..]) {
            Ok(v) => Some((v, decimales)),
            Err(e) => {
                self.error(format!("{{{{{ruta}}}}}: en {}, {e}", fuente.archivo));
                None
            }
        }
    }

    /// El texto de una marca: el número con sus decimales, o el texto tal cual.
    pub fn texto_de_marca(&mut self, marca: &str) -> Option<String> {
        let (valor, decimales) = self.valor(marca)?;
        let ruta = marca.rsplit_once('|').map_or(marca, |p| p.0).trim();
        match self.escribir(valor, decimales) {
            Ok(texto) => Some(texto),
            Err(e) => {
                self.error(format!("{{{{{ruta}}}}}: {e}"));
                None
            }
        }
    }

    /// Un valor como texto del documento. Lo ausente y lo que no es un valor suelto son errores:
    /// nunca sale un cero ni un hueco en su lugar.
    pub fn escribir(&self, valor: &Valor, decimales: Option<usize>) -> Result<String, String> {
        match (valor, decimales) {
            (Valor::Numero(x, _), _) if !x.is_finite() => Err("no es un número finito".into()),
            (Valor::Numero(x, _), Some(d)) => Ok(self.formato.fijo(*x, d)),
            (Valor::Numero(_, escrito), None) => Ok(self.formato.tal_cual(escrito)),
            (Valor::Texto(s), None) => Ok(s.clone()),
            (Valor::Texto(s), Some(_)) => {
                Err(format!("se pidieron decimales y «{s}» no es un número"))
            }
            (Valor::Vacio, _) => Err("el dato está vacío".into()),
            (Valor::Logico(_), _) => Err("es verdadero o falso, no un texto ni un número".into()),
            (Valor::Lista(_) | Valor::Grupo(_), _) => {
                Err("es un grupo de datos, no un valor; complete la ruta".into())
            }
        }
    }

    /// La plantilla con cada marca cambiada por su dato. Si alguna falla, queda anotada y en su
    /// sitio no se escribe nada: el documento no llega a generarse.
    pub fn sustituir(&mut self, plantilla: &str) -> String {
        let partes = match partir(plantilla) {
            Ok(p) => p,
            Err(e) => {
                self.error(e);
                return String::new();
            }
        };
        let mut s = String::with_capacity(plantilla.len());
        for parte in partes {
            match parte {
                Parte::Texto(t) => s.push_str(t),
                Parte::Marca(m) => s.push_str(&self.texto_de_marca(m).unwrap_or_default()),
            }
        }
        s
    }

    /// Un número: escrito en el JSON, también entre comillas, o una sola marca que apunte a uno.
    pub fn numero(&mut self, v: &Value, que: &str) -> Option<Numero> {
        let numero = |x: f64, escrito: &str, formato: &Formato| Numero {
            x,
            texto: formato.tal_cual(escrito),
            decimales: None,
        };
        match v {
            Value::Number(n) => Some(numero(n.as_f64()?, &n.to_string(), &self.formato)),
            Value::String(s) => match partir(s.trim()).unwrap_or_default().as_slice() {
                [Parte::Marca(m)] => {
                    let (valor, decimales) = self.valor(m)?;
                    match valor {
                        Valor::Numero(x, _) if x.is_finite() => Some(Numero {
                            x: *x,
                            texto: self.escribir(valor, decimales).ok()?,
                            decimales,
                        }),
                        otro => {
                            let hay = match self.escribir(otro, None) {
                                Ok(texto) => format!("vale «{texto}»"),
                                Err(e) => e,
                            };
                            self.error(format!(
                                "{que}: hace falta un número, pero {{{{{m}}}}}: {hay}"
                            ));
                            None
                        }
                    }
                }
                _ => match s.trim().parse::<f64>() {
                    Ok(x) if x.is_finite() && crate::texto::es_numero(s.trim()) => {
                        Some(numero(x, s.trim(), &self.formato))
                    }
                    _ => {
                        self.error(format!(
                            "{que}: hace falta un número o una sola marca {{{{…}}}}, y llegó «{s}»"
                        ));
                        None
                    }
                },
            },
            otro => {
                self.error(format!("{que}: hace falta un número y llegó {otro}"));
                None
            }
        }
    }

    /// Registra una clave que se podrá citar; repetirla es un error.
    pub fn declarar(&mut self, clave: &str, clase: Clase) {
        if clave.trim().is_empty() || clave.contains(['[', ']']) {
            self.error(format!(
                "la clave «{clave}» no puede estar vacía ni llevar corchetes"
            ));
        } else if self.claves.iter().any(|(c, k)| *c == clase && k == clave) {
            // Una figura y un ejemplo pueden llamarse igual; dos figuras, no.
            let otra = match clase.nombre().strip_prefix("una ") {
                Some(nombre) => format!("otra {nombre}"),
                None => clase.nombre().replacen("un ", "otro ", 1),
            };
            self.error(format!("la clave «{clave}» ya la tiene {otra}"));
        } else {
            self.claves.push((clase, clave.to_owned()));
        }
    }

    pub fn citar(&mut self, clave: &str) {
        self.citas.push((clave.to_owned(), self.lugar.clone()));
    }

    /// Las claves declaradas, con su clase.
    pub fn claves(&self) -> Vec<(Clase, String)> {
        self.claves.clone()
    }

    /// Cada `[[clave]]` debe apuntar a algo declarado, y de la clase que diga su prefijo.
    pub fn comprobar_citas(&mut self) {
        for (cita, lugar) in std::mem::take(&mut self.citas) {
            let fallo = destino(&self.claves, &cita).err();
            if let Some(e) = fallo {
                self.lugar = lugar;
                self.error(format!("[[{cita}]]: {e}"));
            }
        }
    }
}

/// La clave declarada a la que apunta una cita, y su clase. Cada clase tiene sus claves: con
/// prefijo (`fig:x`) se busca en la suya; sin él, la cita es de una ecuación o, si no la hay,
/// de lo único que se llame así.
pub(super) fn destino<'c>(
    claves: &'c [(Clase, String)],
    cita: &str,
) -> Result<(&'c str, Clase), String> {
    let cita = cita.trim();
    let con_esa = |clave: &str| -> Vec<(&'c str, Clase)> {
        let iguales = claves.iter().filter(|(_, k)| k == clave);
        iguales.map(|(c, k)| (k.as_str(), *c)).collect()
    };
    let con_prefijo = cita.split_once(':').and_then(|(prefijo, clave)| {
        let clase = Clase::TODAS
            .into_iter()
            .find(|c| c.prefijo() == prefijo.trim())?;
        Some((clase, clave.trim()))
    });
    if let Some((clase, clave)) = con_prefijo {
        let halladas = con_esa(clave);
        if let Some(suya) = halladas.iter().find(|h| h.1 == clase) {
            return Ok(*suya);
        }
        // Puede ser una clave que lleve los dos puntos dentro: se mira entera más abajo.
        if !halladas.is_empty() && con_esa(cita).is_empty() {
            return Err(format!("esa clave no es de {}", clase.nombre()));
        }
    }
    let halladas = con_esa(cita);
    let ecuacion = halladas.iter().find(|h| h.1 == Clase::Ecuacion);
    match (ecuacion, halladas.as_slice()) {
        (Some(e), _) => Ok(*e),
        (None, [unica]) => Ok(*unica),
        (None, []) => Err("ningún bloque tiene esa clave".into()),
        (None, varias) => {
            let formas: Vec<String> = varias
                .iter()
                .map(|(k, c)| format!("[[{}:{k}]]", c.prefijo()))
                .collect();
            Err(format!(
                "hay más de un bloque con esa clave; diga cuál: {}",
                formas.join(" o ")
            ))
        }
    }
}

#[cfg(test)]
#[path = "lector_pruebas.rs"]
mod pruebas;
