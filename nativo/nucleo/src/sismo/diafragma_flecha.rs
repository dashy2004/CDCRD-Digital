//! La cuenta de 2.10.3.2.1, ecuación 13: δMD / ΔPD, con los desplazamientos del caso estático
//! de la dirección (Figura 9, p. 61 del PDF).
//!
//! El diafragma trabaja como una viga tendida a lo largo del eje perpendicular al sismo. Sus
//! nudos se agrupan en líneas de igual coordenada sobre ese eje y de cada línea se toma la
//! mediana de lo que se mueven. La deflexión δMD es lo que la línea que más se aparta se separa de
//! una recta de referencia, y ΔPD, el desplazamiento promedio de los puntos que la definen.
//! El Código no dice entre qué puntos se traza la recta, y el cociente cambia mucho con ello.
//! Se dan las dos lecturas:
//!
//! - **entre los extremos del diafragma**, como dibuja la Figura 9: la recta une sus dos
//!   líneas extremas y ΔPD es el promedio de las dos;
//!   No vale si un extremo es un voladizo más allá de la última línea de muros;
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
/// Parte de la distancia entre las líneas de muro extremas desde la que lo que queda fuera es
/// un voladizo.
const VOLADIZO: f64 = 0.10;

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

/// Un nudo que se mueve distinto que los de su misma línea.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct NudoLocal {
    pub x: f64,
    pub y: f64,
    pub movido_mm: f64,
    pub mediana_de_su_linea_mm: f64,
}

/// La ecuación 13 de un nivel en una dirección.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ecuacion13 {
    pub caso: String,
    /// Eje a lo largo del cual se tiende el diafragma: «X» o «Y».
    pub eje_del_vano: &'static str,
    pub lineas: usize,
    pub entre_extremos: Flecha,
    /// Si la lectura entre extremos vale: no, si un extremo es un voladizo que queda más allá
    /// de la última línea de elementos resistentes.
    pub entre_extremos_vale: bool,
    /// Por qué no vale, si no vale.
    pub voladizo: Option<String>,
    /// El nudo que más se aparta de la mediana de su línea: un movimiento local, no del diafragma.
    pub nudo_local_mayor: Option<NudoLocal>,
    /// `None` si no hay nudos del nivel sobre dos líneas de muro de esa dirección.
    pub entre_muros: Option<Flecha>,
}

impl Ecuacion13 {
    /// Las lecturas que valen, la de los extremos primero.
    pub(super) fn lecturas(&self) -> impl Iterator<Item = &Flecha> {
        let de_extremos = self.entre_extremos_vale.then_some(&self.entre_extremos);
        de_extremos.into_iter().chain(&self.entre_muros)
    }
}

/// Un nudo del diafragma: dónde está, su coordenada sobre el vano, lo que se mueve y si está
/// sobre un muro.
struct Nudo {
    x: f64,
    y: f64,
    coordenada: f64,
    movido: f64,
    en_muro: bool,
}

fn mediana(valores: &mut [f64]) -> f64 {
    valores.sort_by(f64::total_cmp);
    let medio = valores.len() / 2;
    if valores.len() % 2 == 1 {
        valores[medio]
    } else {
        (valores[medio - 1] + valores[medio]) / 2.0
    }
}

/// La mayor separación entre las líneas y una recta, con la coordenada en que se da.
fn mayor_separacion(lineas: &[(f64, f64)], recta: impl Fn(f64) -> f64) -> (f64, f64) {
    let separadas = lineas.iter().map(|(c, u)| ((u - recta(*c)).abs(), *c));
    separadas.fold((0.0, f64::NAN), |m, x| if x.0 > m.0 { x } else { m })
}

fn flecha(entre: String, (deflexion, en): (f64, f64), promedio: f64) -> Option<Flecha> {
    (promedio > 0.0 && promedio.is_finite() && deflexion.is_finite()).then_some(Flecha {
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
                x: p.x,
                y: p.y,
                coordenada: [p.x, p.y][eje],
                movido,
                en_muro: muros.iter().any(|m| sobre_el_muro(m, p.x, p.y)),
            })
        })
        .collect();
    medidos.sort_by(|a, b| a.coordenada.total_cmp(&b.coordenada));
    // Cada línea: su coordenada y la mediana de lo que se mueven sus nudos. La mediana, y no la
    // media, para que un nudo que se mueve solo (la flexión local de una correa) no pase por
    // deflexión del diafragma. El nudo que más se aparta de su línea se da aparte.
    let mut lineas: Vec<(f64, f64)> = Vec::new();
    let mut nudo_local_mayor: Option<NudoLocal> = None;
    let mut desde = 0;
    while desde < medidos.len() {
        let coordenada = medidos[desde].coordenada;
        let hasta = medidos[desde..]
            .iter()
            .position(|n| n.coordenada - coordenada > MISMA_LINEA)
            .map_or(medidos.len(), |k| desde + k);
        let suyos = &medidos[desde..hasta];
        let mut movidos: Vec<f64> = suyos.iter().map(|n| n.movido).collect();
        let de_la_linea = mediana(&mut movidos);
        for n in suyos {
            let aparte = (n.movido - de_la_linea).abs();
            let mayor = nudo_local_mayor.as_ref().map_or(0.0, |x| {
                (x.movido_mm - x.mediana_de_su_linea_mm).abs() / A_MM
            });
            if aparte > mayor {
                nudo_local_mayor = Some(NudoLocal {
                    x: n.x,
                    y: n.y,
                    movido_mm: n.movido * A_MM,
                    mediana_de_su_linea_mm: de_la_linea * A_MM,
                });
            }
        }
        lineas.push((coordenada, de_la_linea));
        desde = hasta;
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
    // Un extremo en voladizo: queda más allá de la última línea de muros en más de una décima
    // parte de la distancia entre las líneas de muro extremas. Ahí la recta entre extremos pasa
    // por la punta libre y no mide la flexión del diafragma.
    let voladizo = recta_por(&de_muro).and_then(|(_, _, desde, hasta)| {
        let margen = VOLADIZO * (hasta - desde);
        let vuela = [desde - primera.0, ultima.0 - hasta];
        vuela.iter().any(|v| *v > margen).then(|| {
            format!(
                "el diafragma vuela {:.2} m y {:.2} m más allá de las líneas de muro extremas, \
                 {minuscula} = {desde:.2} m y {minuscula} = {hasta:.2} m: es un voladizo, la recta \
                 entre sus extremos pasa por la punta libre y esa lectura no vale",
                vuela[0].max(0.0),
                vuela[1].max(0.0)
            )
        })
    });
    Some(Ecuacion13 {
        caso: caso.to_owned(),
        eje_del_vano: letra,
        lineas: lineas.len(),
        entre_extremos,
        entre_extremos_vale: voladizo.is_none(),
        voladizo,
        nudo_local_mayor,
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
