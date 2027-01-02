//! La huella de la losa de un nivel: sus esquinas reentrantes (H-2, Figura 11) y sus aberturas
//! (H-3, Figura 12).
//!
//! Con los paños de «Floor Object Connectivity» la planta se lleva a una retícula con las
//! coordenadas de sus nudos: una celda es piso si su centro cae dentro de un paño. Vale para
//! plantas de lados paralelos a los ejes; un paño de lados inclinados se aproxima por celdas.
//! Sin paños solo quedan los nudos del nivel: el entrante se mide como el mayor rectángulo sin
//! nudos pegado a una esquina de la planta, y las aberturas no se pueden medir.

use serde::Serialize;

use super::planta::Planta;
use crate::etabs::Sismica;

/// Distancia, en m, con que dos coordenadas son la misma línea de la retícula.
const MISMA_LINEA: f64 = 0.01;
const ESQUINAS: [(&str, usize, usize); 4] = [
    ("x mínima, y mínima", 0, 0),
    ("x máxima, y mínima", 1, 0),
    ("x mínima, y máxima", 0, 1),
    ("x máxima, y máxima", 1, 1),
];

/// La esquina de la planta que más entra.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entrante {
    pub esquina: &'static str,
    /// Proyecciones más allá de la esquina reentrante, Xp e Yp, en m.
    pub proyeccion_x_m: f64,
    pub proyeccion_y_m: f64,
    /// Dimensiones de la planta, Dx y Dy, en m.
    pub dimension_x_m: f64,
    pub dimension_y_m: f64,
    /// Xp / Dx e Yp / Dy.
    pub parte_x: f64,
    pub parte_y: f64,
}

impl Entrante {
    /// La menor de las dos partes: hay esquina reentrante si las dos pasan del límite.
    pub(super) fn menor_parte(&self) -> f64 {
        self.parte_x.min(self.parte_y)
    }
}

/// Las aberturas de la losa de un nivel.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Aberturas {
    pub cuantas: usize,
    /// Área circunscrita por el perímetro del diafragma: piso más aberturas, en m².
    pub area_bruta_m2: f64,
    pub mayor_m2: f64,
    pub suma_m2: f64,
}

/// La retícula de una planta con paños: líneas en X y en Y y qué celdas son piso.
struct Reticula {
    xs: Vec<f64>,
    ys: Vec<f64>,
    piso: Vec<bool>,
}

fn lineas(mut valores: Vec<f64>) -> Vec<f64> {
    valores.sort_by(f64::total_cmp);
    valores.dedup_by(|b, a| (*b - *a).abs() <= MISMA_LINEA);
    valores
}

fn contiene(contorno: &[[f64; 2]], p: [f64; 2]) -> bool {
    let mut dentro = false;
    for (i, a) in contorno.iter().enumerate() {
        let b = contorno[(i + 1) % contorno.len()];
        if (a[1] > p[1]) != (b[1] > p[1])
            && p[0] < a[0] + (p[1] - a[1]) / (b[1] - a[1]) * (b[0] - a[0])
        {
            dentro = !dentro;
        }
    }
    dentro
}

impl Reticula {
    fn de(planta: &Planta, g: &Sismica) -> Option<Self> {
        if planta.panos.is_empty() {
            return None;
        }
        let puntos = planta.de_la_planta.iter().filter_map(|n| g.puntos.get(n));
        let (xs, ys): (Vec<f64>, Vec<f64>) = puntos.map(|p| (p.x, p.y)).unzip();
        let (xs, ys) = (lineas(xs), lineas(ys));
        if xs.len() < 2 || ys.len() < 2 {
            return None;
        }
        let mut piso = Vec::with_capacity((xs.len() - 1) * (ys.len() - 1));
        for j in 0..ys.len() - 1 {
            for i in 0..xs.len() - 1 {
                let centro = [(xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0];
                piso.push(planta.panos.iter().any(|c| contiene(c, centro)));
            }
        }
        Some(Self { xs, ys, piso })
    }

    fn ancho(&self) -> usize {
        self.xs.len() - 1
    }

    fn area(&self, celda: usize) -> f64 {
        let (i, j) = (celda % self.ancho(), celda / self.ancho());
        (self.xs[i + 1] - self.xs[i]) * (self.ys[j + 1] - self.ys[j])
    }

    /// Las celdas vecinas de una celda, por sus cuatro lados.
    fn vecinas(&self, celda: usize) -> impl Iterator<Item = usize> {
        let (ancho, alto) = (self.ancho(), self.ys.len() - 1);
        let (i, j) = (celda % ancho, celda / ancho);
        let lados = [
            (i > 0).then(|| celda - 1),
            (i + 1 < ancho).then(|| celda + 1),
            (j > 0).then(|| celda - ancho),
            (j + 1 < alto).then(|| celda + ancho),
        ];
        lados.into_iter().flatten()
    }

    fn en_el_borde(&self, celda: usize) -> bool {
        let (ancho, alto) = (self.ancho(), self.ys.len() - 1);
        let (i, j) = (celda % ancho, celda / ancho);
        i == 0 || j == 0 || i + 1 == ancho || j + 1 == alto
    }

    /// Área de cada grupo de celdas vacías unidas entre sí, y si el grupo toca el borde.
    fn vacios(&self) -> Vec<(f64, bool)> {
        let mut visto = self.piso.clone();
        let mut grupos = Vec::new();
        for inicio in 0..visto.len() {
            if visto[inicio] {
                continue;
            }
            visto[inicio] = true;
            let (mut area, mut abierto, mut cola) = (0.0, false, vec![inicio]);
            while let Some(celda) = cola.pop() {
                area += self.area(celda);
                abierto |= self.en_el_borde(celda);
                for vecina in self.vecinas(celda) {
                    if !visto[vecina] {
                        visto[vecina] = true;
                        cola.push(vecina);
                    }
                }
            }
            grupos.push((area, abierto));
        }
        grupos
    }

    /// Lo que estorba a un entrante desde una esquina: la distancia a cada celda de piso.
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
}

/// El mayor rectángulo sin estorbos pegado a la esquina: el que hace mayor la menor de sus dos
/// partes, Xp / Dx e Yp / Dy.
fn mayor_hueco(estorbos: &[[f64; 2]], dimension: [f64; 2]) -> [f64; 2] {
    let mut candidatos: Vec<f64> = estorbos.iter().map(|e| e[0]).collect();
    candidatos.push(dimension[0]);
    let mut mejor = [0.0, 0.0];
    for xp in candidatos.into_iter().filter(|x| *x > MISMA_LINEA) {
        let delante = estorbos.iter().filter(|e| e[0] < xp - MISMA_LINEA);
        let yp = delante.map(|e| e[1]).fold(dimension[1], f64::min);
        let parte = |hueco: [f64; 2]| (hueco[0] / dimension[0]).min(hueco[1] / dimension[1]);
        if parte([xp, yp]) > parte(mejor) {
            mejor = [xp, yp];
        }
    }
    mejor
}

/// La esquina que más entra en la planta; `None` si la planta no tiene área.
pub(super) fn entrante(planta: &Planta, g: &Sismica) -> Option<Entrante> {
    let dimension = [planta.x[1] - planta.x[0], planta.y[1] - planta.y[0]];
    if dimension.iter().any(|d| *d <= MISMA_LINEA) {
        return None;
    }
    let reticula = Reticula::de(planta, g);
    let mut peor: Option<Entrante> = None;
    for (nombre, en_x, en_y) in ESQUINAS {
        let esquina = [planta.x[en_x], planta.y[en_y]];
        let estorbos = match &reticula {
            Some(r) => r.estorbos(esquina),
            None => {
                let puntos = planta.de_la_planta.iter().filter_map(|n| g.puntos.get(n));
                puntos
                    .map(|p| [(p.x - esquina[0]).abs(), (p.y - esquina[1]).abs()])
                    .collect()
            }
        };
        let [xp, yp] = mayor_hueco(&estorbos, dimension);
        let hallado = Entrante {
            esquina: nombre,
            proyeccion_x_m: xp,
            proyeccion_y_m: yp,
            dimension_x_m: dimension[0],
            dimension_y_m: dimension[1],
            parte_x: xp / dimension[0],
            parte_y: yp / dimension[1],
        };
        if peor
            .as_ref()
            .is_none_or(|p| hallado.menor_parte() > p.menor_parte())
        {
            peor = Some(hallado);
        }
    }
    peor
}

/// Las aberturas de la losa; `None` si la planta no trae sus paños.
pub(super) fn aberturas(planta: &Planta, g: &Sismica) -> Option<Aberturas> {
    let reticula = Reticula::de(planta, g)?;
    let de_piso = reticula.piso.iter().enumerate().filter(|(_, es)| **es);
    let area_de_piso: f64 = de_piso.map(|(celda, _)| reticula.area(celda)).sum();
    let cerradas: Vec<f64> = reticula
        .vacios()
        .into_iter()
        .filter(|(_, abierto)| !abierto)
        .map(|(area, _)| area)
        .collect();
    let suma: f64 = cerradas.iter().sum();
    Some(Aberturas {
        cuantas: cerradas.len(),
        area_bruta_m2: area_de_piso + suma,
        mayor_m2: cerradas.iter().copied().fold(0.0, f64::max),
        suma_m2: suma,
    })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_mayor_hueco_de_una_esquina_sale_de_los_estorbos_mas_cercanos() {
        // Planta de 10 × 8. Desde la esquina hay nudos a (4, 0), (4, 3) y (0, 3): el hueco es
        // de 4 × 3, es decir 0.40 de Dx y 0.375 de Dy.
        let estorbos = [[4.0, 0.0], [4.0, 3.0], [0.0, 3.0], [10.0, 8.0]];
        assert_eq!(mayor_hueco(&estorbos, [10.0, 8.0]), [4.0, 3.0]);
        // Con un nudo en la propia esquina no hay hueco.
        let con_esquina = [[0.0, 0.0], [4.0, 3.0]];
        assert_eq!(mayor_hueco(&con_esquina, [10.0, 8.0]), [0.0, 0.0]);
    }

    #[test]
    fn un_punto_esta_dentro_de_un_contorno_solo_si_lo_encierra() {
        let pano = [[0.0, 0.0], [4.0, 0.0], [4.0, 2.0], [0.0, 2.0]];
        assert!(contiene(&pano, [1.0, 1.0]) && !contiene(&pano, [5.0, 1.0]));
    }
}

#[cfg(test)]
mod pruebas_de_aberturas {
    use super::*;
    use crate::etabs::Punto;

    /// Una losa de 40 m × 40 m hecha de ocho paños alrededor de un hueco central.
    fn con_hueco(lineas: [f64; 4]) -> (Planta, Sismica) {
        let mut g = Sismica::default();
        let mut nudos = Vec::new();
        for (i, x) in lineas.iter().enumerate() {
            for (j, y) in lineas.iter().enumerate() {
                let nombre = format!("{i}{j}");
                let punto = Punto {
                    x: *x,
                    y: *y,
                    z: 4.0,
                    piso: "N1".to_owned(),
                };
                g.puntos.insert(nombre.clone(), punto);
                nudos.push(nombre);
            }
        }
        let mut panos = Vec::new();
        for i in 0..3 {
            for j in 0..3 {
                if (i, j) != (1, 1) {
                    let esquina = |a: usize, b: usize| [lineas[a], lineas[b]];
                    panos.push(vec![
                        esquina(i, j),
                        esquina(i + 1, j),
                        esquina(i + 1, j + 1),
                        esquina(i, j + 1),
                    ]);
                }
            }
        }
        let planta = Planta {
            piso: "N1".to_owned(),
            cota_m: 4.0,
            x: [lineas[0], lineas[3]],
            y: [lineas[0], lineas[3]],
            nudos: nudos.len(),
            origen: "de prueba",
            losas_separadas: 1,
            partes: Vec::new(),
            grupos_de_vigas: 1,
            de_la_planta: nudos,
            contorno: Vec::new(),
            panos,
        };
        (planta, g)
    }

    #[test]
    fn un_hueco_grande_se_mide_contra_el_area_bruta() {
        // Hueco de 24 m × 24 m en una losa de 40 m × 40 m: 576 / 1 600 = 0.36.
        let (planta, g) = con_hueco([0.0, 8.0, 32.0, 40.0]);
        let a = aberturas(&planta, &g).unwrap();
        assert_eq!(
            (a.cuantas, a.area_bruta_m2, a.suma_m2, a.mayor_m2),
            (1, 1600.0, 576.0, 576.0)
        );
        // Uno de 10 m × 10 m: 100 / 1 600 = 0.0625. Y la losa no tiene entrantes.
        let (planta, g) = con_hueco([0.0, 15.0, 25.0, 40.0]);
        assert_eq!(aberturas(&planta, &g).unwrap().suma_m2, 100.0);
        assert_eq!(entrante(&planta, &g).unwrap().menor_parte(), 0.0);
    }
}
