//! La huella de la losa de un nivel: sus esquinas reentrantes (H-2, Figura 11) y sus aberturas
//! (H-3, Figura 12).
//!
//! Con los paños de «Floor Object Connectivity» la planta se lleva a una retícula con las
//! coordenadas de sus nudos: una celda es piso si su centro cae dentro de un paño. Vale para
//! plantas de lados paralelos a los ejes; un paño de lados inclinados se aproxima por celdas.
//! El entrante se mide con dos medidas, la firme y la envolvente (`entrantes`). Sin paños solo quedan los nudos
//! del nivel: el entrante se mide como el mayor rectángulo sin nudos pegado a una esquina de la
//! planta, y las aberturas no se pueden medir.

use serde::Serialize;

use super::entrantes::Firme;
use super::losas_juntas::{hay_junta, losas_que_se_tocan};
use super::planta::Planta;
#[cfg(test)]
use super::reticula::contiene;
use super::reticula::{Reticula, MISMA_LINEA, RENDIJA};
use crate::etabs::Sismica;

pub(super) const ESQUINAS: [(&str, usize, usize); 4] = [
    ("x mínima, y mínima", 0, 0),
    ("x máxima, y mínima", 1, 0),
    ("x mínima, y máxima", 0, 1),
    ("x máxima, y máxima", 1, 1),
];

/// La esquina de la planta que más entra.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Entrante {
    /// Hacia qué esquina de la planta se abre el entrante.
    pub esquina: &'static str,
    /// Dónde está la esquina cóncava, en m; la de la planta si no se midió con los paños.
    pub en_x_m: f64,
    pub en_y_m: f64,
    /// Proyecciones más allá de la esquina reentrante, Xp e Yp, en m.
    pub proyeccion_x_m: f64,
    pub proyeccion_y_m: f64,
    /// Dimensiones de la planta, Dx y Dy, en m.
    pub dimension_x_m: f64,
    pub dimension_y_m: f64,
    /// Xp / Dx e Yp / Dy.
    pub parte_x: f64,
    pub parte_y: f64,
    /// La envolvente del entrante que más entra: su ancho y su fondo totales si toca una esquina
    /// de la planta; si está en medio de un lado, su fondo y el mayor entre su ancho y el ala
    /// contigua más ancha. En m y como parte de la dimensión.
    pub envolvente_x_m: f64,
    pub envolvente_y_m: f64,
    pub envolvente_parte_x: f64,
    pub envolvente_parte_y: f64,
    /// Dónde está ese entrante; vacío si la planta no tiene ninguno.
    pub envolvente_donde: String,
    /// Lo que están girados los lados de la planta respecto de X, en grados: se mide en sus ejes.
    pub giro_grados: f64,
    /// Qué losa del nivel es, por su caja, si el nivel tiene más de una; si no, vacío. Las
    /// dimensiones y las partes son entonces las de esa losa.
    pub losa: String,
    /// Rendijas de menos de 5 cm que se rellenaron antes de medir.
    pub rendijas: usize,
    /// La lectura del nivel entero con las juntas de menos de 5 cm entre losas rellenas, si
    /// losa a losa no hay entrante y con el conjunto sí lo habría o quedaría por decidir.
    pub conjunto: Option<Box<Entrante>>,
}

/// Lo que dicen las dos medidas de un entrante contra el límite.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Salida {
    /// La medida firme pasa en las dos direcciones.
    Hay,
    /// La envolvente no pasa en alguna dirección: ni con la lectura más amplia hay entrante.
    NoHay,
    /// La firme no pasa y la envolvente sí, o losa a losa no hay y con las juntas rellenas sí:
    /// lo decide quien proyecta.
    PorDecidir,
}

impl Entrante {
    /// La menor de las dos partes: hay esquina reentrante si las dos pasan del límite.
    pub(super) fn menor_parte(&self) -> f64 {
        self.parte_x.min(self.parte_y)
    }

    /// La menor de las dos partes de la envolvente.
    pub(super) fn menor_envolvente(&self) -> f64 {
        self.envolvente_parte_x.min(self.envolvente_parte_y)
    }

    pub(super) fn salida(&self, limite: f64) -> Salida {
        if self.menor_parte() > limite {
            Salida::Hay
        } else if self.menor_envolvente() > limite || self.conjunto.is_some() {
            Salida::PorDecidir
        } else {
            Salida::NoHay
        }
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

/// El mayor rectángulo sin estorbos pegado a la esquina: el que hace mayor la menor de sus dos
/// partes, Xp / Dx e Yp / Dy.
pub(super) fn mayor_hueco(estorbos: &[[f64; 2]], dimension: [f64; 2]) -> [f64; 2] {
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

/// El entrante que más entra en la planta, con sus dos medidas; `None` si la planta no tiene
/// área.
///
/// Con los paños se mide sobre la retícula, en los ejes de la planta y con las aberturas
/// cerradas rellenas (`entrantes`). Sin paños solo quedan los nudos: se mide el mayor
/// rectángulo vacío pegado a cada esquina de la caja, y no hay envolvente que dar. `limite` es
/// el de la Tabla 12: con varias losas en el nivel, dice cuál manda.
pub(super) fn entrante(planta: &Planta, g: &Sismica, limite: f64) -> Option<Entrante> {
    if planta.partes.len() < 2 || planta.panos.is_empty() {
        return de_una(planta, g, Reticula::de(planta, g), String::new());
    }
    // Con varias losas separadas, cada una se mide con su caja, sus ejes y sus dimensiones, y
    // manda la peor: primero la que da «hay», luego la que queda por decidir.
    let mut peor: Option<Entrante> = None;
    let losas = losas_que_se_tocan(planta, g);
    for partes in &losas {
        let Some(reticula) = Reticula::de_losa(planta, g, partes) else {
            continue;
        };
        let (a, b) = (
            reticula.en_el_modelo([reticula.xs[0], reticula.ys[0]]),
            reticula.dimension(),
        );
        let losa = format!(
            "la losa que arranca en x = {:.2}, y = {:.2} m, de {:.2} × {:.2} m",
            a[0], a[1], b[0], b[1]
        );
        let Some(suyo) = de_una(planta, g, Some(reticula), losa) else {
            continue;
        };
        let orden = |e: &Entrante| {
            let grado = match e.salida(limite) {
                Salida::Hay => 2,
                Salida::PorDecidir => 1,
                Salida::NoHay => 0,
            };
            (grado, e.menor_parte(), e.menor_envolvente())
        };
        if peor.as_ref().is_none_or(|p| orden(&suyo) > orden(p)) {
            peor = Some(suyo);
        }
    }
    let mut peor = peor?;
    // Losa a losa no hay entrante: si dos losas quedan a menos de 5 cm, se mide también el
    // nivel entero con la junta rellena. Si así sí lo habría, no se calla. La junta se busca
    // con la distancia real entre losas: la retícula junta las líneas a menos de 1 cm y no la ve.
    if peor.salida(limite) == Salida::NoHay && hay_junta(planta, g, &losas, RENDIJA) {
        let conjunto = Reticula::de(planta, g)
            .map(|r| r.sin_juntas().0)
            .and_then(|sin_juntas| de_una(planta, g, Some(sin_juntas), String::new()));
        if let Some(del_nivel) = conjunto.filter(|c| c.salida(limite) != Salida::NoHay) {
            peor.conjunto = Some(Box::new(del_nivel));
        }
    }
    Some(peor)
}

/// El entrante de una retícula, o de los nudos de la planta si no hay retícula.
fn de_una(
    planta: &Planta,
    g: &Sismica,
    reticula: Option<Reticula>,
    losa: String,
) -> Option<Entrante> {
    let reticula = reticula.map(|r| r.rellena());
    let dimension = match &reticula {
        Some(r) => r.dimension(),
        None => [planta.x[1] - planta.x[0], planta.y[1] - planta.y[0]],
    };
    if dimension.iter().any(|d| *d <= MISMA_LINEA) {
        return None;
    }
    let firmes: Vec<Firme> = match &reticula {
        Some(r) => {
            let en_el_modelo = |(nombre, en, medida): Firme| (nombre, r.en_el_modelo(en), medida);
            r.firmes().into_iter().map(en_el_modelo).collect()
        }
        None => ESQUINAS
            .iter()
            .map(|(nombre, en_x, en_y)| {
                let esquina = [planta.x[*en_x], planta.y[*en_y]];
                let puntos = planta.de_la_planta.iter().filter_map(|n| g.puntos.get(n));
                let estorbos: Vec<[f64; 2]> = puntos
                    .map(|p| [(p.x - esquina[0]).abs(), (p.y - esquina[1]).abs()])
                    .collect();
                (*nombre, esquina, mayor_hueco(&estorbos, dimension))
            })
            .collect(),
    };
    let parte = |medida: &[f64; 2]| (medida[0] / dimension[0]).min(medida[1] / dimension[1]);
    // La primera de las que más entran: así una planta sin entrante da su primera esquina.
    let mut firme: Option<Firme> = None;
    for hallada in firmes {
        if firme
            .as_ref()
            .is_none_or(|f| parte(&hallada.2) > parte(&f.2))
        {
            firme = Some(hallada);
        }
    }
    let (esquina, en, [xp, yp]) = firme?;
    let envolvente = reticula.as_ref().and_then(Reticula::envolvente);
    let ([ex, ey], donde) = envolvente.unwrap_or(([0.0, 0.0], String::new()));
    // Sin cero negativo: un ala que no vuela mide 0, no −0.
    let limpio = |x: f64| x + 0.0;
    Some(Entrante {
        esquina,
        en_x_m: limpio(en[0]),
        en_y_m: limpio(en[1]),
        proyeccion_x_m: limpio(xp),
        proyeccion_y_m: limpio(yp),
        dimension_x_m: dimension[0],
        dimension_y_m: dimension[1],
        parte_x: limpio(xp / dimension[0]),
        parte_y: limpio(yp / dimension[1]),
        envolvente_x_m: limpio(ex),
        envolvente_y_m: limpio(ey),
        envolvente_parte_x: limpio(ex / dimension[0]),
        envolvente_parte_y: limpio(ey / dimension[1]),
        envolvente_donde: donde,
        giro_grados: reticula.as_ref().map_or(0.0, |r| r.giro.to_degrees()),
        losa,
        rendijas: reticula.as_ref().map_or(0, |r| r.rendijas),
        conjunto: None,
    })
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
            huecos: Vec::new(),
            panos_sin_seccion: false,
            nudo_de_pano: Vec::new(),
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
        assert_eq!(entrante(&planta, &g, 0.2).unwrap().menor_parte(), 0.0);
    }
}
