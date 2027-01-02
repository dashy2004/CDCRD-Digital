//! Las dos medidas de los entrantes de una planta con paños (H-2, Tabla 12 y Figura 11).
//!
//! Se mide sobre la retícula con las aberturas cerradas ya rellenas. Cada grupo de celdas
//! vacías que toca el borde de la caja de la planta es un entrante. De todos sale una medida
//! **firme**, la mayor entre el mayor rectángulo vacío pegado a cada esquina de la caja y las
//! proyecciones de cada esquina cóncava; y de cada uno, una **envolvente**: su ancho y su fondo
//! totales si toca una esquina de la caja y, si está en medio de un lado, su fondo y el mayor
//! entre su ancho y el ala contigua más ancha. La firme dice que hay; la envolvente, que no
//! hay; entre las dos queda por decidir.

use super::huella::{mayor_hueco, ESQUINAS};
use super::reticula::Reticula;

/// Una medida firme: hacia qué esquina se abre, dónde está y sus dos proyecciones.
pub(super) type Firme = (&'static str, [f64; 2], [f64; 2]);

/// La caja de un grupo de celdas: de qué columna a cuál y de qué fila a cuál.
struct Caja {
    i: [usize; 2],
    j: [usize; 2],
}

impl Reticula {
    fn alto(&self) -> usize {
        self.ys.len() - 1
    }

    pub fn dimension(&self) -> [f64; 2] {
        let de = |lineas: &[f64]| lineas[lineas.len() - 1] - lineas[0];
        [de(&self.xs), de(&self.ys)]
    }

    /// Lo que estorba a un rectángulo vacío desde una esquina de la caja: la distancia a cada
    /// celda de piso, en X y en Y.
    fn estorbos(&self, esquina: [f64; 2]) -> Vec<[f64; 2]> {
        let cerca = |a: f64, b: f64, c: f64| (a - c).abs().min((b - c).abs());
        let de_piso = self.piso.iter().enumerate().filter(|(_, es)| **es);
        de_piso
            .map(|(celda, _)| {
                let (i, j) = (celda % self.ancho(), celda / self.ancho());
                [
                    cerca(self.xs[i], self.xs[i + 1], esquina[0]),
                    cerca(self.ys[j], self.ys[j + 1], esquina[1]),
                ]
            })
            .collect()
    }

    /// Las medidas firmes de la planta, en los ejes de la retícula: primero la del mayor
    /// rectángulo vacío de cada esquina de la caja y luego la de cada esquina cóncava.
    pub fn firmes(&self) -> Vec<Firme> {
        let dimension = self.dimension();
        let de_la_caja = ESQUINAS.iter().map(|(nombre, en_x, en_y)| {
            let esquina = [
                self.xs[*en_x * (self.xs.len() - 1)],
                self.ys[*en_y * (self.ys.len() - 1)],
            ];
            let hueco = mayor_hueco(&self.estorbos(esquina), dimension);
            (*nombre, esquina, hueco)
        });
        let concavas = self
            .concavas()
            .into_iter()
            .map(|(en, [sx, sy], proyecciones)| {
                let hacia = |(_, en_x, en_y): &&(&str, usize, usize)| {
                    (*en_x == 1) == (sx > 0) && (*en_y == 1) == (sy > 0)
                };
                let nombre = ESQUINAS.iter().find(hacia).map_or(ESQUINAS[0].0, |e| e.0);
                (nombre, en, proyecciones)
            });
        de_la_caja.chain(concavas).collect()
    }

    fn caja_de(&self, celdas: &[usize]) -> Caja {
        let mut caja = Caja {
            i: [usize::MAX, 0],
            j: [usize::MAX, 0],
        };
        for celda in celdas {
            let (i, j) = (celda % self.ancho(), celda / self.ancho());
            caja.i = [caja.i[0].min(i), caja.i[1].max(i)];
            caja.j = [caja.j[0].min(j), caja.j[1].max(j)];
        }
        caja
    }

    /// El ala más ancha junto a un entrante de un lado: el piso seguido a cada lado de él, en
    /// la fila o la columna del borde.
    fn ala(&self, caja: &Caja, a_lo_largo_de_x: bool, borde: usize) -> f64 {
        let (desde, hasta) = if a_lo_largo_de_x {
            (caja.i[0], caja.i[1])
        } else {
            (caja.j[0], caja.j[1])
        };
        let lados = [(desde as isize - 1, -1), (hasta as isize + 1, 1)];
        let de_un_lado = |(k, paso): (isize, isize)| {
            if a_lo_largo_de_x {
                self.tramo((k, borde as isize), (paso, 0))
            } else {
                self.tramo((borde as isize, k), (0, paso))
            }
        };
        lados.into_iter().map(de_un_lado).fold(0.0, f64::max)
    }

    /// La envolvente de un entrante, X e Y en m, y dónde está. `None` si el vacío cruza la
    /// planta de lado a lado: eso separa dos losas, no es un entrante.
    fn envolvente_de(&self, celdas: &[usize]) -> Option<([f64; 2], String)> {
        let caja = self.caja_de(celdas);
        let (ultima_i, ultima_j) = (self.ancho() - 1, self.alto() - 1);
        let toca = [
            caja.i[0] == 0,
            caja.i[1] == ultima_i,
            caja.j[0] == 0,
            caja.j[1] == ultima_j,
        ];
        if (toca[0] && toca[1]) || (toca[2] && toca[3]) {
            return None;
        }
        let (x, y) = (
            [self.xs[caja.i[0]], self.xs[caja.i[1] + 1]],
            [self.ys[caja.j[0]], self.ys[caja.j[1] + 1]],
        );
        let (ancho, fondo) = (x[1] - x[0], y[1] - y[0]);
        let tiene = |i: usize, j: usize| celdas.contains(&(j * self.ancho() + i));
        for (nombre, en_x, en_y) in ESQUINAS {
            if tiene(en_x * ultima_i, en_y * ultima_j) {
                return Some(([ancho, fondo], format!("en la esquina de {nombre}")));
            }
        }
        // En medio de un lado: su fondo, y el mayor entre su ancho y el ala más ancha.
        let lados = [
            (toca[2], true, 0, "y mínima"),
            (toca[3], true, ultima_j, "y máxima"),
            (toca[0], false, 0, "x mínima"),
            (toca[1], false, ultima_i, "x máxima"),
        ];
        let mut peor: Option<([f64; 2], String)> = None;
        for (_, a_lo_largo_de_x, borde, lado) in lados.into_iter().filter(|l| l.0) {
            let ala = self.ala(&caja, a_lo_largo_de_x, borde);
            let (medida, donde) = if a_lo_largo_de_x {
                (
                    [ancho.max(ala), fondo],
                    format!(
                        "en el lado de {lado}, de x = {:.2} a x = {:.2} m",
                        x[0], x[1]
                    ),
                )
            } else {
                (
                    [ancho, fondo.max(ala)],
                    format!(
                        "en el lado de {lado}, de y = {:.2} a y = {:.2} m",
                        y[0], y[1]
                    ),
                )
            };
            let parte = |m: &[f64; 2]| self.menor_parte(*m);
            if peor.as_ref().is_none_or(|(p, _)| parte(&medida) > parte(p)) {
                peor = Some((medida, donde));
            }
        }
        peor
    }

    /// La menor de las dos partes de una medida, X / Dx e Y / Dy.
    pub fn menor_parte(&self, medida: [f64; 2]) -> f64 {
        let [dx, dy] = self.dimension();
        (medida[0] / dx).min(medida[1] / dy)
    }

    /// La envolvente del entrante que más entra; `None` si la planta no tiene ninguno.
    pub fn envolvente(&self) -> Option<([f64; 2], String)> {
        let mut peor: Option<([f64; 2], String)> = None;
        for (_, _, celdas) in self.grupos_vacios() {
            let Some(suya) = self.envolvente_de(&celdas) else {
                continue;
            };
            let entra_mas = peor
                .as_ref()
                .is_none_or(|(p, _)| self.menor_parte(suya.0) > self.menor_parte(*p));
            if entra_mas {
                peor = Some(suya);
            }
        }
        peor
    }
}
