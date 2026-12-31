//! El proyecto en un solo archivo (`.cdcrd`): niveles, textos de la memoria y verificaciones.
//!
//! Es JSON legible. Las rutas de los listados se guardan relativas al archivo cuando están en
//! su carpeta, y con ellas va la última lectura: el proyecto abre aunque viaje sin listados.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::config::Memoria;
use crate::datos::{armar_con_respaldo, leer_json, Datos, FuenteNivel};
use crate::losas::Nivel;
use crate::verificaciones::{titulo, Verificacion};
use crate::{ErrorNucleo, Resultado};

pub const EXTENSION: &str = "cdcrd";
const FORMATO: &str = "cdcrd-proyecto";
const VERSION: u32 = 1;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contenido {
    pub niveles: Vec<FuenteNivel>,
    /// Lectura de cada nivel, en el mismo orden; sirve de respaldo si falta su listado.
    pub lecturas: Vec<Nivel>,
    pub memoria: Memoria,
    pub verificaciones: Vec<Verificacion>,
}

#[derive(Serialize, Deserialize)]
struct Archivo {
    formato: String,
    version: u32,
    #[serde(default)]
    niveles: Vec<FuenteNivel>,
    #[serde(default)]
    lecturas: Vec<Nivel>,
    #[serde(default)]
    memoria: serde_json::Value,
    #[serde(default)]
    verificaciones: Vec<Verificacion>,
}

impl Contenido {
    pub fn abrir(ruta: &Path) -> Resultado<Self> {
        let v = leer_json(ruta)?;
        if v["formato"] != FORMATO {
            return Err(ErrorNucleo::formato(ruta, "no es un proyecto de CDCRD"));
        }
        if v["version"].as_u64().is_none_or(|n| n > u64::from(VERSION)) {
            return Err(ErrorNucleo::formato(
                ruta,
                "lo guardó una versión más nueva de la aplicación; actualícela para abrirlo",
            ));
        }
        let a: Archivo = serde_json::from_value(v).map_err(|e| ErrorNucleo::formato(ruta, e))?;
        if let Some(x) = a.verificaciones.iter().find(|x| titulo(&x.tipo).is_none()) {
            return Err(ErrorNucleo::formato(
                ruta,
                format!("no existe la verificación «{}»", x.tipo),
            ));
        }
        let memoria = match a.memoria {
            serde_json::Value::Null => Memoria::default(),
            m => Memoria::desde_json(m).map_err(|e| ErrorNucleo::formato(ruta, e))?,
        };
        let base = carpeta(ruta);
        let completa = |p: PathBuf| base.join(p); // una ruta absoluta sustituye a la base
        Ok(Self {
            niveles: a
                .niveles
                .into_iter()
                .map(|n| FuenteNivel {
                    nombre: n.nombre,
                    txt: n.txt.map(completa),
                    dl: n.dl.map(completa),
                })
                .collect(),
            lecturas: a.lecturas,
            memoria: memoria.con_imagenes_de(&base),
            verificaciones: a.verificaciones,
        })
    }

    /// Escribe el proyecto. Si algo falla a medias, el archivo anterior queda intacto.
    pub fn guardar(&self, ruta: &Path) -> Resultado<()> {
        let base = carpeta(ruta);
        let en_el_archivo = |imagen: &str| match Path::new(imagen) {
            p if p.is_absolute() => relativa(p, &base).to_string_lossy().into_owned(),
            _ => imagen.to_owned(),
        };
        let archivo = Archivo {
            formato: FORMATO.to_owned(),
            version: VERSION,
            niveles: self
                .niveles
                .iter()
                .map(|n| FuenteNivel {
                    nombre: n.nombre.clone(),
                    txt: n.txt.as_deref().map(|p| relativa(p, &base)),
                    dl: n.dl.as_deref().map(|p| relativa(p, &base)),
                })
                .collect(),
            lecturas: self.lecturas.clone(),
            memoria: serde_json::to_value(self.memoria.clone().con_imagenes(en_el_archivo))
                .map_err(|e| ErrorNucleo::formato(ruta, e))?,
            verificaciones: self.verificaciones.clone(),
        };
        let texto =
            serde_json::to_string_pretty(&archivo).map_err(|e| ErrorNucleo::formato(ruta, e))?;
        let provisional = ruta.with_extension(format!("{EXTENSION}.tmp"));
        escribir_a_disco(&provisional, (texto + "\n").as_bytes())
            .and_then(|()| std::fs::rename(&provisional, ruta))
            .map_err(|e| {
                // Si ni siquiera se pudo crear, no hay nada que limpiar.
                let _ = std::fs::remove_file(&provisional);
                ErrorNucleo::archivo(ruta, e)
            })
    }

    /// Lee los listados; `None` si el proyecto no tiene niveles.
    pub fn datos(&self) -> Resultado<Option<Datos>> {
        if self.niveles.is_empty() {
            return Ok(None);
        }
        armar_con_respaldo(&self.niveles, &self.lecturas).map(Some)
    }
}

/// Escribe y espera a que quede en el disco: un corte de luz después del reemplazo no debe
/// dejar el proyecto vacío.
fn escribir_a_disco(ruta: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut archivo = std::fs::File::create(ruta)?;
    archivo.write_all(bytes)?;
    archivo.sync_all()
}

/// Carpeta del archivo, absoluta para poder comparar rutas con ella.
fn carpeta(ruta: &Path) -> PathBuf {
    let absoluta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    absoluta.parent().map(Path::to_path_buf).unwrap_or_default()
}

fn relativa(ruta: &Path, base: &Path) -> PathBuf {
    let absoluta = std::path::absolute(ruta).unwrap_or_else(|_| ruta.to_path_buf());
    match absoluta.strip_prefix(base) {
        // Con «/», para que el archivo se pueda abrir también fuera de Windows.
        Ok(r) => r
            .components()
            .filter_map(|c| match c {
                Component::Normal(x) => Some(x.to_string_lossy()),
                _ => None,
            })
            .collect::<Vec<_>>()
            .join("/")
            .into(),
        Err(_) => absoluta,
    }
}
