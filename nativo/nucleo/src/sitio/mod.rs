//! Espectro de diseño a partir de un punto del mapa.
//!
//! De la latitud, la longitud y la clase de sitio salen Ss, S1, la zona, el campo cercano, los
//! factores de sitio y la curva T–Sa, con el CDCRD o con el R-001 para comparar. El factor de
//! reducción y el de uso o importancia no entran: son datos del proyecto.

mod datos;
mod espectro;
mod factores;
mod geometria;
mod salida;
mod ubicacion;

use serde::Serialize;
use unicode_normalization::UnicodeNormalization;

pub use espectro::{
    alcanza, categorias, parametros, Categorias, Parametros, HOLGURA_DE_UMBRAL, PERIODO_FINAL,
};
pub use factores::factores;
pub use salida::{capas_del_mapa, texto_para_etabs, CapasDelMapa};
pub use ubicacion::{ubicar, Ubicacion, Zona};

use crate::verificaciones::redondear;
use crate::{ErrorNucleo, Resultado};

/// Latitud y longitud en grados decimales; al oeste de Greenwich la longitud es negativa.
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
pub struct Punto {
    pub lat: f64,
    pub lon: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Codigo {
    /// Código de Construcción de la República Dominicana, Tomo I, Título 2 (2026).
    Cdcrd,
    /// Reglamento R-001 para el análisis y diseño sísmico de estructuras (2011).
    R001,
}

/// De dónde toma el R-001 los valores de referencia: el Art. 34 admite la Tabla 1 o los mapas.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum OrigenR001 {
    #[default]
    Tabla,
    Mapa,
}

/// Clase de sitio de la Tabla 6 del CDCRD (Tabla 3 del R-001). La clase F pide un estudio
/// específico y no tiene factores de tabla.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaseSitio {
    A,
    B,
    C,
    D,
    E,
}

impl ClaseSitio {
    pub fn leer(texto: &str) -> Resultado<Self> {
        match texto.trim().to_uppercase().as_str() {
            "A" => Ok(Self::A),
            "B" => Ok(Self::B),
            "C" => Ok(Self::C),
            "D" => Ok(Self::D),
            "E" => Ok(Self::E),
            "F" => Err(ErrorNucleo::Entrada(
                "la clase de sitio F requiere una evaluación específica del sitio (CDCRD 2.9.3): no hay \
                 factores de tabla"
                    .to_owned(),
            )),
            otro => Err(ErrorNucleo::Entrada(format!(
                "clase de sitio «{otro}» no reconocida; son A, B, C, D y E"
            ))),
        }
    }

    pub fn letra(self) -> &'static str {
        match self {
            Self::A => "A",
            Self::B => "B",
            Self::C => "C",
            Self::D => "D",
            Self::E => "E",
        }
    }
}

impl Codigo {
    pub fn leer(texto: &str) -> Resultado<Self> {
        match texto.trim().to_lowercase().replace('-', "").as_str() {
            "cdcrd" => Ok(Self::Cdcrd),
            "r001" => Ok(Self::R001),
            otro => Err(ErrorNucleo::Entrada(format!(
                "código «{otro}» no reconocido; son cdcrd y r001"
            ))),
        }
    }

    fn nombre(self) -> &'static str {
        match self {
            Self::Cdcrd => "CDCRD, Tomo I, Título 2 (2026)",
            Self::R001 => "R-001 (2011)",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct Consulta {
    pub punto: Punto,
    pub clase: ClaseSitio,
    pub codigo: Codigo,
    pub origen_r001: OrigenR001,
}

/// Espectro elástico de diseño en un punto, con lo que hace falta para reproducirlo.
#[derive(Clone, Debug, Serialize)]
pub struct Espectro {
    pub codigo: &'static str,
    pub clase_sitio: &'static str,
    pub ubicacion: Ubicacion,
    pub origen_de_ss_y_s1: &'static str,
    /// Aceleraciones de referencia usadas, en g.
    pub ss: f64,
    pub s1: f64,
    pub fa: f64,
    pub fv: f64,
    #[serde(flatten)]
    pub parametros: Parametros,
    pub categoria_de_diseno_sismico: Option<Categorias>,
    pub unidades: &'static str,
    /// Puntos `(T en s, Sa en g)`.
    pub curva: Vec<(f64, f64)>,
    pub fuentes: Vec<&'static str>,
    pub avisos: Vec<String>,
}

const UNIDADES: &str =
    "aceleraciones en g, períodos en s, distancias en km; espectro elástico con 5 % de amortiguamiento, sin \
     dividir entre el factor de reducción ni multiplicar por el de uso o importancia";

const FUENTES_CDCRD: [&str; 6] = [
    "Zona: CDCRD, Tomo I, 2.9.4.1 y Figura 3 (p. 45 del PDF)",
    "Ss y S1: 2.9.4.2, Figuras 4 y 5 (pp. 46 y 47)",
    "Campo cercano: 2.9.4.3 y Figura 6 (pp. 46 y 48)",
    "Fa y Fv: 2.9.2, Tablas 7 y 8 (p. 44)",
    "SDS, SD1 y forma del espectro: 2.9.4.4 y 2.9.4.5.1, ecuaciones 7, 8, 11 y 12; en campo cercano, 2.9.4.4.1 y \
     2.9.4.5.2, ecuaciones 9 y 10 (pp. 46 a 50)",
    "Categoría de diseño sísmico: 2.9.5, Tablas 9 y 10 (pp. 49 a 51)",
];
const FUENTES_R001: [&str; 5] = [
    "Zona: R-001, Art. 8 y Mapa 1 (pp. 10 y 11 del PDF)",
    "Ss y S1: Art. 9, Tabla 1 (p. 11); por mapa, Art. 11 y 34, Mapas 6 y 7 (pp. 51 y 52)",
    "Campo cercano: Art. 6 y párrafo del Art. 34, Mapa 11 (pp. 6, 24 y 56)",
    "Fa y Fv: Art. 21, Tablas 4, 5 y 6 (p. 17)",
    "Espectro: Art. 34 (pp. 23 y 24)",
];

/// Valores de la Tabla 1 del R-001 para la zona.
fn de_la_tabla_1(zona: Zona) -> (f64, f64) {
    let tabla: serde_json::Value = datos::leer(datos::TABLAS_R001, "Tabla 1 del R-001");
    let fila = &tabla["zonas"][if zona == Zona::I { "I" } else { "II" }];
    (
        fila["Ss"].as_f64().unwrap_or(f64::NAN),
        fila["S1"].as_f64().unwrap_or(f64::NAN),
    )
}

/// Espectro de diseño de la consulta. Los avisos dicen cuándo el resultado depende de un
/// límite que la figura no permite fijar.
pub fn espectro(c: Consulta) -> Resultado<Espectro> {
    let ubicacion = ubicar(c.punto)?;
    let por_tabla = c.codigo == Codigo::R001 && c.origen_r001 == OrigenR001::Tabla;
    let (ss, s1) = if por_tabla {
        de_la_tabla_1(ubicacion.zona)
    } else {
        (ubicacion.ss_mapa, ubicacion.s1_mapa)
    };
    let (fa, fv) = factores(c.codigo, c.clase, ss, s1)?;
    let p = parametros(ss, s1, fa, fv, ubicacion.campo_cercano);
    let mut avisos = ubicacion.avisos.clone();
    if c.clase == ClaseSitio::E && c.codigo == Codigo::Cdcrd {
        avisos.push(
            "Sitio clase E: revise 2.9.3 y 2.9.3.1 del CDCRD antes de usar los factores de tabla."
                .to_owned(),
        );
    }
    let a4 = |x: f64| redondear(x, 4);
    Ok(Espectro {
        codigo: c.codigo.nombre(),
        clase_sitio: c.clase.letra(),
        origen_de_ss_y_s1: if por_tabla {
            "Tabla 1 del R-001, por zona"
        } else {
            "mapas de isoaceleraciones"
        },
        ss,
        s1,
        fa: a4(fa),
        fv: a4(fv),
        parametros: Parametros {
            sms: a4(p.sms),
            sm1: a4(p.sm1),
            sds: a4(p.sds),
            sd1: a4(p.sd1),
            t0: p.t0.map(a4),
            ts: a4(p.ts),
        },
        categoria_de_diseno_sismico: (c.codigo == Codigo::Cdcrd)
            .then(|| categorias(p.sds, p.sd1, s1)),
        unidades: UNIDADES,
        curva: p
            .curva()
            .into_iter()
            .map(|(t, sa)| (a4(t), redondear(sa, 5)))
            .collect(),
        fuentes: match c.codigo {
            Codigo::Cdcrd => FUENTES_CDCRD.to_vec(),
            Codigo::R001 => FUENTES_R001.to_vec(),
        },
        avisos,
        ubicacion,
    })
}

fn sin_acentos(texto: &str) -> String {
    let letras = texto.nfd().filter(|c| c.is_alphanumeric() || *c == ' ');
    letras
        .collect::<String>()
        .to_lowercase()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

/// Punto de la cabecera de provincia con ese nombre (o el de su provincia). Las coordenadas son
/// aproximadas: sirven para comparar ciudades, no para un proyecto.
pub fn cabecera(nombre: &str) -> Resultado<(Punto, String)> {
    let buscado = sin_acentos(nombre);
    let lista = &datos::mapas().cabeceras;
    let todas = lista.valores.iter().chain(&lista.otras_localidades_art10);
    let hallada = todas
        .clone()
        .find(|c| sin_acentos(&c.cabecera) == buscado)
        .or_else(|| todas.clone().find(|c| sin_acentos(&c.provincia) == buscado));
    match hallada {
        Some(c) => Ok((
            Punto {
                lat: c.lat,
                lon: c.lon,
            },
            format!("{} ({})", c.cabecera, c.provincia),
        )),
        None => {
            Err(ErrorNucleo::Entrada(format!(
            "no hay una cabecera de provincia llamada «{nombre}»; use --lat y --lon, o una de: {}",
            lista.valores.iter().map(|c| c.cabecera.as_str()).collect::<Vec<_>>().join(", ")
        )))
        }
    }
}

#[cfg(test)]
mod pruebas;
