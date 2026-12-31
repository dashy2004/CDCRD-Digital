//! Tablas de los capítulos: escritas fila por fila o sacadas de un archivo de datos.

mod columnas;
mod de_datos;
#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_huecos;
mod resaltado;

use serde_json::Value;

use super::bloques::{clave_de, sobran, titulo_obligado, Objeto};
use super::lector::{partir, Lector, Parte};
use super::numeros::cuantos;
use super::valor::Valor;
use super::{Clase, ColumnaDeTabla, FilaDeTabla, Lado, Tabla, Tramo};
use super::{FILAS_POR_PAGINA, PAGINAS_EN_EL_CAPITULO};
use columnas::Columna;

/// Lo que se escribe donde una columna de números no tiene dato.
const RAYA: &str = "—";

/// Un dato que dice «no hay»: vacío, o una raya puesta en su lugar.
fn sin_dato(valor: &Valor) -> bool {
    match valor {
        Valor::Vacio => true,
        Valor::Texto(t) => matches!(t.trim(), "—" | "–" | "-"),
        _ => false,
    }
}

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
    /// Sin dato: vacía o con una raya. No cuenta para resaltar por un número.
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
    /// Una comprobación de la fila no tuvo con qué comparar.
    pub sin_comprobar: bool,
}

impl Lector<'_> {
    pub fn tabla(&mut self, o: &Objeto) -> Option<Tabla> {
        sobran(self, o, &ADMITIDAS, "la tabla");
        let (titulo, titulo_escrito) = titulo_obligado(self, o, "titulo", "la tabla");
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
            titulo_escrito,
            clave,
            columnas: columnas.collect(),
            en_anexo: en_anexo.unwrap_or(filas.len() > largo),
            no_cumplen: filas.iter().filter(|f| f.no_cumple).count(),
            sin_comprobar: filas.iter().filter(|f| f.sin_comprobar).count(),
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
                    "la fila {nombre} debe ser una lista de {}, como los encabezados",
                    cuantos(columnas.len(), "celda", "celdas")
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
                sin_comprobar: false,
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
                _ => {
                    let texto = self.sustituir(s);
                    self.avisar_si_afirma_que_cumple(&texto);
                    Celda {
                        tramos: self.tramos(s),
                        // Solo lo que dice «no hay» se salta al resaltar por un número: un
                        // número entre comillas no pasaría la regla ni se sabría.
                        vacia: sin_dato(&Valor::Texto(texto.clone())) || texto.trim().is_empty(),
                        texto,
                        numero: None,
                    }
                }
            },
            // En una columna de números, una celda sin valor es una raya.
            Value::Null if columna.decimales.is_some() => self.celda_de_texto(RAYA, true),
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

    fn celda_de_texto(&self, texto: &str, vacia: bool) -> Celda {
        Celda {
            tramos: self.texto_llano(texto),
            texto: texto.to_owned(),
            numero: None,
            vacia,
        }
    }

    /// La celda de un dato. En una columna con decimales, un dato vacío o una raya salen como
    /// una raya. En las demás, lo ausente solo se admite si la columna dice qué escribir en su
    /// lugar. Un texto donde se pidieron decimales es un error, y también un campo que la fila
    /// no tiene.
    fn celda_de_dato(
        &mut self,
        valor: Option<&Valor>,
        decimales: Option<usize>,
        vacio: Option<&str>,
        lugar: &str,
    ) -> Celda {
        match (valor, vacio) {
            (None | Some(Valor::Vacio), Some(texto)) => self.celda_de_texto(texto, true),
            (Some(valor), _) if decimales.is_some() && sin_dato(valor) => {
                self.celda_de_texto(RAYA, true)
            }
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
