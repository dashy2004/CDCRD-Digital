//! La cuenta de 2.10.3.2.1, ecuación 13: δMD / ΔPD, con los desplazamientos del caso estático
//! de la dirección (Figura 9, p. 61 del PDF).
//!
//! El diafragma trabaja como una viga tendida a lo largo del eje perpendicular al sismo. Sus
//! nudos se agrupan en líneas de igual coordenada sobre ese eje y de cada línea se toma el
//! desplazamiento medio. La deflexión δMD es lo que la línea que más se aparta se separa de
//! una recta de referencia, y ΔPD, el desplazamiento promedio de los puntos que la definen.
//! El Código no dice entre qué puntos se traza la recta, y el cociente cambia mucho con ello.
//! Se dan las dos lecturas:
//!
//! - **entre los extremos del diafragma**, como dibuja la Figura 9: la recta une sus dos
//!   líneas extremas y ΔPD es el promedio de las dos;
//! - **entre los muros**: la recta es la de mínimos cuadrados por los nudos que están sobre
//!   los muros de esa dirección, y ΔPD, el promedio de esos nudos.

use serde::Serialize;

use super::muros::{del_piso, direccion_de, sobre_el_muro};
use super::planta::Geometria;
use super::Direccion;
use crate::etabs::Machon;

/// Distancia, en m, con que dos nudos están en la misma línea del diafragma.
const MISMA_LINEA: f64 = 0.01;
const A_MM: f64 = 1000.0;

/// Una lectura de la ecuación 13.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Flecha {
    /// Entre qué puntos se traza la recta de referencia.
    pub entre: String,
    /// δMD, en mm, y la coordenada de la línea en que se da, en m.
    pub deflexion_mm: f64,
    pub en_m: f64,
    /// ΔPD, en mm.
    pub promedio_mm: f64,
    pub cociente: f64,
}

/// La ecuación 13 de un nivel en una dirección.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ecuacion13 {
    pub caso: String,
    /// Eje a lo largo del cual se tiende el diafragma: «X» o «Y».
    pub eje_del_vano: &'static str,
    pub lineas: usize,
    pub entre_extremos: Flecha,
    /// `None` si no hay nudos del nivel sobre dos líneas de muro de esa dirección.
    pub entre_muros: Option<Flecha>,
}

impl Ecuacion13 {
    /// Las lecturas que hay, la de los extremos primero.
    pub(super) fn lecturas(&self) -> impl Iterator<Item = &Flecha> {
        std::iter::once(&self.entre_extremos).chain(&self.entre_muros)
    }
}

/// Un nudo del diafragma: su coordenada sobre el vano, lo que se mueve y si está sobre un muro.
struct Nudo {
    coordenada: f64,
    movido: f64,
    en_muro: bool,
}

/// La mayor separación entre las líneas y una recta, con la coordenada en que se da.
fn mayor_separacion(lineas: &[(f64, f64)], recta: impl Fn(f64) -> f64) -> (f64, f64) {
    let separadas = lineas.iter().map(|(c, u)| ((u - recta(*c)).abs(), *c));
    separadas.fold((0.0, f64::NAN), |m, x| if x.0 > m.0 { x } else { m })
}

fn flecha(entre: String, (deflexion, en): (f64, f64), promedio: f64) -> Option<Flecha> {
    (promedio > 0.0 && promedio.is_finite() && deflexion.is_finite()).then(|| Flecha {
        entre,
        deflexion_mm: deflexion * A_MM,
        en_m: en,
        promedio_mm: promedio * A_MM,
        cociente: deflexion / promedio,
    })
}

/// Mide la ecuación 13 con los nudos dados. `None` si hay menos de tres líneas con
/// desplazamiento o el caso no mueve los extremos.
pub(super) fn medir(
    geo: &Geometria,
    (caso, d): (&str, Direccion),
    nudos: &[String],
    machones: &[Machon],
    piso: &str,
) -> Option<Ecuacion13> {
    let eje = 1 - d.indice();
    let muros: Vec<&Machon> = del_piso(machones, piso)
        .filter(|m| direccion_de(m) == Some(d.indice()))
        .collect();
    let mut medidos: Vec<Nudo> = nudos
        .iter()
        .filter_map(|nombre| {
            let p = geo.punto(nombre)?;
            let movido = geo.g.movimientos.de(caso, nombre)?[d.indice()];
            Some(Nudo {
                coordenada: [p.x, p.y][eje],
                movido,
                en_muro: muros.iter().any(|m| sobre_el_muro(m, p.x, p.y)),
            })
        })
        .collect();
    medidos.sort_by(|a, b| a.coordenada.total_cmp(&b.coordenada));
    // Cada línea: su coordenada y el desplazamiento medio de sus nudos.
    let mut lineas: Vec<(f64, f64)> = Vec::new();
    let mut cuantos: Vec<f64> = Vec::new();
    for nudo in &medidos {
        match (lineas.last_mut(), cuantos.last_mut()) {
            (Some(ultima), Some(k)) if nudo.coordenada - ultima.0 <= MISMA_LINEA => {
                ultima.1 += (nudo.movido - ultima.1) / (*k + 1.0);
                *k += 1.0;
            }
            _ => {
                lineas.push((nudo.coordenada, nudo.movido));
                cuantos.push(1.0);
            }
        }
    }
    if lineas.len() < 3 {
        return None;
    }
    let (primera, ultima) = (lineas[0], lineas[lineas.len() - 1]);
    let cuerda =
        |c: f64| primera.1 + (ultima.1 - primera.1) * (c - primera.0) / (ultima.0 - primera.0);
    let letra = ["X", "Y"][eje];
    let minuscula = letra.to_lowercase();
    let entre_extremos = flecha(
        format!(
            "los dos extremos del diafragma, {minuscula} = {:.2} m y {minuscula} = {:.2} m",
            primera.0, ultima.0
        ),
        mayor_separacion(&lineas, cuerda),
        ((primera.1 + ultima.1) / 2.0).abs(),
    )?;
    let de_muro: Vec<&Nudo> = medidos.iter().filter(|n| n.en_muro).collect();
    let entre_muros = recta_por(&de_muro).and_then(|(recta, media, desde, hasta)| {
        flecha(
            format!(
                "la recta de mínimos cuadrados por los {} nudos que están sobre los muros de \
                 esa dirección, de {minuscula} = {desde:.2} m a {minuscula} = {hasta:.2} m",
                de_muro.len()
            ),
            mayor_separacion(&lineas, |c| recta[0] + recta[1] * c),
            media.abs(),
        )
    });
    Some(Ecuacion13 {
        caso: caso.to_owned(),
        eje_del_vano: letra,
        lineas: lineas.len(),
        entre_extremos,
        entre_muros,
    })
}

/// La recta de mínimos cuadrados por los nudos de muro, su desplazamiento medio y entre qué
/// coordenadas están. `None` si no ocupan al menos dos líneas distintas.
fn recta_por(nudos: &[&Nudo]) -> Option<([f64; 2], f64, f64, f64)> {
    let n = nudos.len() as f64;
    let desde = nudos
        .iter()
        .map(|x| x.coordenada)
        .fold(f64::INFINITY, f64::min);
    let hasta = nudos
        .iter()
        .map(|x| x.coordenada)
        .fold(f64::NEG_INFINITY, f64::max);
    if nudos.len() < 2 || hasta - desde <= MISMA_LINEA {
        return None;
    }
    let media_c = nudos.iter().map(|x| x.coordenada).sum::<f64>() / n;
    let media_u = nudos.iter().map(|x| x.movido).sum::<f64>() / n;
    let (mut arriba, mut abajo) = (0.0, 0.0);
    for x in nudos {
        arriba += (x.coordenada - media_c) * (x.movido - media_u);
        abajo += (x.coordenada - media_c).powi(2);
    }
    let pendiente = arriba / abajo;
    Some((
        [media_u - pendiente * media_c, pendiente],
        media_u,
        desde,
        hasta,
    ))
}
