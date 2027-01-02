//! Rigidez lateral de cada piso, para el piso suave (V-1 y V-2): el cortante del piso en el
//! caso estático de la dirección entre la deriva media del piso.
//!
//! K = V / Δ. V es el cortante al pie del tramo que va de una losa a la siguiente («Story
//! Forces») y Δ, la diferencia entre el desplazamiento medio de los nudos de la losa de arriba
//! y el de los de la losa de abajo («Joint Displacements»). Es la cuenta de la tabla «Story
//! Stiffness» de ETABS, hecha aquí con los niveles que tienen losa: un nivel sin losa no es un
//! piso y no entra en la comparación.

use serde::Serialize;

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

/// Desplazamiento medio de los nudos de una planta en el caso, en m.
fn medio(geo: &Geometria, planta: usize, caso: &str, d: Direccion) -> Option<f64> {
    let nudos = geo.plantas[planta].de_la_planta.iter();
    let movidos: Vec<f64> = nudos
        .filter_map(|n| geo.g.movimientos.de(caso, n))
        .map(|u| u[d.indice()])
        .collect();
    (!movidos.is_empty()).then(|| movidos.iter().sum::<f64>() / movidos.len() as f64)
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
        let mut abajo: Option<(usize, f64)> = None;
        for (i, planta) in geo.plantas.iter().enumerate() {
            let Some(arriba) = medio(geo, i, caso, d) else {
                return Err(format!(
                    "ningún nudo de la losa de «{}» trae desplazamiento en el caso «{caso}»",
                    planta.piso
                ));
            };
            // El tramo arranca en el piso del modelo que sigue a la losa de abajo.
            let arranque = match abajo {
                Some((k, _)) => {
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
            let deriva = (arriba - abajo.map_or(0.0, |(_, u)| u)).abs();
            if cortante <= 0.0 || deriva <= 0.0 {
                return Err(format!(
                    "en el piso que acaba en «{}» el caso «{caso}» no da cortante o no da deriva",
                    planta.piso
                ));
            }
            filas.push(RigidezDePiso {
                piso: planta.piso.clone(),
                desde: abajo.map_or("base".to_owned(), |(k, _)| geo.plantas[k].piso.clone()),
                direccion: d.letra(),
                caso: caso.to_owned(),
                cortante_kn: cortante,
                deriva_mm: deriva * A_MM,
                rigidez_kn_mm: cortante / (deriva * A_MM),
            });
            abajo = Some((i, arriba));
        }
    }
    Ok(filas)
}
