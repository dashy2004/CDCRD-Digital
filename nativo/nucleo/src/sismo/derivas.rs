//! Deriva de diseño de cada tramo de columna: δ = Cd·δe/Ie (2.10.8.1.17, ecuación 32), sobre la
//! altura del tramo.
//!
//! - δe se combina **modo a modo**: en cada modo, lo que se mueve el nudo de arriba menos lo
//!   que se mueve el de abajo, y después CQC o SRSS (2.10.8.2.1.5). Restar dos máximos ya
//!   combinados no es la deriva; se informa al lado, como contraste.
//! - La torsión accidental se suma en valor absoluto, una sola vez, por dos caminos que estiman
//!   lo mismo, y manda el mayor:
//!   1. *trasladada*: la deriva del caso estático de torsión, llevada al 5 %, por la proporción
//!      entre el desplazamiento espectral y el estático del nudo de arriba del tramo;
//!   2. *del caso espectral*: si el caso de ETABS lleva su propia excentricidad, lo que sus
//!      desplazamientos pasan del CQC sin torsión en ese mismo nudo, llevado al 5 %.
//! - Con irregularidad H-1, la parte de la torsión se multiplica por Ax (2.10.8.2.1.10).
//!
//! El tramo que arranca en la base se mide desde el terreno: si el pie tiene resortes, su giro
//! y su corrimiento quedan dentro.

use serde::Serialize;

use super::columnas::Tramo;
use super::espectral::Espectral;
use super::planta::Geometria;
use super::torsion::{Torsion, EXCENTRICIDAD};
use super::Direccion;

/// La deriva de un tramo. Las derivas son fracciones de la altura; lo demás, en mm.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilaDeDeriva {
    /// Entre qué pisos va la columna: «N2 a cubierta».
    pub piso: String,
    pub x: f64,
    pub y: f64,
    pub z_abajo_m: f64,
    pub z_arriba_m: f64,
    pub altura_m: f64,
    pub termina_en: String,
    /// δe: desplazamiento relativo elástico, combinado modo a modo, en mm.
    pub elastica_mm: f64,
    /// Deriva de diseño sin torsión accidental.
    pub sin_torsion: f64,
    /// Lo que daría restar los máximos combinados de arriba y de abajo: no es la deriva.
    pub restando_maximos: f64,
    /// Parte elástica de la torsión accidental por cada camino, en mm.
    pub torsion_trasladada_mm: Option<f64>,
    pub torsion_del_caso_espectral_mm: Option<f64>,
    /// Deriva de diseño con la torsión accidental, antes de Ax.
    pub con_torsion: Option<f64>,
    /// Con la parte de la torsión multiplicada por Ax. Es la que se compara con el límite.
    pub con_ax: Option<f64>,
    pub porcentaje_del_limite: Option<f64>,
    /// Con torsión y con Ax, pero con el caso de torsión tal como está en el modelo, sin
    /// llevarlo al 5 % de la dimensión perpendicular: para ver cuánto pesa esa corrección.
    pub con_la_torsion_del_modelo: Option<[f64; 2]>,
    /// Con los casos estáticos del modelo, como contraste: sin torsión, con ella y con Ax.
    pub estatica: Option<[f64; 3]>,
    /// Los otros finales posibles del mismo tramo: dónde acaba, su altura y su deriva.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub otros_finales: Vec<(String, f64, f64)>,
    /// Lo que hace falta para escribir el ejemplo: desplazamientos del nudo de arriba, en mm.
    #[serde(skip)]
    pub(super) de_arriba: DeArriba,
}

/// Lo que se mueve el nudo de arriba del tramo, en mm.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct DeArriba {
    pub espectral: f64,
    pub estatico: Option<f64>,
    /// Desplazamiento relativo del caso de torsión en el tramo, ya con su factor.
    pub de_torsion: Option<f64>,
    /// El del caso espectral de ETABS y el del CQC con las amplitudes del modelo.
    pub del_caso: Option<(f64, f64)>,
}

impl FilaDeDeriva {
    /// La deriva más completa que se pudo calcular.
    pub(super) fn la_que_rige(&self) -> f64 {
        self.con_ax.or(self.con_torsion).unwrap_or(self.sin_torsion)
    }
}

/// Con qué se calcula la deriva de una dirección.
pub(super) struct Datos<'a> {
    pub geo: &'a Geometria<'a>,
    pub espectral: &'a Espectral,
    pub torsion: Option<&'a Torsion>,
    pub d: Direccion,
    pub cd_sobre_ie: f64,
    /// `None` si no se pudo calcular el giro: sin él no se sabe si hay que amplificar.
    pub ax: Option<f64>,
    /// El Ax que saldría con el caso de torsión del modelo sin llevarlo al 5 %.
    pub ax_con_la_torsion_del_modelo: Option<f64>,
    pub limite: f64,
}

const A_MM: f64 = 1000.0;

impl Datos<'_> {
    /// La deriva de un tramo; `None` si falta el desplazamiento modal de alguno de sus nudos.
    pub fn de_tramo(&self, t: &Tramo) -> Option<FilaDeDeriva> {
        let (i, m) = (self.d.indice(), &self.geo.g.movimientos);
        let modal = |nudo: &str| m.modal(&self.espectral.caso_modal, nudo);
        let arriba = modal(&t.arriba)?;
        let abajo = match &t.abajo {
            Some(nudo) => Some(modal(nudo)?),
            None => None,
        };
        let de_abajo = |k: usize| abajo.map_or(0.0, |u| u[k][i]);
        let h = t.altura();
        let elastica = self
            .espectral
            .combinar(|k| arriba[k][i] - de_abajo(k), true);
        let u_arriba = self.espectral.combinar(|k| arriba[k][i], true);
        let u_abajo = self.espectral.combinar(de_abajo, true);
        let sin_torsion = self.cd_sobre_ie * elastica / h;
        // Casos estáticos: el de la dirección y el de torsión, con su factor.
        let estatico = self.torsion.and_then(|tor| {
            let de = |caso: &str, nudo: &str| Some(m.de(caso, nudo)?[i]);
            let relativo = |caso: &str| {
                let abajo = match &t.abajo {
                    Some(nudo) => de(caso, nudo)?,
                    None => 0.0,
                };
                Some((de(caso, &t.arriba)? - abajo).abs())
            };
            let factor = tor.factor_del_conjunto[i];
            Some((
                de(&tor.estaticos[i], &t.arriba)?.abs(),
                relativo(&tor.estaticos[i])?,
                factor * relativo(&tor.caso)?,
            ))
        });
        let trasladada = estatico
            .filter(|(de_arriba, _, _)| *de_arriba > 0.0)
            .map(|(de_arriba, _, de_torsion)| de_torsion * u_arriba / de_arriba);
        let del_caso = self.del_caso_espectral(&t.arriba, arriba);
        let propia = del_caso.map(|(del_libro, sin_ella)| {
            let exceso = (del_libro / sin_ella - 1.0).max(0.0);
            elastica * exceso * EXCENTRICIDAD / self.espectral.excentricidad_del_caso
        });
        let torsion = match (trasladada, propia) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let con_torsion = torsion.map(|x| sin_torsion + self.cd_sobre_ie * x / h);
        let con_ax = match (con_torsion, self.ax) {
            (Some(con), Some(ax)) => Some(sin_torsion + ax * (con - sin_torsion)),
            _ => None,
        };
        let factor = self.torsion.map_or(1.0, |tor| tor.factor_del_conjunto[i]);
        let del_modelo = match (trasladada, self.ax_con_la_torsion_del_modelo) {
            (Some(con_factor), Some(ax)) if factor > 0.0 => {
                let torsion = (con_factor / factor).max(propia.unwrap_or(0.0));
                let con = self.cd_sobre_ie * torsion / h;
                Some([sin_torsion + con, sin_torsion + ax * con])
            }
            _ => None,
        };
        let estatica = estatico.map(|(_, relativo, de_torsion)| {
            let de = |x: f64| self.cd_sobre_ie * x / h;
            let ax = self.ax.unwrap_or(1.0);
            [
                de(relativo),
                de(relativo + de_torsion),
                de(relativo + ax * de_torsion),
            ]
        });
        Some(FilaDeDeriva {
            piso: t.piso.clone(),
            x: t.x,
            y: t.y,
            z_abajo_m: t.z_abajo,
            z_arriba_m: t.z_arriba,
            altura_m: h,
            termina_en: t.termina_en.clone(),
            elastica_mm: elastica * A_MM,
            sin_torsion,
            restando_maximos: self.cd_sobre_ie * (u_arriba - u_abajo).abs() / h,
            torsion_trasladada_mm: trasladada.map(|x| x * A_MM),
            torsion_del_caso_espectral_mm: propia.map(|x| x * A_MM),
            con_torsion,
            con_ax,
            porcentaje_del_limite: con_ax.map(|x| 100.0 * x / self.limite),
            con_la_torsion_del_modelo: del_modelo,
            estatica,
            otros_finales: Vec::new(),
            de_arriba: DeArriba {
                espectral: u_arriba * A_MM,
                estatico: estatico.map(|x| x.0 * A_MM),
                de_torsion: estatico.map(|x| x.2 * A_MM),
                del_caso: del_caso.map(|(a, b)| (a * A_MM, b * A_MM)),
            },
        })
    }

    /// El desplazamiento del nudo en el caso espectral de ETABS y el del CQC sin torsión con
    /// las amplitudes del modelo; `None` si el caso no lleva excentricidad o falta el dato.
    fn del_caso_espectral(&self, nudo: &str, formas: &[[f64; 2]]) -> Option<(f64, f64)> {
        if self.espectral.excentricidad_del_caso <= 0.0 {
            return None;
        }
        let i = self.d.indice();
        let del_libro = self.geo.g.movimientos.de(&self.espectral.caso, nudo)?[i].abs();
        let sin_ella = self.espectral.combinar(|k| formas[k][i], false);
        (sin_ella > 0.0).then_some((del_libro, sin_ella))
    }
}
