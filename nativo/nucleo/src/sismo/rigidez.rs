//! Rigidez lateral de cada piso, para el piso suave (V-1 y V-2): el cortante del piso en el
//! caso estático de la dirección entre la deriva del piso.
//!
//! K = V / Δ. V es el cortante al pie del tramo que va de una losa a la siguiente («Story
//! Forces»). Δ se mide en los bordes de la losa, los mismos del CIT: el promedio de los dos
//! extremos opuestos, cada nudo contra el que tiene debajo («Joint Displacements»). No es la
//! media de todos los nudos del nivel: una correa que se mueve sola la falsearía. Un nivel sin
//! losa no es un piso y no entra en la comparación.

use serde::Serialize;

use super::giro_bordes::de_los_extremos;
use super::peso::{normal, KN_POR_TONF};
use super::planta::Geometria;
use super::{Direccion, DIRECCIONES};
use crate::etabs::Etabs;

const A_MM: f64 = 1000.0;

/// La rigidez de un piso en una dirección.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RigidezDePiso {
    /// El nivel con losa en que acaba el piso.
    pub piso: String,
    /// Desde dónde se mide: el nivel con losa de abajo, o la base.
    pub desde: String,
    pub direccion: &'static str,
    pub caso: String,
    pub cortante_kn: f64,
    pub deriva_mm: f64,
    pub rigidez_kn_mm: f64,
}

/// Deriva del piso que acaba en la planta, en m: el promedio de sus dos bordes extremos, cada
/// nudo medido desde el que tiene debajo, o desde el terreno. `None` si algún borde no trae
/// desplazamientos.
fn deriva_de(geo: &Geometria, planta: usize, caso: &str, d: Direccion) -> Option<f64> {
    let (m, eje) = (&geo.g.movimientos, d.indice());
    let mut suma = 0.0_f64;
    for borde in de_los_extremos(geo, planta, d) {
        let derivas: Vec<f64> = borde
            .iter()
            .filter_map(|nudo| {
                let arriba = m.de(caso, nudo)?[eje];
                let abajo = match geo.debajo(nudo, planta) {
                    Some((otro, _)) => m.de(caso, otro)?[eje],
                    None => 0.0,
                };
                Some(arriba - abajo)
            })
            .collect();
        if derivas.is_empty() {
            return None;
        }
        suma += derivas.iter().sum::<f64>() / derivas.len() as f64;
    }
    Some((suma / 2.0).abs())
}

/// La rigidez de cada piso, de abajo arriba, en X y en Y. El error dice qué falta.
pub(super) fn rigideces(
    e: &Etabs,
    geo: &Geometria,
    estaticos: [Option<&str>; 2],
) -> Result<Vec<RigidezDePiso>, String> {
    let mut filas = Vec::new();
    // De abajo arriba, como las plantas.
    let pisos: Vec<&String> = e.stories.iter().rev().map(|(p, _)| p).collect();
    for d in DIRECCIONES {
        let Some(caso) = estaticos[d.indice()] else {
            return Err(format!(
                "falta el caso estático en {}, uno solo («casos.q{}»)",
                d.letra(),
                d.letra().to_lowercase()
            ));
        };
        if !geo.g.movimientos.de_caso.contains_key(caso) {
            return Err(format!(
                "faltan los desplazamientos de los nudos en el caso «{caso}»"
            ));
        }
        let mut abajo: Option<usize> = None;
        for (i, planta) in geo.plantas.iter().enumerate() {
            let Some(deriva) = deriva_de(geo, i, caso, d) else {
                return Err(format!(
                    "los bordes de la losa de «{}» no traen desplazamiento en el caso «{caso}»",
                    planta.piso
                ));
            };
            // El tramo arranca en el piso del modelo que sigue a la losa de abajo.
            let arranque = match abajo {
                Some(k) => {
                    let de_abajo = normal(&geo.plantas[k].piso);
                    pisos
                        .iter()
                        .position(|p| normal(p) == de_abajo)
                        .map(|x| x + 1)
                }
                None => Some(0),
            };
            let al_pie = arranque.and_then(|k| pisos.get(k)).and_then(|piso| {
                let suya = |f: &&crate::etabs::FuerzaDePiso| {
                    f.caso == caso && normal(&f.piso) == normal(piso)
                };
                geo.g.fuerzas_de_piso.iter().find(suya)
            });
            let Some(al_pie) = al_pie else {
                return Err(format!(
                    "falta el cortante del caso «{caso}» al pie del piso que acaba en «{}»",
                    planta.piso
                ));
            };
            let cortante = [al_pie.vx, al_pie.vy][d.indice()].abs() * KN_POR_TONF;
            if cortante <= 0.0 || deriva <= 0.0 {
                return Err(format!(
                    "en el piso que acaba en «{}» el caso «{caso}» no da cortante o no da deriva",
                    planta.piso
                ));
            }
            filas.push(RigidezDePiso {
                piso: planta.piso.clone(),
                desde: abajo.map_or("base".to_owned(), |k| geo.plantas[k].piso.clone()),
                direccion: d.letra(),
                caso: caso.to_owned(),
                cortante_kn: cortante,
                deriva_mm: deriva * A_MM,
                rigidez_kn_mm: cortante / (deriva * A_MM),
            });
            abajo = Some(i);
        }
    }
    Ok(filas)
}
