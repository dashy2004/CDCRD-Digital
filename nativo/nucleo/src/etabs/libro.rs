//! Del libro de Excel a las tablas: qué hoja es cada una, qué columna es cada campo y en qué
//! unidades está.

use std::fmt::Display;

use super::campos::{definicion_de, Campo, Clase, Definicion, Presencia, MUROS, MUROS_PREF};
use super::tablas::{Tabla, Tablas, Valor};
use super::unidades::{factor, Factor, Falla};
use super::vacias::exigido_vacio;
use super::{avisos, error, COMO_EXPORTAR};
use crate::hojas::{real_como_texto, recortar, Celda, Hoja, Libro};
use crate::Resultado;

const MARCA: &str = "TABLE:";
/// Filas, desde 0, de los encabezados y de las unidades; después van los datos.
const ENCABEZADOS: usize = 1;
const UNIDADES: usize = 2;
const DATOS: usize = 3;
/// Muros mixtos de acero y concreto: su resumen no trae ninguno de los campos que se usan.
const MUROS_COMPUESTOS: &str = "Composite";

/// Qué tabla se está leyendo, para los mensajes.
struct Sitio<'a> {
    tabla: &'a str,
    codigo: &'a str,
    hoja: &'a str,
}

impl Sitio<'_> {
    fn falla<T>(&self, causa: impl Display) -> Resultado<T> {
        Err(error(format!(
            "la tabla «{}» (hoja «{}») {causa}",
            self.tabla, self.hoja
        )))
    }

    /// `fila` se cuenta desde 0; en el mensaje va el número que muestra Excel.
    fn en_fila<T>(&self, fila: usize, causa: impl Display) -> Resultado<T> {
        self.falla(format!("no se puede leer en la fila {}: {causa}", fila + 1))
    }
}

/// Una columna de la hoja que se usa; las de texto no tienen factor.
struct Columna {
    posicion: usize,
    factor: Option<Factor>,
}

impl Tablas {
    /// Lee las tablas de un libro exportado por ETABS. `archivo` es el nombre del libro.
    pub fn de_libro(libro: &Libro, archivo: &str) -> Resultado<Self> {
        let mut tablas = Self {
            archivo: archivo.to_owned(),
            ..Self::default()
        };
        let mut ajenas = Vec::new();
        let mut alguna = false;
        for (nombre, hoja) in libro.hojas() {
            let Some(titulo) = titulo_de(hoja) else {
                if !hoja.iter().all(|f| fila_vacia(f)) {
                    ajenas.push(format!("«{nombre}»"));
                }
                continue;
            };
            alguna = true;
            if let Some((definicion, codigo)) = definicion_de(&titulo) {
                let sitio = Sitio {
                    tabla: &titulo,
                    codigo,
                    hoja: nombre,
                };
                tablas.agregar(definicion, &sitio, hoja)?;
            }
        }
        if !alguna {
            return Err(error(format!(
                "ninguna hoja es una tabla de ETABS: la celda A1 debe decir «{MARCA} …». {COMO_EXPORTAR}"
            )));
        }
        if !ajenas.is_empty() {
            tablas.avisar(format!(
                "El libro trae hojas que no son tablas de ETABS y no se leyeron: {}.",
                ajenas.join(", ")
            ));
        }
        tablas.elegir_preferencias();
        avisos::revisar(&mut tablas);
        Ok(tablas)
    }

    fn agregar(
        &mut self,
        definicion: &'static Definicion,
        sitio: &Sitio,
        celdas: &Hoja,
    ) -> Resultado<()> {
        if definicion.nombre == MUROS && sitio.codigo.ends_with(MUROS_COMPUESTOS) {
            self.avisar(format!(
                "La tabla «{}» es de muros compuestos y no se incluye.",
                sitio.tabla
            ));
            return Ok(());
        }
        self.sin_repetir(definicion, sitio)?;
        let (sin_columna, filas) = self.leer_filas(definicion, sitio, celdas)?;
        self.tablas.push(Tabla {
            definicion,
            codigo: sitio.codigo.to_owned(),
            hoja: sitio.hoja.to_owned(),
            sin_columna,
            filas,
        });
        Ok(())
    }

    fn sin_repetir(&self, definicion: &Definicion, sitio: &Sitio) -> Resultado<()> {
        let mut iguales = self
            .tablas
            .iter()
            .filter(|t| t.definicion.nombre == definicion.nombre);
        // ETABS exporta unas preferencias por cada código: se elige después.
        let otra = iguales.find(|t| definicion.nombre != MUROS_PREF || t.codigo == sitio.codigo);
        match otra {
            None => Ok(()),
            Some(t) if t.codigo == sitio.codigo => sitio.falla(format!(
                "está dos veces en el libro; la otra es la hoja «{}»",
                t.hoja
            )),
            Some(t) => sitio.falla(format!(
                "está también con el código {}, en la hoja «{}»: deje solo la del diseño vigente",
                t.codigo, t.hoja
            )),
        }
    }

    /// Las claves sin columna y los valores de cada fila.
    fn leer_filas(
        &mut self,
        definicion: &'static Definicion,
        sitio: &Sitio,
        celdas: &Hoja,
    ) -> Resultado<(Vec<&'static str>, Vec<Vec<Valor>>)> {
        let unidades = celdas.get(UNIDADES).map_or(&[][..], Vec::as_slice);
        if unidades.iter().any(|c| numero_de(c).is_some()) {
            return sitio.falla("no trae la fila de unidades: la tercera ya tiene datos");
        }
        let datos = || {
            let filas = celdas.iter().enumerate().skip(DATOS);
            filas.filter(|(_, f)| !fila_vacia(f))
        };
        if datos().next().is_none() {
            return Ok((Vec::new(), Vec::new()));
        }
        let encabezados = encabezados_de(celdas);
        let mut columnas = Vec::with_capacity(definicion.campos.len());
        for campo in definicion.campos {
            let columna = columna_de(campo, &encabezados, celdas, sitio)?;
            if columna.is_none() && campo.presencia == Presencia::Avisar {
                self.avisar(format!(
                    "La tabla «{}» no trae la columna «{}»: ese dato queda vacío.",
                    sitio.tabla,
                    campo.visible()
                ));
            }
            columnas.push(columna);
        }
        let campos = definicion.campos.iter().zip(&columnas);
        let sin_columna: Vec<&'static str> = campos
            .filter(|(_, c)| c.is_none())
            .map(|(c, _)| c.clave)
            .collect();
        let leer = |(i, fila): (usize, &Vec<Celda>)| {
            sin_sobrantes(fila, &encabezados, i, sitio)?;
            let campos = definicion.campos.iter().zip(&columnas);
            let valores = campos
                .map(|(campo, columna)| match columna {
                    Some(c) => valor_de(campo, c, fila, i, sitio),
                    None => Ok(Valor::Vacio),
                })
                .collect::<Resultado<Vec<_>>>()?;
            match exigido_vacio(definicion, &valores) {
                None => Ok(valores),
                Some(c) if sin_columna.contains(&c.clave) => {
                    sitio.falla(format!("no trae la columna «{}»", c.visible()))
                }
                Some(c) => sitio.en_fila(
                    i,
                    format!("la celda de la columna «{}» está vacía", c.visible()),
                ),
            }
        };
        let filas = datos().map(leer).collect::<Resultado<_>>()?;
        Ok((sin_columna, filas))
    }

    /// Deja solo las preferencias del código con que se diseñaron los muros.
    fn elegir_preferencias(&mut self) {
        // CSI no escribe igual el código en las dos tablas: «CSA A23-3-19» y «CSA A233-19».
        let sin_signos =
            |s: &str| -> String { s.chars().filter(|c| c.is_alphanumeric()).collect() };
        let del_diseno = self.tabla(MUROS).map(|t| sin_signos(&t.codigo));
        self.tablas.retain(|t| {
            t.definicion.nombre != MUROS_PREF || del_diseno == Some(sin_signos(&t.codigo))
        });
    }
}

/// Si la hoja es una de las tablas que se usan; basta con su primera fila.
pub(super) fn hace_falta(hoja: &Hoja) -> bool {
    titulo_de(hoja).is_some_and(|t| definicion_de(&t).is_some())
}

/// Nombre de la tabla que declara la primera celda.
fn titulo_de(hoja: &Hoja) -> Option<String> {
    let Celda::Texto(primera) = hoja.first()?.first()? else {
        return None;
    };
    let nombre = recortar(primera).strip_prefix(MARCA)?;
    Some(nombre.split_whitespace().collect::<Vec<_>>().join(" "))
}

fn esta_vacia(c: &Celda) -> bool {
    match c {
        Celda::Vacia | Celda::Error => true,
        Celda::Texto(s) => recortar(s).is_empty(),
        _ => false,
    }
}

fn fila_vacia(fila: &[Celda]) -> bool {
    fila.iter().all(esta_vacia)
}

fn encabezados_de(celdas: &Hoja) -> Vec<String> {
    let fila = celdas.get(ENCABEZADOS).map_or(&[][..], Vec::as_slice);
    fila.iter()
        .map(|c| recortar(&como_texto(c)).to_owned())
        .collect()
}

fn columna_de(
    campo: &Campo,
    encabezados: &[String],
    celdas: &Hoja,
    sitio: &Sitio,
) -> Resultado<Option<Columna>> {
    let mut iguales = encabezados
        .iter()
        .enumerate()
        .filter(|(_, e)| campo.se_llama(e, sitio.codigo));
    let Some((posicion, encabezado)) = iguales.next() else {
        if campo.presencia.es_exigida() {
            return sitio.falla(format!("no trae la columna «{}»", campo.visible()));
        }
        return Ok(None);
    };
    if iguales.next().is_some() {
        return sitio.falla(format!("repite la columna «{encabezado}»"));
    }
    let unidad = celdas.get(UNIDADES).and_then(|f| f.get(posicion));
    let unidad = unidad.map(como_texto).unwrap_or_default();
    let factor = match campo.clase {
        Clase::Texto | Clase::Marca => None,
        Clase::Numero(magnitud) => match factor(&unidad, magnitud) {
            Ok(f) => Some(f),
            // Una columna sin ningún valor no necesita unidad.
            Err(_) if columna_vacia(celdas, posicion) => Some(Factor::UNO),
            Err(falla) => return sitio.falla(causa_de(falla, encabezado, &unidad)),
        },
    };
    // Bajo una columna de texto no puede haber unidad: si la hay, esa fila son datos.
    if campo.clase == Clase::Texto && !recortar(&unidad).is_empty() {
        return sitio.falla(format!(
            "no trae la fila de unidades: en la tercera, la columna «{encabezado}» dice «{unidad}»"
        ));
    }
    Ok(Some(Columna { posicion, factor }))
}

fn causa_de(falla: Falla, encabezado: &str, unidad: &str) -> String {
    match falla {
        Falla::SinUnidad => {
            format!("no trae unidad en la tercera fila para la columna «{encabezado}»")
        }
        Falla::Desconocida => {
            format!("trae la columna «{encabezado}» en «{unidad}», una unidad desconocida")
        }
        Falla::OtraMagnitud => {
            format!("trae la columna «{encabezado}» en «{unidad}», que no mide ese dato")
        }
    }
}

fn columna_vacia(celdas: &Hoja, posicion: usize) -> bool {
    let datos = celdas.iter().skip(DATOS);
    datos.filter_map(|f| f.get(posicion)).all(esta_vacia)
}

/// Un dato bajo una columna sin nombre es señal de una fila corrida.
fn sin_sobrantes(
    celdas: &[Celda],
    encabezados: &[String],
    fila: usize,
    sitio: &Sitio,
) -> Resultado<()> {
    let sin_nombre = |i: usize| encabezados.get(i).is_none_or(String::is_empty);
    let mut sobran = celdas
        .iter()
        .enumerate()
        .filter(|(i, c)| sin_nombre(*i) && !esta_vacia(c));
    match sobran.next() {
        None => Ok(()),
        Some((_, c)) => sitio.en_fila(
            fila,
            format!("«{}» está en una columna sin encabezado", como_texto(c)),
        ),
    }
}

fn valor_de(
    campo: &Campo,
    columna: &Columna,
    celdas: &[Celda],
    fila: usize,
    sitio: &Sitio,
) -> Resultado<Valor> {
    let Some(celda) = celdas.get(columna.posicion) else {
        if campo.presencia == Presencia::Completa {
            let nombre = campo.visible();
            return sitio.en_fila(fila, format!("termina antes de la columna «{nombre}»"));
        }
        return Ok(Valor::Vacio);
    };
    let Some(factor) = columna.factor else {
        let texto = como_texto(celda);
        return Ok(if texto.is_empty() {
            Valor::Vacio
        } else {
            Valor::Texto(texto)
        });
    };
    if esta_vacia(celda) {
        return Ok(Valor::Vacio);
    }
    match numero_de(celda) {
        Some(x) => Ok(Valor::Numero(factor.aplicar(x))),
        None => sitio.en_fila(
            fila,
            format!(
                "en la columna «{}», «{}» no es un número",
                campo.visible(),
                como_texto(celda)
            ),
        ),
    }
}

fn numero_de(celda: &Celda) -> Option<f64> {
    let numero: f64 = match celda {
        Celda::Entero(i) => *i as f64,
        Celda::Real(x) => *x,
        Celda::Texto(s) => recortar(s).parse().ok()?,
        _ => return None,
    };
    numero.is_finite().then_some(numero)
}

/// El texto que daría la API: el libro guarda como número un nombre que parece un número.
fn como_texto(celda: &Celda) -> String {
    match celda {
        Celda::Vacia | Celda::Error => String::new(),
        Celda::Entero(i) => i.to_string(),
        Celda::Real(x) if x.fract() == 0.0 && x.abs() < 1e15 => format!("{x:.0}"),
        Celda::Real(x) => real_como_texto(*x),
        Celda::Texto(s) => s.clone(),
        Celda::Logico(true) => "Yes".into(),
        Celda::Logico(false) => "No".into(),
        Celda::Fecha(f) => f.texto().to_owned(),
    }
}
