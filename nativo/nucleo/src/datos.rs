//! Junta las fuentes declaradas en un manifiesto (`fuentes.json`) en los datos de la memoria.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::losas::{self, Nivel};
use crate::{ErrorNucleo, Resultado};

/// Contenido de `data.json`, el mismo contrato que usa `calculo/memoria-diseno`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Datos {
    pub referencia_pdf: bool,
    pub paginas_total: u32,
    pub sobrecarga: Vec<Value>,
    pub niveles: Vec<Nivel>,
    pub bloques: Vec<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fundaciones: Option<Value>,
    pub avisos: Vec<String>,
}

/// Un nivel de losas declarado en el manifiesto.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct FuenteNivel {
    #[serde(default)]
    pub nombre: String,
    #[serde(default)]
    pub txt: Option<PathBuf>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dl: Option<PathBuf>,
}

/// Lo que esta versión no lee todavía; se rechaza en vez de omitirse sin avisar.
const FUENTES_PENDIENTES: [(&str, &str); 4] = [
    ("cargas", "el libro de cargas de Excel"),
    ("bloques", "los modelos de ETABS"),
    ("bloques_json", "los bloques en JSON"),
    ("fundaciones", "el modelo de SAFE"),
];

pub fn leer_json(ruta: &Path) -> Resultado<Value> {
    let texto = std::fs::read_to_string(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    serde_json::from_str(texto.trim_start_matches('\u{FEFF}'))
        .map_err(|e| ErrorNucleo::formato(ruta, e))
}

/// Lee el manifiesto y todas las fuentes que declara.
pub fn armar(manifiesto: &Path) -> Resultado<Datos> {
    armar_niveles(&niveles_del_manifiesto(manifiesto)?)
}

/// Niveles que declara el manifiesto, con sus rutas ya resueltas. Falla si pide algo que
/// esta versión no lee.
pub fn niveles_del_manifiesto(manifiesto: &Path) -> Resultado<Vec<FuenteNivel>> {
    let man = leer_json(manifiesto)?;
    let pendientes: Vec<&str> = FUENTES_PENDIENTES
        .iter()
        .filter(|(clave, _)| man.get(clave).is_some_and(tiene_contenido))
        .map(|(_, texto)| *texto)
        .collect();
    if !pendientes.is_empty() {
        return Err(ErrorNucleo::Entrada(format!(
            "el manifiesto pide {}, que esta aplicación todavía no lee; use el motor de calculo/memoria-diseno",
            pendientes.join(", ")
        )));
    }
    let niveles: Vec<FuenteNivel> = match man.get("niveles") {
        None | Some(Value::Null) => Vec::new(),
        Some(v) => {
            serde_json::from_value(v.clone()).map_err(|e| ErrorNucleo::formato(manifiesto, e))?
        }
    };
    let base = manifiesto.parent().unwrap_or(Path::new(""));
    let completa = |p: PathBuf| base.join(p); // una ruta absoluta sustituye a la base
    let con_contenido = |p: &PathBuf| !p.as_os_str().is_empty();
    Ok(niveles
        .into_iter()
        .enumerate()
        .map(|(i, n)| FuenteNivel {
            nombre: match n.nombre.trim() {
                "" => format!("Nivel {}", i + 1),
                s => s.to_owned(),
            },
            txt: n.txt.filter(con_contenido).map(completa),
            dl: n.dl.filter(con_contenido).map(completa),
        })
        .collect())
}

pub(crate) fn tiene_contenido(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => o.values().any(|x| !x.is_null() && x != ""),
        Value::Bool(b) => *b,
        Value::String(s) => !s.trim().is_empty(),
        Value::Number(_) => true,
    }
}

/// Lee el listado y el `.DL` de cada nivel.
pub fn armar_niveles(niveles: &[FuenteNivel]) -> Resultado<Datos> {
    armar_con_respaldo(niveles, &[])
}

/// Lee cada nivel; si su listado o su `.DL` ya no está, usa la lectura guardada y lo avisa.
pub fn armar_con_respaldo(niveles: &[FuenteNivel], guardados: &[Nivel]) -> Resultado<Datos> {
    if niveles.is_empty() {
        return Err(ErrorNucleo::Entrada(
            "no hay ningún nivel de losas que leer".into(),
        ));
    }
    let leer = |n: &FuenteNivel| match guardados.iter().find(|g| g.nombre == n.nombre) {
        Some(g) if falta_un_archivo(n) => Ok(desde_respaldo(g)),
        _ => leer_nivel(n),
    };
    let leidos: Resultado<Vec<Nivel>> = niveles.iter().map(leer).collect();
    Datos::de_niveles(leidos?)
}

const AVISO_RESPALDO: &str =
    "no se encontró el listado; se usa la última lectura guardada en el proyecto";

fn falta_un_archivo(n: &FuenteNivel) -> bool {
    [&n.txt, &n.dl].into_iter().flatten().any(|p| !p.is_file())
}

fn desde_respaldo(guardado: &Nivel) -> Nivel {
    let mut nivel = guardado.clone();
    if !nivel.avisos.iter().any(|a| a == AVISO_RESPALDO) {
        nivel.avisos.push(AVISO_RESPALDO.to_owned());
    }
    nivel
}

fn leer_nivel(n: &FuenteNivel) -> Resultado<Nivel> {
    let falta = || {
        ErrorNucleo::Entrada(format!(
            "falta la ruta del listado .TXT del nivel «{}»",
            n.nombre
        ))
    };
    let txt = n.txt.as_deref().ok_or_else(falta)?;
    for (ruta, que) in [
        (Some(txt), "el listado .TXT"),
        (n.dl.as_deref(), "el archivo .DL"),
    ] {
        if let Some(ruta) = ruta.filter(|p| !p.is_file()) {
            return Err(ErrorNucleo::Entrada(format!(
                "no existe {que} del nivel «{}»: {}",
                n.nombre,
                ruta.display()
            )));
        }
    }
    losas::nivel(&n.nombre, txt, n.dl.as_deref())
}

impl Datos {
    /// Reúne niveles ya leídos y sus avisos. Dos niveles con el mismo nombre se confundirían
    /// en las tablas y en las observaciones.
    pub fn de_niveles(niveles: Vec<Nivel>) -> Resultado<Self> {
        let mut nombres = BTreeSet::new();
        if let Some(n) = niveles
            .iter()
            .find(|n| !nombres.insert(n.nombre.to_lowercase()))
        {
            return Err(ErrorNucleo::Entrada(format!(
                "hay dos niveles con el nombre «{}»",
                n.nombre
            )));
        }
        Ok(Self {
            avisos: niveles.iter().flat_map(avisos_del_nivel).collect(),
            niveles,
            ..Self::default()
        })
    }
}

fn avisos_del_nivel(nv: &Nivel) -> Vec<String> {
    let mut avisos: Vec<String> = nv
        .avisos
        .iter()
        .map(|a| format!("Losas, nivel {}: {a}.", nv.nombre))
        .collect();
    if !nv.sin_leer.is_empty() {
        let muestra: Vec<&str> = nv.sin_leer.iter().take(5).map(String::as_str).collect();
        avisos.push(format!(
            "Losas, nivel {}: {} fila(s) del listado no se pudieron leer: {}.",
            nv.nombre,
            nv.sin_leer.len(),
            muestra.join(" | ")
        ));
    }
    avisos
}

/// Escribe un valor como JSON legible.
pub fn guardar_json(ruta: &Path, valor: &impl Serialize) -> Resultado<()> {
    let texto = serde_json::to_string_pretty(valor).map_err(|e| ErrorNucleo::formato(ruta, e))?;
    std::fs::write(ruta, texto + "\n").map_err(|e| ErrorNucleo::archivo(ruta, e))
}
