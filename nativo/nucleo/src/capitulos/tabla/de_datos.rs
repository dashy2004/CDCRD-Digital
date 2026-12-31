//! Tablas cuyas filas salen de un archivo de datos, una por elemento.

use serde_json::Value;

use super::columnas::{Columna, Origen, Termino};
use super::{sin_dato, Celda, Fila};
use crate::capitulos::bloques::Objeto;
use crate::capitulos::comprobar::veredicto;
use crate::capitulos::lector::Lector;
use crate::capitulos::valor::Valor;

/// Lo que se escribe en una fila que una comprobación no pudo comprobar.
pub(super) const SIN_COMPROBAR: &str = "sin comprobar";

/// Lo que vale en una fila un término de una comprobación.
enum Leido {
    Numero(f64),
    /// El dato está vacío o es una raya: no hay con qué comparar.
    Falta,
    /// No es un número ni un hueco; ya quedó anotado.
    Error,
}

impl Lector<'_> {
    pub(super) fn tabla_de_datos(
        &mut self,
        o: &Objeto,
        datos: &Value,
    ) -> Option<(Vec<Columna>, Vec<Fila>)> {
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
            sin_comprobar: false,
        };
        for c in columnas {
            let lugar = format!("fila {rotulo}, columna «{}»", c.nombre);
            let celda = match &c.origen {
                Origen::Escrita => Celda::hueco(),
                Origen::Nombre => self.celda_de_texto(nombre, false),
                Origen::Campo(campo) => {
                    let tramos: Vec<&str> = campo.split('.').collect();
                    let valor = elemento.buscar(&tramos).ok();
                    self.celda_de_dato(valor, c.decimales, c.vacio.as_deref(), &lugar)
                }
                Origen::Veredicto {
                    valor,
                    operador,
                    limite,
                } => {
                    let valor = self.termino(valor, elemento, &lugar);
                    let limite = self.termino(limite, elemento, &lugar);
                    match (valor, limite) {
                        (Leido::Numero(v), Leido::Numero(l)) => {
                            let cumple = operador.cumple(v, l);
                            fila.no_cumple |= !cumple;
                            fila.resaltada |= !cumple;
                            self.celda_de_texto(veredicto(cumple), false)
                        }
                        (Leido::Error, _) | (_, Leido::Error) => Celda::hueco(),
                        // Sin uno de los dos números no hay veredicto: nunca CUMPLE.
                        _ => {
                            fila.sin_comprobar = true;
                            fila.resaltada = true;
                            self.celda_de_texto(SIN_COMPROBAR, true)
                        }
                    }
                }
            };
            fila.celdas.push(celda);
        }
        fila
    }

    /// El número de un término: fijo, o el del campo de la fila.
    fn termino(&mut self, termino: &Termino, elemento: &Valor, lugar: &str) -> Leido {
        let campo = match termino {
            Termino::Fijo(x) => return Leido::Numero(*x),
            Termino::Campo(campo) => campo,
        };
        let tramos: Vec<&str> = campo.split('.').collect();
        let problema = match elemento.buscar(&tramos) {
            Ok(Valor::Numero(x, _)) if x.is_finite() => return Leido::Numero(*x),
            Ok(valor) if sin_dato(valor) => return Leido::Falta,
            // Con decimales, lo que no es un número dice por qué no lo es.
            Ok(valor) => match self.escribir(valor, Some(0)) {
                Err(e) => e,
                Ok(_) => "no es un número".to_owned(),
            },
            Err(_) => format!("la fila no tiene el campo «{campo}»"),
        };
        self.error(format!("{lugar}: {problema}"));
        Leido::Error
    }
}

fn primera_columna(fila: &Valor) -> Option<&Valor> {
    match fila {
        Valor::Grupo(g) => g.values().next(),
        _ => None,
    }
}
