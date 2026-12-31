//! Las columnas de una tabla: de dónde sale cada una y cómo se escribe.

use serde_json::Value;

use crate::capitulos::bloques::{sobran, Objeto};
use crate::capitulos::comprobar::Operador;
use crate::capitulos::lector::Lector;
use crate::capitulos::numeros::{cuantos, DECIMALES_MAXIMOS};
use crate::capitulos::valor::Valor;
use crate::capitulos::{Lado, Tramo};

/// De dónde sale lo que va en una columna.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Origen {
    /// Lo escrito en las «filas» del capítulo.
    Escrita,
    /// Un campo de cada fila de los datos.
    Campo(String),
    /// El nombre de la fila: su clave o su posición.
    Nombre,
    /// CUMPLE o NO CUMPLE, de comparar dos términos.
    Veredicto {
        valor: Termino,
        operador: Operador,
        limite: Termino,
    },
}

/// Un lado de una comprobación: un campo de la fila o un número igual para todas.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Termino {
    Campo(String),
    Fijo(f64),
}

#[derive(Debug, Clone, PartialEq)]
pub(super) struct Columna {
    pub titulo: Vec<Tramo>,
    /// El título como se escribió, para los mensajes y para «resaltar».
    pub nombre: String,
    pub origen: Origen,
    pub decimales: Option<usize>,
    /// Lo que se escribe si falta el dato; sin esto, que falte es un error.
    pub vacio: Option<String>,
    pub ancho: f64,
    pub lado: Option<Lado>,
}

impl Columna {
    pub fn escrita(titulo: Vec<Tramo>, nombre: String) -> Self {
        Self {
            titulo,
            nombre,
            origen: Origen::Escrita,
            decimales: None,
            vacio: None,
            ancho: 1.0,
            lado: None,
        }
    }
}

fn origen_de(campo: &str) -> Origen {
    if campo == "#" {
        Origen::Nombre
    } else {
        Origen::Campo(campo.to_owned())
    }
}

fn decimales_de(l: &mut Lector, v: &Value) -> Option<usize> {
    match v {
        Value::Null => None,
        _ => match v.as_u64().filter(|n| *n <= DECIMALES_MAXIMOS as u64) {
            Some(n) => Some(n as usize),
            None => {
                l.error(format!(
                    "los decimales van de 0 a {DECIMALES_MAXIMOS}, o null para dejar el número como viene, y llegó {v}"
                ));
                None
            }
        },
    }
}

fn lado_de(l: &mut Lector, v: &Value) -> Option<Lado> {
    match v.as_str().map(str::to_lowercase).as_deref() {
        Some("l" | "i" | "izquierda") => Some(Lado::Izquierda),
        Some("c" | "centro") => Some(Lado::Centro),
        Some("r" | "d" | "derecha") => Some(Lado::Derecha),
        _ => {
            l.error(format!(
                "la alineación es \"l\" (izquierda), \"c\" (centro) o \"r\" (derecha), y llegó {v}"
            ));
            None
        }
    }
}

fn ancho_de(l: &mut Lector, v: &Value) -> Option<f64> {
    let ancho = v.as_f64().filter(|a| *a > 0.0);
    if ancho.is_none() {
        l.error(format!("un ancho es un número mayor que cero y llegó {v}"));
    }
    ancho
}

impl Lector<'_> {
    /// Las columnas que pide una tabla con «datos». Sin «columnas», todas las de la primera fila.
    pub(super) fn columnas(&mut self, o: &Objeto, primera: Option<&Valor>) -> Option<Vec<Columna>> {
        let pedidas = match o.get("columnas") {
            None | Some(Value::Null) => {
                let Some(Valor::Grupo(g)) = primera else {
                    self.error("diga qué «columnas» lleva la tabla");
                    return None;
                };
                return Some(g.keys().map(|k| self.columna_de(origen_de(k), k)).collect());
            }
            Some(Value::Array(a)) if !a.is_empty() => a,
            Some(otro) => {
                self.error(format!(
                    "«columnas» es una lista con al menos una columna y llegó {otro}"
                ));
                return None;
            }
        };
        let columnas: Vec<Columna> = pedidas.iter().filter_map(|c| self.columna(c)).collect();
        (columnas.len() == pedidas.len()).then_some(columnas)
    }

    /// Una columna: `"campo"`, `["campo", "Título", decimales]` o un objeto con más opciones.
    fn columna(&mut self, v: &Value) -> Option<Columna> {
        match v {
            Value::String(campo) => Some(self.columna_de(origen_de(campo), campo)),
            Value::Array(a) => {
                let (Some(campo), true) = (a.first().and_then(Value::as_str), a.len() <= 3) else {
                    self.error(format!(
                        "una columna es [\"campo\", \"Título\", decimales] y llegó {v}"
                    ));
                    return None;
                };
                let titulo = match a.get(1) {
                    None | Some(Value::Null) => campo.to_owned(),
                    Some(Value::String(t)) => t.clone(),
                    Some(otro) => otro.to_string(),
                };
                let mut columna = self.columna_de(origen_de(campo), &titulo);
                columna.decimales = a.get(2).and_then(|d| decimales_de(self, d));
                Some(columna)
            }
            Value::Object(c) => self.columna_con_opciones(c),
            otro => {
                self.error(format!(
                    "una columna es un campo, una lista o un objeto, y llegó {otro}"
                ));
                None
            }
        }
    }

    fn columna_con_opciones(&mut self, c: &Objeto) -> Option<Columna> {
        let admitidas = [
            "campo",
            "titulo",
            "decimales",
            "vacio",
            "ancho",
            "alineacion",
            "comprobacion",
        ];
        sobran(self, c, &admitidas, "la columna");
        let texto = |clave: &str| c.get(clave).and_then(Value::as_str);
        let titulo = texto("titulo");
        let mut columna = match (texto("campo"), c.get("comprobacion")) {
            (Some(campo), None) => self.columna_de(origen_de(campo), titulo.unwrap_or(campo)),
            (None, Some(Value::Object(k))) => {
                sobran(
                    self,
                    k,
                    &["valor", "operador", "limite"],
                    "la comprobación de la columna",
                );
                let campo = |clave: &str| match k.get(clave) {
                    Some(Value::String(s)) => Some(Termino::Campo(s.clone())),
                    Some(Value::Number(n)) => n.as_f64().map(Termino::Fijo),
                    _ => None,
                };
                let operador = k
                    .get("operador")
                    .and_then(Value::as_str)
                    .and_then(Operador::de);
                let (Some(valor), Some(operador), Some(limite)) =
                    (campo("valor"), operador, campo("limite"))
                else {
                    self.error(format!(
                        "la comprobación de una columna lleva «valor» y «limite», cada uno un campo de la fila \
                         o un número fijo, y un «operador» de entre {}",
                        Operador::ADMITIDOS
                    ));
                    return None;
                };
                let origen = Origen::Veredicto {
                    valor,
                    operador,
                    limite,
                };
                self.columna_de(origen, titulo.unwrap_or("Estado"))
            }
            _ => {
                self.error("una columna lleva «campo» o «comprobacion», uno de los dos");
                return None;
            }
        };
        columna.decimales = c.get("decimales").and_then(|d| decimales_de(self, d));
        columna.vacio = texto("vacio").map(str::to_owned);
        if let Some(ancho) = c.get("ancho").and_then(|a| ancho_de(self, a)) {
            columna.ancho = ancho;
        }
        columna.lado = c.get("alineacion").and_then(|a| lado_de(self, a));
        Some(columna)
    }

    /// Una columna con ese origen. El título admite el mismo formato que el texto.
    fn columna_de(&mut self, origen: Origen, titulo: &str) -> Columna {
        Columna {
            origen,
            ..Columna::escrita(self.tramos(titulo), self.sustituir(titulo))
        }
    }

    /// Aplica «decimales», «anchos» y «alineacion» de la tabla, uno por columna.
    pub(super) fn ajustar_columnas(&mut self, o: &Objeto, columnas: &mut [Columna]) {
        let mut cada_una =
            |clave: &str, aplicar: &mut dyn FnMut(&mut Lector, &mut Columna, &Value)| match o
                .get(clave)
            {
                None | Some(Value::Null) => {}
                Some(Value::Array(a)) if a.len() == columnas.len() => {
                    for (columna, v) in columnas.iter_mut().zip(a) {
                        aplicar(self, columna, v);
                    }
                }
                Some(_) => self.error(format!(
                    "«{clave}» lleva un valor por columna y la tabla tiene {}",
                    cuantos(columnas.len(), "columna", "columnas")
                )),
            };
        cada_una("decimales", &mut |l, c, v| {
            if !v.is_null() {
                c.decimales = decimales_de(l, v);
            }
        });
        cada_una("anchos", &mut |l, c, v| {
            c.ancho = ancho_de(l, v).unwrap_or(c.ancho);
        });
        cada_una("alineacion", &mut |l, c, v| c.lado = lado_de(l, v));
    }
}
