//! Deriva de diseño de cada tramo de columna: δ = Cd·δe/Ie (2.10.8.1.17, ecuación 32), sobre la
//! altura del tramo.
//!
//! - δe se combina **modo a modo**: en cada modo, lo que se mueve el nudo de arriba menos lo
//!   que se mueve el de abajo, y después CQC o SRSS (2.10.8.2.1.5). Restar dos máximos ya
//!   combinados no es la deriva; se informa al lado, como contraste.
//! - La torsión accidental se suma en valor absoluto, una sola vez, por dos caminos que estiman
//!   lo mismo, y manda el mayor:
//!   1. *trasladada*: la deriva del caso estático de torsión, llevada al 5 %, por la proporción
//!      entre el cortante de piso del caso espectral y el del estático, que es la fuerza de
//!      piso combinada de 2.10.8.2.1.9; al lado va la de la proporción de desplazamientos del
//!      nudo de arriba, que es la que se usa si el libro no trae esos cortantes;
//!   2. *del caso espectral*: si el caso de ETABS lleva su propia excentricidad, lo que sus
//!      desplazamientos pasan del CQC sin torsión en ese mismo nudo, llevado al 5 %.
//! - Con irregularidad H-1, la parte de la torsión se multiplica por Ax (2.10.8.2.1.10).
//!
//! Con S1 ≥ 0.6 g, δe lleva el factor de escala de las derivas de 2.10.8.2.1.7.
//!
//! El tramo que arranca en la base se mide desde el terreno: si el pie tiene resortes, su giro
//! y su corrimiento quedan dentro.

use std::collections::HashSet;

use serde::Serialize;

use super::columnas::Tramo;
use super::espectral::Espectral;
use super::peso::normal;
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
    /// Dónde se mide: en una columna o en un nudo del borde de la losa sin columna.
    pub donde: &'static str,
    /// δe: desplazamiento relativo elástico, combinado modo a modo, en mm, sin escalar.
    pub elastica_mm: f64,
    /// Factor de escala de las derivas de 2.10.8.2.1.7, que multiplica a δe: 1 si S1 < 0.6 g.
    pub factor_de_escala: f64,
    /// Deriva de diseño sin torsión accidental.
    pub sin_torsion: f64,
    /// Lo que daría restar los máximos combinados de arriba y de abajo: no es la deriva.
    pub restando_maximos: f64,
    /// Parte elástica de la torsión accidental por cada camino, en mm. La trasladada es la de
    /// la proporción de fuerzas de piso (2.10.8.2.1.9) y, si el libro no trae los cortantes de
    /// piso del caso espectral, la de desplazamientos.
    pub torsion_trasladada_mm: Option<f64>,
    pub torsion_por_fuerzas_mm: Option<f64>,
    pub torsion_por_desplazamientos_mm: Option<f64>,
    pub torsion_del_caso_espectral_mm: Option<f64>,
    /// Deriva de diseño con la torsión accidental, antes de Ax.
    pub con_torsion: Option<f64>,
    /// Con la parte de la torsión multiplicada por Ax. Es la que se compara con el límite.
    pub con_ax: Option<f64>,
    /// La misma, llevando la torsión al espectro por la proporción de desplazamientos.
    pub con_ax_por_desplazamientos: Option<f64>,
    /// La misma, con la torsión llevada al espectro solo por la proporción de fuerzas de piso.
    pub con_ax_por_fuerzas: Option<f64>,
    /// Cuál de los caminos de la torsión accidental rige en este tramo.
    pub camino_de_la_torsion: &'static str,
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
    /// Si la torsión se llevó por fuerzas: los cortantes de piso del caso espectral y del
    /// estático, en tonf, y lo que va del desplazamiento del modelo al de diseño.
    pub por_fuerzas: Option<([f64; 2], f64)>,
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
    /// Factor de escala de las derivas de 2.10.8.2.1.7: 1 si S1 < 0.6 g.
    pub factor_de_escala: f64,
    /// Los nudos que el diafragma marca como de movimiento local en esta dirección.
    pub locales: &'a HashSet<String>,
    /// Los pisos del modelo, de arriba abajo, como en «Story Definitions».
    pub pisos: &'a [(String, f64)],
}

const A_MM: f64 = 1000.0;
const DEL_CASO_ESPECTRAL: &str = "la excentricidad que el caso espectral del modelo ya lleva";
const POR_FUERZAS: &str = "el caso de torsión, por la proporción de fuerzas de piso (2.10.8.2.1.9)";
const POR_DESPLAZAMIENTOS: &str = "el caso de torsión, por la proporción de desplazamientos: \
                                   «Story Forces» no trae el cortante del caso espectral";

/// Lo que vale una magnitud al pie del tramo: en su nudo o, si no hay nudo en la vertical,
/// interpolada entre dos nudos de la losa de abajo. Desde el terreno vale cero.
fn al_pie(t: &Tramo, de: impl Fn(&str) -> Option<f64>) -> Option<f64> {
    match (&t.abajo, &t.interpolado) {
        (None, _) => Some(0.0),
        (Some(nudo), None) => de(nudo),
        (Some(nudo), Some((otro, peso))) => {
            let (a, b) = (de(nudo)?, de(otro)?);
            Some(a + peso * (b - a))
        }
    }
}

impl Datos<'_> {
    /// Cortante de piso del caso espectral entre el del estático: la proporción de fuerzas de
    /// 2.10.8.2.1.9. Se toma en el entrepiso en que arranca el tramo, el que sigue al piso de
    /// su nudo de abajo; si «Story Forces» no lo trae, en el del nudo de arriba.
    fn proporcion_de_fuerzas(&self, t: &Tramo, tor: &Torsion) -> Option<[f64; 2]> {
        let del_arranque = match &t.abajo {
            Some(nudo) => {
                let de_abajo = normal(&self.geo.punto(nudo)?.piso);
                let k = self.pisos.iter().position(|(p, _)| normal(p) == de_abajo);
                k.and_then(|k| k.checked_sub(1))
                    .and_then(|k| self.pisos.get(k))
            }
            None => self.pisos.last(),
        };
        let de_arriba = &self.geo.punto(&t.arriba)?.piso;
        let candidatos = [del_arranque.map(|(p, _)| p), Some(de_arriba)];
        candidatos
            .into_iter()
            .flatten()
            .find_map(|piso| self.proporcion_en(piso, tor))
    }

    /// Los dos cortantes del piso, el del caso espectral y el del estático, en tonf.
    fn proporcion_en(&self, piso: &str, tor: &Torsion) -> Option<[f64; 2]> {
        let i = self.d.indice();
        let de = |caso: &str| {
            let suya =
                |f: &&crate::etabs::FuerzaDePiso| f.caso == caso && normal(&f.piso) == normal(piso);
            let fila = self.geo.g.fuerzas_de_piso.iter().find(suya)?;
            Some([fila.vx, fila.vy][i].abs())
        };
        let (espectral, estatico) = (de(&self.espectral.caso)?, de(&tor.estaticos[i])?);
        (estatico > 0.0 && espectral > 0.0).then_some([espectral, estatico])
    }

    /// La deriva de un tramo; `None` si falta el desplazamiento modal de alguno de sus nudos.
    pub fn de_tramo(&self, t: &Tramo) -> Option<FilaDeDeriva> {
        let (i, m) = (self.d.indice(), &self.geo.g.movimientos);
        let f = self.factor_de_escala;
        let modal = |nudo: &str| m.modal(&self.espectral.caso_modal, nudo);
        let arriba = modal(&t.arriba)?;
        let abajo: Vec<f64> = (0..arriba.len())
            .map(|k| al_pie(t, |nudo| modal(nudo).and_then(|u| u.get(k)).map(|u| u[i])))
            .collect::<Option<_>>()?;
        let h = t.altura();
        let elastica = self.espectral.combinar(|k| arriba[k][i] - abajo[k], true);
        let u_arriba = f * self.espectral.combinar(|k| arriba[k][i], true);
        let u_abajo = f * self.espectral.combinar(|k| abajo[k], true);
        let sin_torsion = self.cd_sobre_ie * f * elastica / h;
        // Casos estáticos: el de la dirección y el de torsión, con su factor.
        let estatico = self.torsion.and_then(|tor| {
            let de = |caso: &str, nudo: &str| Some(m.de(caso, nudo)?[i]);
            let relativo = |caso: &str| {
                let pie = al_pie(t, |nudo| de(caso, nudo))?;
                Some((de(caso, &t.arriba)? - pie).abs())
            };
            // La torsión de todos los casos, cada uno con su factor y todos con su signo.
            let de_torsion = |nudo: &str| {
                let mut suma = tor.factor_del_conjunto[i] * de(&tor.caso, nudo)?;
                for otro in &tor.otros {
                    suma += otro.sentido * otro.factor[i] * de(&otro.caso, nudo)?;
                }
                Some(suma)
            };
            let pie_de_torsion = al_pie(t, de_torsion)?;
            Some((
                de(&tor.estaticos[i], &t.arriba)?.abs(),
                relativo(&tor.estaticos[i])?,
                (de_torsion(&t.arriba)? - pie_de_torsion).abs(),
            ))
        });
        // La torsión estática se lleva al espectro por la proporción de fuerzas de piso
        // (2.10.8.2.1.9); al lado, por la de desplazamientos del nudo de arriba.
        let por_desplazamientos = estatico
            .filter(|(de_arriba, _, _)| *de_arriba > 0.0)
            .map(|(de_arriba, _, de_torsion)| de_torsion * u_arriba / de_arriba);
        let del_modelo_a_diseno = {
            let del_modelo = self.espectral.combinar(|k| arriba[k][i], false);
            (del_modelo > 0.0).then_some(u_arriba / del_modelo)
        };
        let cortantes = self
            .torsion
            .and_then(|tor| self.proporcion_de_fuerzas(t, tor));
        let por_fuerzas = cortantes.and_then(|[espectral, del_estatico]| {
            Some(estatico?.2 * espectral / del_estatico * del_modelo_a_diseno?)
        });
        let trasladada = por_fuerzas.or(por_desplazamientos);
        let del_caso = self.del_caso_espectral(&t.arriba, arriba);
        let propia = del_caso.map(|(del_libro, sin_ella)| {
            let exceso = (del_libro / sin_ella - 1.0).max(0.0);
            f * elastica * exceso * EXCENTRICIDAD / self.espectral.excentricidad_del_caso
        });
        let mayor_con = |trasladada: Option<f64>| match (trasladada, propia) {
            (Some(a), Some(b)) => Some(a.max(b)),
            (a, b) => a.or(b),
        };
        let con = |torsion: Option<f64>, ax: Option<f64>| {
            Some(sin_torsion + ax? * self.cd_sobre_ie * torsion? / h)
        };
        let con_torsion = con(mayor_con(trasladada), Some(1.0));
        let con_ax = con(mayor_con(trasladada), self.ax);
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
            donde: t.donde(),
            elastica_mm: elastica * A_MM,
            factor_de_escala: f,
            sin_torsion,
            restando_maximos: self.cd_sobre_ie * (u_arriba - u_abajo).abs() / h,
            torsion_trasladada_mm: trasladada.map(|x| x * A_MM),
            torsion_por_fuerzas_mm: por_fuerzas.map(|x| x * A_MM),
            torsion_por_desplazamientos_mm: por_desplazamientos.map(|x| x * A_MM),
            torsion_del_caso_espectral_mm: propia.map(|x| x * A_MM),
            con_torsion,
            con_ax,
            con_ax_por_desplazamientos: con(mayor_con(por_desplazamientos), self.ax),
            con_ax_por_fuerzas: con(por_fuerzas, self.ax),
            camino_de_la_torsion: match (trasladada, propia) {
                (Some(a), Some(b)) if b > a => DEL_CASO_ESPECTRAL,
                (None, Some(_)) => DEL_CASO_ESPECTRAL,
                (Some(_), _) if por_fuerzas.is_some() => POR_FUERZAS,
                (Some(_), _) => POR_DESPLAZAMIENTOS,
                (None, None) => "ninguno: falta el caso de torsión",
            },
            porcentaje_del_limite: con_ax.map(|x| 100.0 * x / self.limite),
            con_la_torsion_del_modelo: del_modelo,
            estatica,
            otros_finales: Vec::new(),
            de_arriba: DeArriba {
                espectral: u_arriba * A_MM,
                estatico: estatico.map(|x| x.0 * A_MM),
                de_torsion: estatico.map(|x| x.2 * A_MM),
                del_caso: del_caso.map(|(a, b)| (a * A_MM, b * A_MM)),
                por_fuerzas: por_fuerzas.and(cortantes).zip(del_modelo_a_diseno),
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
