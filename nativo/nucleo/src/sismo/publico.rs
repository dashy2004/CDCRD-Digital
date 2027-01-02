//! Lo que usa la ventana además del cálculo: las listas de las Tablas 11, 16 y 19, con su clave
//! y su nombre, y el cálculo desde un proyecto ya leído, que devuelve también el modelo.

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::entrada::Proyecto;
use super::{limite, tablas, Salida};
use crate::bloques::Papel;
use crate::etabs::{self, Archivos, Etabs, TablasSueltas};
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

/// Los archivos de tablas sueltas del proyecto: los que nombra y, de su carpeta, los que llevan
/// el nombre de una tabla de geometría. Devuelve también los `.csv` de la carpeta que no.
fn tablas_sueltas(proyecto: &Proyecto, carpeta: &Path) -> Resultado<(Vec<PathBuf>, Vec<String>)> {
    let Some(declaradas) = &proyecto.tablas_sueltas else {
        return Ok((Vec::new(), Vec::new()));
    };
    let archivos = declaradas.archivos.iter();
    let mut rutas: Vec<PathBuf> = archivos.map(|a| carpeta.join(a.trim())).collect();
    let mut ignorados = Vec::new();
    let suya = declaradas.carpeta.as_deref().map(str::trim);
    if let Some(suya) = suya.filter(|c| !c.is_empty()) {
        let de_tablas = carpeta.join(suya);
        let listado =
            std::fs::read_dir(&de_tablas).map_err(|e| ErrorNucleo::archivo(&de_tablas, e))?;
        let mut suyos: Vec<PathBuf> = listado.filter_map(|e| e.ok()).map(|e| e.path()).collect();
        suyos.sort();
        for ruta in suyos.into_iter().filter(|r| r.is_file()) {
            let nombre = ruta.file_name().map(|n| n.to_string_lossy().to_string());
            let es_csv = nombre.as_deref().is_some_and(|n| {
                let n = n.to_lowercase();
                n.ends_with(".csv") || n.ends_with(".csv.gz")
            });
            match (etabs::tabla_suelta_de(&ruta).is_some(), es_csv) {
                (true, _) => rutas.push(ruta),
                (false, true) => ignorados.extend(nombre),
                (false, false) => {}
            }
        }
    }
    if rutas.is_empty() {
        return Err(ErrorNucleo::Entrada(
            "«tablas_sueltas» no da ninguna tabla: hace falta «carpeta» o «archivos» con algún \
             `.csv` que lleve el nombre de una tabla de geometría de ETABS"
                .to_owned(),
        ));
    }
    Ok((rutas, ignorados))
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
    let (rutas, ignorados) = tablas_sueltas(proyecto, carpeta)?;
    let sueltas = proyecto.tablas_sueltas.as_ref().map(|t| TablasSueltas {
        rutas,
        unidad_de_longitud: t.unidad_de_longitud.trim(),
    });
    let mut sismica = etabs::leer_sismica(&libro, archivos.as_ref(), sueltas.as_ref(), &interesa)?;
    if !ignorados.is_empty() {
        sismica.avisos.push(format!(
            "En la carpeta de tablas sueltas hay archivos que no llevan el nombre de una tabla \
             de geometría y no se leyeron: {}.",
            ignorados.join(", ")
        ));
    }
    let mut salida = super::calcular(proyecto, &lectura.etabs, &sismica)?;
    let del_libro = lectura.avisos.into_iter().chain(sismica.avisos.clone());
    salida
        .avisos
        .extend(del_libro.map(|a| format!("Libro de ETABS: {a}")));
    Ok((salida, lectura.etabs))
}

/// Lee el proyecto y su libro de ETABS, y calcula.
pub fn calcular_archivo(ruta: &Path) -> Resultado<Salida> {
    let texto = std::fs::read_to_string(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    let proyecto = Proyecto::de_texto(&texto).map_err(|e| ErrorNucleo::formato(ruta, e))?;
    let carpeta = ruta.parent().unwrap_or(Path::new(""));
    match calcular_proyecto(&proyecto, carpeta) {
        Ok((salida, _)) => Ok(salida),
        Err(ErrorNucleo::Entrada(e)) if e.starts_with("falta «etabs_xlsx»") => {
            Err(ErrorNucleo::formato(ruta, e))
        }
        Err(otro) => Err(otro),
    }
}
