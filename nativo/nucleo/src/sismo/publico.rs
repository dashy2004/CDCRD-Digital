//! Lo que usa la ventana además del cálculo: las listas de las Tablas 11, 16 y 19, con su clave
//! y su nombre, y el cálculo desde un proyecto ya leído, que devuelve también el modelo.

use std::path::Path;

use serde::Serialize;

use super::entrada::Proyecto;
use super::{limite, tablas, Salida};
use crate::bloques::Papel;
use crate::etabs::{self, Archivos, Etabs};
use crate::{ErrorNucleo, Resultado};

/// Una fila de una tabla del Código que el proyecto elige por su clave.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Opcion {
    pub clave: String,
    pub nombre: String,
}

/// Los sistemas de la Tabla 11 (2.10.2), para «sistema».
pub fn sistemas_de_la_tabla_11() -> Resultado<Vec<Opcion>> {
    tablas::sistemas()
}

/// Las filas de la Tabla 16 (2.10.8.1.5), para «tabla_16».
pub fn filas_de_la_tabla_16() -> Resultado<Vec<Opcion>> {
    tablas::filas_de_periodo()
}

/// Las filas de la Tabla 19 (2.10.11), para «tabla_19».
pub fn filas_de_la_tabla_19() -> Resultado<Vec<Opcion>> {
    limite::filas()
}

/// Los casos de los que hacen falta los desplazamientos de los nudos.
fn casos_con_desplazamientos(p: &Proyecto) -> Vec<String> {
    let papeles = [
        Papel::EspectralX,
        Papel::EspectralY,
        Papel::EstaticoX,
        Papel::EstaticoY,
        Papel::TorsionAccidental,
        Papel::Modal,
    ];
    let casos = papeles.into_iter().flat_map(|papel| p.casos.de(papel));
    casos.map(str::to_owned).collect()
}

/// Calcula con un proyecto ya leído; las rutas del libro y de los desplazamientos se toman
/// desde `carpeta`. Devuelve también el modelo leído del libro.
pub fn calcular_proyecto(proyecto: &Proyecto, carpeta: &Path) -> Resultado<(Salida, Etabs)> {
    let libro = proyecto.etabs_xlsx.as_deref().map(str::trim);
    let Some(libro) = libro.filter(|l| !l.is_empty()) else {
        return Err(ErrorNucleo::Entrada(
            "falta «etabs_xlsx», la ruta del libro de tablas exportado de ETABS".to_owned(),
        ));
    };
    let libro = carpeta.join(libro);
    let lectura = etabs::leer_libro(&libro)?;
    let archivos = proyecto.desplazamientos.as_ref().map(|d| Archivos {
        rutas: d.archivos.iter().map(|a| carpeta.join(a.trim())).collect(),
        unidad: d.unidad.trim(),
    });
    let con_papel = casos_con_desplazamientos(proyecto);
    let interesa = |caso: &str| {
        con_papel
            .iter()
            .any(|c| c.eq_ignore_ascii_case(caso.trim()))
    };
    let sismica = etabs::leer_sismica(&libro, archivos.as_ref(), &interesa)?;
    let mut salida = super::calcular(proyecto, &lectura.etabs, &sismica)?;
    let del_libro = lectura.avisos.into_iter().chain(sismica.avisos.clone());
    salida
        .avisos
        .extend(del_libro.map(|a| format!("Libro de ETABS: {a}")));
    Ok((salida, lectura.etabs))
}
