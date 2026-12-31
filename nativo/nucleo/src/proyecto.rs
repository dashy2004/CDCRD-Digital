//! El proyecto en un solo archivo (`.cdcrd`): niveles, bloques, textos de la memoria y
//! verificaciones.
//!
//! Es JSON legible. Las rutas de los listados se guardan relativas al archivo cuando están en
//! su carpeta, y con ellas va la última lectura: el proyecto abre aunque viaje sin listados.

use std::io::Write;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::bloques::{Bloque, FuenteBloque};
use crate::cargas::{LibroDeCargas, SinHojas};
use crate::config::Memoria;
use crate::datos::{leer_json, Datos, FuenteNivel, Fuentes, Lectura};
use crate::losas::Nivel;
use crate::verificaciones::{titulo, Verificacion};
use crate::{ErrorNucleo, Resultado};

pub const EXTENSION: &str = "cdcrd";
const FORMATO: &str = "cdcrd-proyecto";
/// La 2 trajo el libro de cargas; la 3, los bloques de ETABS; la 4, los nombres de sus casos; la 5,
/// el factor de un caso y los papeles de viento y torsión accidental; y la 6, los capítulos propios
/// y la entrega académica.
const VERSION: u32 = 6;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Contenido {
    pub fuentes: Fuentes,
    /// Lo último leído; sirve de respaldo si falta un archivo.
    pub lectura: Lectura,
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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    cargas: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    lectura_cargas: Option<LibroDeCargas>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    bloques: Vec<FuenteBloque>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    lectura_bloques: Vec<Bloque>,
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
        let nivel = |n: FuenteNivel| FuenteNivel {
            txt: n.txt.map(completa),
            dl: n.dl.map(completa),
            ..n
        };
        Ok(Self {
            fuentes: Fuentes {
                niveles: a.niveles.into_iter().map(nivel).collect(),
                cargas: a.cargas.map(completa),
                bloques: a
                    .bloques
                    .into_iter()
                    .map(|b| b.con_rutas(completa))
                    .collect(),
            },
            lectura: Lectura {
                niveles: a.lecturas,
                cargas: a.lectura_cargas,
                bloques: a.lectura_bloques,
            },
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
            version: self.version(),
            niveles: self
                .fuentes
                .niveles
                .iter()
                .map(|n| FuenteNivel {
                    txt: n.txt.as_deref().map(|p| relativa(p, &base)),
                    dl: n.dl.as_deref().map(|p| relativa(p, &base)),
                    ..n.clone()
                })
                .collect(),
            lecturas: self.lectura.niveles.clone(),
            cargas: self.fuentes.cargas.as_deref().map(|p| relativa(p, &base)),
            lectura_cargas: self.lectura.cargas.clone(),
            bloques: self
                .fuentes
                .bloques
                .iter()
                .map(|b| b.clone().con_rutas(|p| relativa(&p, &base)))
                .collect(),
            lectura_bloques: self.lectura.bloques.clone(),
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

    /// La menor versión que entiende lo que lleva: así lo abren también las aplicaciones viejas.
    fn version(&self) -> u32 {
        let m = &self.memoria;
        let bloques = &self.fuentes.bloques;
        if !m.capitulos.is_empty() || !m.tipo_entrega.is_empty() {
            // Una aplicación anterior los callaría: mejor que pida actualizarse.
            VERSION
        } else if bloques.iter().any(|b| b.casos.es_ampliado()) {
            5
        } else if bloques.iter().any(|b| !b.casos.es_vacio()) {
            4
        } else if !bloques.is_empty() {
            3
        } else if self.fuentes.cargas.is_some() {
            2
        } else {
            1
        }
    }

    /// Vuelve a leer las fuentes, con lo guardado como respaldo.
    pub fn leer(&self) -> Resultado<Lectura> {
        Lectura::nueva(&self.fuentes, &self.lectura)
    }

    /// Lee las fuentes y las une; `None` si el proyecto no tiene ninguna.
    pub fn datos(&self) -> Resultado<Option<Datos>> {
        self.leer()?.datos(&self.fuentes, SinHojas::Avisa)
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
