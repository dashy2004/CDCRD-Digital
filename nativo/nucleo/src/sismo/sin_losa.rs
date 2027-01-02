//! Los niveles sin losa (una cubierta de correas, una cumbrera): cuánto miden en planta y si
//! tienen riostras en su plano.
//!
//! La dimensión sale de los nudos de las vigas y riostras del nivel; si no tiene barras, de los
//! nudos con masa («Assembled Joint Masses»). Una dimensión declarada, con su motivo, manda.

use serde::Serialize;

use super::entrada::Proyecto;
use super::peso::normal;
use crate::etabs::{Barra, Punto, Sismica};

/// Pendiente, Δz entre la proyección en planta, hasta la que una riostra está en el plano de
/// la cubierta y no baja de un nivel a otro.
const PENDIENTE_EN_EL_PLANO: f64 = 0.5;
/// Ángulo con X o con Y, en grados, desde el que una viga es diagonal.
const DIAGONAL_GRADOS: f64 = 5.0;
/// Largo en planta, en m, por debajo del cual una barra no cuenta como diagonal.
const LARGO_MINIMO_M: f64 = 0.5;

/// Lo que mide un nivel en planta, a lo largo de X y de Y.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Dimension {
    pub en_x_m: f64,
    pub en_y_m: f64,
    pub origen: String,
}

impl Dimension {
    /// Dimensión perpendicular al sismo en esa dirección (0 es X y 1 es Y).
    pub(super) fn perpendicular_a(&self, direccion: usize) -> f64 {
        [self.en_y_m, self.en_x_m][direccion]
    }
}

fn extremos<'a>(puntos: impl Iterator<Item = &'a Punto>) -> Option<[f64; 2]> {
    let mut caja = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut hay = false;
    for p in puntos {
        hay = true;
        caja = [
            caja[0].min(p.x),
            caja[1].max(p.x),
            caja[2].min(p.y),
            caja[3].max(p.y),
        ];
    }
    hay.then_some([caja[1] - caja[0], caja[3] - caja[2]])
}

fn barras_de<'a>(g: &'a Sismica, piso: &'a str) -> impl Iterator<Item = &'a Barra> {
    let suya = move |b: &&Barra| normal(&b.piso) == normal(piso);
    g.vigas.iter().chain(&g.riostras).filter(suya)
}

/// La dimensión en planta de un nivel sin losa; `None` si no hay de dónde sacarla.
pub(super) fn dimension_de(p: &Proyecto, g: &Sismica, piso: &str) -> Option<Dimension> {
    if let Some((d, x, y)) = p
        .diafragma_de(piso)
        .and_then(|d| Some((d, d.dimension_x_m?, d.dimension_y_m?)))
    {
        return Some(Dimension {
            en_x_m: x,
            en_y_m: y,
            origen: format!("declarada en «diafragmas»: {}", d.motivo.trim()),
        });
    }
    let de_barras = barras_de(g, piso).flat_map(|b| [&b.i, &b.j]);
    let de_barras = extremos(de_barras.filter_map(|n| g.puntos.get(n.as_str())));
    if let Some([x, y]) = de_barras {
        return Some(Dimension {
            en_x_m: x,
            en_y_m: y,
            origen: "nudos de las vigas y riostras del nivel («Beam Object Connectivity» y \
                     «Brace Object Connectivity»)"
                .to_owned(),
        });
    }
    let masas = g.masas_de_nudo.as_ref()?;
    let con_masa = masas.iter().filter(|(_, m)| *m > 0.0);
    let suyos = con_masa
        .filter_map(|(nudo, _)| g.puntos.get(nudo.as_str()))
        .filter(|punto| normal(&punto.piso) == normal(piso));
    let [x, y] = extremos(suyos)?;
    Some(Dimension {
        en_x_m: x,
        en_y_m: y,
        origen: "nudos con masa del nivel («Assembled Joint Masses»)".to_owned(),
    })
}

/// Riostras en el plano del nivel y vigas diagonales: con ellas la cubierta trabaja como una
/// cercha horizontal. Devuelve cuántas hay de cada una.
pub(super) fn arriostramiento_en_el_plano(g: &Sismica, piso: &str) -> [usize; 2] {
    let tramo = |b: &Barra| {
        let (i, j) = (g.puntos.get(b.i.as_str())?, g.puntos.get(b.j.as_str())?);
        Some((j.x - i.x, j.y - i.y, j.z - i.z))
    };
    let suya = |b: &&Barra| normal(&b.piso) == normal(piso);
    let riostras = g.riostras.iter().filter(suya).filter_map(tramo);
    let en_el_plano = riostras.filter(|(dx, dy, dz)| {
        let en_planta = dx.hypot(*dy);
        en_planta >= LARGO_MINIMO_M && dz.abs() <= PENDIENTE_EN_EL_PLANO * en_planta
    });
    let vigas = g.vigas.iter().filter(suya).filter_map(tramo);
    let diagonales = vigas.filter(|(dx, dy, _)| {
        let grados = dy.abs().atan2(dx.abs()).to_degrees();
        dx.hypot(*dy) >= LARGO_MINIMO_M
            && grados > DIAGONAL_GRADOS
            && grados < 90.0 - DIAGONAL_GRADOS
    });
    [en_el_plano.count(), diagonales.count()]
}

/// Los nudos de las barras del nivel, sin repetir.
pub(super) fn nudos_de(g: &Sismica, piso: &str) -> Vec<String> {
    let mut nudos: Vec<String> = barras_de(g, piso)
        .flat_map(|b| [b.i.clone(), b.j.clone()])
        .collect();
    nudos.sort();
    nudos.dedup();
    nudos
}
