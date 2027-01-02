//! Deriva entre los centros de masa de los pisos (2.10.8.1.18), para cuando no hay H-1.
//!
//! Sin irregularidad torsional el Código permite medir la deriva entre los centros de masa de
//! dos pisos consecutivos. Aquí lo que se mueve el centro de cada losa se toma como el promedio
//! de sus dos bordes extremos, que es lo que se mueve el centro si la losa gira como un cuerpo;
//! el libro no trae el desplazamiento modal del centro de masa, y la media de todos los nudos
//! se iría con una correa que se mueva sola. Se combina modo a modo, como en las columnas, y
//! sirve para juzgar un resultado que solo no cumpla por medir en todas las columnas.

use serde::Serialize;

use super::derivas::Datos;
use super::giro_bordes::de_los_extremos;

const A_MM: f64 = 1000.0;

/// La deriva de un piso medida entre centros de masa.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DerivaEntreCentros {
    /// Entre qué niveles: «N2 a N3».
    pub piso: String,
    pub altura_m: f64,
    /// δe entre los dos centros, combinado modo a modo, en mm, sin escalar.
    pub elastica_mm: f64,
    /// Cd·f·δe / (Ie·h).
    pub deriva: f64,
}

/// Lo que se mueve el centro de una planta en la dirección, modo a modo: el promedio de sus
/// dos bordes extremos.
fn del_centro(datos: &Datos, planta: usize) -> Option<Vec<f64>> {
    let (i, m) = (datos.d.indice(), &datos.geo.g.movimientos);
    let bordes = de_los_extremos(datos.geo, planta, datos.d);
    let formas = bordes.map(|borde| {
        let suyas = borde.iter();
        let suyas = suyas.filter_map(|n| m.modal(&datos.espectral.caso_modal, n));
        suyas.collect::<Vec<&[[f64; 2]]>>()
    });
    let modos = formas[0].first()?.len();
    if formas[1].is_empty() {
        return None;
    }
    let media = |k: usize| {
        let de_un_borde = |suyas: &Vec<&[[f64; 2]]>| {
            let suma: f64 = suyas.iter().filter_map(|u| u.get(k)).map(|u| u[i]).sum();
            suma / suyas.len() as f64
        };
        (de_un_borde(&formas[0]) + de_un_borde(&formas[1])) / 2.0
    };
    Some((0..modos).map(media).collect())
}

/// Las derivas entre centros de masa, de abajo arriba. Vacío si falta el desplazamiento modal.
pub(super) fn entre_centros(datos: &Datos) -> Vec<DerivaEntreCentros> {
    let geo = datos.geo;
    let base = geo
        .g
        .puntos
        .values()
        .map(|p| p.z)
        .fold(f64::INFINITY, f64::min);
    let mut filas = Vec::new();
    let mut abajo: Option<(Vec<f64>, f64, &str)> = None;
    for (k, planta) in geo.plantas.iter().enumerate() {
        let Some(arriba) = del_centro(datos, k) else {
            return Vec::new();
        };
        let (de_abajo, cota, desde) = match &abajo {
            Some((u, cota, piso)) => (u.as_slice(), *cota, *piso),
            None => (&[][..], base, "base"),
        };
        let altura = planta.cota_m - cota;
        let relativo = |modo: usize| arriba[modo] - de_abajo.get(modo).copied().unwrap_or(0.0);
        let elastica = datos.espectral.combinar(relativo, true);
        filas.push(DerivaEntreCentros {
            piso: format!("{desde} a {}", planta.piso),
            altura_m: altura,
            elastica_mm: elastica * A_MM,
            deriva: datos.cd_sobre_ie * datos.factor_de_escala * elastica / altura,
        });
        abajo = Some((arriba, planta.cota_m, planta.piso.as_str()));
    }
    filas
}
