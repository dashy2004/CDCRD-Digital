//! Memoria de cálculo en Word a partir de los datos leídos y de lo editable.

mod academica;
mod bloque;
mod capitulos;
mod cargas;
mod frente;
mod numeros;
mod observaciones;
mod piezas;
mod propios;
mod tekla;
mod verificaciones;

use std::path::{Path, PathBuf};

use indexmap::IndexMap;

use crate::bloques::{self, Bloque, Papeles};
use crate::capitulos::{Lugar, Propios, Tabla};
use crate::config::Memoria;
use crate::datos::{tiene_contenido, Datos};
use crate::docx::{tiene_sobrantes, Documento, Pagina};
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
    /// De cada figura con poca resolución, su aviso entero y el resumido.
    figuras_borrosas: Vec<(String, String)>,
    /// Número y título de cada capítulo ya abierto, para decir cuál ocupa un número.
    abiertos: Vec<(String, String)>,
    /// Entrega académica: otra portada y sin firmas.
    academica: bool,
    /// Los capítulos propios y lo que se lleva contado en el que está abierto.
    propios: &'a Propios,
    secciones: u32,
    ecuaciones: u32,
    ejemplos: u32,
    /// Rótulo de cada clave que se puede citar con `[[clave]]`.
    remisiones: IndexMap<String, String>,
    /// Tablas largas que esperan al anexo.
    tablas_de_anexo: Vec<&'a Tabla>,
}

/// Lo que se escribe en la memoria.
#[derive(Clone, Copy)]
pub struct Entrada<'a> {
    pub cfg: &'a Memoria,
    pub datos: &'a Datos,
    /// Solo se escriben las marcadas para la memoria.
    pub verificaciones: &'a [Verificacion],
    /// Carpetas donde se buscan las imágenes y los archivos de los capítulos propios, en orden.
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
    // Lo mal escrito en `memoria.json` se dice antes de escribir nada.
    numeros::Sistema::de(&cfg.unidades)?;
    cfg.resolucion_minima()?;
    bloques::comprobar(&datos.bloques)?;
    let papeles = datos.bloques.iter().map(Bloque::papeles);
    let papeles = papeles.collect::<Resultado<Vec<_>>>()?;
    let academica = cfg.es_academica()?;
    let propios = crate::capitulos::leer(cfg, carpetas_imagenes)?;
    let avisos_de_los_propios = propios.avisos.clone();
    // Con las marcas `{{…}}` de sus textos ya cambiadas por los datos.
    let cfg = propios.memoria.as_ref().unwrap_or(cfg);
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
        observaciones: avisos_de_los_propios,
        figuras_borrosas: Vec::new(),
        abiertos: Vec::new(),
        academica,
        propios: &propios,
        secciones: 0,
        ecuaciones: 0,
        ejemplos: 0,
        remisiones: IndexMap::new(),
        tablas_de_anexo: Vec::new(),
    };
    let logo = g.imagen(&cfg.portada.logo);
    g.portada(logo.as_ref());
    if !academica || cfg.academica.hoja_de_control {
        g.hoja_de_control(!academica);
    }
    g.indice();
    // Los capítulos propios pueden traer su propia descripción del proyecto.
    let mut ultimo = if cfg.omitir_descripcion && !propios.capitulos.is_empty() {
        0
    } else {
        g.capitulo_proyecto(1);
        1
    };
    if solo_capitulos_propios(cfg, datos, verificaciones) {
        // Nada del programa los separa: van seguidos y manda el número que pida cada uno.
        ultimo = g.capitulos_propios_por_numero(ultimo)?;
    } else {
        ultimo = g.capitulos_propios(ultimo, Lugar::DespuesDeProyecto)?;
        if g.capitulo_cargas(ultimo + 1) {
            ultimo += 1;
        }
        if !datos.niveles.is_empty() {
            ultimo += 1;
            g.capitulo_losas(ultimo);
        }
        ultimo = g.capitulos_propios(ultimo, Lugar::AntesDeEdificio)?;
        for (bloque, papeles) in datos.bloques.iter().zip(&papeles) {
            ultimo += 1;
            g.capitulo_de_bloque(ultimo, bloque, papeles)?;
        }
        ultimo = g.capitulos_propios(ultimo, Lugar::DespuesDeEdificio)?;
        if g.capitulo_tekla(ultimo + 1)? {
            ultimo += 1;
        }
        if g.capitulo_fundaciones(ultimo + 1) {
            ultimo += 1;
        }
        if g.capitulo_verificaciones(ultimo + 1, verificaciones)? {
            ultimo += 1;
        }
        ultimo = g.capitulos_propios(ultimo, Lugar::AlFinal)?;
    }
    let anexo = g.imagenes_del_anexo();
    g.observar_figuras_borrosas();
    let observaciones = g.capitulo_observaciones(ultimo + 1);
    g.anexo_de_figuras(anexo);
    g.anexo_de_tablas();
    g.resolver_remisiones()?;
    let pagina = pagina(cfg, logo, academica);
    if !propios.capitulos.is_empty() || !cfg.datos_capitulos.is_empty() {
        sin_marcas_sobrantes(&g.doc, &pagina)?;
    }
    Ok(Generada {
        docx: g.doc.empaquetar(&pagina)?,
        observaciones,
    })
}

/// El programa no escribe ningún capítulo entre los propios: ni cargas, ni losas, ni edificios,
/// ni fundaciones, ni verificaciones.
fn solo_capitulos_propios(cfg: &Memoria, datos: &Datos, verificaciones: &[Verificacion]) -> bool {
    let fundaciones = &cfg.fundaciones;
    datos.sobrecarga.is_empty()
        && datos.niveles.is_empty()
        && datos.bloques.is_empty()
        && cfg.tekla.is_empty()
        && fundaciones.texto.is_empty()
        && fundaciones.figuras.is_empty()
        && !verificaciones.iter().any(|v| v.en_memoria)
}

/// Comprobación final de una memoria con capítulos propios: en el documento no puede quedar
/// una marca `{{…}}` ni una cita `[[…]]` sin cambiar. Si queda, se dice dónde y no se emite.
fn sin_marcas_sobrantes(doc: &Documento, pagina: &Pagina) -> Resultado<()> {
    let mut hallados = doc.sin_cambiar();
    let de_la_pagina = [
        ("el encabezado", &pagina.encabezado_fuerte),
        ("el encabezado", &pagina.encabezado),
        ("el pie de página", &pagina.pie),
    ];
    for (donde, texto) in de_la_pagina {
        if tiene_sobrantes(texto) {
            hallados.push(format!("en {donde}: «{texto}»"));
        }
    }
    if hallados.is_empty() {
        return Ok(());
    }
    let lista: Vec<String> = hallados
        .iter()
        .enumerate()
        .map(|(i, h)| format!("  {}. {h}", i + 1))
        .collect();
    Err(ErrorNucleo::Entrada(format!(
        "en el documento quedó texto sin interpretar ({{{{…}}}} o [[…]]); la memoria no se generó:\n{}",
        lista.join("\n")
    )))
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

fn pagina(cfg: &Memoria, logo: Option<Imagen>, es_academica: bool) -> Pagina {
    let revision = match cfg.control.revision.as_str() {
        "" => String::new(),
        r => format!("   |   Rev. {r}"),
    };
    let pie = if es_academica {
        academica::pie(cfg)
    } else {
        unir(
            " · ",
            &[&cfg.responsable.nombre, &cfg.responsable.credencial],
        )
    };
    let titulo = match cfg.portada.titulo_corto.as_str() {
        "" => unir(" · ", &[&cfg.portada.titulo, &cfg.portada.subtitulo]),
        corto => corto.to_owned(),
    };
    Pagina {
        ancho_texto_cm: ANCHO_CM,
        encabezado_fuerte: titulo,
        encabezado: format!("   |   Memoria de cálculos estructurales{revision}"),
        pie,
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
        // En las carpetas del proyecto, no en el directorio de trabajo.
        let ruta = crate::capitulos::hallar(nombre, self.carpetas_imagenes);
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
