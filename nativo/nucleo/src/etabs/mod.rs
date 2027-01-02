//! Resultados de un edificio, leídos del libro de Excel que exporta ETABS (Display > Show
//! Tables > Export to Excel), sin ETABS ni COM. Réplica de `etabs_de`, de `fuentes_etabs.py`.
//!
//! Dos pasos: [`Tablas::de_libro`] reconoce las tablas y las pasa a toneladas y metros, y
//! [`de_tablas`] las resume en el contrato de la memoria.
//!
//! Diferencias con el motor en Python, que pregunta a ETABS:
//!
//! - Un texto donde va un número es un error, y también una celda vacía o una fórmula sin
//!   calcular en un dato que ETABS siempre da; el Python los toma por cero.
//! - Una unidad desconocida, una columna que falta, una fila cortada o una tabla repetida son
//!   errores. Lo que no impide leer el resto queda en los avisos, como una exportación a medias.
//! - Sin la tabla de patrones no se sabe si hay viento; el Python dice que no.
//! - El diseño es el que tenga el modelo al exportar: aquí no se corre nada.

mod avisos;
mod campos;
mod contrato;
mod definicion;
mod diseno;
mod incompletas;
mod libro;
mod mensajes;
mod muros;
mod resultados;
mod sismica;
mod tablas;
mod unidades;
mod vacias;

use std::path::Path;

use crate::{hojas, ErrorNucleo, Resultado};
use campos::{BASE, CORTANTES, DERIVAS, MODAL, PISOS, PROGRAMA, PROYECTO};
pub use contrato::{
    Columnas, Combinacion, DisenoMuros, EstadoDiseno, Etabs, Mapa, Modo, Muros, MurosDisenados,
    Nudos, Patron, Pila, Reaccion, SeccionArea, SeccionPortico, SismoEstatico, Vigas,
};
pub(crate) use diseno::EXCEDE as NUDO_EXCEDE;
pub use sismica::{
    leer_sismica, tabla_suelta_de, Archivos, AreaAsignada, Barra, CasoEspectral, FuerzaDePiso,
    Losa, Machon, MaxSobrePromedio, ModoEspectral, Movimientos, Punto, Sismica, TablasSueltas,
};
pub use tablas::Tablas;

const OBLIGATORIAS: [&str; 5] = [PISOS, BASE, DERIVAS, CORTANTES, MODAL];
pub(crate) const COMO_EXPORTAR: &str =
    "En ETABS, con el modelo analizado y diseñado: Display > Show Tables, \
    marque las tablas, seleccione todos los casos de carga y use Export to Excel";
const ORIGEN: &str = "exportado de ETABS";
const PROGRAMA_ESPERADO: &str = "ETABS";

/// Lo leído de un libro y lo que conviene revisar.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lectura {
    pub etabs: Etabs,
    pub avisos: Vec<String>,
}

fn error(mensaje: impl Into<String>) -> ErrorNucleo {
    ErrorNucleo::Entrada(mensaje.into())
}

/// Lee el libro de tablas que exporta ETABS.
pub fn leer_libro(ruta: &Path) -> Resultado<Lectura> {
    let libro = hojas::abrir_exportacion(ruta, &libro::hace_falta)?;
    let archivo = ruta
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default();
    let leer = || {
        let tablas = Tablas::de_libro(&libro, &archivo)?;
        let avisos = tablas.avisos().to_vec();
        Ok(Lectura {
            etabs: de_tablas(tablas)?,
            avisos,
        })
    };
    leer().map_err(|e: ErrorNucleo| ErrorNucleo::formato(ruta, e))
}

/// Resume las tablas en la clave `etabs` de un bloque.
pub fn de_tablas(tablas: Tablas) -> Resultado<Etabs> {
    let programa = tablas.filas(PROGRAMA).next();
    let del_programa = |clave| programa.map_or("", |f| f.texto(clave));
    match del_programa("ProgramName") {
        "" | PROGRAMA_ESPERADO => {}
        otro => return Err(error(format!("las tablas son de {otro}, no de ETABS"))),
    }
    let faltan: Vec<&str> = OBLIGATORIAS
        .into_iter()
        .filter(|t| !tablas.tiene(t))
        .collect();
    if !faltan.is_empty() {
        return Err(error(format!(
            "faltan tablas o vinieron vacías: {}. {COMO_EXPORTAR}",
            faltan.join(", ")
        )));
    }
    let version = match del_programa("Version") {
        "" => PROGRAMA_ESPERADO.to_owned(),
        v => format!("{PROGRAMA_ESPERADO} v{v}"),
    };
    let general = Etabs {
        modelo: nombre_del_modelo(&tablas),
        archivo: tablas.archivo.clone(),
        version,
        codigo_concreto: del_programa("ConcFrmCode").to_owned(),
        origen_diseno: ORIGEN.to_owned(),
        unidad_long: "m".to_owned(),
        muros: muros::resumir(&tablas),
        ..Etabs::default()
    };
    let con_definicion = definicion::completar(general, &tablas);
    let con_resultados = resultados::completar(con_definicion, &tablas);
    Ok(diseno::completar(con_resultados, &tablas))
}

/// El que declara el modelo o, si no lo dice, el del libro sin su extensión.
fn nombre_del_modelo(tablas: &Tablas) -> String {
    let proyecto = tablas.filas(PROYECTO).next();
    let declarado = proyecto.map_or("", |f| f.texto("ModelName"));
    if !declarado.is_empty() {
        return declarado.to_owned();
    }
    let del_archivo = Path::new(&tablas.archivo).file_stem();
    del_archivo
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}
