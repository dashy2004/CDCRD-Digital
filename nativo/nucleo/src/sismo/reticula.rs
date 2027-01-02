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
    /// Lo que están girados los lados de la planta respecto de X, en radianes. La retícula va
    /// en los ejes de la planta: sus coordenadas son las del modelo giradas eso mismo al revés.
    pub giro: f64,
    /// Rendijas de menos de `RENDIJA` m que se rellenaron.
    pub rendijas: usize,
}

/// Ancho por debajo del cual un corte en la losa es una rendija, y no un entrante, en m.
pub(super) const RENDIJA: f64 = 0.05;

/// Giro por debajo del cual la planta se toma como paralela a los ejes, en radianes.
const SIN_GIRO: f64 = 1e-4;

/// La dirección de los lados de los paños respecto de X, entre −45° y 45°, en radianes: la
/// media de la de cada lado, pesada por su largo y tomada de cuatro en cuatro cuadrantes.
fn giro_de(panos: &[&Vec<[f64; 2]>]) -> f64 {
    let (mut seno, mut coseno) = (0.0, 0.0);
    for pano in panos {
        for (i, a) in pano.iter().enumerate() {
            let b = pano[(i + 1) % pano.len()];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let (largo, cuatro) = (dx.hypot(dy), 4.0 * dy.atan2(dx));
            seno += largo * cuatro.sin();
            coseno += largo * cuatro.cos();
        }
    }
    let giro = seno.atan2(coseno) / 4.0;
    if giro.abs() < SIN_GIRO {
        0.0
    } else {
        giro
    }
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
    /// La retícula del nivel entero.
    pub fn de(planta: &Planta, g: &Sismica) -> Option<Self> {
        let panos: Vec<&Vec<[f64; 2]>> = planta.panos.iter().collect();
        let huecos: Vec<&Vec<[f64; 2]>> = planta.huecos.iter().collect();
        Self::con(&panos, &huecos, &planta.de_la_planta, g)
    }

    /// La retícula de una sola losa del nivel, con su caja y sus ejes: la de los paños cuyos
    /// nudos están en esas partes de la planta.
    pub fn de_losa(planta: &Planta, g: &Sismica, partes: &[usize]) -> Option<Self> {
        let nudos: Vec<String> = partes
            .iter()
            .filter_map(|k| planta.partes.get(*k))
            .flatten()
            .cloned()
            .collect();
        let suyo = |k: &usize| {
            planta
                .nudo_de_pano
                .get(*k)
                .is_some_and(|n| nudos.contains(n))
        };
        let indices = (0..planta.panos.len()).filter(suyo);
        let panos: Vec<&Vec<[f64; 2]>> = indices.map(|k| &planta.panos[k]).collect();
        // Las aberturas dibujadas sobre esta losa: las que empiezan dentro de uno de sus paños.
        let sobre_ella = |h: &&Vec<[f64; 2]>| {
            h.first()
                .is_some_and(|p| panos.iter().any(|c| contiene(c, *p)))
        };
        let huecos: Vec<&Vec<[f64; 2]>> = planta.huecos.iter().filter(sobre_ella).collect();
        Self::con(&panos, &huecos, &nudos, g)
    }

    fn con(
        panos: &[&Vec<[f64; 2]>],
        huecos: &[&Vec<[f64; 2]>],
        nudos: &[String],
        g: &Sismica,
    ) -> Option<Self> {
        if panos.is_empty() {
            return None;
        }
        // Todo se lleva a los ejes de la planta: una planta girada no tiene por eso entrantes.
        let giro = giro_de(panos);
        let (seno, coseno) = giro.sin_cos();
        let a_sus_ejes = |p: [f64; 2]| {
            if giro == 0.0 {
                p
            } else {
                [p[0] * coseno + p[1] * seno, p[1] * coseno - p[0] * seno]
            }
        };
        let girados = |lazos: &[&Vec<[f64; 2]>]| -> Vec<Vec<[f64; 2]>> {
            let de_lazo = |lazo: &&Vec<[f64; 2]>| lazo.iter().map(|p| a_sus_ejes(*p)).collect();
            lazos.iter().map(de_lazo).collect()
        };
        let (panos, huecos) = (girados(panos), girados(huecos));
        let puntos = nudos.iter().filter_map(|n| g.puntos.get(n));
        let de_losa = puntos.map(|p| a_sus_ejes([p.x, p.y]));
        // Las aberturas dibujadas sobre la losa ponen también sus líneas.
        let de_huecos = huecos.iter().flatten().copied();
        let (xs, ys): (Vec<f64>, Vec<f64>) = de_losa.chain(de_huecos).map(|p| (p[0], p[1])).unzip();
        let (xs, ys) = (lineas(xs), lineas(ys));
        if xs.len() < 2 || ys.len() < 2 {
            return None;
        }
        let mut piso = Vec::with_capacity((xs.len() - 1) * (ys.len() - 1));
        for j in 0..ys.len() - 1 {
            for i in 0..xs.len() - 1 {
                let centro = [(xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0];
                let en = |lazos: &[Vec<[f64; 2]>]| lazos.iter().any(|c| contiene(c, centro));
                piso.push(en(&panos) && !en(&huecos));
            }
        }
        Some(Self {
            xs,
            ys,
            piso,
            giro,
            rendijas: 0,
        })
    }

    /// La misma retícula con las aberturas cerradas y las rendijas hechas piso: las primeras son
    /// de H-3 y ninguna corta un ala.
    pub fn rellena(&self) -> Self {
        let mut piso = self.piso.clone();
        let mut rendijas = 0;
        for (_, abierto, celdas) in self.grupos_vacios() {
            // Una rendija que entra desde el borde tampoco corta un ala: mide el ancho de una
            // junta, no el de un entrante.
            let es_rendija = abierto && self.ancho_menor(&celdas) < RENDIJA;
            rendijas += usize::from(es_rendija);
            if !abierto || es_rendija {
                celdas.into_iter().for_each(|c| piso[c] = true);
            }
        }
        Self {
            xs: self.xs.clone(),
            ys: self.ys.clone(),
            piso,
            giro: self.giro,
            rendijas,
        }
    }

    /// La misma retícula con las juntas hechas piso: las celdas vacías de una fila o una columna
    /// de menos de `RENDIJA` que tienen piso a sus dos lados. Con ella se mide el nivel como un
    /// solo cuerpo. Devuelve también cuántas celdas rellenó.
    pub fn sin_juntas(&self) -> (Self, usize) {
        let (ancho, alto) = (self.ancho() as isize, self.ys.len() as isize - 1);
        let mut piso = self.piso.clone();
        let mut rellenas = 0;
        for j in 0..alto {
            for i in 0..ancho {
                if self.es_piso(i, j) {
                    continue;
                }
                let (a, b) = (i as usize, j as usize);
                let fina_en_x = self.xs[a + 1] - self.xs[a] < RENDIJA;
                let fina_en_y = self.ys[b + 1] - self.ys[b] < RENDIJA;
                let entre_piso = (fina_en_x && self.es_piso(i - 1, j) && self.es_piso(i + 1, j))
                    || (fina_en_y && self.es_piso(i, j - 1) && self.es_piso(i, j + 1));
                if entre_piso {
                    piso[(j * ancho + i) as usize] = true;
                    rellenas += 1;
                }
            }
        }
        let sin_ellas = Self {
            xs: self.xs.clone(),
            ys: self.ys.clone(),
            piso,
            giro: self.giro,
            rendijas: 0,
        };
        (sin_ellas, rellenas)
    }

    /// El menor de los dos lados de la caja de un grupo de celdas, en m.
    fn ancho_menor(&self, celdas: &[usize]) -> f64 {
        let lado = |lineas: &[f64], de: &dyn Fn(usize) -> usize| {
            let indices = celdas.iter().map(|c| de(*c));
            let (menor, mayor) = indices.fold((usize::MAX, 0), |m, k| (m.0.min(k), m.1.max(k)));
            lineas[mayor + 1] - lineas[menor]
        };
        let ancho = self.ancho();
        lado(&self.xs, &|c| c % ancho).min(lado(&self.ys, &|c| c / ancho))
    }

    /// Un punto de la retícula en las coordenadas del modelo.
    pub fn en_el_modelo(&self, p: [f64; 2]) -> [f64; 2] {
        let (seno, coseno) = self.giro.sin_cos();
        if self.giro == 0.0 {
            p
        } else {
            [p[0] * coseno - p[1] * seno, p[0] * seno + p[1] * coseno]
        }
    }

    pub fn ancho(&self) -> usize {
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
    pub fn grupos_vacios(&self) -> Vec<(f64, bool, Vec<usize>)> {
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

    pub fn es_piso(&self, i: isize, j: isize) -> bool {
        let (ancho, alto) = (self.ancho() as isize, self.ys.len() as isize - 1);
        let dentro = i >= 0 && j >= 0 && i < ancho && j < alto;
        dentro && self.piso[(j * ancho + i) as usize]
    }

    /// Lo que mide el piso seguido desde una celda, en el sentido del paso.
    pub fn tramo(&self, (mut i, mut j): (isize, isize), (di, dj): (isize, isize)) -> f64 {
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
    /// En cada dirección la proyección es la menor entre lo que mide el piso frente al vacío y
    /// lo que mide el ala que lo bordea: el ala que vuela, no el cuerpo del que sale (Tabla 12
    /// y Figura 11).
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
                let al_otro_lado_x = self.tramo((del_otro_x, del_vacio_y), (-sx, 0));
                let hacia_el_vacio_y = self.tramo((del_otro_x, del_vacio_y), (0, sy));
                let al_otro_lado_y = self.tramo((del_vacio_x, del_otro_y), (0, -sy));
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
