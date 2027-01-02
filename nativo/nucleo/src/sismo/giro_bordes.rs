//! Los nudos de los dos bordes extremos de una losa y lo que se mueven con el caso estático más
//! o menos la torsión accidental.

use super::planta::{Geometria, EN_EL_BORDE};
use super::Direccion;
use crate::etabs::Movimientos;

/// Lo que se mueve un nudo en la dirección, con la torsión por `factor` y con su signo.
pub(super) struct Campo<'a> {
    pub m: &'a Movimientos,
    pub estatico: &'a str,
    pub torsion: &'a str,
    /// Los demás casos de torsión, cada uno con su factor.
    pub otros: &'a [(String, f64)],
    pub eje: usize,
}

impl Campo<'_> {
    pub fn en(&self, nudo: &str, signo: f64, factor: f64) -> Option<f64> {
        let e = self.m.de(self.estatico, nudo)?[self.eje];
        let mut t = factor * self.m.de(self.torsion, nudo)?[self.eje];
        for (caso, suyo) in self.otros {
            t += suyo * self.m.de(caso, nudo)?[self.eje];
        }
        Some(e + signo * t)
    }

    /// El caso en que el nudo no trae desplazamiento, si falta en alguno.
    fn caso_sin(&self, nudo: &str) -> Option<&str> {
        let de_los_otros = self.otros.iter().map(|(caso, _)| caso.as_str());
        let casos = [self.estatico, self.torsion]
            .into_iter()
            .chain(de_los_otros);
        casos
            .into_iter()
            .find(|caso| self.m.de(caso, nudo).is_none())
    }
}

/// Un nudo de borde: dónde está y desde qué nudo de abajo se mide su deriva.
pub(super) struct DeBorde<'a> {
    pub nudo: &'a str,
    pub x: f64,
    pub y: f64,
    pub abajo: Option<&'a str>,
    pub planta_de_abajo: Option<usize>,
}

/// Los nudos de los dos bordes extremos de la planta para esa dirección. El error dice qué
/// nudo de borde no trae desplazamiento y en qué caso.
pub(super) fn bordes<'a>(
    geo: &'a Geometria,
    (i, d): (usize, Direccion),
    nudos: &'a [String],
    c: &Campo,
) -> Result<[Vec<DeBorde<'a>>; 2], String> {
    let planta = &geo.plantas[i];
    // El sismo en Y separa la planta a lo largo de X: sus extremos son x mínima y x máxima.
    let eje_del_borde = 1 - d.indice();
    let coordenadas = nudos
        .iter()
        .filter_map(|n| geo.punto(n))
        .map(|p| [p.x, p.y][eje_del_borde]);
    let [menor, mayor] = coordenadas.fold([f64::INFINITY, f64::NEG_INFINITY], |m, v| {
        [m[0].min(v), m[1].max(v)]
    });
    let mut lados = [Vec::new(), Vec::new()];
    for (lado, extremo) in [menor, mayor].into_iter().enumerate() {
        for nudo in nudos {
            let Some(p) = geo.punto(nudo) else { continue };
            if ([p.x, p.y][eje_del_borde] - extremo).abs() > EN_EL_BORDE {
                continue;
            }
            let debajo = geo.debajo(nudo, i);
            let con_falta = [Some(nudo.as_str()), debajo.map(|(abajo, _)| abajo)]
                .into_iter()
                .flatten()
                .find_map(|x| Some((x, c.caso_sin(x)?)));
            if let Some((sin_dato, caso)) = con_falta {
                return Err(format!(
                    "el nudo «{sin_dato}», del borde {} = {extremo} m de «{}» (x = {}, y = {}) o \
                     debajo de él, no trae desplazamiento en el caso «{caso}»: sin él no se \
                     conoce el giro de ese borde, y no se quita de la cuenta",
                    ["x", "y"][eje_del_borde],
                    planta.piso,
                    p.x,
                    p.y
                ));
            }
            lados[lado].push(DeBorde {
                nudo: nudo.as_str(),
                x: p.x,
                y: p.y,
                abajo: debajo.map(|(abajo, _)| abajo),
                planta_de_abajo: debajo.map(|(_, planta)| planta),
            });
        }
    }
    Ok(lados)
}

/// Los nombres de los nudos de los dos bordes extremos de la losa de la planta para esa
/// dirección, sin más condición. Es con lo que se mide lo que se mueve un piso entero: el
/// promedio de sus dos extremos opuestos, donde una correa o un nudo suelto del interior no
/// cuenta.
pub(super) fn de_los_extremos<'a>(
    geo: &'a Geometria<'a>,
    i: usize,
    d: Direccion,
) -> [Vec<&'a str>; 2] {
    let eje_del_borde = 1 - d.indice();
    let nudos = &geo.plantas[i].de_la_planta;
    let coordenada = |n: &String| geo.punto(n).map(|p| [p.x, p.y][eje_del_borde]);
    let todas = nudos.iter().filter_map(coordenada);
    let [menor, mayor] = todas.fold([f64::INFINITY, f64::NEG_INFINITY], |m, v| {
        [m[0].min(v), m[1].max(v)]
    });
    [menor, mayor].map(|extremo| {
        let del_borde =
            |n: &&String| coordenada(n).is_some_and(|c| (c - extremo).abs() <= EN_EL_BORDE);
        nudos.iter().filter(del_borde).map(String::as_str).collect()
    })
}
