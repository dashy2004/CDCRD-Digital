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
//! - **entre los extremos del cuerpo apoyado**, como dibuja la Figura 9: la recta une sus dos
//!   líneas extremas y ΔPD es el promedio de las dos;
//! - **entre los muros**: la recta es la de mínimos cuadrados por los nudos que están sobre
//!   los muros de esa dirección, y ΔPD, el promedio de esos nudos. Solo se mide entre las
//!   líneas de muro extremas: más allá la recta se extrapola y no dice nada del diafragma.
//!
//! El **cuerpo apoyado** es la caja que encierra los apoyos verticales del nivel: los nudos
//! que están sobre un muro o son cabeza de una columna vertical que baja hasta un piso o hasta
//! la base (no un poste apoyado en otra estructura ni un tubo inclinado). Lo que queda fuera (un alero, un ala en
//! voladizo) no es el diafragma que reparte la fuerza entre los elementos verticales: se mide
//! aparte, como aviso, y nunca decide la clase. Si no se conoce ningún apoyo, entran todos.
//! Dentro del cuerpo, una línea solo cuenta si tiene un apoyo vertical o al menos tres nudos:
//! una correa de uno o dos nudos que se mueve sola no es el diafragma.

use serde::Serialize;

use super::columnas::cabezas_de_columna;
use super::muros::{del_piso, direccion_de, sobre_el_muro};
use super::planta::{Geometria, EN_EL_BORDE};
use super::Direccion;
use crate::etabs::Machon;

/// Distancia, en m, con que dos nudos están en la misma línea del diafragma.
const MISMA_LINEA: f64 = 0.01;
const A_MM: f64 = 1000.0;
/// Parte de lo que se mueve su línea desde la que lo que un nudo se aparta de ella es un
/// movimiento local.
pub(super) const NUDO_LOCAL: f64 = 0.5;
/// Nudos que hacen falta en una línea sin apoyo vertical para que cuente.
const NUDOS_DE_UNA_LINEA: usize = 3;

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
    /// Los nudos que se apartan de su línea, o de la cuerda si quedan fuera del cuerpo, más de
    /// la mitad de lo que esta se mueve: su movimiento es local.
    #[serde(skip)]
    pub(super) locales: Vec<String>,
    /// Lo que se apartan de la cuerda los nudos que quedan fuera del cuerpo apoyado del
    /// diafragma (un alero, un ala en voladizo): se da aparte y no decide la clase.
    pub fuera_del_cuerpo: Option<Flecha>,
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

/// Un nudo del diafragma: dónde está, su coordenada sobre el vano y en el otro eje, lo que se
/// mueve, si está sobre un muro de la dirección y si es un apoyo vertical.
struct Nudo {
    nombre: String,
    x: f64,
    y: f64,
    coordenada: f64,
    otra: f64,
    movido: f64,
    en_muro: bool,
    apoyo: bool,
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

/// Los nudos del nivel con lo que hace falta de cada uno.
fn nudos_medidos(
    geo: &Geometria,
    (caso, d): (&str, Direccion),
    nudos: &[String],
    machones: &[Machon],
    piso: &str,
) -> Vec<Nudo> {
    let eje = 1 - d.indice();
    let muros: Vec<&Machon> = del_piso(machones, piso).collect();
    let cabezas = cabezas_de_columna(geo);
    let de_columna = |nombre: &str| cabezas.contains(nombre);
    let medidos = nudos.iter().filter_map(|nombre| {
        let p = geo.punto(nombre)?;
        let movido = geo.g.movimientos.de(caso, nombre)?[d.indice()];
        let sobre: Vec<&&Machon> = muros
            .iter()
            .filter(|m| sobre_el_muro(m, p.x, p.y))
            .collect();
        Some(Nudo {
            nombre: nombre.clone(),
            x: p.x,
            y: p.y,
            coordenada: [p.x, p.y][eje],
            otra: [p.y, p.x][eje],
            movido,
            en_muro: sobre.iter().any(|m| direccion_de(m) == Some(d.indice())),
            apoyo: !sobre.is_empty() || de_columna(nombre),
        })
    });
    medidos.collect()
}

/// El cuerpo apoyado del diafragma: la caja que encierra sus apoyos verticales (nudos sobre un
/// muro o cabeza de columna), a lo largo del vano y a lo ancho. `None` si no se conoce ninguno.
fn caja_de_apoyos(medidos: &[Nudo]) -> Option<[[f64; 2]; 2]> {
    let apoyos = medidos.iter().filter(|n| n.apoyo);
    apoyos.fold(None, |caja: Option<[[f64; 2]; 2]>, n| {
        let c = caja.unwrap_or([[n.coordenada; 2], [n.otra; 2]]);
        Some([
            [c[0][0].min(n.coordenada), c[0][1].max(n.coordenada)],
            [c[1][0].min(n.otra), c[1][1].max(n.otra)],
        ])
    })
}

fn en_la_caja(caja: Option<[[f64; 2]; 2]>, n: &Nudo) -> bool {
    let entre =
        |lados: [f64; 2], v: f64| v >= lados[0] - EN_EL_BORDE && v <= lados[1] + EN_EL_BORDE;
    caja.is_none_or(|c| entre(c[0], n.coordenada) && entre(c[1], n.otra))
}

/// Los nudos del nivel que están en el cuerpo apoyado del diafragma, con el caso dado.
pub(super) fn del_cuerpo(
    geo: &Geometria,
    (caso, d): (&str, Direccion),
    nudos: &[String],
    machones: &[Machon],
    piso: &str,
) -> Vec<String> {
    let medidos = nudos_medidos(geo, (caso, d), nudos, machones, piso);
    let caja = caja_de_apoyos(&medidos);
    let dentro = medidos.into_iter().filter(|n| en_la_caja(caja, n));
    dentro.map(|n| n.nombre).collect()
}

/// Mide la ecuación 13 con los nudos dados. `None` si el cuerpo apoyado tiene menos de tres
/// líneas con desplazamiento o el caso no mueve sus extremos.
pub(super) fn medir(
    geo: &Geometria,
    (caso, d): (&str, Direccion),
    nudos: &[String],
    machones: &[Machon],
    piso: &str,
) -> Option<Ecuacion13> {
    let eje = 1 - d.indice();
    let mut medidos = nudos_medidos(geo, (caso, d), nudos, machones, piso);
    medidos.sort_by(|a, b| a.coordenada.total_cmp(&b.coordenada));
    let caja = caja_de_apoyos(&medidos);
    let (cuerpo, fuera): (Vec<&Nudo>, Vec<&Nudo>) =
        medidos.iter().partition(|n| en_la_caja(caja, n));
    // Cada línea del cuerpo: su coordenada y la mediana de lo que se mueven sus nudos. La
    // mediana, y no la media, para que un nudo que se mueve solo no pase por deflexión del
    // diafragma. El nudo que más se aparta se da aparte.
    let mut lineas: Vec<(f64, f64)> = Vec::new();
    let mut local: Option<(f64, NudoLocal)> = None;
    let mut locales: Vec<String> = Vec::new();
    let mut anotar = |n: &Nudo, referencia: f64| {
        let aparte = (n.movido - referencia).abs();
        if aparte > NUDO_LOCAL * referencia.abs() {
            locales.push(n.nombre.clone());
        }
        if local.as_ref().is_none_or(|(mayor, _)| aparte > *mayor) {
            let dicho = NudoLocal {
                x: n.x,
                y: n.y,
                movido_mm: n.movido * A_MM,
                mediana_de_su_linea_mm: referencia * A_MM,
            };
            local = Some((aparte, dicho));
        }
    };
    let mut sueltos: Vec<&Nudo> = Vec::new();
    let mut desde = 0;
    while desde < cuerpo.len() {
        let coordenada = cuerpo[desde].coordenada;
        let fin = cuerpo[desde..]
            .iter()
            .position(|n| n.coordenada - coordenada > MISMA_LINEA);
        let hasta = fin.map_or(cuerpo.len(), |k| desde + k);
        let suyos = &cuerpo[desde..hasta];
        desde = hasta;
        // Una línea cuenta si tiene un apoyo vertical o al menos tres nudos: con uno o dos
        // nudos sueltos (una correa interior) su mediana es el propio movimiento local.
        if !suyos.iter().any(|n| n.apoyo) && suyos.len() < NUDOS_DE_UNA_LINEA {
            sueltos.extend(suyos.iter().copied());
            continue;
        }
        let mut movidos: Vec<f64> = suyos.iter().map(|n| n.movido).collect();
        let de_la_linea = mediana(&mut movidos);
        suyos.iter().for_each(|n| anotar(n, de_la_linea));
        lineas.push((coordenada, de_la_linea));
    }
    if lineas.len() < 3 {
        return None;
    }
    let (primera, ultima) = (lineas[0], lineas[lineas.len() - 1]);
    let cuerda =
        |c: f64| primera.1 + (ultima.1 - primera.1) * (c - primera.0) / (ultima.0 - primera.0);
    let letra = ["X", "Y"][eje];
    let minuscula = letra.to_lowercase();
    let promedio = ((primera.1 + ultima.1) / 2.0).abs();
    let entre_extremos = flecha(
        format!(
            "los dos extremos del cuerpo apoyado del diafragma, {minuscula} = {:.2} m y \
             {minuscula} = {:.2} m",
            primera.0, ultima.0
        ),
        mayor_separacion(&lineas, cuerda),
        promedio,
    )?;
    // Respecto a los muros, solo entre sus líneas extremas: más allá la recta se extrapola.
    let de_muro: Vec<&Nudo> = cuerpo.iter().copied().filter(|n| n.en_muro).collect();
    let entre_muros = recta_por(&de_muro).and_then(|(recta, media, desde, hasta)| {
        let entre: Vec<(f64, f64)> = lineas
            .iter()
            .copied()
            .filter(|(c, _)| *c >= desde - MISMA_LINEA && *c <= hasta + MISMA_LINEA)
            .collect();
        flecha(
            format!(
                "la recta de mínimos cuadrados por los {} nudos que están sobre los muros de \
                 esa dirección, de {minuscula} = {desde:.2} m a {minuscula} = {hasta:.2} m, sin \
                 extrapolarla",
                de_muro.len()
            ),
            mayor_separacion(&entre, |c| recta[0] + recta[1] * c),
            media.abs(),
        )
    });
    // Lo que queda fuera del cuerpo apoyado: aleros y alas en voladizo. Se da aparte.
    fuera.iter().for_each(|n| anotar(n, cuerda(n.coordenada)));
    sueltos.iter().for_each(|n| anotar(n, cuerda(n.coordenada)));
    let de_fuera: Vec<(f64, f64)> = fuera.iter().map(|n| (n.coordenada, n.movido)).collect();
    let fuera_del_cuerpo = (!de_fuera.is_empty())
        .then(|| {
            flecha(
                format!(
                    "los {} nudos que quedan fuera del cuerpo apoyado y la cuerda de este",
                    de_fuera.len()
                ),
                mayor_separacion(&de_fuera, cuerda),
                promedio,
            )
        })
        .flatten();
    let voladizo = fuera_del_cuerpo.as_ref().map(|f| {
        format!(
            "{} nudos del nivel quedan fuera de la caja de sus apoyos verticales (un alero o un \
             ala en voladizo) y no entran en la medida; se apartan hasta {:.3} mm de la cuerda",
            de_fuera.len(),
            f.deflexion_mm
        )
    });
    Some(Ecuacion13 {
        caso: caso.to_owned(),
        eje_del_vano: letra,
        lineas: lineas.len(),
        entre_extremos,
        entre_extremos_vale: true,
        voladizo,
        nudo_local_mayor: local.map(|(_, dicho)| dicho),
        locales,
        fuera_del_cuerpo,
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
