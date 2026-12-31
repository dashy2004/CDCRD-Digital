//! Tablas de los capítulos: escritas fila por fila o sacadas de un archivo de datos.

mod columnas;
#[cfg(test)]
mod pruebas;
mod resaltado;

use serde_json::Value;

use super::bloques::{clave_de, sobran, texto_obligado, Objeto};
use super::comprobar::veredicto;
use super::lector::{partir, Lector, Parte};
use super::valor::Valor;
use super::{Clase, ColumnaDeTabla, FilaDeTabla, Lado, Tabla, Tramo};
use super::{FILAS_POR_PAGINA, PAGINAS_EN_EL_CAPITULO};
use columnas::{Columna, Origen};

const LETRA: f64 = 8.5;
const LETRA_MINIMA: f64 = 6.0;
const LETRA_MAXIMA: f64 = 11.0;
const ADMITIDAS: [&str; 13] = [
    "titulo",
    "clave",
    "encabezados",
    "filas",
    "datos",
    "columnas",
    "decimales",
    "anchos",
    "alineacion",
    "resaltar",
    "nota",
    "anexo",
    "letra",
];

/// Una celda ya escrita, con su número si lo es.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Celda {
    pub tramos: Vec<Tramo>,
    /// Lo mismo, sin formato, para comparar y para los mensajes.
    pub texto: String,
    pub numero: Option<f64>,
    /// Sin dato, o con un texto puesto a mano: no cuenta para resaltar por un número.
    pub vacia: bool,
}

impl Celda {
    fn hueco() -> Self {
        Self {
            tramos: Vec::new(),
            texto: String::new(),
            numero: None,
            vacia: true,
        }
    }
}

/// Una fila con el nombre con que la citan los mensajes.
pub(super) struct Fila {
    pub nombre: String,
    pub celdas: Vec<Celda>,
    pub resaltada: bool,
    pub no_cumple: bool,
}

impl Lector<'_> {
    pub fn tabla(&mut self, o: &Objeto) -> Option<Tabla> {
        sobran(self, o, &ADMITIDAS, "la tabla");
        let titulo = texto_obligado(self, o, "titulo", "la tabla");
        let clave = clave_de(self, o, Clase::Tabla);
        let nota = match o.get("nota") {
            None | Some(Value::Null) => Vec::new(),
            Some(Value::String(s)) => self.tramos(s),
            Some(otro) => {
                self.error(format!("«nota» debe ser un texto y llegó {otro}"));
                Vec::new()
            }
        };
        let letra = self.letra(o);
        let (columnas, mut filas) = match (o.get("datos"), o.get("encabezados")) {
            (Some(_), Some(_)) => {
                self.error("una tabla lleva «datos» o «encabezados» con «filas», no las dos cosas");
                return None;
            }
            (Some(datos), None) => self.tabla_de_datos(o, datos)?,
            (None, _) => self.tabla_escrita(o)?,
        };
        if filas.is_empty() {
            self.error("la tabla no tiene ninguna fila");
        }
        self.resaltar(o, &columnas, &mut filas);
        let en_anexo = match o.get("anexo") {
            None | Some(Value::Null) => None,
            Some(Value::Bool(b)) => Some(*b),
            Some(Value::String(s)) if s == "auto" => None,
            Some(otro) => {
                self.error(format!("«anexo» es \"auto\", true o false, y llegó {otro}"));
                None
            }
        };
        let largo = FILAS_POR_PAGINA * PAGINAS_EN_EL_CAPITULO;
        let columnas = columnas.into_iter().enumerate().map(|(i, c)| {
            let por_defecto = if i == 0 {
                Lado::Izquierda
            } else {
                Lado::Centro
            };
            ColumnaDeTabla {
                titulo: c.titulo,
                ancho: c.ancho,
                lado: c.lado.unwrap_or(por_defecto),
            }
        });
        Some(Tabla {
            titulo,
            clave,
            columnas: columnas.collect(),
            en_anexo: en_anexo.unwrap_or(filas.len() > largo),
            no_cumplen: filas.iter().filter(|f| f.no_cumple).count(),
            filas: filas
                .into_iter()
                .map(|f| FilaDeTabla {
                    celdas: f.celdas.into_iter().map(|c| c.tramos).collect(),
                    resaltada: f.resaltada,
                })
                .collect(),
            nota,
            letra,
        })
    }

    fn letra(&mut self, o: &Objeto) -> f64 {
        let Some(v) = o.get("letra").filter(|v| !v.is_null()) else {
            return LETRA;
        };
        match v
            .as_f64()
            .filter(|x| (LETRA_MINIMA..=LETRA_MAXIMA).contains(x))
        {
            Some(x) => x,
            None => {
                self.error(format!(
                    "«letra» va de {LETRA_MINIMA} a {LETRA_MAXIMA} puntos y llegó {v}"
                ));
                LETRA
            }
        }
    }

    /// Tabla con sus «encabezados» y sus «filas» escritos en el capítulo.
    fn tabla_escrita(&mut self, o: &Objeto) -> Option<(Vec<Columna>, Vec<Fila>)> {
        if o.contains_key("columnas") {
            self.error("«columnas» solo vale en una tabla con «datos»");
        }
        let Some(titulos) = o
            .get("encabezados")
            .and_then(Value::as_array)
            .filter(|a| !a.is_empty())
        else {
            self.error("a la tabla le faltan «encabezados», o «datos» si sale de un archivo");
            return None;
        };
        let mut columnas = Vec::with_capacity(titulos.len());
        for titulo in titulos {
            let escrito = match titulo {
                Value::String(s) => s.clone(),
                otro => otro.to_string(),
            };
            let nombre = self.sustituir(&escrito);
            columnas.push(Columna::escrita(self.tramos(&escrito), nombre));
        }
        self.ajustar_columnas(o, &mut columnas);
        let Some(escritas) = o.get("filas").and_then(Value::as_array) else {
            self.error("a la tabla le faltan sus «filas»");
            return None;
        };
        let mut filas = Vec::new();
        for (i, fila) in escritas.iter().enumerate() {
            let nombre = (i + 1).to_string();
            let Some(valores) = fila.as_array().filter(|a| a.len() == columnas.len()) else {
                self.error(format!(
                    "la fila {nombre} debe ser una lista de {} celdas, como los encabezados",
                    columnas.len()
                ));
                continue;
            };
            let mut celdas = Vec::with_capacity(columnas.len());
            for (v, c) in valores.iter().zip(&columnas) {
                celdas.push(self.celda_escrita(v, c, &nombre));
            }
            filas.push(Fila {
                nombre,
                celdas,
                resaltada: false,
                no_cumple: false,
            });
        }
        Some((columnas, filas))
    }

    fn celda_escrita(&mut self, v: &Value, columna: &Columna, fila: &str) -> Celda {
        let lugar = format!("fila {fila}, columna «{}»", columna.nombre);
        match v {
            Value::Number(n) => {
                let valor = Valor::Numero(n.as_f64().unwrap_or(f64::NAN), n.to_string());
                self.celda_de_dato(Some(&valor), columna.decimales, None, &lugar)
            }
            Value::String(s) => match partir(s).unwrap_or_default().as_slice() {
                // Una marca sola es un dato: toma los decimales de la columna si no trae los suyos.
                [Parte::Marca(m)] => match self.valor(m) {
                    Some((valor, decimales)) => {
                        let decimales = decimales.or(columna.decimales);
                        self.celda_de_dato(Some(valor), decimales, None, &lugar)
                    }
                    None => Celda::hueco(),
                },
                _ => Celda {
                    tramos: self.tramos(s),
                    texto: self.sustituir(s),
                    numero: None,
                    vacia: true,
                },
            },
            Value::Null => {
                self.error(format!(
                    "{lugar}: la celda está vacía; escriba lo que debe salir, por ejemplo \"—\""
                ));
                Celda::hueco()
            }
            otro => {
                self.error(format!(
                    "{lugar}: una celda es un texto o un número y llegó {otro}"
                ));
                Celda::hueco()
            }
        }
    }

    /// Tabla cuyas filas salen de un archivo de datos, una por elemento.
    fn tabla_de_datos(&mut self, o: &Objeto, datos: &Value) -> Option<(Vec<Columna>, Vec<Fila>)> {
        if o.contains_key("filas") {
            self.error("«filas» sobra en una tabla con «datos»: sus filas salen del archivo");
        }
        let Some(ruta) = datos.as_str() else {
            self.error(format!(
                "«datos» es el nombre de una fuente de datos_capitulos y llegó {datos}"
            ));
            return None;
        };
        let (origen, _) = self.valor(ruta)?;
        let Some(elementos) = origen.filas() else {
            self.error(format!(
                "«{ruta}» no es una tabla: hace falta una lista de filas o un grupo con un grupo por fila"
            ));
            return None;
        };
        let mut columnas = self.columnas(o, elementos.first().map(|e| e.1))?;
        self.ajustar_columnas(o, &mut columnas);
        let mut filas = Vec::with_capacity(elementos.len());
        for (nombre, elemento) in &elementos {
            filas.push(self.fila_de_datos(nombre, elemento, &columnas));
        }
        Some((columnas, filas))
    }

    fn fila_de_datos(&mut self, nombre: &str, elemento: &Valor, columnas: &[Columna]) -> Fila {
        // En los mensajes, la posición o la clave y, si ayuda, la primera columna.
        let rotulo = match primera_columna(elemento) {
            Some(Valor::Texto(t) | Valor::Numero(_, t)) if t != nombre => {
                format!("{nombre} («{t}»)")
            }
            _ => nombre.to_owned(),
        };
        let mut fila = Fila {
            nombre: rotulo.clone(),
            celdas: Vec::with_capacity(columnas.len()),
            resaltada: false,
            no_cumple: false,
        };
        let campo = |campo: &str| {
            let tramos: Vec<&str> = campo.split('.').collect();
            elemento.buscar(&tramos).ok()
        };
        for c in columnas {
            let lugar = format!("fila {rotulo}, columna «{}»", c.nombre);
            let vacio = c.vacio.as_deref();
            let celda = match &c.origen {
                Origen::Escrita => Celda::hueco(),
                Origen::Nombre => self.celda_de_texto(nombre, false),
                Origen::Campo(nombre) => {
                    self.celda_de_dato(campo(nombre), c.decimales, vacio, &lugar)
                }
                Origen::Veredicto {
                    valor,
                    operador,
                    limite,
                } => {
                    // Los decimales solo obligan a que los dos campos sean números.
                    let v = self.celda_de_dato(campo(valor), Some(0), vacio, &lugar);
                    let l = self.celda_de_dato(campo(limite), Some(0), vacio, &lugar);
                    match (v.numero, l.numero) {
                        (Some(v), Some(l)) => {
                            let cumple = operador.cumple(v, l);
                            fila.no_cumple |= !cumple;
                            fila.resaltada |= !cumple;
                            self.celda_de_texto(veredicto(cumple), false)
                        }
                        _ => self.celda_de_texto(vacio.unwrap_or(""), true),
                    }
                }
            };
            fila.celdas.push(celda);
        }
        fila
    }

    fn celda_de_texto(&self, texto: &str, vacia: bool) -> Celda {
        Celda {
            tramos: self.texto_llano(texto),
            texto: texto.to_owned(),
            numero: None,
            vacia,
        }
    }

    /// La celda de un dato. Lo ausente solo se admite si la columna dice qué escribir en su
    /// lugar; un texto donde se pidieron decimales es un error.
    fn celda_de_dato(
        &mut self,
        valor: Option<&Valor>,
        decimales: Option<usize>,
        vacio: Option<&str>,
        lugar: &str,
    ) -> Celda {
        match (valor, vacio) {
            (None | Some(Valor::Vacio), Some(texto)) => self.celda_de_texto(texto, true),
            (None | Some(Valor::Vacio), None) => {
                self.error(format!(
                    "{lugar}: falta el dato; si es correcto que falte, dé a la columna «vacio», por ejemplo \"—\""
                ));
                Celda::hueco()
            }
            (Some(valor), _) => match self.escribir(valor, decimales) {
                Ok(texto) => Celda {
                    numero: match valor {
                        Valor::Numero(x, _) => Some(*x),
                        _ => None,
                    },
                    ..self.celda_de_texto(&texto, false)
                },
                Err(e) => {
                    self.error(format!("{lugar}: {e}"));
                    Celda::hueco()
                }
            },
        }
    }
}

fn primera_columna(fila: &Valor) -> Option<&Valor> {
    match fila {
        Valor::Grupo(g) => g.values().next(),
        _ => None,
    }
}
