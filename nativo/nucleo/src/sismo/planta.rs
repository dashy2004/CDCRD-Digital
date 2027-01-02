//! Dónde hay piso de verdad: la planta de cada nivel con losa y los nudos que están sobre ella.
//!
//! Con la tabla «Floor Object Connectivity», la planta es la de sus paños. Sin ella se deduce,
//! y se dice: el nivel tiene losa si algún objeto de área suyo es losa («Area Assignments -
//! Section Properties»), y hay piso en un nudo si a él llega una viga de ese nivel a la cota del
//! piso («Beam Object Connectivity»). ETABS parte las columnas en cada piso aunque allí no haya
//! losa: por eso un nudo a la cota del piso no basta.

use serde::Serialize;

use super::contorno::{contornos, Contorno};
use super::partes_de_losa::grupos;
use super::pasos::Registro;
use super::peso::normal;
use super::techo::cota_de_la_base;
use crate::etabs::{Etabs, Punto, Sismica};

/// Diferencia de cota, en m, con que un nudo está en el piso.
pub(super) const EN_LA_COTA: f64 = 0.02;
/// Distancia en planta, en m, con que dos nudos están en la misma vertical o un nudo en un borde.
pub(super) const EN_LA_VERTICAL: f64 = 0.05;
pub(super) const EN_EL_BORDE: f64 = 0.10;

const CON_PANOS: &str = "los paños de la tabla «Floor Object Connectivity»";
const DEDUCIDA: &str = "deducida: nudos del nivel a los que llega una viga a la cota del piso \
                        (el libro no trae «Floor Object Connectivity»)";

/// La planta de un nivel con losa.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Planta {
    pub piso: String,
    /// Cota del piso, en m, en las coordenadas del modelo.
    pub cota_m: f64,
    /// Extremos en X y en Y, en m.
    pub x: [f64; 2],
    pub y: [f64; 2],
    pub nudos: usize,
    pub origen: &'static str,
    /// Cuántas losas separadas tiene el nivel: grupos de paños sin ningún nudo en común.
    pub losas_separadas: usize,
    /// Los nudos de cada losa separada. Solo se separan con los paños: sin ellos, las vigas no
    /// dicen si el nivel es una losa o varias.
    #[serde(skip)]
    pub(super) partes: Vec<Vec<String>>,
    /// Grupos de nudos que las vigas del nivel unen entre sí, cuando la planta se dedujo.
    #[serde(skip)]
    pub(super) grupos_de_vigas: usize,
    /// Nudos de la planta, por su nombre.
    #[serde(skip)]
    pub(super) de_la_planta: Vec<String>,
    /// El borde de la planta, para dibujarla: los lazos de fuera y los de las aberturas. Vacío
    /// si la planta se dedujo de las vigas o si sus paños no cierran.
    pub contorno: Vec<Contorno>,
    /// Contorno de cada paño; vacío si la planta se dedujo de las vigas.
    #[serde(skip)]
    pub(super) panos: Vec<Vec<[f64; 2]>>,
}

impl Planta {
    /// Dimensión de la planta perpendicular al sismo en esa dirección (0 es X y 1 es Y).
    pub(super) fn perpendicular_a(&self, direccion: usize) -> f64 {
        let lado = [self.y, self.x][direccion];
        lado[1] - lado[0]
    }
}

pub(super) struct Geometria<'a> {
    pub g: &'a Sismica,
    /// De abajo arriba.
    pub plantas: Vec<Planta>,
    pisos: Vec<String>,
}

/// Si el punto está dentro de un contorno o a menos de `EN_EL_BORDE` de él.
fn dentro(contorno: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut cruza = false;
    let n = contorno.len();
    for i in 0..n {
        let (a, b) = (contorno[i], contorno[(i + 1) % n]);
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        let largo2 = dx * dx + dy * dy;
        let t = if largo2 > 0.0 {
            (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / largo2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if (a[0] + t * dx - p[0]).hypot(a[1] + t * dy - p[1]) <= EN_EL_BORDE {
            return true;
        }
        if (a[1] > p[1]) != (b[1] > p[1]) && p[0] < a[0] + (p[1] - a[1]) / dy * dx {
            cruza = !cruza;
        }
    }
    cruza
}

impl<'a> Geometria<'a> {
    /// `None` si el libro no deja saber qué niveles tienen losa ni dónde; queda anotado.
    pub fn de(e: &Etabs, g: &'a Sismica, acepta_vigas: bool, r: &mut Registro) -> Option<Self> {
        let dato = "planta de los niveles con losa";
        if g.puntos.is_empty() {
            return r.falta(
                dato,
                "el libro no trae las coordenadas de los nudos",
                "tabla «Point Object Connectivity» de ETABS",
            );
        }
        let Some(base) = cota_de_la_base(e, g) else {
            return r.falta(
                dato,
                "ningún nudo está asignado al nivel de la base: no se sabe la cota de cada piso",
                "tabla «Point Object Connectivity» de ETABS, con los nudos de la base",
            );
        };
        let con_losa: Vec<String> =
            match (&g.losas, &g.pisos_con_losa) {
                (Some(losas), _) => losas.iter().map(|l| normal(&l.piso)).collect(),
                (None, Some(pisos)) => pisos.iter().map(|p| normal(p)).collect(),
                (None, None) => return r.falta(
                    dato,
                    "el libro no dice qué niveles tienen losa",
                    "tabla «Floor Object Connectivity» o «Area Assignments - Section Properties»",
                ),
            };
        let mut plantas = Vec::new();
        let mut cota = base;
        for (piso, altura) in e.stories.iter().rev() {
            cota += altura;
            if !con_losa.contains(&normal(piso)) {
                continue;
            }
            match planta_de(g, piso, cota) {
                Some(planta) => {
                    revisar(g, &planta, acepta_vigas, r);
                    plantas.push(planta);
                }
                None => {
                    let _: Option<()> = r.falta(
                        &format!("planta del nivel «{piso}»"),
                        "el nivel tiene losa y el libro no trae sus paños ni ninguna viga a su \
                         cota: no se sabe hasta dónde llega el piso",
                        "tabla «Floor Object Connectivity» de ETABS",
                    );
                }
            }
        }
        if plantas.is_empty() {
            return r.falta(
                dato,
                "ningún nivel del modelo tiene losa con planta conocida",
                "tabla «Floor Object Connectivity» de ETABS",
            );
        }
        Some(Self {
            g,
            plantas,
            pisos: e.stories.iter().map(|(p, _)| normal(p)).collect(),
        })
    }

    /// La misma geometría con un nivel sin losa puesto encima como una planta más, para medir
    /// su giro. `None` si no queda por encima de todas las losas o no tiene nudos.
    pub fn con_nivel_sin_losa(&self, piso: &str, nudos: Vec<String>) -> Option<Self> {
        let puntos = nudos.iter().filter_map(|n| self.punto(n));
        let caja = puntos.fold(None, |m: Option<[f64; 5]>, p| {
            let m = m.unwrap_or([p.x, p.x, p.y, p.y, p.z]);
            Some([
                m[0].min(p.x),
                m[1].max(p.x),
                m[2].min(p.y),
                m[3].max(p.y),
                m[4].max(p.z),
            ])
        })?;
        let mas_alta = self
            .plantas
            .iter()
            .map(|p| p.cota_m)
            .fold(f64::NEG_INFINITY, f64::max);
        if caja[4] <= mas_alta + EN_LA_COTA {
            return None;
        }
        let mut plantas = self.plantas.clone();
        plantas.push(Planta {
            piso: piso.to_owned(),
            cota_m: caja[4],
            x: [caja[0], caja[1]],
            y: [caja[2], caja[3]],
            nudos: nudos.len(),
            origen: "nudos de las vigas y riostras del nivel, que no tiene losa",
            losas_separadas: 1,
            partes: Vec::new(),
            grupos_de_vigas: 1,
            de_la_planta: nudos,
            contorno: Vec::new(),
            panos: Vec::new(),
        });
        Some(Self {
            g: self.g,
            plantas,
            pisos: self.pisos.clone(),
        })
    }

    pub fn punto(&self, nudo: &str) -> Option<&'a Punto> {
        self.g.puntos.get(nudo)
    }

    /// Si el nudo es del nivel de la base del modelo.
    pub fn es_de_la_base(&self, nudo: &str) -> bool {
        self.punto(nudo)
            .is_some_and(|p| !self.pisos.contains(&normal(&p.piso)))
    }

    /// La planta en que está el nudo, si hay piso en él.
    pub fn piso_en(&self, nudo: &str) -> Option<usize> {
        let p = self.punto(nudo)?;
        self.plantas.iter().position(|planta| {
            (p.z - planta.cota_m).abs() <= EN_LA_COTA
                && if planta.panos.is_empty() {
                    planta.de_la_planta.iter().any(|n| n == nudo)
                } else {
                    planta.panos.iter().any(|c| dentro(c, [p.x, p.y]))
                }
        })
    }

    /// El nudo con piso que queda en la vertical de `nudo`, en la planta más alta por debajo de
    /// la `planta`; `None` si debajo no hay más que el terreno.
    pub fn debajo(&self, nudo: &str, planta: usize) -> Option<(&str, usize)> {
        let p = self.punto(nudo)?;
        (0..planta).rev().find_map(|i| {
            let cota = self.plantas[i].cota_m;
            let en_la_vertical = |(otro, q): &(&'a String, &'a Punto)| {
                (q.z - cota).abs() <= EN_LA_COTA
                    && (q.x - p.x).hypot(q.y - p.y) <= EN_LA_VERTICAL
                    && self.piso_en(otro) == Some(i)
            };
            let (suyo, _) = self.g.puntos.iter().find(en_la_vertical)?;
            Some((suyo.as_str(), i))
        })
    }
}

/// Lo que la planta de un nivel no deja dar por bueno en silencio: columnas que cruzan el nivel
/// sin viga cuando no hay paños, y losas separadas.
fn revisar(g: &Sismica, planta: &Planta, acepta_vigas: bool, r: &mut Registro) {
    if planta.panos.is_empty() && !acepta_vigas {
        let en_la_cota = |nudo: &&String| {
            let punto = g.puntos.get(nudo.as_str());
            punto.is_some_and(|p| (p.z - planta.cota_m).abs() <= EN_LA_COTA)
        };
        let mut sueltos: Vec<&String> = g
            .columnas
            .iter()
            .flat_map(|c| [&c.i, &c.j])
            .filter(en_la_cota)
            .filter(|n| !planta.de_la_planta.contains(n))
            .collect();
        sueltos.sort();
        sueltos.dedup();
        if let Some(primero) = sueltos.first() {
            let _: Option<()> = r.falta(
                &format!("planta del nivel «{}»", planta.piso),
                format!(
                    "{} nudos de columna a la cota del piso no tienen viga (el primero, «{primero}»): \
                     con vigas solas no se sabe si allí hay losa, como en una losa plana, o no \
                     hay piso y la columna cruza el nivel",
                    sueltos.len()
                ),
                "tabla «Floor Object Connectivity» de ETABS; o «planta_por_vigas» en el proyecto, \
                 con su «motivo», si donde no hay viga no hay losa",
            );
        }
    }
    if planta.grupos_de_vigas > 1 && !acepta_vigas {
        let _: Option<()> = r.falta(
            &format!("planta del nivel «{}»", planta.piso),
            format!(
                "las vigas del nivel forman {} grupos de nudos sin viga que los una: con vigas \
                 solas no se sabe si es una sola losa o varias separadas, y el CIT se mide en \
                 los extremos de cada losa",
                planta.grupos_de_vigas
            ),
            "tabla «Floor Object Connectivity» de ETABS; o «planta_por_vigas» en el proyecto, \
             con su «motivo», si el nivel es una sola losa",
        );
    }
    if planta.losas_separadas > 1 {
        r.avisar(format!(
            "El nivel «{}» tiene {} losas separadas: grupos de paños sin ningún nudo en común. \
             El CIT se calcula en cada una, con el factor de torsión del nivel entero, \
             porque «Story Forces» no separa la fuerza de cada losa.",
            planta.piso, planta.losas_separadas
        ));
    }
}

fn planta_de(g: &Sismica, piso: &str, cota: f64) -> Option<Planta> {
    let en_la_cota = |nudo: &&String| {
        g.puntos
            .get(nudo.as_str())
            .is_some_and(|p| (p.z - cota).abs() <= EN_LA_COTA)
    };
    let mut nudos: Vec<String> = Vec::new();
    let mut panos = Vec::new();
    // Lo que une unos nudos con otros: cada paño o, sin paños, cada viga del nivel.
    let mut uniones: Vec<Vec<&String>> = Vec::new();
    if g.losas.is_none() {
        let del_nivel = g.vigas.iter().filter(|v| normal(&v.piso) == normal(piso));
        for viga in del_nivel.filter(|v| en_la_cota(&&v.i) && en_la_cota(&&v.j)) {
            uniones.push(vec![&viga.i, &viga.j]);
        }
    }
    let origen = match &g.losas {
        Some(losas) => {
            for losa in losas.iter().filter(|l| normal(&l.piso) == normal(piso)) {
                let vertices: Vec<&String> = losa.puntos.iter().filter(en_la_cota).collect();
                if vertices.len() < 3 || vertices.len() != losa.puntos.len() {
                    // Una rampa o un paño inclinado no es el piso del nivel.
                    continue;
                }
                let de = |nudo: &&String| g.puntos.get(nudo.as_str()).map(|p| [p.x, p.y]);
                panos.push(vertices.iter().filter_map(de).collect());
                uniones.push(vertices.clone());
                nudos.extend(vertices.into_iter().cloned());
            }
            CON_PANOS
        }
        None => {
            let suyas = g.vigas.iter().filter(|v| normal(&v.piso) == normal(piso));
            for viga in suyas {
                if en_la_cota(&&viga.i) && en_la_cota(&&viga.j) {
                    nudos.push(viga.i.clone());
                    nudos.push(viga.j.clone());
                }
            }
            DEDUCIDA
        }
    };
    nudos.sort();
    nudos.dedup();
    let de = |eje: fn(&Punto) -> f64| {
        let valores = nudos.iter().filter_map(|n| g.puntos.get(n)).map(eje);
        valores.fold([f64::INFINITY, f64::NEG_INFINITY], |m, v| {
            [m[0].min(v), m[1].max(v)]
        })
    };
    let (x, y) = (de(|p| p.x), de(|p| p.y));
    let unidos = grupos(&nudos, &uniones);
    let (partes, grupos_de_vigas) = if panos.is_empty() {
        (Vec::new(), unidos.len())
    } else {
        (unidos, 1)
    };
    (!nudos.is_empty()).then(|| Planta {
        piso: piso.to_owned(),
        cota_m: cota,
        x,
        y,
        nudos: nudos.len(),
        origen,
        losas_separadas: partes.len().max(1),
        partes,
        grupos_de_vigas,
        de_la_planta: nudos,
        contorno: contornos(&panos).unwrap_or_default(),
        panos,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn un_punto_esta_en_un_pano_si_cae_dentro_o_en_su_borde() {
        let pano = [[0.0, 0.0], [10.0, 0.0], [10.0, 5.0], [0.0, 5.0]];
        assert!(dentro(&pano, [5.0, 2.5]));
        assert!(dentro(&pano, [10.0, 5.0]) && dentro(&pano, [10.05, 2.0]));
        assert!(!dentro(&pano, [10.5, 2.0]) && !dentro(&pano, [5.0, -0.5]));
    }
}
