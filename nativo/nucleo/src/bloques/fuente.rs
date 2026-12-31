//! De dónde sale cada bloque: el manifiesto, los libros de Excel y el respaldo del proyecto.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{Bloque, Campos, CasoArt38, Casos};
use crate::datos::{leer_json, tiene_contenido, RESPALDO};
use crate::etabs::{self, Etabs, COMO_EXPORTAR};
use crate::hojas::{self, HojasDeBloque};
use crate::{ErrorNucleo, Resultado};

/// Los archivos de un bloque.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FuenteBloque {
    /// Título de su capítulo. Lo distingue de los demás bloques.
    pub nombre: String,
    /// Libro de tablas exportado por ETABS (`.xlsx`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub etabs_xlsx: Option<PathBuf>,
    /// Libro con la hoja de espectro y la de cortante basal cuasiestático.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub espectro: Option<PathBuf>,
    /// Libro con las hojas «Art.38(n)».
    #[serde(skip_serializing_if = "Option::is_none")]
    pub art38: Option<PathBuf>,
    /// Bloque ya leído, con el contrato de `data.json`. Sustituye a los tres libros.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub json: Option<PathBuf>,
    /// Los casos del modelo que hacen cada papel, si no llevan los nombres de costumbre.
    #[serde(skip_serializing_if = "Casos::es_vacio")]
    pub casos: Casos,
    /// Parte del peso sísmico (ton) que cae en el nivel de la base y no da fuerza de piso.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub peso_en_la_base: Option<f64>,
}

impl FuenteBloque {
    /// La misma fuente con sus rutas cambiadas por `f`.
    #[must_use]
    pub fn con_rutas(self, f: impl Fn(PathBuf) -> PathBuf) -> Self {
        Self {
            nombre: self.nombre,
            etabs_xlsx: self.etabs_xlsx.map(&f),
            espectro: self.espectro.map(&f),
            art38: self.art38.map(&f),
            json: self.json.map(&f),
            casos: self.casos,
            peso_en_la_base: self.peso_en_la_base,
        }
    }
}

/// Un elemento de `bloques` en el manifiesto. `etabs` es la clave del motor en Python, que abre
/// el modelo; un manifiesto con las dos sirve para ambos.
#[derive(Default, Deserialize)]
#[serde(default)]
struct Declarado {
    nombre: Option<String>,
    etabs: Option<String>,
    etabs_xlsx: Option<String>,
    espectro: Option<String>,
    art38: Option<String>,
    casos: Option<Casos>,
    peso_en_la_base: Option<f64>,
}

fn con_texto(s: Option<String>) -> Option<String> {
    s.filter(|s| !s.trim().is_empty())
}

/// Bloques que declara el manifiesto, con las rutas resueltas desde `base`. Primero los de
/// `bloques_json`, como en el Python.
pub(crate) fn del_manifiesto(
    man: &Value,
    manifiesto: &Path,
    base: &Path,
) -> Resultado<Vec<FuenteBloque>> {
    let ya_leidos: Vec<String> = lista(man, "bloques_json", manifiesto)?;
    let declarados: Vec<Declarado> = lista(man, "bloques", manifiesto)?;
    let de_json = ya_leidos.into_iter().map(|p| {
        let ruta = base.join(p);
        Ok(FuenteBloque {
            nombre: nombre_en(&ruta)?,
            json: Some(ruta),
            ..FuenteBloque::default()
        })
    });
    let de_libros = declarados.into_iter().enumerate().map(|(i, d)| {
        let nombre = con_texto(d.nombre).unwrap_or_else(|| format!("Bloque {}", i + 1));
        let Some(libro) = con_texto(d.etabs_xlsx) else {
            return Err(sin_libro(&nombre, con_texto(d.etabs).as_deref()));
        };
        let ruta = |s| con_texto(s).map(|p| base.join(p));
        Ok(FuenteBloque {
            nombre: nombre.trim().to_owned(),
            etabs_xlsx: ruta(Some(libro)),
            espectro: ruta(d.espectro),
            art38: ruta(d.art38),
            json: None,
            casos: d.casos.unwrap_or_default(),
            peso_en_la_base: d.peso_en_la_base,
        })
    });
    de_json.chain(de_libros).collect()
}

fn lista<T: serde::de::DeserializeOwned>(
    man: &Value,
    clave: &str,
    manifiesto: &Path,
) -> Resultado<Vec<T>> {
    match man.get(clave).filter(|v| tiene_contenido(v)) {
        None => Ok(Vec::new()),
        Some(v) => serde_json::from_value(v.clone())
            .map_err(|e| ErrorNucleo::formato(manifiesto, format!("«{clave}»: {e}"))),
    }
}

fn sin_libro(nombre: &str, modelo: Option<&str>) -> ErrorNucleo {
    let causa = match modelo {
        Some(m) => {
            format!("«{nombre}» pide abrir el modelo «{m}», y esta aplicación no abre ETABS")
        }
        None => format!("«{nombre}» no dice de qué libro salen los resultados de ETABS"),
    };
    ErrorNucleo::Entrada(format!(
        "{causa}. {COMO_EXPORTAR}. Ponga la ruta de ese libro en «etabs_xlsx»"
    ))
}

/// El nombre que trae el bloque ya leído o, si no lo dice, el del archivo.
fn nombre_en(ruta: &Path) -> Resultado<String> {
    let v = leer_json(ruta)?;
    let declarado = v["nombre"].as_str().map(str::trim).unwrap_or_default();
    Ok(match declarado {
        "" => ruta
            .file_stem()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default(),
        n => n.to_owned(),
    })
}

/// Lee un bloque de sus archivos.
pub fn leer_bloque(fuente: &FuenteBloque) -> Resultado<Bloque> {
    leer(fuente, None)
}

/// Lee cada archivo del bloque. Lo que no se pueda leer sale de `guardado`, con su aviso.
pub(crate) fn leer(f: &FuenteBloque, guardado: Option<&Bloque>) -> Resultado<Bloque> {
    let con_nombre = |e: ErrorNucleo| ErrorNucleo::Entrada(format!("{}: {e}", f.nombre));
    leer_partes(f, guardado).map_err(con_nombre)
}

fn leer_partes(f: &FuenteBloque, guardado: Option<&Bloque>) -> Resultado<Bloque> {
    let mut respaldos = Vec::new();
    if let Some(ruta) = &f.json {
        let previo = guardado.map(sin_respaldos);
        let leido = o_guardado(de_json(ruta), previo, "el bloque en JSON", &mut respaldos)?;
        let casos = if f.casos.es_vacio() {
            leido.casos
        } else {
            f.casos.clone()
        };
        return Ok(Bloque {
            nombre: f.nombre.clone(),
            avisos: [leido.avisos, respaldos].concat(),
            casos,
            peso_en_la_base: f.peso_en_la_base.or(leido.peso_en_la_base),
            ..leido
        });
    }
    let (etabs, propios) = o_guardado(
        modelo(f),
        guardado.map(sin_respaldos).map(|g| (g.etabs, g.avisos)),
        "el libro exportado de ETABS",
        &mut respaldos,
    )?;
    let previas = guardado.map(hojas_guardadas);
    let hojas = match &f.espectro {
        None => HojasDeBloque::default(),
        Some(ruta) => o_guardado(
            hojas::hojas_de(ruta),
            previas.filter(|h| *h != HojasDeBloque::default()),
            "el libro de espectro",
            &mut respaldos,
        )?,
    };
    let ausentes = match &f.espectro {
        Some(_) => hojas_ausentes(&hojas),
        None => Vec::new(),
    };
    let art38 = match &f.art38 {
        None => Vec::new(),
        Some(ruta) => o_guardado(
            casos_de_art38(ruta),
            guardado.map(|g| g.art38.clone()).filter(|c| !c.is_empty()),
            "el libro del Art. 38",
            &mut respaldos,
        )?,
    };
    Ok(Bloque {
        nombre: f.nombre.clone(),
        etabs,
        espectro: hojas.espectro,
        tabla_espectro: hojas.tabla_espectro,
        cuasi: hojas.cuasi,
        art38,
        casos: f.casos.clone(),
        peso_en_la_base: f.peso_en_la_base,
        torsion: Vec::new(),
        avisos: [propios, respaldos, ausentes].concat(),
        otros: Campos::new(),
    })
}

fn o_guardado<T>(
    leido: Resultado<T>,
    guardado: Option<T>,
    que: &str,
    avisos: &mut Vec<String>,
) -> Resultado<T> {
    match (leido, guardado) {
        (Err(e), Some(g)) => {
            avisos.push(format!("no se pudo leer {que} ({e}); {RESPALDO}"));
            Ok(g)
        }
        (leido, _) => leido,
    }
}

/// Principio del aviso de una hoja que se esperaba en el libro de espectro.
const SIN_HOJA: &str = "el libro de espectro no trae la hoja de";

/// Las hojas que faltan en un libro de espectro declarado: el capítulo no abre su sección.
fn hojas_ausentes(h: &HojasDeBloque) -> Vec<String> {
    [
        (
            h.espectro.is_empty(),
            "parámetros sísmicos (SDS, SD1, Fa y Fv)",
        ),
        (
            h.cuasi.is_empty(),
            "cortante basal cuasiestático («Cortante basal» y «Carga Total de Edificio»)",
        ),
    ]
    .iter()
    .filter(|(falta, _)| *falta)
    .map(|(_, hoja)| format!("{SIN_HOJA} {hoja}; la memoria sale sin esa sección"))
    .collect()
}

/// Lo guardado sin los avisos de respaldos y hojas de entonces, que ya no dicen lo de ahora.
fn sin_respaldos(g: &Bloque) -> Bloque {
    let de_entonces = |a: &&String| a.ends_with(RESPALDO) || a.starts_with(SIN_HOJA);
    let propios = g.avisos.iter().filter(|a| !de_entonces(a));
    Bloque {
        avisos: propios.cloned().collect(),
        ..g.clone()
    }
}

fn hojas_guardadas(g: &Bloque) -> HojasDeBloque {
    HojasDeBloque {
        espectro: g.espectro.clone(),
        tabla_espectro: g.tabla_espectro.clone(),
        cuasi: g.cuasi.clone(),
    }
}

fn modelo(f: &FuenteBloque) -> Resultado<(Etabs, Vec<String>)> {
    let ruta = f
        .etabs_xlsx
        .as_deref()
        .ok_or_else(|| sin_libro(&f.nombre, None))?;
    let leido = etabs::leer_libro(ruta)?;
    Ok((leido.etabs, leido.avisos))
}

fn de_json(ruta: &Path) -> Resultado<Bloque> {
    let v = leer_json(ruta)?;
    if !v["etabs"].is_object() {
        return Err(ErrorNucleo::formato(
            ruta,
            "no trae los datos de un modelo de ETABS (clave «etabs»)",
        ));
    }
    serde_json::from_value(v).map_err(|e| ErrorNucleo::formato(ruta, e))
}

fn casos_de_art38(ruta: &Path) -> Resultado<Vec<CasoArt38>> {
    let casos = hojas::art38_de(&hojas::abrir(ruta)?)?;
    serde_json::from_value(Value::Array(casos)).map_err(|e| ErrorNucleo::formato(ruta, e))
}

/// Los avisos de cada bloque, con su nombre delante: así llegan a su apartado de observaciones.
pub(crate) fn avisos_de(bloques: &[Bloque]) -> impl Iterator<Item = String> + '_ {
    bloques.iter().flat_map(|b| {
        b.avisos
            .iter()
            .map(|a| format!("{}: {}.", b.nombre, a.trim_end_matches('.')))
    })
}

/// Nombres de los bloques cuya lectura cambió respecto de la guardada. No cuentan los avisos ni
/// los casos, que los declara la persona.
pub(crate) fn nombres_cambiados(leidos: &[Bloque], guardados: &[Bloque]) -> Vec<String> {
    let leido = |b: &Bloque| Bloque {
        avisos: Vec::new(),
        casos: Casos::default(),
        peso_en_la_base: None,
        ..b.clone()
    };
    let cambio = |b: &&Bloque| {
        let previo = guardados.iter().find(|g| g.nombre == b.nombre);
        previo.is_some_and(|g| leido(g) != leido(b))
    };
    let distintos = leidos.iter().filter(cambio);
    distintos.map(|b| b.nombre.clone()).collect()
}
