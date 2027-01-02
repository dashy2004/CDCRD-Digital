//! Los nudos del borde de cada losa que no son cabeza de columna, para la deriva con
//! irregularidad H-1: 2.10.8.1.19 pide la mayor diferencia en cualquier punto de los bordes,
//! no solo donde hay columna.
//!
//! Cada nudo de los cuatro bordes extremos de la losa se mide contra el punto que tiene debajo
//! en la losa inferior. Si allí hay un nudo en la misma vertical, es ese. Si no, el movimiento
//! de la losa de abajo en ese punto se interpola linealmente entre los dos nudos de la losa
//! inferior que lo flanquean sobre la misma línea de borde. Si la losa de abajo no llega a esa
//! línea, el nudo queda fuera y se cuenta. Los de la losa más baja se miden desde el terreno.

use super::columnas::{Columnas, Tramo, TERRENO};
use super::planta::{Geometria, EN_EL_BORDE};

/// Un nudo de la losa de abajo y su posición a lo largo del borde.
type Vecino<'a> = Option<(&'a String, f64)>;

/// Los tramos de los nudos de borde sin columna y cuántos quedaron sin punto debajo.
pub(super) fn tramos_de_borde(geo: &Geometria, columnas: &Columnas) -> (Vec<Tramo>, usize) {
    let con_columna = |nudo: &str| columnas.tramos.iter().any(|t| t.arriba == nudo);
    let cota_de_la_base = geo
        .g
        .puntos
        .values()
        .map(|p| p.z)
        .fold(f64::INFINITY, f64::min);
    let (mut tramos, mut sin_punto) = (Vec::new(), 0);
    for (i, planta) in geo.plantas.iter().enumerate() {
        for nudo in planta.de_la_planta.iter().filter(|n| !con_columna(n)) {
            let Some(p) = geo.punto(nudo) else { continue };
            // En qué borde está: el eje cuya coordenada es un extremo de la planta.
            let en_borde = |eje: usize| {
                let (valor, lados) = ([p.x, p.y][eje], [planta.x, planta.y][eje]);
                lados.iter().any(|lado| (valor - lado).abs() <= EN_EL_BORDE)
            };
            let Some(eje) = [0, 1].into_iter().find(|eje| en_borde(*eje)) else {
                continue;
            };
            let nuevo = |abajo: Option<String>, interpolado, z_abajo: f64, desde: &str| Tramo {
                x: p.x,
                y: p.y,
                abajo,
                arriba: nudo.clone(),
                z_abajo,
                z_arriba: p.z,
                piso: format!("{desde} a {}", planta.piso),
                termina_en: planta.piso.clone(),
                interpolado,
                de_borde: true,
                inclinada: false,
            };
            if i == 0 {
                tramos.push(nuevo(None, None, cota_de_la_base, TERRENO));
                continue;
            }
            if let Some((abajo, k)) = geo.debajo(nudo, i) {
                let inferior = &geo.plantas[k];
                tramos.push(nuevo(
                    Some(abajo.to_owned()),
                    None,
                    inferior.cota_m,
                    &inferior.piso,
                ));
                continue;
            }
            // Sin nudo en la vertical: entre los dos de la losa de abajo que lo flanquean sobre
            // la misma línea de borde.
            let inferior = &geo.plantas[i - 1];
            let (a_lo_largo, fijo) = ([p.y, p.x][eje], [p.x, p.y][eje]);
            let en_la_linea = inferior.de_la_planta.iter().filter_map(|otro| {
                let q = geo.punto(otro)?;
                let sobre = ([q.x, q.y][eje] - fijo).abs() <= EN_EL_BORDE;
                sobre.then_some((otro, [q.y, q.x][eje]))
            });
            let (mut antes, mut despues): (Vecino, Vecino) = (None, None);
            for (otro, s) in en_la_linea {
                if s <= a_lo_largo && antes.is_none_or(|(_, mejor)| s > mejor) {
                    antes = Some((otro, s));
                }
                if s >= a_lo_largo && despues.is_none_or(|(_, mejor)| s < mejor) {
                    despues = Some((otro, s));
                }
            }
            match (antes, despues) {
                (Some((a, sa)), Some((b, sb))) if sb > sa => {
                    let peso = (a_lo_largo - sa) / (sb - sa);
                    let interpolado = Some((b.clone(), peso));
                    tramos.push(nuevo(
                        Some(a.clone()),
                        interpolado,
                        inferior.cota_m,
                        &inferior.piso,
                    ));
                }
                _ => sin_punto += 1,
            }
        }
    }
    (tramos, sin_punto)
}
