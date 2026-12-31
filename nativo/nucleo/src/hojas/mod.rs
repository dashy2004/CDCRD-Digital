//! Lectores de las hojas de cálculo de la memoria, réplica de `fuentes_excel.py` y
//! `fuentes_cargas.py`: la misma salida, campo por campo.
//!
//! Las tablas se localizan por sus rótulos, no por posiciones fijas de celda. Las funciones
//! `*_de` reciben las hojas ya cargadas y no tocan el disco.
//!
//! Los `.xls` se leen con `calamine`. Los `.xlsx` y `.xlsm` se leen con un lector propio,
//! porque `calamine` no distingue un entero de un decimal ni conserva el ancho de cada
//! fila, y la salida depende de ambas cosas.
//!
//! Donde el Python omite un dato o se detiene con una excepción interna, aquí sale un error
//! que dice qué hoja es.

mod art38;
mod celda;
mod cuasi;
mod espectro;
mod fecha;
mod limites;
mod niveles;
mod rotulos;
mod sobrecarga;
mod xls;
mod xls_integridad;
mod xls_limpio;
mod xls_sst;
mod xlsx;
mod xlsx_hoja;
mod xml;

use std::path::Path;

use serde_json::{json, Map, Value};

use crate::{ErrorNucleo, Resultado};
use limites::Opciones;

pub use art38::art38_de;
pub(crate) use celda::{real_como_texto, recortar};
pub use celda::{Celda, Hoja};
pub use cuasi::cuasi_de;
pub use espectro::{espectro_de, tabla_espectro_de};
pub use fecha::Fecha;
pub(crate) use niveles::espesores_exactos_de;
pub use niveles::{cargas_de, diferencias_de_luces, espesores_de, hoja_del_nivel};
pub(crate) use rotulos::normalizar;
pub use sobrecarga::{encabezado_de, sobrecarga_de};

/// Las hojas de un libro, en su orden.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Libro(Vec<(String, Hoja)>);

impl Libro {
    /// Añade una hoja; si el nombre ya estaba, sustituye su contenido sin moverla.
    pub fn insertar(&mut self, nombre: String, hoja: Hoja) {
        match self.0.iter_mut().find(|(n, _)| *n == nombre) {
            Some(puesta) => puesta.1 = hoja,
            None => self.0.push((nombre, hoja)),
        }
    }

    pub fn hoja(&self, nombre: &str) -> Option<&Hoja> {
        self.hojas().find(|(n, _)| *n == nombre).map(|(_, h)| h)
    }

    pub fn hojas(&self) -> impl Iterator<Item = (&str, &Hoja)> {
        self.0.iter().map(|(n, h)| (n.as_str(), h))
    }
}

impl FromIterator<(String, Hoja)> for Libro {
    fn from_iter<I: IntoIterator<Item = (String, Hoja)>>(hojas: I) -> Self {
        let mut libro = Self::default();
        for (nombre, hoja) in hojas {
            libro.insertar(nombre, hoja);
        }
        libro
    }
}

fn error(mensaje: impl Into<String>) -> ErrorNucleo {
    ErrorNucleo::Entrada(mensaje.into())
}

/// Carga todas las hojas de un `.xls`, `.xlsx` o `.xlsm`.
pub fn abrir(ruta: &Path) -> Resultado<Libro> {
    abrir_con(ruta, Opciones::LIBRO, None)
}

/// Como `abrir`, para las tablas que exporta un programa de análisis: las de un edificio alto
/// tienen decenas de miles de filas, y una celda con error no puede pasar por vacía. Solo se
/// cargan enteras las hojas cuyo comienzo `interesa`.
pub(crate) fn abrir_exportacion(ruta: &Path, interesa: &dyn Fn(&Hoja) -> bool) -> Resultado<Libro> {
    if extension_de(ruta) == ".xls" {
        return Err(ErrorNucleo::formato(
            ruta,
            "un .xls corta las tablas en 65 536 filas; use el .xlsx que escribe el programa",
        ));
    }
    abrir_con(ruta, Opciones::EXPORTACION, Some(interesa))
}

fn extension_de(ruta: &Path) -> String {
    ruta.extension()
        .map(|e| format!(".{}", e.to_string_lossy().to_lowercase()))
        .unwrap_or_default()
}

fn abrir_con(
    ruta: &Path,
    opciones: Opciones,
    interesa: Option<&dyn Fn(&Hoja) -> bool>,
) -> Resultado<Libro> {
    if !ruta.is_file() {
        return Err(error(format!(
            "no existe la hoja de cálculo: {}",
            ruta.display()
        )));
    }
    let extension = extension_de(ruta);
    let leido = match extension.as_str() {
        ".xls" => xls::leer(ruta),
        ".xlsx" | ".xlsm" => xlsx::leer(ruta, opciones, interesa),
        _ => {
            return Err(error(format!(
                "formato de hoja de cálculo no admitido: {extension}"
            )))
        }
    };
    leido.map_err(|causa| ErrorNucleo::Formato {
        ruta: ruta.display().to_string(),
        causa,
    })
}

/// Lo que trae el libro de espectro de un bloque; vacío lo que no está.
#[derive(Debug, Clone, Default, PartialEq)]
pub(crate) struct HojasDeBloque {
    pub espectro: Map<String, Value>,
    pub tabla_espectro: Vec<(f64, f64)>,
    pub cuasi: Map<String, Value>,
}

/// Lee las hojas que tenga el libro. Que falte una no impide leer las otras; una que está pero
/// no se entiende sí es un error.
pub(crate) fn hojas_de(ruta: &Path) -> Resultado<HojasDeBloque> {
    let libro = abrir(ruta)?;
    let campos = |v: Value| match v {
        Value::Object(o) => o,
        _ => Map::new(),
    };
    let leer = |hay: bool, lector: fn(&Libro) -> Resultado<Value>| {
        if !hay {
            return Ok(Map::new());
        }
        lector(&libro)
            .map(campos)
            .map_err(|e| ErrorNucleo::formato(ruta, e))
    };
    let hojas = HojasDeBloque {
        espectro: leer(espectro::tiene_espectro(&libro), espectro_de)?,
        tabla_espectro: tabla_espectro_de(&libro),
        cuasi: leer(cuasi::tiene_cuasi(&libro), cuasi_de)?,
    };
    if hojas == HojasDeBloque::default() {
        return Err(ErrorNucleo::formato(
            ruta,
            "no trae la hoja de espectro ni la de cortante basal",
        ));
    }
    Ok(hojas)
}

/// Claves `espectro`, `tabla_espectro`, `cuasi`, `art38` y `torsion` de un bloque de `data.json`.
pub fn hojas_de_bloque(espectro: &Path, art38: Option<&Path>) -> Resultado<Value> {
    let libro = abrir(espectro)?;
    let parametros = espectro_de(&libro)?;
    let tabla: Vec<Value> = tabla_espectro_de(&libro)
        .into_iter()
        .map(|(periodo, aceleracion)| json!([periodo, aceleracion]))
        .collect();
    let cuasi = cuasi_de(&libro)?;
    let casos = match art38.filter(|r| !r.as_os_str().is_empty()) {
        Some(ruta) => art38_de(&abrir(ruta)?)?,
        None => Vec::new(),
    };
    Ok(json!({
        "espectro": parametros,
        "tabla_espectro": tabla,
        "cuasi": cuasi,
        "art38": casos,
        "torsion": [],
    }))
}
