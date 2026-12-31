//! Entrega académica: la portada nombra a los integrantes, al profesor y la asignatura, y no hay
//! credenciales profesionales ni firmas.

use super::{unir, Generador};
use crate::config::Memoria;
use crate::docx::{estilo, Alineacion, Parrafo, Trazo};

/// Pie de las páginas: el que se escribió o la asignatura y la institución.
pub(super) fn pie(cfg: &Memoria) -> String {
    let a = &cfg.academica;
    match a.pie.as_str() {
        "" => unir(" · ", &[&a.asignatura, &a.institucion]),
        escrito => escrito.to_owned(),
    }
}

/// Alto útil de la página carta con los márgenes de la memoria, en puntos.
const ALTO_UTIL: f64 = 656.0;
/// Lo que se deja libre por si el texto ocupa algo más de lo estimado.
const HOLGURA: f64 = 24.0;
const PUNTOS_POR_CM: f64 = 72.0 / 2.54;
/// Una imagen más baja ya no dice nada: de ahí no se reduce.
const ALTO_MINIMO_DE_IMAGEN_CM: f64 = 3.0;

/// Alto de un renglón de cada texto de la portada, en puntos, con su interlineado.
const RENGLON_DE_TITULO: f64 = 51.5;
const RENGLON_DE_SUBTITULO: f64 = 35.2;
const RENGLON_DE_DOCUMENTO: f64 = 20.0;
const RENGLON_DE_ALCANCE: f64 = 16.2;
const RENGLON_DE_NOMBRE: f64 = 17.0;
const RENGLON_MENUDO: f64 = 13.7;
const RENGLON_EN_BLANCO: f64 = 15.5;
/// Letras que caben en un renglón de cada texto. Son estimaciones prudentes: un renglón de más
/// achica la imagen; uno de menos partiría la portada.
const LETRAS_DE_TITULO: usize = 22;
const LETRAS_DE_SUBTITULO: usize = 32;
const LETRAS_DE_DOCUMENTO: usize = 55;
const LETRAS_DE_ALCANCE: usize = 80;
const LETRAS_DEL_BLOQUE: usize = 55;

/// Espacios y alto de la imagen de la portada, en puntos y en cm.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Medidas {
    pub arriba: f64,
    pub tras_la_imagen: f64,
    pub antes_del_pie: f64,
    pub alto_de_imagen_cm: f64,
    /// El hueco que ocupa su sitio si no hay imagen.
    pub sin_imagen: f64,
}

impl Medidas {
    /// Las de la entrega profesional: no dependen del contenido.
    pub(super) const FIJAS: Self = Self {
        arriba: 12.0,
        tras_la_imagen: 26.0,
        antes_del_pie: 34.0,
        alto_de_imagen_cm: 10.5,
        sin_imagen: 220.0,
    };
    /// Los espacios cuando el texto no deja sitio para los normales.
    const APRETADAS: Self = Self {
        arriba: 6.0,
        tras_la_imagen: 12.0,
        antes_del_pie: 14.0,
        ..Self::FIJAS
    };

    fn espacios(&self) -> f64 {
        self.arriba + self.tras_la_imagen + self.antes_del_pie
    }

    /// Las de la portada académica de esta memoria: toda ella debe caber en una página.
    pub(super) fn para(cfg: &Memoria, alto_del_logo_cm: f64) -> Self {
        Self::con_texto_de(alto_del_texto(cfg, alto_del_logo_cm))
    }

    /// Las que dejan sitio a un texto de ese alto. Primero se aprietan los espacios y después
    /// se reduce la imagen, hasta un mínimo.
    fn con_texto_de(alto_del_texto: f64) -> Self {
        let libre = ALTO_UTIL - HOLGURA - alto_del_texto;
        let deseado = Self::FIJAS.alto_de_imagen_cm * PUNTOS_POR_CM;
        if libre >= Self::FIJAS.espacios() + deseado {
            return Self::FIJAS;
        }
        let minimo = ALTO_MINIMO_DE_IMAGEN_CM * PUNTOS_POR_CM;
        let para_la_imagen = (libre - Self::APRETADAS.espacios()).clamp(minimo, deseado);
        Self {
            alto_de_imagen_cm: para_la_imagen / PUNTOS_POR_CM,
            sin_imagen: para_la_imagen.min(Self::FIJAS.sin_imagen),
            ..Self::APRETADAS
        }
    }

    /// Lo que ocupan, con una imagen que llene su alto.
    #[cfg(test)]
    fn alto(&self) -> f64 {
        self.espacios() + self.alto_de_imagen_cm * PUNTOS_POR_CM
    }
}

/// Renglones que ocupa un texto con esa cantidad de letras por renglón.
fn renglones(texto: &str, por_renglon: usize) -> f64 {
    texto.chars().count().div_ceil(por_renglon) as f64
}

/// Alto estimado de todo el texto de la portada académica, en puntos: título, subtítulo,
/// documento, alcance y el bloque de personas, que no baja del alto del logo que va a su lado.
fn alto_del_texto(cfg: &Memoria, alto_del_logo_cm: f64) -> f64 {
    let (p, a) = (&cfg.portada, &cfg.academica);
    let tras_el_titulo = 14.0;
    let titulo = renglones(&p.titulo, LETRAS_DE_TITULO).max(1.0) * RENGLON_DE_TITULO;
    let subtitulo = renglones(&p.subtitulo, LETRAS_DE_SUBTITULO) * RENGLON_DE_SUBTITULO;
    // Con su separación del título, la línea de encima y el espacio de debajo.
    let documento =
        renglones(&p.documento, LETRAS_DE_DOCUMENTO).max(1.0) * RENGLON_DE_DOCUMENTO + 14.0;
    let alcance = renglones(&p.alcance, LETRAS_DE_ALCANCE).max(1.0) * RENGLON_DE_ALCANCE;
    let profesor = renglones(&a.profesor, LETRAS_DEL_BLOQUE) * RENGLON_MENUDO;
    let lugar = unir(" · ", &[&a.institucion, &a.facultad, &a.asignatura]);
    let encabezado = if a.integrantes.is_empty() {
        0.0
    } else {
        RENGLON_MENUDO
    };
    let personas = encabezado
        + a.integrantes.len() as f64 * RENGLON_DE_NOMBRE
        + profesor
        + renglones(&lugar, LETRAS_DEL_BLOQUE) * RENGLON_MENUDO
        + RENGLON_EN_BLANCO
        + RENGLON_DE_ALCANCE;
    let bloque = personas.max(alto_del_logo_cm * PUNTOS_POR_CM) + 9.0;
    // El último renglón es el del salto de página.
    titulo + subtitulo + tras_el_titulo + documento + alcance + bloque + RENGLON_EN_BLANCO
}

impl Generador<'_> {
    /// Lo que va abajo a la derecha de la portada, donde la entrega profesional pone al
    /// responsable: integrantes con su matrícula, profesor, asignatura y fecha.
    pub(super) fn personas_de_portada(&self) -> Parrafo {
        let a = &self.cfg.academica;
        let gris = |t| Trazo::nuevo(t, estilo::INTERFAZ, 8.5, estilo::GRIS);
        let normal = |t| Trazo::nuevo(t, estilo::INTERFAZ, 10.0, estilo::TINTA);
        let mut p = Parrafo::nuevo()
            .alinear(Alineacion::Derecha)
            .interlineado(1.2);
        if !a.integrantes.is_empty() {
            p = p.trazo(gris("Preparado por")).salto_de_linea();
        }
        for integrante in &a.integrantes {
            p = p.trazo(Trazo::nuevo(
                &integrante.0,
                estilo::INTERFAZ_FUERTE,
                10.5,
                estilo::TINTA,
            ));
            if !integrante.1.is_empty() {
                p = p.trazo(gris("   ")).trazo(gris(&integrante.1));
            }
            p = p.salto_de_linea();
        }
        // «Profesor: » delante, salvo que el texto ya diga quién es, como en «Asesor: …».
        let profesor = match a.profesor.as_str() {
            "" => String::new(),
            con_cargo if con_cargo.contains(':') => con_cargo.to_owned(),
            nombre => format!("Profesor: {nombre}"),
        };
        let lugar = unir(" · ", &[&a.institucion, &a.facultad, &a.asignatura]);
        for linea in [&profesor, &lugar] {
            if !linea.is_empty() {
                p = p.trazo(gris(linea)).salto_de_linea();
            }
        }
        p.salto_de_linea()
            .trazo(normal(&self.cfg.portada.lugar_fecha))
    }
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use super::*;

    fn memoria(v: serde_json::Value) -> Memoria {
        Memoria::desde_json(v).unwrap()
    }

    /// Título de dos renglones, subtítulo largo y cinco integrantes.
    fn cargada() -> Memoria {
        memoria(json!({
            "portada": {"titulo": "Edificio de aulas y laboratorios del campus norte",
                        "subtitulo": "Diseño estructural del bloque principal y de sus anexos",
                        "alcance": "Muestra de dos capítulos"},
            "academica": {"institucion": "Universidad de Ejemplo", "facultad": "Escuela de Ingeniería Civil",
                          "asignatura": "Proyecto de Diseño de Ingeniería Civil I",
                          "integrantes": ["Ana Pérez", "Luis Gómez", "Eva Marte", "Juan Rosario", "Sara Díaz"],
                          "profesor": "Ing. María Santos"}
        }))
    }

    #[test]
    fn con_poco_texto_la_portada_academica_es_como_la_profesional() {
        let ligera = memoria(
            json!({"portada": {"titulo": "Edificio"}, "academica": {"integrantes": ["Ana"]}}),
        );
        assert_eq!(Medidas::para(&ligera, 1.5), Medidas::FIJAS);
    }

    #[test]
    fn con_mucho_texto_se_aprietan_los_espacios_y_se_reduce_la_imagen_hasta_caber() {
        let cfg = cargada();
        let texto = alto_del_texto(&cfg, 1.8);
        let m = Medidas::para(&cfg, 1.8);
        // Con las medidas fijas no cabría en la página; con las ajustadas, sí y con holgura.
        assert!(texto + Medidas::FIJAS.alto() > ALTO_UTIL, "{texto}");
        assert!(
            texto + m.alto() <= ALTO_UTIL - HOLGURA + 1e-6,
            "{texto} + {}",
            m.alto()
        );
        assert!(m.alto_de_imagen_cm < Medidas::FIJAS.alto_de_imagen_cm);
        assert!(m.alto_de_imagen_cm >= ALTO_MINIMO_DE_IMAGEN_CM);
        assert!(m.arriba < Medidas::FIJAS.arriba && m.antes_del_pie < Medidas::FIJAS.antes_del_pie);
        // Sin imagen, su hueco se reduce igual.
        assert!(m.sin_imagen <= m.alto_de_imagen_cm * PUNTOS_POR_CM + 1e-6);
    }

    #[test]
    fn cada_renglon_de_mas_quita_alto_a_la_imagen_y_un_logo_alto_tambien() {
        let cfg = cargada();
        let mut con_mas = cfg.clone();
        con_mas
            .academica
            .integrantes
            .push(crate::config::Integrante("Otro".into(), String::new()));
        assert!(
            Medidas::para(&con_mas, 1.8).alto_de_imagen_cm
                < Medidas::para(&cfg, 1.8).alto_de_imagen_cm
        );
        assert!(
            Medidas::para(&cfg, 9.0).alto_de_imagen_cm < Medidas::para(&cfg, 1.8).alto_de_imagen_cm
        );
        // Por mucho texto que haya, la imagen no baja de su mínimo.
        let minima = Medidas::con_texto_de(ALTO_UTIL).alto_de_imagen_cm;
        assert!((minima - ALTO_MINIMO_DE_IMAGEN_CM).abs() < 1e-9, "{minima}");
        assert_eq!(renglones("", 22), 0.0);
        assert_eq!(renglones("veintitrés letras aquí.", 22), 2.0);
    }
}
