//! Memoria de cálculo en Word a partir de los datos leídos y de lo editable.

mod bloque;
mod capitulos;
mod cargas;
mod frente;
mod numeros;
mod observaciones;
mod piezas;
mod verificaciones;

use std::path::{Path, PathBuf};

use crate::bloques::{self, Bloque, Papeles};
use crate::config::Memoria;
use crate::datos::{tiene_contenido, Datos};
use crate::docx::{Documento, Pagina};
use crate::imagenes::Imagen;
use crate::verificaciones::Verificacion;
use crate::{ErrorNucleo, Resultado};

/// Ancho útil de la página carta con los márgenes de la memoria.
const ANCHO_CM: f64 = 17.2;

#[derive(Debug)]
pub struct Generada {
    pub docx: Vec<u8>,
    /// Puntos que el documento deja para que los revise el ingeniero.
    pub observaciones: Vec<String>,
}

struct Generador<'a> {
    cfg: &'a Memoria,
    datos: &'a Datos,
    /// Los casos de cada bloque, en el orden de los datos.
    papeles: &'a [Papeles],
    carpetas_imagenes: &'a [PathBuf],
    doc: Documento,
    capitulo: String,
    /// Número de la sección abierta y subsecciones que lleva.
    seccion: String,
    subsecciones: u32,
    tablas: u32,
    figuras: u32,
    observaciones: Vec<String>,
}

/// Lo que se escribe en la memoria.
#[derive(Clone, Copy)]
pub struct Entrada<'a> {
    pub cfg: &'a Memoria,
    pub datos: &'a Datos,
    /// Solo se escriben las marcadas para la memoria.
    pub verificaciones: &'a [Verificacion],
    /// Carpetas donde se buscan las imágenes, en orden.
    pub carpetas_imagenes: &'a [PathBuf],
}

pub fn generar(entrada: Entrada) -> Resultado<Generada> {
    let Entrada {
        cfg,
        datos,
        verificaciones,
        carpetas_imagenes,
    } = entrada;
    rechazar_lo_pendiente(cfg, datos)?;
    bloques::comprobar(&datos.bloques)?;
    let papeles = datos.bloques.iter().map(Bloque::papeles);
    let papeles = papeles.collect::<Resultado<Vec<_>>>()?;
    let mut g = Generador {
        cfg,
        datos,
        papeles: &papeles,
        carpetas_imagenes,
        doc: Documento::nuevo(),
        capitulo: String::new(),
        seccion: String::new(),
        subsecciones: 0,
        tablas: 0,
        figuras: 0,
        observaciones: Vec::new(),
    };
    let logo = g.imagen(&cfg.portada.logo);
    g.portada(logo.as_ref());
    g.hoja_de_control();
    g.indice();
    g.capitulo_proyecto(1);
    let mut ultimo = 1;
    if g.capitulo_cargas(ultimo + 1) {
        ultimo += 1;
    }
    if !datos.niveles.is_empty() {
        ultimo += 1;
        g.capitulo_losas(ultimo);
    }
    for (bloque, papeles) in datos.bloques.iter().zip(&papeles) {
        ultimo += 1;
        g.capitulo_de_bloque(ultimo, bloque, papeles)?;
    }
    if g.capitulo_fundaciones(ultimo + 1) {
        ultimo += 1;
    }
    if g.capitulo_verificaciones(ultimo + 1, verificaciones)? {
        ultimo += 1;
    }
    let anexo = g.imagenes_del_anexo();
    let observaciones = g.capitulo_observaciones(ultimo + 1);
    g.anexo_de_figuras(anexo);
    Ok(Generada {
        docx: g.doc.empaquetar(&pagina(cfg, logo))?,
        observaciones,
    })
}

/// Un capítulo que falta debe detener la emisión: el documento parecería completo sin estarlo.
fn rechazar_lo_pendiente(cfg: &Memoria, datos: &Datos) -> Resultado<()> {
    let cruce = cfg
        .otros
        .get("checklist_mivhed")
        .is_some_and(tiene_contenido);
    let pendientes: Vec<&str> = [
        (datos.fundaciones.is_some(), "fundaciones"),
        (datos.referencia_pdf, "referencia en PDF"),
        (cruce, "el cruce con el checklist del MIVHED"),
    ]
    .iter()
    .filter(|(hay, _)| *hay)
    .map(|(_, que)| *que)
    .collect();
    if pendientes.is_empty() {
        return Ok(());
    }
    Err(ErrorNucleo::Entrada(format!(
        "la memoria pide {}, que esta aplicación todavía no escribe; use el motor de calculo/memoria-diseno",
        pendientes.join(", ")
    )))
}

fn pagina(cfg: &Memoria, logo: Option<Imagen>) -> Pagina {
    let revision = match cfg.control.revision.as_str() {
        "" => String::new(),
        r => format!("   |   Rev. {r}"),
    };
    Pagina {
        ancho_texto_cm: ANCHO_CM,
        encabezado_fuerte: unir(" · ", &[&cfg.portada.titulo, &cfg.portada.subtitulo]),
        encabezado: format!("   |   Memoria de cálculos estructurales{revision}"),
        pie: unir(
            " · ",
            &[&cfg.responsable.nombre, &cfg.responsable.credencial],
        ),
        logo,
        marca_de_agua: cfg.control.marca_de_agua.clone(),
    }
}

/// Une los textos que no están vacíos.
fn unir(separador: &str, textos: &[&str]) -> String {
    let llenos: Vec<&str> = textos.iter().copied().filter(|t| !t.is_empty()).collect();
    llenos.join(separador)
}

fn o_guion(s: &str) -> &str {
    if s.is_empty() {
        "—"
    } else {
        s
    }
}

impl Generador<'_> {
    /// Imagen indicada en `memoria.json`; si no se puede usar, queda como observación.
    fn imagen(&mut self, nombre: &str) -> Option<Imagen> {
        if nombre.is_empty() {
            return None;
        }
        let directa = PathBuf::from(nombre);
        let ruta = std::iter::once(directa.clone())
            .chain(self.carpetas_imagenes.iter().map(|c| c.join(nombre)))
            .find(|p| p.is_file());
        let problema = match ruta.as_deref().map(Imagen::leer) {
            Some(Ok(i)) => return Some(i),
            Some(Err(_)) => {
                format!("La imagen «{nombre}» indicada en memoria.json no es PNG ni JPEG.")
            }
            None => format!("No se encontró la imagen «{nombre}» indicada en memoria.json."),
        };
        if !self.observaciones.contains(&problema) {
            self.observaciones.push(problema);
        }
        None
    }
}

/// Genera la memoria y la escribe en `salida`.
pub fn generar_archivo(entrada: Entrada, salida: &Path) -> Resultado<Generada> {
    let generada = generar(entrada)?;
    std::fs::write(salida, &generada.docx).map_err(|e| {
        let causa =
            if e.kind() == std::io::ErrorKind::PermissionDenied || e.raw_os_error() == Some(32) {
                "está abierto en otro programa o no hay permiso; ciérrelo y repita".to_owned()
            } else {
                e.to_string()
            };
        ErrorNucleo::archivo(salida, causa)
    })?;
    Ok(generada)
}
