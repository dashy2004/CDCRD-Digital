//! Capítulos propios de la memoria: texto, ecuaciones, figuras, tablas y ejemplos escritos en
//! archivos JSON, con los datos en archivos aparte (JSON o CSV).
//!
//! Aquí se leen y se comprueban; `memoria::propios` los escribe. Todo lo que está mal en el
//! contenido se reúne en un solo error, para corregirlo de una vez.

mod archivos;
mod bloques;
pub(crate) mod citas;
mod comprobar;
mod csv;
mod ejemplo;
mod fuentes;
mod lector;
mod memoria;
mod numeros;
#[cfg(test)]
mod pruebas;
mod simbolos;
mod tabla;
mod texto;
mod valor;

use std::path::{Path, PathBuf};

use crate::config::Memoria;
use crate::datos::leer_json;
use crate::docx::Ecuacion;
use crate::{ErrorNucleo, Resultado};

pub(crate) use archivos::{hallar, si_esta_fuera};
pub use comprobar::Operador;
use fuentes::Fuentes;
use lector::Lector;
pub(crate) use numeros::cuantos;
use numeros::Formato;

/// Filas de una tabla que caben en una página carta, con la letra y los márgenes de la
/// memoria y sin que ninguna celda ocupe dos renglones. Es una estimación.
pub const FILAS_POR_PAGINA: usize = 40;
/// Una tabla con `"anexo": "auto"` pasa al anexo si ocupa más páginas que estas.
pub const PAGINAS_EN_EL_CAPITULO: usize = 3;

/// Los capítulos propios ya comprobados, listos para escribirse.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Propios {
    pub capitulos: Vec<Capitulo>,
    /// Nombre y archivo de cada fuente de datos declarada.
    pub fuentes: Vec<(String, String)>,
    /// `memoria.json` con sus marcas `{{…}}` ya cambiadas, si llevaba alguna.
    pub memoria: Option<Memoria>,
    /// Textos escritos a mano que hablan de cumplir: no detienen la memoria y salen en sus
    /// observaciones.
    pub avisos: Vec<String>,
    /// Las claves que se pueden citar, cada una con su clase.
    claves: Vec<(Clase, String)>,
}

impl Propios {
    /// Las claves que se pueden citar, cada una con su clase.
    pub(crate) fn claves(&self) -> &[(Clase, String)] {
        &self.claves
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Capitulo {
    /// El título sin formato, para los mensajes.
    pub titulo: String,
    /// El título como se escribe: puede llevar datos y citas.
    pub titulo_escrito: Vec<Tramo>,
    /// Número que pide el capítulo; sin él, el que sigue al anterior.
    pub numero: Option<u32>,
    pub lugar: Lugar,
    pub provisional: bool,
    pub bloques: Vec<Bloque>,
    /// Nombre del archivo del capítulo, para los mensajes.
    pub archivo: String,
    /// Su carpeta: las figuras se buscan primero en ella.
    pub carpeta: PathBuf,
}

/// Dónde va un capítulo propio entre los que escribe el programa.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lugar {
    /// Tras la descripción del proyecto.
    DespuesDeProyecto,
    /// Tras las cargas y las losas, antes del primer edificio.
    AntesDeEdificio,
    /// Tras el último edificio.
    DespuesDeEdificio,
    /// Tras las verificaciones, antes de las observaciones.
    AlFinal,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Bloque {
    Seccion(Vec<Tramo>),
    Subseccion(Vec<Tramo>),
    Parrafo(Vec<Tramo>),
    Lista(Vec<Vec<Tramo>>),
    Nota(Vec<Tramo>),
    Aviso(Vec<Tramo>),
    Ecuacion {
        formula: Ecuacion,
        numerada: bool,
        clave: Option<String>,
    },
    Figura(Figura),
    Tabla(Tabla),
    Ejemplo(Box<Ejemplo>),
}

/// Un trozo de texto con una sola apariencia, una fórmula o una remisión.
#[derive(Debug, Clone, PartialEq)]
pub enum Tramo {
    Texto {
        texto: String,
        negrita: bool,
        cursiva: bool,
        /// El subíndice de un símbolo declarado en `simbolos`.
        subindice: bool,
    },
    Formula(Ecuacion),
    /// La cita de una ecuación, figura, tabla o ejemplo; se cambia por su nombre y su número.
    Referencia(String),
}

impl Tramo {
    /// Texto corriente, sin formato.
    pub fn texto(texto: impl Into<String>) -> Self {
        Self::Texto {
            texto: texto.into(),
            negrita: false,
            cursiva: false,
            subindice: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Figura {
    pub ruta: String,
    /// El título sin formato: texto alternativo de la imagen y nombre en los mensajes.
    pub titulo: String,
    pub titulo_escrito: Vec<Tramo>,
    pub ancho_cm: f64,
    pub fuente: Vec<Tramo>,
    pub clave: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lado {
    Izquierda,
    Centro,
    Derecha,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ColumnaDeTabla {
    pub titulo: Vec<Tramo>,
    /// Ancho relativo a los de las demás.
    pub ancho: f64,
    pub lado: Lado,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilaDeTabla {
    pub celdas: Vec<Vec<Tramo>>,
    pub resaltada: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Tabla {
    /// El título sin formato, para los mensajes.
    pub titulo: String,
    pub titulo_escrito: Vec<Tramo>,
    pub clave: Option<String>,
    pub columnas: Vec<ColumnaDeTabla>,
    pub filas: Vec<FilaDeTabla>,
    pub nota: Vec<Tramo>,
    pub en_anexo: bool,
    /// Tamaño de la letra, en puntos.
    pub letra: f64,
    /// Filas en que una columna de comprobación dio NO CUMPLE.
    pub no_cumplen: usize,
    /// Filas que una columna de comprobación no pudo comprobar por faltarle un dato.
    pub sin_comprobar: usize,
}

/// Un dato de un ejemplo: nombre, valor y unidad.
#[derive(Debug, Clone, PartialEq)]
pub struct Dato {
    pub nombre: Vec<Tramo>,
    pub valor: Vec<Tramo>,
    pub unidad: Vec<Tramo>,
}

/// Un paso: su explicación y sus renglones de fórmula. El resultado va al final del último.
#[derive(Debug, Clone, PartialEq)]
pub struct Paso {
    pub texto: Vec<Tramo>,
    pub renglones: Vec<Ecuacion>,
}

/// Lo que el programa comprobó: los dos números y el veredicto.
#[derive(Debug, Clone, PartialEq)]
pub struct Comprobacion {
    pub nombre: Vec<Tramo>,
    pub valor: String,
    pub limite: String,
    pub unidad: String,
    pub operador: Operador,
    pub cumple: bool,
}

/// El cotejo de lo calculado en el ejemplo con un valor guardado en los datos.
#[derive(Debug, Clone, PartialEq)]
pub struct Cotejo {
    pub nombre: Vec<Tramo>,
    pub calculado: String,
    pub guardado: String,
    /// Diferencia relativa al valor guardado y tolerancia, las dos en porcentaje.
    pub diferencia: String,
    pub tolerancia: String,
    pub coincide: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Ejemplo {
    /// El título sin formato, para los mensajes.
    pub titulo: String,
    pub titulo_escrito: Vec<Tramo>,
    pub clausula: Vec<Tramo>,
    pub clave: Option<String>,
    pub datos: Vec<Dato>,
    pub pasos: Vec<Paso>,
    pub comprobacion: Option<Comprobacion>,
    pub cotejo: Option<Cotejo>,
}

/// Clase de lo que se puede citar con `[[clave]]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clase {
    Ecuacion,
    Figura,
    Tabla,
    Ejemplo,
}

impl Clase {
    pub(crate) const TODAS: [Self; 4] = [Self::Ecuacion, Self::Figura, Self::Tabla, Self::Ejemplo];

    /// Lo que la distingue en una cita: `[[fig:clave]]`.
    pub(crate) fn prefijo(self) -> &'static str {
        match self {
            Self::Ecuacion => "ec",
            Self::Figura => "fig",
            Self::Tabla => "tab",
            Self::Ejemplo => "ej",
        }
    }

    /// Su nombre con el artículo indefinido.
    pub(crate) fn nombre(self) -> &'static str {
        match self {
            Self::Ecuacion => "una ecuación",
            Self::Figura => "una figura",
            Self::Tabla => "una tabla",
            Self::Ejemplo => "un ejemplo",
        }
    }
}

/// Lee y comprueba los capítulos que declara `memoria.json`. Las rutas relativas se buscan en
/// las carpetas, en orden. Si algo está mal, el error los dice todos.
pub fn leer(cfg: &Memoria, carpetas: &[PathBuf]) -> Resultado<Propios> {
    let mut errores = Vec::new();
    let formato = Formato::de(&cfg.formato_numeros).unwrap_or_else(|e| {
        errores.push(format!("memoria.json, {e}"));
        Formato::default()
    });
    let fuentes = Fuentes::leer(cfg, carpetas, &mut errores);
    let simbolos = simbolos::declarados(&cfg.simbolos, &mut errores);
    let mut lector = Lector::nuevo(&fuentes, formato, simbolos);
    if cfg.omitir_descripcion && cfg.capitulos.is_empty() {
        errores.push(
            "memoria.json: «omitir_descripcion» solo vale con capítulos propios: sin ellos nadie \
             describiría el proyecto"
                .to_owned(),
        );
    }
    let mut capitulos = Vec::new();
    for nombre in &cfg.capitulos {
        let Some(ruta) = hallar(nombre, carpetas) else {
            lector.errores.push(format!(
                "no se encontró el capítulo «{nombre}»{}",
                si_esta_fuera(nombre, carpetas)
            ));
            continue;
        };
        let archivo = nombre_de(&ruta);
        match leer_json(&ruta) {
            Ok(v) => {
                let carpeta = ruta.parent().unwrap_or(Path::new(""));
                capitulos.extend(bloques::capitulo(&mut lector, &v, &archivo, carpeta));
            }
            Err(e) => lector.errores.push(e.to_string()),
        }
    }
    // Después de los capítulos: sus textos pueden citar lo que estos declaran.
    let memoria = lector.memoria(cfg);
    lector.comprobar_citas();
    errores.append(&mut lector.errores);
    if errores.is_empty() {
        return Ok(Propios {
            capitulos,
            fuentes: fuentes.declaradas(),
            memoria,
            avisos: std::mem::take(&mut lector.avisos),
            claves: lector.claves(),
        });
    }
    let lista: Vec<String> = errores
        .iter()
        .enumerate()
        .map(|(i, e)| format!("  {}. {e}", i + 1))
        .collect();
    let cuenta = match errores.len() {
        1 => "un error".to_owned(),
        n => format!("{n} errores"),
    };
    Err(ErrorNucleo::Entrada(format!(
        "los capítulos propios tienen {cuenta}; la memoria no se generó:\n{}",
        lista.join("\n")
    )))
}

pub(crate) fn nombre_de(ruta: &Path) -> String {
    ruta.file_name().map_or_else(
        || ruta.display().to_string(),
        |n| n.to_string_lossy().into_owned(),
    )
}
