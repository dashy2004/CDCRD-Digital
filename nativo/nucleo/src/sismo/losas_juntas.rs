//! Qué grupos de paños de un nivel forman una misma losa a efectos de su forma (H-2).

use super::planta::Planta;
use super::reticula::contiene;
use crate::etabs::Sismica;

/// Distancia, en m, con que un nudo de una losa toca un paño de otra.
const SE_TOCAN: f64 = 0.001;

/// Las partes de la planta que forman cada losa a efectos de su forma. Dos grupos de paños sin
/// nudo común son una sola losa si un nudo de uno cae sobre un paño del otro: paños que se
/// apoyan uno en el lado de otro sin partirlo. Una junta, por fina que sea, los separa.
pub(super) fn losas_que_se_tocan(planta: &Planta, g: &Sismica) -> Vec<Vec<usize>> {
    let panos_de = |parte: usize| {
        let suyo = move |k: &usize| {
            let nudo = planta.nudo_de_pano.get(*k);
            nudo.is_some_and(|n| planta.partes[parte].contains(n))
        };
        (0..planta.panos.len())
            .filter(suyo)
            .map(|k| &planta.panos[k])
    };
    let sobre = |pano: &Vec<[f64; 2]>, p: [f64; 2]| {
        let en_un_lado = pano.iter().enumerate().any(|(i, a)| {
            let b = pano[(i + 1) % pano.len()];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let largo2 = dx * dx + dy * dy;
            let t = if largo2 > 0.0 {
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / largo2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1]) <= SE_TOCAN
        });
        en_un_lado || contiene(pano, p)
    };
    let toca = |a: usize, b: usize| {
        let puntos = planta.partes[a].iter().filter_map(|n| g.puntos.get(n));
        puntos
            .map(|p| [p.x, p.y])
            .any(|p| panos_de(b).any(|pano| sobre(pano, p)))
    };
    let mut grupos: Vec<Vec<usize>> = Vec::new();
    for parte in 0..planta.partes.len() {
        let suyos: Vec<usize> = (0..grupos.len())
            .filter(|k| {
                grupos[*k]
                    .iter()
                    .any(|otra| toca(parte, *otra) || toca(*otra, parte))
            })
            .collect();
        let mut nuevo = vec![parte];
        for k in suyos.into_iter().rev() {
            nuevo.extend(grupos.remove(k));
        }
        grupos.push(nuevo);
    }
    grupos
}
