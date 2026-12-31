//! Junta las fuentes declaradas en un manifiesto (`fuentes.json`) en los datos de la memoria.

use std::collections::BTreeSet;
use std::io::{BufWriter, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::bloques::{self, Bloque, FuenteBloque};
use crate::cargas::{del_libro, Encabezado, LibroDeCargas, SinHojas, Sobrecarga};
use crate::losas::{self, Nivel};
use crate::{ErrorNucleo, Resultado};

/// Contenido de `data.json`, el mismo contrato que usa `calculo/memoria-diseno`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Datos {
    pub referencia_pdf: bool,
    pub paginas_total: u32,
    pub sobrecarga: Vec<Sobrecarga>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cargas_meta: Option<Encabezado>,
    pub niveles: Vec<Nivel>,
    /// Un edificio, con su modelo de ETABS, por elemento.
    pub bloques: Vec<Bloque>,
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
    /// Hojas del libro de cargas, si no se llaman como el nivel.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoja_espesor: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hoja_carga: Option<String>,
    /// El nivel no está en el libro de cargas, y es correcto.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub sin_hojas: bool,
}

/// Los archivos de los que salen los datos.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Fuentes {
    pub niveles: Vec<FuenteNivel>,
    /// Libro de Excel con las cargas y los espesores.
    pub cargas: Option<PathBuf>,
    pub bloques: Vec<FuenteBloque>,
}

/// Lo leído de cada fuente, antes de unirlo. Se guarda en el proyecto como respaldo.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Lectura {
    /// En el mismo orden que las fuentes.
    pub niveles: Vec<Nivel>,
    pub cargas: Option<LibroDeCargas>,
    /// En el mismo orden que las fuentes.
    pub bloques: Vec<Bloque>,
}

/// Lo que esta versión no lee todavía; se rechaza en vez de omitirse sin avisar.
const FUENTES_PENDIENTES: [(&str, &str); 1] = [("fundaciones", "el modelo de SAFE")];

pub fn leer_json(ruta: &Path) -> Resultado<Value> {
    let texto = std::fs::read_to_string(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    serde_json::from_str(texto.trim_start_matches('\u{FEFF}'))
        .map_err(|e| ErrorNucleo::formato(ruta, e))
}

/// Lee el manifiesto y todas las fuentes que declara.
pub fn armar(manifiesto: &Path) -> Resultado<Datos> {
    let fuentes = fuentes_del_manifiesto(manifiesto)?;
    let datos = Lectura::nueva(&fuentes, &Lectura::default())?
        .datos(&fuentes, SinHojas::Falla)?
        .ok_or_else(|| {
            ErrorNucleo::Entrada(
                "no hay ningún nivel de losas, libro de cargas ni bloque de ETABS que leer".into(),
            )
        })?;
    // Un caso mal declarado se dice ya, y no al escribir la memoria.
    for b in &datos.bloques {
        b.papeles()?;
    }
    Ok(datos)
}

/// Fuentes que declara el manifiesto, con sus rutas ya resueltas. Falla si pide algo que
/// esta versión no lee.
pub fn fuentes_del_manifiesto(manifiesto: &Path) -> Resultado<Fuentes> {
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
    let bloques = bloques::del_manifiesto(&man, manifiesto, base)?;
    let completa = |p: PathBuf| base.join(p); // una ruta absoluta sustituye a la base
    let con_contenido = |p: &PathBuf| !p.as_os_str().is_empty();
    let cargas = libro_del_manifiesto(&man, manifiesto)?.map(completa);
    let niveles = niveles
        .into_iter()
        .enumerate()
        .map(|(i, n)| FuenteNivel {
            nombre: match n.nombre.trim() {
                "" => format!("Nivel {}", i + 1),
                s => s.to_owned(),
            },
            txt: n.txt.filter(con_contenido).map(completa),
            dl: n.dl.filter(con_contenido).map(completa),
            ..n
        })
        .collect();
    Ok(Fuentes {
        niveles,
        cargas,
        bloques,
    })
}

/// Ruta que declara `"cargas": {"libro": …}`. Si `cargas` dice otra cosa es un error: sin él, la
/// memoria saldría sin sus cargas y nadie lo sabría.
fn libro_del_manifiesto(man: &Value, manifiesto: &Path) -> Resultado<Option<PathBuf>> {
    let Some(cargas) = man.get("cargas").filter(|c| tiene_contenido(c)) else {
        return Ok(None);
    };
    match cargas.get("libro") {
        Some(Value::String(s)) if !s.trim().is_empty() => Ok(Some(PathBuf::from(s))),
        _ => Err(ErrorNucleo::formato(
            manifiesto,
            "«cargas» debe traer la ruta del libro, así: {\"libro\": \"cargas.xlsx\"}",
        )),
    }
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

impl Lectura {
    /// Lee cada fuente. Lo que no se pueda leer sale de la lectura guardada, con su aviso: así
    /// un proyecto abre aunque falte un archivo o lo tenga tomado otro programa.
    pub fn nueva(fuentes: &Fuentes, guardada: &Self) -> Resultado<Self> {
        let leer = |n: &FuenteNivel| {
            let previo = guardada.niveles.iter().find(|g| g.nombre == n.nombre);
            match previo {
                Some(g) => Ok(leer_o_respaldar(n, g)),
                None => leer_nivel(n),
            }
        };
        let libro = |ruta: &PathBuf| leer_libro(ruta, &fuentes.niveles, guardada.cargas.as_ref());
        let bloque = |f: &FuenteBloque| {
            let previo = guardada.bloques.iter().find(|g| g.nombre == f.nombre);
            bloques::leer(f, previo)
        };
        Ok(Self {
            niveles: fuentes.niveles.iter().map(leer).collect::<Resultado<_>>()?,
            cargas: fuentes.cargas.as_ref().map(libro).transpose()?,
            bloques: fuentes
                .bloques
                .iter()
                .map(bloque)
                .collect::<Resultado<_>>()?,
        })
    }

    /// Une lo leído; `None` si no hay ninguna fuente.
    pub fn datos(&self, fuentes: &Fuentes, sin_hojas: SinHojas) -> Resultado<Option<Datos>> {
        if self.niveles.is_empty() && self.cargas.is_none() && self.bloques.is_empty() {
            return Ok(None);
        }
        let datos = Datos::de_niveles(self.niveles.clone())?;
        let mut datos = match &self.cargas {
            Some(libro) => libro.unir(datos, &fuentes.niveles, sin_hojas)?,
            None => datos,
        };
        bloques::comprobar(&self.bloques)?;
        datos.avisos.extend(bloques::avisos_de(&self.bloques));
        datos.bloques.clone_from(&self.bloques);
        Ok(Some(datos))
    }

    /// Lo que cambió respecto de la guardada, escrito para seguir a «cambió». Los avisos no
    /// cuentan.
    pub fn cambios(&self, guardada: &Self) -> Option<String> {
        let niveles = niveles_cambiados(&self.niveles, &guardada.niveles);
        let sin_avisos = |l: &LibroDeCargas| LibroDeCargas {
            avisos: Vec::new(),
            ..l.clone()
        };
        let libro = match (&self.cargas, &guardada.cargas) {
            (Some(a), Some(b)) => sin_avisos(a) != sin_avisos(b),
            _ => false,
        };
        let bloques = bloques::nombres_cambiados(&self.bloques, &guardada.bloques);
        let partes: Vec<String> = [
            (!niveles.is_empty()).then(|| format!("el listado de {}", niveles.join(", "))),
            libro.then(|| "el libro de cargas".to_owned()),
            (!bloques.is_empty()).then(|| format!("lo leído de {}", bloques.join(", "))),
        ]
        .into_iter()
        .flatten()
        .collect();
        (!partes.is_empty()).then(|| partes.join(" y "))
    }
}

fn leer_libro(
    ruta: &Path,
    niveles: &[FuenteNivel],
    guardado: Option<&LibroDeCargas>,
) -> Resultado<LibroDeCargas> {
    let (motivo, error) = if ruta.is_file() {
        match LibroDeCargas::leer(ruta, niveles, guardado) {
            Ok(libro) => return Ok(libro),
            Err(e) => (format!("no se pudo leer el libro ({e})"), e),
        }
    } else {
        let causa = format!("no existe el archivo {}", ruta.display());
        (
            "no se encontró el libro".to_owned(),
            del_libro(&ErrorNucleo::Entrada(causa)),
        )
    };
    match guardado {
        Some(g) => Ok(LibroDeCargas {
            avisos: vec![format!("{motivo}; {RESPALDO}")],
            ..g.clone()
        }),
        None => Err(error),
    }
}

/// Con esto terminan los avisos de que se usó el respaldo.
pub(crate) const RESPALDO: &str = "se usa la última lectura guardada en el proyecto";

fn leer_o_respaldar(n: &FuenteNivel, guardado: &Nivel) -> Nivel {
    let falta = |p: &Option<PathBuf>| p.as_deref().is_none_or(|p| !p.is_file());
    if falta(&n.txt) {
        return desde_respaldo(guardado, "no se encontró el listado");
    }
    // Un `.DL` que no se puede leer no impide leer el listado.
    let motivo_del_dl = if n.dl.is_none() {
        None
    } else if falta(&n.dl) {
        Some("no se encontró el archivo .DL".to_owned())
    } else {
        match leer_nivel(n) {
            Ok(nuevo) => return con_losas_o_respaldo(nuevo, guardado),
            Err(e) => Some(format!("no se pudo leer el archivo .DL ({e})")),
        }
    };
    let solo_txt = FuenteNivel {
        dl: None,
        ..n.clone()
    };
    match (leer_nivel(&solo_txt), motivo_del_dl) {
        (Err(e), _) => desde_respaldo(guardado, &format!("no se pudo leer el listado ({e})")),
        (Ok(nuevo), None) => con_losas_o_respaldo(nuevo, guardado),
        // Solo si el listado sigue igual valen los datos del `.DL` que se guardaron con él.
        (Ok(nuevo), Some(motivo))
            if !guardado.esp.is_empty() && mismo_listado(&nuevo, guardado) =>
        {
            desde_respaldo(guardado, &motivo)
        }
        (Ok(mut nuevo), Some(motivo)) => {
            nuevo
                .avisos
                .push(format!("{motivo}; el listado no se contrastó"));
            con_losas_o_respaldo(nuevo, guardado)
        }
    }
}

fn con_losas_o_respaldo(nuevo: Nivel, guardado: &Nivel) -> Nivel {
    if nuevo.mom.is_empty() && !guardado.mom.is_empty() {
        desde_respaldo(guardado, "el listado no trae ninguna losa")
    } else {
        nuevo
    }
}

/// Si el listado recién leído, sin `.DL`, es el que se guardó.
fn mismo_listado(nuevo: &Nivel, guardado: &Nivel) -> bool {
    // Lo que el listado no dice pudo tomarse del `.DL`; lo que dice tiene que coincidir.
    let encabezado = |n: &Nivel| {
        let m = &n.meta;
        [
            &m.sistema,
            &m.archivo,
            &m.version,
            &m.reglamento,
            &m.fecha,
            &m.fc,
            &m.fy,
            &m.motor,
        ]
        .map(Clone::clone)
    };
    let mut pares = encabezado(nuevo).into_iter().zip(encabezado(guardado));
    pares.all(|(a, b)| a.is_none() || a == b)
        && nuevo.mom == guardado.mom
        && nuevo.ax == guardado.ax
        && nuevo.ay == guardado.ay
        && nuevo.apx == guardado.apx
        && nuevo.apy == guardado.apy
        && nuevo.sin_leer == guardado.sin_leer
}

fn desde_respaldo(guardado: &Nivel, motivo: &str) -> Nivel {
    let propios = guardado.avisos.iter().filter(|a| !a.ends_with(RESPALDO));
    Nivel {
        avisos: propios
            .cloned()
            .chain([format!("{motivo}; {RESPALDO}")])
            .collect(),
        ..guardado.clone()
    }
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

/// Nombres de los niveles cuya lectura cambió respecto de la guardada. Los avisos no cuentan.
fn niveles_cambiados(leidos: &[Nivel], guardados: &[Nivel]) -> Vec<String> {
    let igual = |a: &Nivel, b: &Nivel| {
        let sin_avisos = |n: &Nivel| Nivel {
            avisos: Vec::new(),
            ..n.clone()
        };
        sin_avisos(a) == sin_avisos(b)
    };
    leidos
        .iter()
        .filter(|n| {
            let previo = guardados.iter().find(|g| g.nombre == n.nombre);
            previo.is_some_and(|g| !igual(n, g))
        })
        .map(|n| n.nombre.clone())
        .collect()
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
    let error = |e: std::io::Error| ErrorNucleo::archivo(ruta, e);
    let mut archivo = BufWriter::new(std::fs::File::create(ruta).map_err(error)?);
    serde_json::to_writer_pretty(&mut archivo, valor).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    archivo.write_all(b"\n").map_err(error)?;
    archivo.flush().map_err(error)
}
