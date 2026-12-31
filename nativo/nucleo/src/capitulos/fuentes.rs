//! Los archivos de datos que declara `datos_capitulos`, ya leídos.

use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use super::csv::{self, Declarado};
use super::valor::Valor;
use super::{hallar, nombre_de, si_esta_fuera};
use crate::config::{FuenteDeDatos, Memoria};
use crate::datos::leer_json;
use crate::texto::decodificar;

pub(super) struct Fuente {
    /// Nombre del archivo, para los mensajes.
    pub archivo: String,
    /// `None` si no se pudo leer; el motivo ya quedó entre los errores.
    pub valor: Option<Valor>,
}

#[derive(Default)]
pub(super) struct Fuentes(IndexMap<String, Fuente>);

impl Fuentes {
    /// Lee cada archivo declarado. Lo que falle se anota en `errores` y no detiene a los demás.
    pub fn leer(cfg: &Memoria, carpetas: &[PathBuf], errores: &mut Vec<String>) -> Self {
        let del_proyecto = Declarado::de(&cfg.formato_datos.decimal, &cfg.formato_datos.miles)
            .unwrap_or_else(|e| {
                errores.push(format!("memoria.json, formato_datos: {e}"));
                Declarado::default()
            });
        let mut fuentes = IndexMap::new();
        for (nombre, declarada) in &cfg.datos_capitulos {
            let leida = fuente(nombre, declarada, del_proyecto, carpetas);
            let archivo = nombre_de(Path::new(&declarada.ruta));
            let valor = leida
                .map_err(|e| errores.push(format!("memoria.json, datos_capitulos «{nombre}»: {e}")))
                .ok();
            fuentes.insert(nombre.clone(), Fuente { archivo, valor });
        }
        Self(fuentes)
    }

    pub fn de(&self, nombre: &str) -> Option<&Fuente> {
        self.0.get(nombre)
    }

    pub fn nombres(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    /// Nombre y archivo de cada una.
    pub fn declaradas(&self) -> Vec<(String, String)> {
        let pares = self.0.iter();
        pares.map(|(n, f)| (n.clone(), f.archivo.clone())).collect()
    }

    #[cfg(test)]
    pub fn de_prueba(pares: &[(&str, serde_json::Value)]) -> Self {
        let fuente = |(nombre, v): &(&str, serde_json::Value)| {
            let archivo = format!("{nombre}.json");
            let valor = Some(Valor::de_json(v));
            ((*nombre).to_owned(), Fuente { archivo, valor })
        };
        Self(pares.iter().map(fuente).collect())
    }

    /// Dos fuentes inventadas: muros por nombre y vigas en filas.
    #[cfg(test)]
    pub fn de_ejemplo() -> Self {
        use serde_json::json;
        Self::de_prueba(&[
            (
                "m",
                json!({"M3": {"Vu": 1180, "phiVn": 1462.24, "fc": 28, "nombre": "Muro norte",
                              "vacio": null, "ok": true, "dc": 0.807},
                       "M4": {"Vu": 1500.5, "phiVn": 1462.24}}),
            ),
            (
                "v",
                json!([{"viga": "V-1", "Mu": 185.0, "phiMn": 217.53, "nota": "ø3/4\""},
                       {"viga": "V-2", "Mu": 230.25, "phiMn": 217.53, "nota": null}]),
            ),
        ])
    }
}

/// El nombre se escribe dentro de `{{…}}`: no puede llevar lo que ahí separa.
fn nombre_valido(nombre: &str) -> bool {
    !nombre.is_empty() && !nombre.contains(['.', '|', '{', '}', '#']) && nombre.trim() == nombre
}

fn fuente(
    nombre: &str,
    declarada: &FuenteDeDatos,
    del_proyecto: Declarado,
    carpetas: &[PathBuf],
) -> Result<Valor, String> {
    if !nombre_valido(nombre) {
        return Err("el nombre no puede estar vacío ni llevar puntos, llaves, «|» ni «#»".into());
    }
    if let Some(problema) = &declarada.ilegible {
        return Err(problema.clone());
    }
    let propio = Declarado::de(&declarada.decimal, &declarada.miles)?;
    let formato = if propio == Declarado::default() {
        del_proyecto
    } else {
        propio
    };
    let ruta = hallar(&declarada.ruta, carpetas).ok_or_else(|| {
        format!(
            "no se encontró el archivo «{}»{}",
            declarada.ruta,
            si_esta_fuera(&declarada.ruta, carpetas)
        )
    })?;
    let extension = ruta.extension().and_then(|e| e.to_str()).unwrap_or("");
    match extension.to_lowercase().as_str() {
        "json" => leer_json(&ruta)
            .map(|v| Valor::de_json(&v))
            .map_err(|e| e.to_string()),
        "csv" | "txt" => {
            let bytes = std::fs::read(&ruta).map_err(|e| format!("{}: {e}", ruta.display()))?;
            csv::leer(&decodificar(&bytes), formato)
                .map_err(|e| format!("{}: {e}", nombre_de(&ruta)))
        }
        _ => Err(format!(
            "«{}» no es un archivo .json ni .csv",
            declarada.ruta
        )),
    }
}
