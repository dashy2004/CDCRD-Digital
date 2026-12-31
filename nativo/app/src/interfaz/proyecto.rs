//! Lo que la ventana tiene abierto: niveles de losas, verificaciones y textos de la memoria.

use std::path::{Path, PathBuf};

use cdcrd_nucleo::cargas::{LibroDeCargas, SinHojas};
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{
    fuentes_del_manifiesto, leer_json, Datos, FuenteNivel, Fuentes, Lectura,
};
use cdcrd_nucleo::losas::Nivel;
use cdcrd_nucleo::proyecto::{Contenido, EXTENSION};
use cdcrd_nucleo::verificaciones::Verificacion;
use cdcrd_nucleo::{memoria, ErrorNucleo, Resultado};

/// Extensiones de un libro de Excel.
pub const LIBROS: [&str; 3] = ["xlsx", "xlsm", "xls"];

#[derive(Default, Clone)]
pub struct Proyecto {
    pub fuentes: Fuentes,
    /// Lo leído de cada fuente.
    pub(super) lectura: Lectura,
    /// Lo leído, ya unido: es lo que se muestra y se escribe.
    pub datos: Option<Datos>,
    pub cfg: Memoria,
    pub verificaciones: Vec<Verificacion>,
    /// Archivo `.cdcrd` abierto o donde se guardó por última vez.
    pub ruta: Option<PathBuf>,
    /// Carpeta del último archivo abierto; ahí se propone guardar.
    pub carpeta: Option<PathBuf>,
    /// Carpeta de donde salió `cfg`; ahí se buscan primero sus imágenes.
    carpeta_cfg: Option<PathBuf>,
    /// Lo último guardado, para saber si hay cambios.
    guardado: Contenido,
}

/// Claves por las que un `.json` es un manifiesto de fuentes.
const FUENTES: [&str; 3] = ["niveles", "bloques", "bloques_json"];

fn es_manifiesto(v: &serde_json::Value) -> bool {
    FUENTES.iter().any(|clave| v.get(clave).is_some())
}

fn con_extension(ruta: &Path, extension: &str) -> bool {
    ruta.extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
}

/// Archivo del mismo nombre y otra extensión, sin distinguir mayúsculas.
fn hermano(ruta: &Path, extension: &str) -> Option<PathBuf> {
    [extension.to_uppercase(), extension.to_lowercase()]
        .iter()
        .map(|e| ruta.with_extension(e))
        .find(|p| p.is_file())
}

/// Windows no distingue mayúsculas en las rutas; al resolverlas quedan escritas igual.
fn es_el_mismo(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => a == b,
    }
}

impl Proyecto {
    /// Abre un proyecto, que sustituye a todo lo abierto, o añade a este listados `.TXT`, sus
    /// `.DL`, un libro de cargas, un manifiesto o un `memoria.json`. Devuelve un aviso si hay algo que revisar.
    pub fn abrir(&mut self, rutas: &[PathBuf]) -> Resultado<Option<String>> {
        if let [ruta] = rutas {
            if es_proyecto(ruta) {
                let (abierto, aviso) = Self::del_archivo(ruta)?;
                *self = abierto;
                return Ok(aviso);
            }
        }
        if rutas.iter().any(|r| es_proyecto(r)) {
            return Err(ErrorNucleo::Entrada(
                "abra el proyecto solo y añada después los demás archivos".into(),
            ));
        }
        // Se trabaja en una copia: si un archivo falla, lo que estaba abierto queda como estaba.
        let mut nuevo = self.clone();
        // Primero los `.json`: un manifiesto sustituye los niveles, y borraría los recién puestos.
        let (json, listados): (Vec<&PathBuf>, Vec<_>) =
            rutas.iter().partition(|r| con_extension(r, "json"));
        for ruta in json {
            nuevo.abrir_json(ruta)?;
        }
        let (libros, listados): (Vec<&PathBuf>, Vec<_>) =
            listados.into_iter().partition(|r| es_libro(r));
        match libros.as_slice() {
            [] => {}
            [libro] => nuevo.poner_libro(libro),
            _ => {
                return Err(ErrorNucleo::Entrada(
                    "elija un solo libro de cargas: el proyecto lleva uno".into(),
                ))
            }
        }
        for ruta in listados {
            nuevo.agregar_nivel(ruta)?;
        }
        let previos = nuevo.contenido();
        nuevo.lectura = previos.leer()?;
        nuevo.unir()?;
        nuevo.carpeta = rutas.last().and_then(|r| r.parent()).map(Path::to_path_buf);
        // Un nivel al que se le acaba de añadir su `.DL` cambia porque se pidió.
        let igual_que_antes = |n: &&Nivel| {
            let abiertas = &previos.fuentes.niveles;
            let mut fuentes = self.fuentes.niveles.iter().filter(|f| abiertas.contains(f));
            fuentes.any(|f| f.nombre == n.nombre)
        };
        let niveles = nuevo.lectura.niveles.iter().filter(igual_que_antes);
        let leido = Lectura {
            niveles: niveles.cloned().collect(),
            cargas: nuevo.lectura.cargas.clone(),
            bloques: nuevo.lectura.bloques.clone(),
        };
        let cambios = leido.cambios(&previos.lectura);
        *self = nuevo;
        Ok(cambios.map(|c| {
            format!("Mientras estaba abierto cambió {c}. Ya se muestra lo nuevo: revíselo.")
        }))
    }

    /// Lo que ya está escrito y se perdería al abrir `rutas`, para preguntarlo antes.
    pub fn se_perderia(&self, rutas: &[PathBuf]) -> Vec<&'static str> {
        let trae = |clave: &str| {
            let mut json = rutas.iter().filter(|r| con_extension(r, "json"));
            json.any(|r| leer_json(r).is_ok_and(|v| v.get(clave).is_some()))
        };
        let textos = self.cfg != Memoria::default() && trae("portada");
        let otras_fuentes = FUENTES.iter().any(|clave| trae(clave));
        let niveles = !self.fuentes.niveles.is_empty() && otras_fuentes;
        let bloques = !self.fuentes.bloques.is_empty() && otras_fuentes;
        let otro_libro = |actual: &PathBuf| {
            let mut libros = rutas.iter().filter(|r| es_libro(r));
            otras_fuentes || libros.any(|r| !es_el_mismo(r, actual))
        };
        let cargas = self.fuentes.cargas.as_ref().is_some_and(otro_libro);
        [
            (textos, "los textos del documento"),
            (niveles, "los niveles de losas"),
            (bloques, "los bloques de ETABS"),
            (cargas, "el libro de cargas"),
        ]
        .into_iter()
        .filter_map(|(si, que)| si.then_some(que))
        .collect()
    }

    fn del_archivo(ruta: &Path) -> Resultado<(Self, Option<String>)> {
        let c = Contenido::abrir(ruta)?;
        let carpeta = ruta.parent().map(Path::to_path_buf);
        let lectura = c.leer()?;
        let cambios = lectura.cambios(&c.lectura);
        let mut p = Self {
            lectura,
            datos: None,
            fuentes: c.fuentes,
            cfg: c.memoria,
            verificaciones: c.verificaciones,
            ruta: Some(ruta.to_path_buf()),
            carpeta: carpeta.clone(),
            carpeta_cfg: carpeta,
            guardado: Contenido::default(),
        };
        p.unir()?;
        p.guardado = p.contenido();
        let Some(cambios) = cambios else {
            return Ok((p, None));
        };
        // Lo que hay en pantalla ya no es lo guardado.
        p.guardado.lectura = c.lectura;
        let aviso = format!(
            "Desde que se guardó el proyecto cambió {cambios}. Ya se muestra lo nuevo: revíselo \
             y guarde."
        );
        Ok((p, Some(aviso)))
    }

    fn contenido(&self) -> Contenido {
        Contenido {
            fuentes: self.fuentes.clone(),
            lectura: self.lectura.clone(),
            memoria: self.cfg.clone(),
            verificaciones: self.verificaciones.clone(),
        }
    }

    /// Une lo leído con lo que dicen las fuentes; no vuelve al disco.
    fn unir(&mut self) -> Resultado<()> {
        self.datos = self.lectura.datos(&self.fuentes, SinHojas::Avisa)?;
        Ok(())
    }

    pub fn sin_guardar(&self) -> bool {
        // Sin copiar nada: la ventana lo pregunta en cada cuadro.
        let g = &self.guardado;
        self.fuentes != g.fuentes
            || self.cfg != g.memoria
            || self.verificaciones != g.verificaciones
            || self.lectura != g.lectura
    }

    pub fn guardar(&mut self, ruta: &Path) -> Resultado<()> {
        let contenido = self.contenido();
        contenido.guardar(ruta)?;
        self.guardado = contenido;
        self.ruta = Some(ruta.to_path_buf());
        self.carpeta = ruta.parent().map(Path::to_path_buf);
        Ok(())
    }

    /// Nombre para el título de la ventana.
    pub fn nombre(&self) -> String {
        self.ruta
            .as_deref()
            .and_then(Path::file_stem)
            .map_or_else(|| "Sin título".into(), |n| n.to_string_lossy().into_owned())
    }

    fn abrir_json(&mut self, ruta: &Path) -> Resultado<()> {
        let v = leer_json(ruta)?;
        if v.get("portada").is_some() {
            let carpeta = ruta.parent().unwrap_or(Path::new("")).to_path_buf();
            self.cfg = Memoria::leer(ruta)?.con_imagenes_de(&carpeta);
            self.carpeta_cfg = Some(carpeta);
        } else if es_manifiesto(&v) {
            self.fuentes = fuentes_del_manifiesto(ruta)?;
            // Son otras fuentes: las lecturas de las anteriores no les sirven de respaldo.
            self.lectura = Lectura::default();
        } else {
            return Err(ErrorNucleo::formato(
                ruta,
                "no es un fuentes.json ni un memoria.json",
            ));
        }
        Ok(())
    }

    fn poner_libro(&mut self, ruta: &Path) {
        let mismo = |r: &PathBuf| es_el_mismo(r, ruta);
        if self.fuentes.cargas.as_ref().is_some_and(|r| !mismo(r)) {
            // Ni la lectura ni las hojas elegidas del anterior le sirven a este.
            self.lectura.cargas = None;
            for n in &mut self.fuentes.niveles {
                elegir_hojas(n, &Hojas::PorNombre);
            }
        }
        self.fuentes.cargas = Some(ruta.to_path_buf());
    }

    pub fn quitar_libro(&mut self) -> Resultado<()> {
        self.fuentes.cargas = None;
        self.lectura.cargas = None;
        for n in &mut self.fuentes.niveles {
            elegir_hojas(n, &Hojas::PorNombre);
        }
        self.unir()
    }

    pub fn libro(&self) -> Option<&LibroDeCargas> {
        self.lectura.cargas.as_ref()
    }

    /// Cambia las hojas del libro que usa el nivel.
    pub fn usar_hojas(&mut self, i: usize, hojas: &Hojas) -> Resultado<()> {
        if let Some(n) = self.fuentes.niveles.get_mut(i) {
            elegir_hojas(n, hojas);
        }
        self.unir()
    }

    fn agregar_nivel(&mut self, ruta: &Path) -> Resultado<()> {
        let (txt, dl) = if con_extension(ruta, "txt") {
            (Some(ruta.to_path_buf()), hermano(ruta, "dl"))
        } else if con_extension(ruta, "dl") {
            (hermano(ruta, "txt"), Some(ruta.to_path_buf()))
        } else {
            return Err(ErrorNucleo::Entrada(format!(
                "{} no es un listado .TXT, un .DL, un libro de Excel ni un .json",
                ruta.display()
            )));
        };
        let Some(txt) = txt else {
            return Err(ErrorNucleo::Entrada(format!(
                "falta el listado .TXT de {}; expórtelo desde Losas.exe en la misma carpeta",
                ruta.display()
            )));
        };
        let abierto = |n: &&mut FuenteNivel| n.txt.as_deref().is_some_and(|t| es_el_mismo(t, &txt));
        if let Some(n) = self.fuentes.niveles.iter_mut().find(abierto) {
            n.dl = dl.or(n.dl.take());
            return Ok(());
        }
        let nombre = self.nombre_libre(&txt);
        self.fuentes.niveles.push(FuenteNivel {
            nombre,
            txt: Some(txt),
            dl,
            ..FuenteNivel::default()
        });
        Ok(())
    }

    /// Nombre del archivo; si ya hay un nivel así, se le añade la carpeta o un número.
    fn nombre_libre(&self, txt: &Path) -> String {
        let texto =
            |p: Option<&std::ffi::OsStr>| p.unwrap_or_default().to_string_lossy().into_owned();
        let nombre = texto(txt.file_stem());
        let carpeta = texto(txt.parent().and_then(Path::file_name));
        let libre = |x: &String| {
            let ocupado = |n: &FuenteNivel| n.nombre.to_lowercase() == x.to_lowercase();
            !self.fuentes.niveles.iter().any(ocupado)
        };
        [nombre.clone(), format!("{nombre} ({carpeta})")]
            .into_iter()
            .chain((2..).map(|i| format!("{nombre} {i}")))
            .find(libre)
            .unwrap_or(nombre)
    }

    pub fn quitar(&mut self, i: usize) -> Resultado<()> {
        if i >= self.fuentes.niveles.len() || i >= self.lectura.niveles.len() {
            return Ok(());
        }
        let mut nuevo = self.clone();
        nuevo.fuentes.niveles.remove(i);
        nuevo.lectura.niveles.remove(i);
        nuevo.unir()?;
        *self = nuevo;
        Ok(())
    }

    /// Cambia el nombre del nivel y lo lleva a los datos y a sus avisos. Las hojas elegidas a mano
    /// se conservan; las tomadas por el nombre, solo si el libro no tiene otras con el nuevo.
    pub fn renombrar(&mut self, i: usize, nombre: &str) -> Resultado<()> {
        let nombre = nombre.trim();
        let usadas = self
            .datos
            .as_ref()
            .and_then(|d| d.niveles.get(i)?.hojas.clone());
        let mut nuevo = self.clone();
        let (Some(fuente), Some(leido)) = (
            nuevo.fuentes.niveles.get_mut(i),
            nuevo.lectura.niveles.get_mut(i),
        ) else {
            return Ok(());
        };
        if nombre.is_empty() || nombre == fuente.nombre {
            return Ok(());
        }
        nombre.clone_into(&mut fuente.nombre);
        nombre.clone_into(&mut leido.nombre);
        if let (Some(libro), Some(usadas)) = (self.libro(), usadas) {
            let a_mano = fuente.hoja_espesor.is_some() || fuente.hoja_carga.is_some();
            if !a_mano && libro.hojas_del(nombre, None).is_err() {
                fuente.hoja_espesor = Some(usadas.espesor);
                fuente.hoja_carga = Some(usadas.carga);
            }
        }
        nuevo.unir()?;
        *self = nuevo;
        Ok(())
    }

    /// Hay algo que escribir en la memoria.
    pub fn hay_contenido(&self) -> bool {
        self.datos.is_some() || self.verificaciones.iter().any(|v| v.en_memoria)
    }

    /// Escribe el Word; devuelve las observaciones que deja en él.
    pub fn generar(&mut self, salida: &Path) -> Resultado<Vec<String>> {
        if !self.hay_contenido() {
            return Err(ErrorNucleo::Entrada(
                "agregue un nivel de losas o marque una verificación para la memoria".into(),
            ));
        }
        let en_disco = self.contenido().leer()?;
        if en_disco != self.lectura {
            let que = match en_disco.cambios(&self.lectura) {
                None => "cambió lo que se pudo leer de los archivos; vea los avisos".to_owned(),
                Some(c) => format!("desde que se abrió cambió {c}; ya se muestra lo nuevo"),
            };
            self.lectura = en_disco;
            self.unir()?;
            return Err(ErrorNucleo::Entrada(format!(
                "{que}. Revíselo y vuelva a generar"
            )));
        }
        let carpetas: Vec<PathBuf> = [
            self.carpeta_cfg.as_deref(),
            self.carpeta.as_deref(),
            salida.parent(),
        ]
        .into_iter()
        .flatten()
        .map(Path::to_path_buf)
        .collect();
        let sin_datos = Datos::default();
        let entrada = memoria::Entrada {
            cfg: &self.cfg,
            datos: self.datos.as_ref().unwrap_or(&sin_datos),
            verificaciones: &self.verificaciones,
            carpetas_imagenes: &carpetas,
        };
        Ok(memoria::generar_archivo(entrada, salida)?.observaciones)
    }
}

/// Las hojas del libro de cargas que usa un nivel.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hojas {
    /// «Espesor <nivel>» y «Carga <nivel>».
    PorNombre,
    /// Las de otro nombre del libro.
    De(String),
    /// El nivel no está en el libro.
    Ninguna,
}

fn elegir_hojas(n: &mut FuenteNivel, hojas: &Hojas) {
    let de = |prefijo: &str| match hojas {
        Hojas::De(nivel) => Some(format!("{prefijo} {nivel}")),
        _ => None,
    };
    n.hoja_espesor = de("Espesor");
    n.hoja_carga = de("Carga");
    n.sin_hojas = *hojas == Hojas::Ninguna;
}

fn es_libro(ruta: &Path) -> bool {
    LIBROS.iter().any(|e| con_extension(ruta, e))
}

pub fn es_proyecto(ruta: &Path) -> bool {
    con_extension(ruta, EXTENSION)
}

#[cfg(test)]
mod pruebas;
