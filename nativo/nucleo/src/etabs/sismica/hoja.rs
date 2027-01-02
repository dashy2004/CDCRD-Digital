//! Una tabla del libro leída por sus encabezados, con las unidades de su tercera fila.

use crate::etabs::unidades::{factor, Factor, Magnitud};
use crate::hojas::{real_como_texto, recortar, Celda, Hoja, Libro};
use crate::Resultado;

use super::error;

const MARCA: &str = "TABLE:";
pub(super) const ENCABEZADOS: usize = 1;
pub(super) const UNIDADES: usize = 2;
pub(super) const DATOS: usize = 3;

/// Nombre de la tabla que declara la primera celda de una hoja.
pub(super) fn titulo_de(hoja: &Hoja) -> Option<String> {
    let Celda::Texto(primera) = hoja.first()?.first()? else {
        return None;
    };
    let nombre = recortar(primera).strip_prefix(MARCA)?;
    Some(nombre.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// Un encabezado sin espacios ni mayúsculas: ETABS escribe «Unique Name» en una tabla y
/// «UniqueName» en otra.
pub(super) fn llano(encabezado: &str) -> String {
    let letras = encabezado.chars().filter(|c| c.is_alphanumeric());
    letras.flat_map(char::to_lowercase).collect()
}

pub(super) fn como_texto(celda: &Celda) -> String {
    match celda {
        Celda::Vacia | Celda::Error => String::new(),
        Celda::Entero(i) => i.to_string(),
        Celda::Real(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{x:.0}"),
        Celda::Real(x) => real_como_texto(*x),
        Celda::Texto(s) => recortar(s).to_owned(),
        Celda::Logico(true) => "Yes".into(),
        Celda::Logico(false) => "No".into(),
        Celda::Fecha(f) => f.texto().to_owned(),
    }
}

fn vacia(celda: &Celda) -> bool {
    como_texto(celda).is_empty()
}

pub(super) struct Tabla<'a> {
    pub nombre: &'static str,
    hoja: &'a Hoja,
    encabezados: Vec<String>,
}

/// Una columna de números con el factor que la lleva a tonf, m y s.
#[derive(Clone, Copy)]
pub(super) struct Numerica {
    posicion: usize,
    factor: Factor,
}

impl<'a> Tabla<'a> {
    /// La tabla con ese nombre, si el libro la trae con alguna fila. Dos hojas con la misma
    /// tabla son un error.
    pub fn de(libro: &'a Libro, nombre: &'static str) -> Resultado<Option<Self>> {
        let mut suyas = libro
            .hojas()
            .filter(|(_, hoja)| titulo_de(hoja).as_deref() == Some(nombre));
        let Some((_, hoja)) = suyas.next() else {
            return Ok(None);
        };
        if suyas.next().is_some() {
            return Err(error(format!(
                "la tabla «{nombre}» está dos veces en el libro"
            )));
        }
        let fila = hoja.get(ENCABEZADOS).map_or(&[][..], Vec::as_slice);
        let tabla = Self {
            nombre,
            hoja,
            encabezados: fila.iter().map(|c| llano(&como_texto(c))).collect(),
        };
        let con_filas = tabla.filas().next().is_some();
        Ok(con_filas.then_some(tabla))
    }

    /// Las filas de datos que traen algo.
    pub fn filas(&self) -> impl Iterator<Item = &'a [Celda]> + '_ {
        let datos = self.hoja.iter().skip(DATOS).map(Vec::as_slice);
        datos.filter(|fila| !fila.iter().all(vacia))
    }

    fn posicion(&self, nombres: &[&str]) -> Option<usize> {
        let llanos: Vec<String> = nombres.iter().map(|n| llano(n)).collect();
        self.encabezados.iter().position(|e| llanos.contains(e))
    }

    /// Las columnas cuyo encabezado empieza así, en su orden: «UniquePt1», «UniquePt2»…
    pub fn posiciones_con_prefijo(&self, prefijo: &str) -> Vec<usize> {
        let prefijo = llano(prefijo);
        let con = |(_, e): &(usize, &String)| e.starts_with(&prefijo);
        let columnas = self.encabezados.iter().enumerate().filter(con);
        columnas.map(|(i, _)| i).collect()
    }

    /// La columna de texto con alguno de esos encabezados; que falte es un error.
    pub fn texto(&self, nombres: &[&str]) -> Resultado<usize> {
        self.posicion(nombres).ok_or_else(|| {
            error(format!(
                "la tabla «{}» no trae la columna «{}»",
                self.nombre, nombres[0]
            ))
        })
    }

    /// La columna de texto, si está.
    pub fn texto_opcional(&self, nombres: &[&str]) -> Option<usize> {
        self.posicion(nombres)
    }

    /// La columna de números de esa magnitud, con su unidad; que falte es un error.
    pub fn numero(&self, nombres: &[&str], magnitud: Magnitud) -> Resultado<Numerica> {
        let posicion = self.texto(nombres)?;
        let unidades = self.hoja.get(UNIDADES).map_or(&[][..], Vec::as_slice);
        let unidad = unidades.get(posicion).map(como_texto).unwrap_or_default();
        let factor = factor(&unidad, magnitud).map_err(|_| {
            error(format!(
                "la tabla «{}» trae la columna «{}» en «{unidad}», que no es una unidad de ese dato",
                self.nombre, nombres[0]
            ))
        })?;
        Ok(Numerica { posicion, factor })
    }

    pub fn falla(&self, causa: impl std::fmt::Display) -> crate::ErrorNucleo {
        error(format!(
            "la tabla «{}» no se puede leer: {causa}",
            self.nombre
        ))
    }
}

/// El texto de una celda; vacío si no está.
pub(super) fn texto_en(fila: &[Celda], posicion: usize) -> String {
    fila.get(posicion).map(como_texto).unwrap_or_default()
}

impl Numerica {
    /// El número de la celda, en tonf, m y s; `None` si está vacía.
    pub fn en(self, fila: &[Celda], tabla: &Tabla) -> Resultado<Option<f64>> {
        let numero = match fila.get(self.posicion) {
            None | Some(Celda::Vacia) => return Ok(None),
            Some(Celda::Entero(i)) => *i as f64,
            Some(Celda::Real(x)) => *x,
            Some(Celda::Texto(s)) if recortar(s).is_empty() => return Ok(None),
            Some(Celda::Texto(s)) => recortar(s)
                .parse()
                .map_err(|_| tabla.falla(format!("«{s}» no es un número")))?,
            Some(otra) => {
                return Err(tabla.falla(format!("«{}» no es un número", como_texto(otra))))
            }
        };
        if !numero.is_finite() {
            return Err(tabla.falla("trae un número que no es finito"));
        }
        Ok(Some(self.factor.aplicar(numero)))
    }

    /// Como `en`, para un dato que no puede faltar.
    pub fn exigido(self, fila: &[Celda], tabla: &Tabla, que: &str) -> Resultado<f64> {
        self.en(fila, tabla)?
            .ok_or_else(|| tabla.falla(format!("una fila no trae «{que}»")))
    }
}
