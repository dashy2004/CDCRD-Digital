//! Lo que el cálculo del giro y de las derivas necesita del libro y el contrato de la memoria no
//! trae: dónde está cada nudo, qué une cada columna y cada viga, cómo corrió cada caso espectral
//! y cuánto se movió cada nudo.
//!
//! Se lee aparte del resto del libro, y cada tabla por su cuenta: la que falta queda anotada en
//! `ausentes` y deja sin hacer solo lo que depende de ella. Las fuerzas van en tonf, las
//! longitudes en m y las aceleraciones en m/s², sea cual sea la unidad del libro.
//!
//! Los desplazamientos pueden venir dentro del libro, en la tabla «Joint Displacements», o en
//! archivos `.csv` y `.csv.gz` con las mismas columnas. Solo se guardan los casos que se piden.
//! Las tablas de geometría también pueden venir sueltas, una por archivo (`sueltas`).

mod archivos;
mod hoja;
mod movimientos;
mod partes;
mod partes_muros;
mod sueltas;
mod sueltas_modelo;

#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_sueltas;

use std::collections::HashMap;
use std::path::Path;

use crate::{hojas, ErrorNucleo, Resultado};

pub use movimientos::Movimientos;
pub use sueltas::{tabla_suelta_de, TablasSueltas};

pub(crate) const PUNTOS: &str = "Point Object Connectivity";
pub(crate) const COLUMNAS: &str = "Column Object Connectivity";
pub(crate) const VIGAS: &str = "Beam Object Connectivity";
pub(crate) const LOSAS: &str = "Floor Object Connectivity";
pub(crate) const SECCIONES: &str = "Frame Assignments - Section Properties";
pub(crate) const AREAS: &str = "Area Assignments - Section Properties";
pub(crate) const ESPECTRALES: &str = "Load Case Definitions - Response Spectrum";
pub(crate) const MODOS: &str = "Response Spectrum Modal Info";
pub(crate) const FUERZAS: &str = "Story Forces";
pub(crate) const MAX_DERIVAS: &str = "Story Max Over Avg Drifts";
pub(crate) const MAX_DESPLAZAMIENTOS: &str = "Story Max Over Avg Displacements";
pub(crate) const DIAFRAGMAS: &str = "Diaphragm Definitions";
pub(crate) const MASAS_DE_NUDO: &str = "Assembled Joint Masses";
pub(crate) const DESPLAZAMIENTOS: &str = "Joint Displacements";
pub(crate) const RIOSTRAS: &str = "Brace Object Connectivity";
pub(crate) const MACHONES: &str = "Pier Section Properties";

/// Las tablas de este módulo, para decidir qué hojas del libro se cargan.
const TABLAS: [&str; 16] = [
    PUNTOS,
    COLUMNAS,
    VIGAS,
    LOSAS,
    SECCIONES,
    AREAS,
    ESPECTRALES,
    MODOS,
    FUERZAS,
    MAX_DERIVAS,
    MAX_DESPLAZAMIENTOS,
    DIAFRAGMAS,
    MASAS_DE_NUDO,
    DESPLAZAMIENTOS,
    RIOSTRAS,
    MACHONES,
];

/// Un nudo del modelo.
#[derive(Debug, Clone, PartialEq)]
pub struct Punto {
    pub x: f64,
    pub y: f64,
    pub z: f64,
    /// Piso al que ETABS lo asigna; el de la base no está en «Story Definitions».
    pub piso: String,
}

/// Una columna o una viga: los nudos de sus extremos y su sección.
#[derive(Debug, Clone, PartialEq)]
pub struct Barra {
    pub nombre: String,
    pub piso: String,
    pub i: String,
    pub j: String,
    /// Sección asignada; vacía si el libro no trae las asignaciones.
    pub seccion: String,
}

/// Un paño de piso: los nudos de su contorno, en orden.
#[derive(Debug, Clone, PartialEq)]
pub struct Losa {
    /// Nombre único del objeto, para buscar su sección; vacío si no se conoce.
    pub nombre: String,
    pub piso: String,
    pub puntos: Vec<String>,
}

/// Un machón de muro en un piso, de «Pier Section Properties». Los pares son abajo y arriba.
#[derive(Debug, Clone, PartialEq)]
pub struct Machon {
    pub piso: String,
    pub nombre: String,
    /// Ángulo del eje del muro con X, en grados: 0 es un muro en X y 90, uno en Y.
    pub angulo: f64,
    /// Largo del muro en planta, en m.
    pub ancho: [f64; 2],
    pub espesor: [f64; 2],
    /// Centro de la sección: x, y, z.
    pub centro: [[f64; 3]; 2],
}

/// Un objeto de área con su sección y su tipo («Slab», «Deck», «Wall»…).
#[derive(Debug, Clone, PartialEq)]
pub struct AreaAsignada {
    /// Nombre único del objeto; vacío si la tabla no lo trae.
    pub nombre: String,
    pub piso: String,
    pub seccion: String,
    pub tipo: String,
}

/// Cómo corrió un caso espectral.
#[derive(Debug, Clone, PartialEq)]
pub struct CasoEspectral {
    pub nombre: String,
    /// Direcciones cargadas, como las llama ETABS: «U1», «U2».
    pub cargas: Vec<String>,
    pub caso_modal: String,
    /// «CQC», «SRSS»…
    pub combinacion: String,
    /// Fracción de la dimensión del diafragma con que ETABS añade una torsión estática.
    pub excentricidad: f64,
    /// Ángulo de la carga, en grados.
    pub angulo: f64,
}

/// Un modo dentro de un caso espectral.
#[derive(Debug, Clone, PartialEq)]
pub struct ModoEspectral {
    pub caso: String,
    pub modo: i64,
    pub periodo: f64,
    pub amortiguamiento: f64,
    /// Aceleración espectral con que corrió, en m/s², en U1 y en U2.
    pub aceleracion: [f64; 2],
    /// Amplitud modal, en m, en U1 y en U2.
    pub amplitud: [f64; 2],
}

/// El cortante y el momento torsor de un caso al pie de un piso, en tonf y tonf·m.
#[derive(Debug, Clone, PartialEq)]
pub struct FuerzaDePiso {
    pub piso: String,
    pub caso: String,
    pub vx: f64,
    pub vy: f64,
    pub t: f64,
}

/// El cociente entre el máximo y el promedio que ETABS da para un piso y un caso.
#[derive(Debug, Clone, PartialEq)]
pub struct MaxSobrePromedio {
    pub piso: String,
    pub caso: String,
    /// «X» o «Y».
    pub direccion: String,
    pub cociente: f64,
    /// El máximo de la tabla, en m; `None` si es de derivas o la tabla no lo trae.
    pub maximo: Option<f64>,
    /// Si es de derivas; si no, de desplazamientos.
    pub de_derivas: bool,
}

/// Lo leído para el giro y las derivas. Lo que no está en el libro queda vacío y en `ausentes`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Sismica {
    pub puntos: HashMap<String, Punto>,
    pub columnas: Vec<Barra>,
    pub vigas: Vec<Barra>,
    /// Largo de cada columna, viga o riostra según su tabla, en m, por su nombre único.
    pub largos_de_barra: HashMap<String, f64>,
    /// Riostras, de «Brace Object Connectivity»; vacío si el libro no la trae.
    pub riostras: Vec<Barra>,
    /// `None` si el libro no trae «Pier Section Properties».
    pub machones: Option<Vec<Machon>>,
    /// Los objetos de área con su sección; vacío si no está la tabla de asignaciones.
    pub areas: Vec<AreaAsignada>,
    /// `None` si el libro no trae «Floor Object Connectivity».
    pub losas: Option<Vec<Losa>>,
    /// Pisos con algún objeto de área que es losa; `None` si no está la tabla de asignaciones.
    pub pisos_con_losa: Option<Vec<String>>,
    pub espectrales: Vec<CasoEspectral>,
    pub modos: Vec<ModoEspectral>,
    pub fuerzas_de_piso: Vec<FuerzaDePiso>,
    pub max_sobre_promedio: Vec<MaxSobrePromedio>,
    /// Nombre de cada diafragma y su rigidez, como la escribe ETABS.
    pub diafragmas: Vec<(String, String)>,
    /// Masa de cada nudo en X, en tonf·s²/m; `None` si no está «Assembled Joint Masses».
    pub masas_de_nudo: Option<Vec<(String, f64)>>,
    pub movimientos: Movimientos,
    /// La unidad declarada de los desplazamientos, si vienen de archivos y no del libro.
    pub unidad_declarada: Option<String>,
    /// Tablas de este módulo que el libro no trae o trae vacías.
    pub ausentes: Vec<&'static str>,
    /// Lo que conviene saber de la lectura y no impide usarla.
    pub avisos: Vec<String>,
}

impl Sismica {
    pub fn falta(&self, tabla: &str) -> bool {
        self.ausentes.contains(&tabla)
    }
}

/// De dónde salen los desplazamientos cuando no van en el libro.
#[derive(Debug, Clone, PartialEq)]
pub struct Archivos<'a> {
    pub rutas: Vec<std::path::PathBuf>,
    /// Unidad de longitud de sus columnas de desplazamiento.
    pub unidad: &'a str,
}

fn error(mensaje: impl Into<String>) -> ErrorNucleo {
    ErrorNucleo::Entrada(mensaje.into())
}

/// Lee del libro lo que hace falta para el giro y las derivas. De los desplazamientos solo
/// guarda los casos que `interesa` acepta.
pub fn leer_sismica(
    ruta: &Path,
    archivos: Option<&Archivos>,
    sueltas: Option<&TablasSueltas>,
    interesa: &dyn Fn(&str) -> bool,
) -> Resultado<Sismica> {
    let del_libro = archivos.is_none();
    let quiere = |hoja: &hojas::Hoja| {
        hoja::titulo_de(hoja)
            .is_some_and(|t| TABLAS.contains(&t.as_str()) && (del_libro || t != DESPLAZAMIENTOS))
    };
    let mut libro = hojas::abrir_exportacion(ruta, &quiere)?;
    let (puestas, de_las_sueltas) = match sueltas {
        Some(tablas) => sueltas::anadir(&mut libro, tablas)?,
        None => (Vec::new(), Vec::new()),
    };
    let leer = || {
        let mut s = partes::leer(&libro)?;
        match archivos {
            Some(a) => {
                s.unidad_declarada = Some(a.unidad.trim().to_owned());
                for archivo in &a.rutas {
                    archivos::leer(archivo, a.unidad, interesa, &mut s.movimientos)?;
                }
            }
            None => match hoja::Tabla::de(&libro, DESPLAZAMIENTOS)? {
                Some(tabla) => movimientos::de_tabla(&tabla, interesa, &mut s.movimientos)?,
                None => s.ausentes.push(DESPLAZAMIENTOS),
            },
        }
        Ok(s)
    };
    let mut s = leer().map_err(|e: ErrorNucleo| ErrorNucleo::formato(ruta, e))?;
    sueltas_modelo::del_mismo_modelo(&s, &puestas)?;
    s.avisos.extend(de_las_sueltas);
    if !puestas.is_empty() {
        s.avisos.push(format!(
            "Estas tablas se leyeron de archivos sueltos, además del libro: {}.",
            puestas.join(", ")
        ));
    }
    Ok(s)
}
