//! Qué grupos de paños de un nivel forman una misma losa a efectos de su forma (H-2), y si
//! entre dos losas hay una junta.
//!
//! Todo se mide con la distancia real entre los nudos de una losa y los paños de otra, no con
//! la retícula, que junta las líneas a menos de un centímetro y no vería una junta más fina.

use super::planta::Planta;
use super::reticula::contiene;
use crate::etabs::Sismica;

/// Distancia, en m, con que un nudo de una losa toca un paño de otra.
const SE_TOCAN: f64 = 0.001;

/// Distancia de un punto a un paño, en m: cero si cae dentro.
fn distancia(pano: &[[f64; 2]], p: [f64; 2]) -> f64 {
    if contiene(pano, p) {
        return 0.0;
    }
    let a_un_lado = |(i, a): (usize, &[f64; 2])| {
        let b = pano[(i + 1) % pano.len()];
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let largo2 = dx * dx + dy * dy;
        let t = if largo2 > 0.0 {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / largo2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1])
    };
    let lados = pano.iter().enumerate().map(a_un_lado);
    lados.fold(f64::INFINITY, f64::min)
}

/// Los paños de una parte de la planta.
fn panos_de(planta: &Planta, parte: usize) -> impl Iterator<Item = &Vec<[f64; 2]>> {
    let suyo = move |k: &usize| {
        let nudo = planta.nudo_de_pano.get(*k);
        nudo.is_some_and(|n| planta.partes[parte].contains(n))
    };
    (0..planta.panos.len())
        .filter(suyo)
        .map(|k| &planta.panos[k])
}

/// Lo que separa a dos partes de la planta: la menor distancia de un nudo de una a un paño de
/// la otra, mirada en los dos sentidos.
fn separacion(planta: &Planta, g: &Sismica, a: usize, b: usize) -> f64 {
    let de = |desde: usize, hasta: usize| {
        let puntos = planta.partes[desde].iter().filter_map(|n| g.puntos.get(n));
        puntos
            .flat_map(|p| panos_de(planta, hasta).map(move |pano| distancia(pano, [p.x, p.y])))
            .fold(f64::INFINITY, f64::min)
    };
    de(a, b).min(de(b, a))
}

/// Las partes de la planta que forman cada losa a efectos de su forma. Dos grupos de paños sin
/// nudo común son una sola losa si un nudo de uno cae sobre un paño del otro: paños que se
/// apoyan uno en el lado de otro sin partirlo. Una junta, por fina que sea, los separa.
pub(super) fn losas_que_se_tocan(planta: &Planta, g: &Sismica) -> Vec<Vec<usize>> {
    let mut grupos: Vec<Vec<usize>> = Vec::new();
    for parte in 0..planta.partes.len() {
        let toca = |otra: &usize| separacion(planta, g, parte, *otra) <= SE_TOCAN;
        let suyos: Vec<usize> = (0..grupos.len())
            .filter(|k| grupos[*k].iter().any(toca))
            .collect();
        let mut nuevo = vec![parte];
        for k in suyos.into_iter().rev() {
            nuevo.extend(grupos.remove(k));
        }
        grupos.push(nuevo);
    }
    grupos
}

/// Si dos losas distintas del nivel quedan a menos de `umbral` m una de otra: una junta, la vea
/// o no la retícula, o un contacto que no llegó a unirlas.
pub(super) fn hay_junta(planta: &Planta, g: &Sismica, losas: &[Vec<usize>], umbral: f64) -> bool {
    losas.iter().enumerate().any(|(k, una)| {
        let otras = losas[k + 1..].iter().flatten();
        otras
            .clone()
            .any(|b| una.iter().any(|a| separacion(planta, g, *a, *b) < umbral))
    })
}
