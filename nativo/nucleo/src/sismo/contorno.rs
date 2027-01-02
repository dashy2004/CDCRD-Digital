//! El contorno de la planta de un nivel, para dibujarla: el borde de la unión de sus paños.
//!
//! Cada lado de un paño se parte en los nudos de otros paños que caen sobre él; el tramo que
//! queda en un solo paño es borde. Los tramos de borde se encadenan en lazos cerrados: los de
//! fuera y los de las aberturas.

use serde::Serialize;

/// Un lazo cerrado del borde de la planta.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Contorno {
    /// Sus vértices en orden, en m, sin repetir el primero al final.
    pub puntos: Vec<[f64; 2]>,
    pub area_m2: f64,
    /// Si es el borde de una abertura y no el de fuera.
    pub es_hueco: bool,
}

/// Distancia, en m, con que dos puntos son el mismo y un punto está sobre un lado.
const MISMO_PUNTO: f64 = 0.005;

type Clave = (i64, i64);

fn clave(p: [f64; 2]) -> Clave {
    let a_rejilla = |v: f64| (v / MISMO_PUNTO).round() as i64;
    (a_rejilla(p[0]), a_rejilla(p[1]))
}

/// Dónde cae `p` a lo largo del lado `a`–`b`, de 0 a 1, si está sobre él y no en sus extremos.
fn sobre(a: [f64; 2], b: [f64; 2], p: [f64; 2]) -> Option<f64> {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let largo = dx.hypot(dy);
    if largo <= MISMO_PUNTO {
        return None;
    }
    let a_lo_largo = ((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / largo;
    let aparte = ((p[0] - a[0]) * dy - (p[1] - a[1]) * dx).abs() / largo;
    let dentro = a_lo_largo > MISMO_PUNTO && a_lo_largo < largo - MISMO_PUNTO;
    (dentro && aparte <= MISMO_PUNTO).then_some(a_lo_largo / largo)
}

/// Área con signo de un lazo.
fn area(puntos: &[[f64; 2]]) -> f64 {
    let pares = puntos.iter().zip(puntos.iter().cycle().skip(1));
    pares.map(|(a, b)| a[0] * b[1] - b[0] * a[1]).sum::<f64>() / 2.0
}

fn contiene(lazo: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut dentro = false;
    for (i, a) in lazo.iter().enumerate() {
        let b = lazo[(i + 1) % lazo.len()];
        let cruza = (a[1] > p[1]) != (b[1] > p[1]);
        if cruza && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0]) {
            dentro = !dentro;
        }
    }
    dentro
}

/// Los tramos que quedan en un solo paño, cada uno con sus dos extremos.
fn tramos_de_borde(panos: &[Vec<[f64; 2]>]) -> Vec<(Clave, Clave)> {
    let mut puntos: Vec<[f64; 2]> = panos.iter().flatten().copied().collect();
    puntos.sort_by_key(|p| clave(*p));
    puntos.dedup_by_key(|p| clave(*p));
    let mut tramos: Vec<(Clave, Clave)> = Vec::new();
    for pano in panos {
        for (i, a) in pano.iter().enumerate() {
            let b = pano[(i + 1) % pano.len()];
            let mut cortes: Vec<(f64, Clave)> = puntos
                .iter()
                .filter_map(|p| Some((sobre(*a, b, *p)?, clave(*p))))
                .collect();
            cortes.sort_by(|x, y| x.0.total_cmp(&y.0));
            let mut desde = clave(*a);
            for hasta in cortes.into_iter().map(|c| c.1).chain([clave(b)]) {
                if hasta != desde {
                    tramos.push((desde.min(hasta), desde.max(hasta)));
                }
                desde = hasta;
            }
        }
    }
    tramos.sort();
    // El tramo que está en dos paños es interior: quedan los que salen un número impar de veces.
    let mut de_borde = Vec::new();
    for grupo in tramos.chunk_by(|a, b| a == b) {
        if grupo.len() % 2 == 1 {
            de_borde.push(grupo[0]);
        }
    }
    de_borde
}

/// Quita los vértices que están en medio de un lado recto.
fn sin_alineados(puntos: Vec<[f64; 2]>) -> Vec<[f64; 2]> {
    let n = puntos.len();
    let es_esquina = |i: usize| {
        let (a, b, c) = (puntos[(i + n - 1) % n], puntos[i], puntos[(i + 1) % n]);
        let cruz = (b[0] - a[0]) * (c[1] - b[1]) - (b[1] - a[1]) * (c[0] - b[0]);
        let largos = (b[0] - a[0]).hypot(b[1] - a[1]) * (c[0] - b[0]).hypot(c[1] - b[1]);
        cruz.abs() > 1e-6 * largos.max(f64::MIN_POSITIVE)
    };
    (0..n)
        .filter(|i| es_esquina(*i))
        .map(|i| puntos[i])
        .collect()
}

/// Los lazos del borde de la unión de los paños, el mayor primero. `None` si no cierran.
pub(super) fn contornos(panos: &[Vec<[f64; 2]>]) -> Option<Vec<Contorno>> {
    let a_punto = |c: Clave| [c.0 as f64 * MISMO_PUNTO, c.1 as f64 * MISMO_PUNTO];
    let mut libres = tramos_de_borde(panos);
    let mut lazos: Vec<Vec<[f64; 2]>> = Vec::new();
    while let Some((inicio, segundo)) = libres.pop() {
        let mut lazo = vec![inicio];
        let mut actual = segundo;
        while actual != inicio {
            lazo.push(actual);
            let sigue = libres.iter().position(|t| t.0 == actual || t.1 == actual)?;
            let (a, b) = libres.swap_remove(sigue);
            actual = if a == actual { b } else { a };
        }
        let puntos = sin_alineados(lazo.into_iter().map(a_punto).collect());
        if puntos.len() >= 3 {
            lazos.push(puntos);
        }
    }
    lazos.sort_by(|a, b| area(b).abs().total_cmp(&area(a).abs()));
    let contornos = lazos.iter().enumerate().map(|(i, puntos)| {
        // Un lazo dentro de un número impar de lazos mayores es el borde de una abertura.
        let mayores = lazos[..i].iter().filter(|otro| contiene(otro, puntos[0]));
        Contorno {
            puntos: puntos.clone(),
            area_m2: area(puntos).abs(),
            es_hueco: mayores.count() % 2 == 1,
        }
    });
    Some(contornos.collect())
}

/// El lazo de una abertura dibujada como un objeto sobre la losa.
pub(super) fn de_abertura(puntos: &[[f64; 2]]) -> Contorno {
    Contorno {
        puntos: puntos.to_vec(),
        area_m2: area(puntos).abs(),
        es_hueco: true,
    }
}
