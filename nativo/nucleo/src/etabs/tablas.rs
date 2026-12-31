//! Las tablas ya leídas, con los números en toneladas y metros.

use super::campos::{Definicion, TABLAS};
use crate::hojas::recortar;

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Valor {
    Vacio,
    Numero(f64),
    Texto(String),
}

/// Una tabla del libro, solo con los campos que se usan.
#[derive(Debug, Clone)]
pub(super) struct Tabla {
    pub definicion: &'static Definicion,
    /// Código de diseño que lleva el nombre, o vacío.
    pub codigo: String,
    /// Hoja en que está, para los mensajes.
    pub hoja: String,
    /// Claves de los campos cuya columna no está en la hoja.
    pub sin_columna: Vec<&'static str>,
    /// Un valor por campo de la definición, en su orden.
    pub filas: Vec<Vec<Valor>>,
}

impl Tabla {
    /// Como la nombra ETABS, con su código de diseño.
    pub fn titulo(&self) -> String {
        match self.codigo.as_str() {
            "" => self.definicion.nombre.to_owned(),
            codigo => format!("{} - {codigo}", self.definicion.nombre),
        }
    }

    pub fn trae(&self, clave: &str) -> bool {
        !self.sin_columna.contains(&clave)
    }
}

/// Las tablas de un libro exportado por ETABS que hacen falta para la memoria.
#[derive(Debug, Clone, Default)]
pub struct Tablas {
    pub(super) archivo: String,
    pub(super) tablas: Vec<Tabla>,
    pub(super) avisos: Vec<String>,
}

#[derive(Clone, Copy)]
pub(super) struct Fila<'a> {
    tabla: &'a Tabla,
    valores: &'a [Valor],
}

impl<'a> Fila<'a> {
    fn valor(&self, clave: &str) -> &'a Valor {
        let campos = self.tabla.definicion.campos;
        let posicion = campos.iter().position(|c| c.clave == clave);
        debug_assert!(posicion.is_some(), "campo sin definir: {clave}");
        posicion
            .and_then(|i| self.valores.get(i))
            .unwrap_or(&Valor::Vacio)
    }

    /// El texto tal como está en la celda; `None` si está vacía.
    pub fn crudo(&self, clave: &str) -> Option<&'a str> {
        match self.valor(clave) {
            Valor::Texto(s) => Some(s),
            _ => None,
        }
    }

    pub fn texto(&self, clave: &str) -> &'a str {
        recortar(self.crudo(clave).unwrap_or_default())
    }

    pub fn numero(&self, clave: &str) -> Option<f64> {
        match self.valor(clave) {
            Valor::Numero(x) => Some(*x),
            _ => None,
        }
    }

    /// Cero si la celda está vacía. Las de un campo exigido no llegan hasta aquí.
    pub fn o_cero(&self, clave: &str) -> f64 {
        self.numero(clave).unwrap_or(0.0)
    }

    /// Los textos de toda la fila, en el orden de los campos.
    pub fn textos(&self) -> impl Iterator<Item = &'a str> {
        self.valores.iter().filter_map(|v| match v {
            Valor::Texto(s) => Some(s.as_str()),
            _ => None,
        })
    }
}

impl Tablas {
    /// Lo que conviene saber de la lectura y no impide usarla.
    pub fn avisos(&self) -> &[String] {
        &self.avisos
    }

    pub(super) fn avisar(&mut self, aviso: String) {
        self.avisos.push(aviso);
    }

    pub(super) fn tabla(&self, nombre: &str) -> Option<&Tabla> {
        debug_assert!(TABLAS.iter().any(|d| d.nombre == nombre));
        self.tablas.iter().find(|t| t.definicion.nombre == nombre)
    }

    /// Si la tabla está y trae alguna fila.
    pub(super) fn tiene(&self, nombre: &str) -> bool {
        self.tabla(nombre).is_some_and(|t| !t.filas.is_empty())
    }

    /// Las filas de una tabla; ninguna si no está.
    pub(super) fn filas(&self, nombre: &str) -> impl Iterator<Item = Fila<'_>> {
        self.tabla(nombre).into_iter().flat_map(|tabla| {
            let filas = tabla.filas.iter();
            filas.map(move |valores| Fila { tabla, valores })
        })
    }

    /// Como `filas`, con el valor de `clave`: una fila de continuación lo trae vacío y hereda
    /// el de la anterior.
    pub(super) fn arrastrando(
        &self,
        nombre: &str,
        clave: &'static str,
    ) -> impl Iterator<Item = (&str, Fila<'_>)> {
        self.filas(nombre).scan("", move |ultimo, fila| {
            if let Some(propio) = fila.crudo(clave) {
                *ultimo = propio;
            }
            Some((recortar(ultimo), fila))
        })
    }
}
