//! La retícula de una planta con paños: las líneas de sus nudos en X y en Y, y qué celdas son
//! piso. Con ella se miden las aberturas (H-3) y las esquinas cóncavas (H-2).

use super::planta::Planta;
use crate::etabs::Sismica;

/// Distancia, en m, con que dos coordenadas son la misma línea de la retícula.
pub(super) const MISMA_LINEA: f64 = 0.01;

/// La retícula de una planta con paños: líneas en X y en Y y qué celdas son piso.
pub(super) struct Reticula {
    pub xs: Vec<f64>,
    pub ys: Vec<f64>,
    pub piso: Vec<bool>,
}

fn lineas(mut valores: Vec<f64>) -> Vec<f64> {
    valores.sort_by(f64::total_cmp);
    valores.dedup_by(|b, a| (*b - *a).abs() <= MISMA_LINEA);
    valores
}

pub(super) fn contiene(contorno: &[[f64; 2]], p: [f64; 2]) -> bool {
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
    pub fn de(planta: &Planta, g: &Sismica) -> Option<Self> {
        if planta.panos.is_empty() {
            return None;
        }
        let puntos = planta.de_la_planta.iter().filter_map(|n| g.puntos.get(n));
        let de_losa = puntos.map(|p| (p.x, p.y));
        // Las aberturas dibujadas sobre la losa ponen también sus líneas.
        let de_huecos = planta.huecos.iter().flatten().map(|p| (p[0], p[1]));
        let (xs, ys): (Vec<f64>, Vec<f64>) = de_losa.chain(de_huecos).unzip();
        let (xs, ys) = (lineas(xs), lineas(ys));
        if xs.len() < 2 || ys.len() < 2 {
            return None;
        }
        let mut piso = Vec::with_capacity((xs.len() - 1) * (ys.len() - 1));
        for j in 0..ys.len() - 1 {
            for i in 0..xs.len() - 1 {
                let centro = [(xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0];
                let en = |lazos: &[Vec<[f64; 2]>]| lazos.iter().any(|c| contiene(c, centro));
                piso.push(en(&planta.panos) && !en(&planta.huecos));
            }
        }
        Some(Self { xs, ys, piso })
    }

    fn ancho(&self) -> usize {
        self.xs.len() - 1
    }

    pub fn area(&self, celda: usize) -> f64 {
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
    pub fn vacios(&self) -> Vec<(f64, bool)> {
        let grupos = self.grupos_vacios().into_iter();
        grupos.map(|(area, abierto, _)| (area, abierto)).collect()
    }

    /// Cada grupo de celdas vacías: su área, si toca el borde y sus celdas.
    fn grupos_vacios(&self) -> Vec<(f64, bool, Vec<usize>)> {
        let mut visto = self.piso.clone();
        let mut grupos = Vec::new();
        for inicio in 0..visto.len() {
            if visto[inicio] {
                continue;
            }
            visto[inicio] = true;
            let (mut area, mut abierto, mut cola) = (0.0, false, vec![inicio]);
            let mut suyas = Vec::new();
            while let Some(celda) = cola.pop() {
                suyas.push(celda);
                area += self.area(celda);
                abierto |= self.en_el_borde(celda);
                for vecina in self.vecinas(celda) {
                    if !visto[vecina] {
                        visto[vecina] = true;
                        cola.push(vecina);
                    }
                }
            }
            grupos.push((area, abierto, suyas));
        }
        grupos
    }

    fn es_piso(&self, i: isize, j: isize) -> bool {
        let (ancho, alto) = (self.ancho() as isize, self.ys.len() as isize - 1);
        let dentro = i >= 0 && j >= 0 && i < ancho && j < alto;
        dentro && self.piso[(j * ancho + i) as usize]
    }

    /// Lo que mide el piso seguido desde una celda, en el sentido del paso.
    fn tramo(&self, (mut i, mut j): (isize, isize), (di, dj): (isize, isize)) -> f64 {
        let mut largo = 0.0;
        while self.es_piso(i, j) {
            let (a, b) = (i as usize, j as usize);
            largo += if di != 0 {
                self.xs[a + 1] - self.xs[a]
            } else {
                self.ys[b + 1] - self.ys[b]
            };
            (i, j) = (i + di, j + dj);
        }
        largo
    }

    /// Las esquinas cóncavas de la planta: dónde están, hacia dónde se abre el vacío y las dos
    /// proyecciones que deja el piso más allá de la esquina, Xp e Yp.
    ///
    /// En cada dirección el piso sigue a los dos lados de la esquina; la proyección es el lado
    /// menor: el ala que vuela, no el cuerpo del que sale (Tabla 12 y Figura 11).
    pub fn concavas(&self) -> Vec<([f64; 2], [isize; 2], [f64; 2])> {
        // Las esquinas de una abertura cerrada no son entrantes: esas las mide H-3.
        let mut cerrada = vec![false; self.piso.len()];
        for (_, abierto, celdas) in self.grupos_vacios() {
            if !abierto {
                celdas.into_iter().for_each(|c| cerrada[c] = true);
            }
        }
        let ancho = self.ancho() as isize;
        let mut halladas = Vec::new();
        for j in 1..self.ys.len() as isize - 1 {
            for i in 1..self.xs.len() as isize - 1 {
                let celdas = [(i - 1, j - 1), (i, j - 1), (i - 1, j), (i, j)];
                let vacias: Vec<&(isize, isize)> =
                    celdas.iter().filter(|c| !self.es_piso(c.0, c.1)).collect();
                let [vacia] = vacias.as_slice() else {
                    continue;
                };
                if cerrada[(vacia.1 * ancho + vacia.0) as usize] {
                    continue;
                }
                let (sx, sy) = (
                    if vacia.0 == i { 1 } else { -1 },
                    if vacia.1 == j { 1 } else { -1 },
                );
                // La celda de cada lado de la esquina, en X y en Y.
                let lado = |s: isize, k: isize| if s > 0 { k } else { k - 1 };
                let (del_vacio_x, del_otro_x) = (lado(sx, i), lado(-sx, i));
                let (del_vacio_y, del_otro_y) = (lado(sy, j), lado(-sy, j));
                let hacia_el_vacio_x = self.tramo((del_vacio_x, del_otro_y), (sx, 0));
                let al_otro_lado_x = [del_vacio_y, del_otro_y]
                    .map(|fila| self.tramo((del_otro_x, fila), (-sx, 0)))
                    .into_iter()
                    .fold(0.0, f64::max);
                let hacia_el_vacio_y = self.tramo((del_otro_x, del_vacio_y), (0, sy));
                let al_otro_lado_y = [del_vacio_x, del_otro_x]
                    .map(|columna| self.tramo((columna, del_otro_y), (0, -sy)))
                    .into_iter()
                    .fold(0.0, f64::max);
                halladas.push((
                    [self.xs[i as usize], self.ys[j as usize]],
                    [sx, sy],
                    [
                        hacia_el_vacio_x.min(al_otro_lado_x),
                        hacia_el_vacio_y.min(al_otro_lado_y),
                    ],
                ));
            }
        }
        halladas
    }
}
