//! Los tramos de columna entre los que se mide la deriva.
//!
//! Una columna se sigue de abajo arriba por los nudos que comparten sus piezas. Un tramo va de
//! un nudo con piso al siguiente nudo con piso o, si no hay más, a la cima de la columna: un
//! nudo a la cota de un nivel en el que allí no hay losa no lo corta. Si dentro del tramo la
//! sección cambia sin que haya piso (acaba la columna de hormigón y sigue un poste de acero),
//! hay dos tramos posibles, hasta el cambio y hasta el final: se dan los dos.

use std::collections::{HashMap, HashSet};

use super::planta::{Geometria, EN_LA_COTA, EN_LA_VERTICAL};
use crate::etabs::Barra;

/// Altura, en m, por debajo de la cual una pieza no es un tramo.
const ALTURA_MINIMA: f64 = 0.01;
/// Veces que una riostra tiene que subir lo que se corre en planta para ser una columna
/// inclinada: el doble, unos 27° con la vertical.
const SUBIDA_DE_COLUMNA: f64 = 2.0;
pub(super) const TERRENO: &str = "base";
pub(super) const CUBIERTA: &str = "cubierta";

/// Un tramo de columna entre dos paradas.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Tramo {
    pub x: f64,
    pub y: f64,
    /// `None` si arranca en el nivel de la base: se mide desde el terreno.
    pub abajo: Option<String>,
    pub arriba: String,
    pub z_abajo: f64,
    pub z_arriba: f64,
    /// De qué piso a cuál va la columna en ese entrepiso: «N2 a cubierta».
    pub piso: String,
    /// Dónde acaba este tramo: el nombre del nivel, «cubierta» o el fin de una sección.
    pub termina_en: String,
    /// Si el pie no tiene nudo en la vertical: el otro nudo de la losa de abajo y su peso en la
    /// interpolación lineal con `abajo`.
    pub interpolado: Option<(String, f64)>,
    /// Si no es una columna, sino un nudo del borde de la losa.
    pub de_borde: bool,
    /// Si es una pieza inclinada: su cabeza no está en la vertical de su pie.
    pub inclinada: bool,
}

impl Tramo {
    pub fn altura(&self) -> f64 {
        self.z_arriba - self.z_abajo
    }

    pub fn donde(&self) -> &'static str {
        if self.de_borde {
            "nudo del borde de la losa"
        } else if self.inclinada {
            "columna inclinada"
        } else {
            "columna"
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Columnas {
    pub tramos: Vec<Tramo>,
    pub columnas: usize,
    /// Columnas que no arrancan en la base ni en un nudo con piso: postes sobre otra estructura.
    pub sin_piso_al_pie: usize,
}

/// Una pieza orientada de abajo arriba.
struct Pieza<'a> {
    abajo: &'a str,
    arriba: &'a str,
    seccion: &'a str,
}

fn orientada<'a>(geo: &Geometria, barra: &'a Barra) -> Option<Pieza<'a>> {
    let (i, j) = (geo.punto(&barra.i)?, geo.punto(&barra.j)?);
    let (abajo, arriba) = if j.z >= i.z {
        (&barra.i, &barra.j)
    } else {
        (&barra.j, &barra.i)
    };
    ((j.z - i.z).abs() >= ALTURA_MINIMA).then_some(Pieza {
        abajo,
        arriba,
        seccion: &barra.seccion,
    })
}

/// Si una riostra es en realidad un elemento vertical: sube al menos el doble de lo que se
/// corre en planta. Una diagonal de arriostramiento corriente no llega a eso.
fn es_columna_inclinada(geo: &Geometria, barra: &Barra) -> bool {
    let (Some(i), Some(j)) = (geo.punto(&barra.i), geo.punto(&barra.j)) else {
        return false;
    };
    (j.z - i.z).abs() >= SUBIDA_DE_COLUMNA * (j.x - i.x).hypot(j.y - i.y)
}

pub(super) fn tramos(geo: &Geometria) -> Columnas {
    let inclinadas = geo
        .g
        .riostras
        .iter()
        .filter(|b| es_columna_inclinada(geo, b));
    let piezas: Vec<Pieza> = geo
        .g
        .columnas
        .iter()
        .chain(inclinadas)
        .filter_map(|b| orientada(geo, b))
        .collect();
    // De un nudo pueden salir varias piezas hacia arriba: la columna y un tubo inclinado.
    let mut por_abajo: HashMap<&str, Vec<&Pieza>> = HashMap::new();
    for pieza in &piezas {
        por_abajo.entry(pieza.abajo).or_default().push(pieza);
    }
    let cimas: HashSet<&str> = piezas.iter().map(|p| p.arriba).collect();
    let mut arranques: Vec<&Pieza> = piezas.iter().filter(|p| !cimas.contains(p.abajo)).collect();
    // El orden del libro no es estable entre lecturas: se ordena por el nombre del nudo.
    arranques.sort_by_key(|p| p.abajo);
    let mut salida = Columnas::default();
    for primera in arranques {
        // Cada camino hasta una cima es una cadena; lo que comparten no se repite.
        let mut pendientes = vec![vec![primera]];
        let mut con_piso = false;
        while let Some(cadena) = pendientes.pop() {
            let siguientes = por_abajo.get(cadena[cadena.len() - 1].arriba);
            match siguientes.filter(|_| cadena.len() <= piezas.len()) {
                Some(siguientes) => {
                    for siguiente in siguientes {
                        let mut otra = cadena.clone();
                        otra.push(siguiente);
                        pendientes.push(otra);
                    }
                }
                None => {
                    for tramo in de_cadena(geo, &cadena).into_iter().flatten() {
                        con_piso = true;
                        let repetido =
                            |t: &Tramo| t.abajo == tramo.abajo && t.arriba == tramo.arriba;
                        if !salida.tramos.iter().any(repetido) {
                            salida.tramos.push(tramo);
                        }
                    }
                }
            }
        }
        salida.columnas += 1;
        if !con_piso {
            salida.sin_piso_al_pie += 1;
        }
    }
    salida
}

/// Los nudos que son pie o cabeza de un tramo de columna vertical: apoyos reales de un
/// diafragma. No entran los postes que arrancan sobre otra estructura ni los tubos inclinados.
pub(super) fn cabezas_de_columna(geo: &Geometria) -> HashSet<String> {
    let verticales = tramos(geo).tramos.into_iter().filter(|t| !t.inclinada);
    verticales
        .flat_map(|t| t.abajo.into_iter().chain([t.arriba]))
        .collect()
}

/// Los tramos de una columna; `None` si no arranca en la base ni en un piso.
fn de_cadena(geo: &Geometria, cadena: &[&Pieza]) -> Option<Vec<Tramo>> {
    // Nudo k: el de abajo de la pieza k; el último, el de arriba de la última.
    let nudo = |k: usize| match cadena.get(k) {
        Some(pieza) => pieza.abajo,
        None => cadena[cadena.len() - 1].arriba,
    };
    let cima = cadena.len();
    let en_la_base = geo.es_de_la_base(nudo(0));
    // Un pie que queda por debajo de la losa más baja y no es de la base del modelo es un apoyo
    // en el terreno a otra cota: se mide desde ese nudo.
    let bajo_la_primera_losa = geo
        .punto(nudo(0))
        .zip(geo.plantas.first())
        .is_some_and(|(p, l)| p.z < l.cota_m - EN_LA_COTA);
    if !en_la_base && !bajo_la_primera_losa && geo.piso_en(nudo(0)).is_none() {
        return None;
    }
    let nombre_de = |k: usize| match geo.piso_en(nudo(k)) {
        Some(planta) => geo.plantas[planta].piso.clone(),
        None if k == 0 => TERRENO.to_owned(),
        None => CUBIERTA.to_owned(),
    };
    let es_parada = |k: usize| k == 0 || k == cima || geo.piso_en(nudo(k)).is_some();
    let paradas: Vec<usize> = (0..=cima).filter(|k| es_parada(*k)).collect();
    let mut tramos = Vec::new();
    for par in paradas.windows(2) {
        let (a, b) = (par[0], par[1]);
        let (pa, piso) = (
            geo.punto(nudo(a))?,
            format!("{} a {}", nombre_de(a), nombre_de(b)),
        );
        for c in a + 1..=b {
            let cambia = c < b && cadena[c - 1].seccion != cadena[c].seccion;
            if c < b && !cambia {
                continue;
            }
            let pc = geo.punto(nudo(c))?;
            tramos.push(Tramo {
                x: pc.x,
                y: pc.y,
                abajo: (a > 0 || !en_la_base).then(|| nudo(a).to_owned()),
                arriba: nudo(c).to_owned(),
                z_abajo: pa.z,
                z_arriba: pc.z,
                piso: piso.clone(),
                termina_en: if cambia {
                    format!("fin de la sección «{}»", cadena[c - 1].seccion)
                } else {
                    nombre_de(b)
                },
                interpolado: None,
                de_borde: false,
                inclinada: (pc.x - pa.x).hypot(pc.y - pa.y) > EN_LA_VERTICAL,
            });
        }
    }
    Some(tramos)
}
