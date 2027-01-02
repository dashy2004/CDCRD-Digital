//! Giro de la planta: coeficiente de irregularidad torsional, CIT (2.10.8.1.13, ecuación 30), y
//! factor de amplificación de la torsión accidental, Ax (2.10.8.1.14, ecuación 31).
//!
//! Se mide con el caso estático de la dirección más y menos la torsión accidental, en los dos
//! extremos opuestos de la losa de cada nivel: los dos bordes perpendiculares al eje en que la
//! planta se separa del centro. De cada borde se toman sus dos esquinas.
//!
//! - CIT = Δmáx / Δprom con las **derivas**: Δmáx es la mayor de las cuatro esquinas y Δprom,
//!   su promedio con la menor, que está en el borde opuesto.
//! - Ax = (δmáx / 1.2·δprom)², entre 1 y 3, con los **desplazamientos**.
//!
//! Al lado va la lectura con el promedio de todos los nudos de cada borde, que es la del
//! diafragma rígido que 2.10.8.1.13 permite suponer; para clasificar manda la mayor de las dos.
//! Las tablas «Max Over Avg» de ETABS promedian todos los puntos del diafragma, no los dos
//! extremos: solo valen con diafragma rígido.

use serde::Serialize;

use super::pasos::{cita, Cita, Paso, Registro};
use super::planta::{Geometria, Planta, EN_EL_BORDE};
use super::torsion::Torsion;
use super::Direccion;
use crate::etabs::Movimientos;

pub(super) const CIT: Cita = cita("2.10.8.1.13", "ecuación 30", 77);
pub(super) const AX: Cita = cita("2.10.8.1.14", "ecuación 31", 78);
/// Desde aquí hay irregularidad torsional (Tabla 12) y desde aquí es extrema (Tabla 13).
pub(super) const CIT_IRREGULAR: f64 = 1.20;
pub(super) const CIT_EXTREMO: f64 = 1.40;
const AX_MAXIMO: f64 = 3.0;
const A_MM: f64 = 1000.0;

/// Una esquina de un borde extremo, con lo que se mueve.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Esquina {
    pub x: f64,
    pub y: f64,
    pub deriva_mm: f64,
    pub desplazamiento_mm: f64,
}

/// El giro de un nivel con un signo de la torsión accidental.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilaDeGiro {
    pub nivel: String,
    /// Desde dónde se mide la deriva: el nivel con losa de abajo, o la base.
    pub desde: String,
    pub signo: &'static str,
    /// Por lo que se multiplicó el caso de torsión en este nivel.
    pub factor_de_torsion: f64,
    pub esquinas: Vec<Esquina>,
    pub deriva_maxima_mm: f64,
    pub deriva_promedio_mm: f64,
    pub cit: f64,
    /// Con el promedio de todos los nudos de cada borde.
    pub cit_con_bordes_medios: f64,
    /// Con el caso de torsión tal como está en el modelo, sin llevarlo al 5 %.
    pub cit_con_la_torsion_del_modelo: f64,
    pub desplazamiento_maximo_mm: f64,
    pub desplazamiento_promedio_mm: f64,
    pub ax: f64,
    pub ax_con_la_torsion_del_modelo: f64,
}

/// El giro en una dirección de análisis.
#[derive(Debug, Clone, Serialize)]
pub struct Giro {
    pub direccion: &'static str,
    pub de_donde_sale: &'static str,
    pub filas: Vec<FilaDeGiro>,
    /// El mayor de todos los niveles y signos, con la lectura más desfavorable.
    pub cit: f64,
    pub nivel: String,
    pub clasificacion: &'static str,
    /// Si hay irregularidad H-1 (Tabla 12).
    pub h1: bool,
    pub extrema: bool,
    /// El mayor de la ecuación 31; se aplica solo con H-1.
    pub ax_mayor: f64,
    pub ax_que_se_aplica: f64,
    /// Lo mismo con el caso de torsión tal como está en el modelo, sin llevarlo al 5 % de la
    /// dimensión perpendicular: sirve para ver cuánto pesa esa corrección.
    pub cit_con_la_torsion_del_modelo: f64,
    pub ax_con_la_torsion_del_modelo: f64,
    pub notas: Vec<String>,
    pub pasos: Vec<Paso>,
}

/// Lo que se mueve un nudo en la dirección, con la torsión por `factor` y con su signo.
struct Campo<'a> {
    m: &'a Movimientos,
    estatico: &'a str,
    torsion: &'a str,
    eje: usize,
}

impl Campo<'_> {
    fn en(&self, nudo: &str, signo: f64, factor: f64) -> Option<f64> {
        let e = self.m.de(self.estatico, nudo)?[self.eje];
        let t = self.m.de(self.torsion, nudo)?[self.eje];
        Some(e + signo * factor * t)
    }
}

/// Un nudo de borde: dónde está y desde qué nudo de abajo se mide su deriva.
struct DeBorde<'a> {
    nudo: &'a str,
    x: f64,
    y: f64,
    abajo: Option<&'a str>,
    planta_de_abajo: Option<usize>,
}

/// Los nudos de los dos bordes extremos de la planta para esa dirección.
fn bordes<'a>(geo: &'a Geometria, i: usize, d: Direccion, c: &Campo) -> [Vec<DeBorde<'a>>; 2] {
    let planta = &geo.plantas[i];
    // El sismo en Y separa la planta a lo largo de X: sus extremos son x mínima y x máxima.
    let eje_del_borde = 1 - d.indice();
    let coordenada = |nudo: &str| geo.punto(nudo).map(|p| [p.x, p.y][eje_del_borde]);
    let con_datos: Vec<&String> = planta
        .de_la_planta
        .iter()
        .filter(|nudo| c.en(nudo, 0.0, 0.0).is_some())
        .collect();
    let valores = con_datos.iter().filter_map(|nudo| coordenada(nudo));
    let [menor, mayor] = valores.fold([f64::INFINITY, f64::NEG_INFINITY], |m, v| {
        [m[0].min(v), m[1].max(v)]
    });
    [menor, mayor].map(|extremo| {
        let en_el_borde = con_datos
            .iter()
            .filter(|nudo| coordenada(nudo).is_some_and(|v| (v - extremo).abs() <= EN_EL_BORDE));
        en_el_borde
            .filter_map(|nudo| {
                let p = geo.punto(nudo)?;
                let debajo = geo.debajo(nudo, i);
                Some(DeBorde {
                    nudo: nudo.as_str(),
                    x: p.x,
                    y: p.y,
                    abajo: debajo.map(|(abajo, _)| abajo),
                    planta_de_abajo: debajo.map(|(_, planta)| planta),
                })
            })
            .collect()
    })
}

fn cociente(maximo: f64, otro: f64) -> f64 {
    maximo / ((maximo + otro) / 2.0)
}

fn fila(
    geo: &Geometria,
    (i, d): (usize, Direccion),
    c: &Campo,
    (signo, factor): (f64, f64),
) -> Option<FilaDeGiro> {
    let planta: &Planta = &geo.plantas[i];
    let bordes = bordes(geo, i, d, c);
    let a_lo_largo = d.indice();
    // Todos los nudos se miden desde la misma planta de abajo, la de la primera esquina.
    let referencia = bordes[0].first()?.planta_de_abajo;
    let deriva = |b: &DeBorde, f: f64| {
        let arriba = c.en(b.nudo, signo, f)?;
        let abajo = match b.abajo {
            Some(nudo) => c.en(nudo, signo, f)?,
            None => 0.0,
        };
        Some((arriba - abajo).abs())
    };
    let mut esquinas = Vec::with_capacity(4);
    let mut medias = [0.0; 2];
    let mut de_los_extremos: Vec<&DeBorde> = Vec::with_capacity(4);
    for (k, borde) in bordes.iter().enumerate() {
        let validos: Vec<&DeBorde> = borde
            .iter()
            .filter(|b| b.planta_de_abajo == referencia)
            .collect();
        let posicion = |b: &&DeBorde| [b.x, b.y][a_lo_largo];
        let primera = validos
            .iter()
            .min_by(|a, b| posicion(a).total_cmp(&posicion(b)))?;
        let ultima = validos
            .iter()
            .max_by(|a, b| posicion(a).total_cmp(&posicion(b)))?;
        de_los_extremos.push(primera);
        if primera.nudo != ultima.nudo {
            de_los_extremos.push(ultima);
        }
        let suma: f64 = validos.iter().filter_map(|b| deriva(b, factor)).sum();
        medias[k] = suma / validos.len() as f64;
    }
    let (mut derivas, mut del_modelo, mut desplazamientos) = (Vec::new(), Vec::new(), Vec::new());
    let mut movidos_del_modelo = Vec::new();
    for b in de_los_extremos {
        let (propia, movido) = (deriva(b, factor)?, c.en(b.nudo, signo, factor)?.abs());
        derivas.push(propia);
        del_modelo.push(deriva(b, 1.0)?);
        desplazamientos.push(movido);
        movidos_del_modelo.push(c.en(b.nudo, signo, 1.0)?.abs());
        esquinas.push(Esquina {
            x: b.x,
            y: b.y,
            deriva_mm: propia * A_MM,
            desplazamiento_mm: movido * A_MM,
        });
    }
    let extremos = |v: &[f64]| {
        let mayor = v.iter().copied().fold(0.0, f64::max);
        (mayor, v.iter().copied().fold(mayor, f64::min))
    };
    let ((d_max, d_min), (m_max, m_min)) = (extremos(&derivas), extremos(&del_modelo));
    let (u_max, u_min) = extremos(&desplazamientos);
    if d_max <= 0.0 || u_max <= 0.0 {
        return None;
    }
    let u_prom = (u_max + u_min) / 2.0;
    let ax_de = |maximo: f64, minimo: f64| {
        (maximo / (1.2 * (maximo + minimo) / 2.0))
            .powi(2)
            .clamp(1.0, AX_MAXIMO)
    };
    let (n_max, n_min) = extremos(&movidos_del_modelo);
    Some(FilaDeGiro {
        nivel: planta.piso.clone(),
        desde: referencia.map_or("base".to_owned(), |k| geo.plantas[k].piso.clone()),
        signo: if signo > 0.0 { "+" } else { "−" },
        factor_de_torsion: factor,
        esquinas,
        deriva_maxima_mm: d_max * A_MM,
        deriva_promedio_mm: (d_max + d_min) / 2.0 * A_MM,
        cit: cociente(d_max, d_min),
        cit_con_bordes_medios: cociente(medias[0].max(medias[1]), medias[0].min(medias[1])),
        cit_con_la_torsion_del_modelo: cociente(m_max, m_min),
        desplazamiento_maximo_mm: u_max * A_MM,
        desplazamiento_promedio_mm: u_prom * A_MM,
        ax: ax_de(u_max, u_min),
        ax_con_la_torsion_del_modelo: ax_de(n_max, n_min),
    })
}

/// El giro de una dirección con los desplazamientos de los extremos de cada losa.
pub(super) fn con_extremos(
    geo: &Geometria,
    t: &Torsion,
    d: Direccion,
    r: &mut Registro,
) -> Option<Vec<FilaDeGiro>> {
    let campo = Campo {
        m: &geo.g.movimientos,
        estatico: &t.estaticos[d.indice()],
        torsion: &t.caso,
        eje: d.indice(),
    };
    let dato = format!("giro de la planta en {}", d.letra());
    for caso in [campo.estatico, campo.torsion] {
        if !geo.g.movimientos.de_caso.contains_key(caso) {
            return r.falta(
                &dato,
                format!("faltan los desplazamientos de los nudos en el caso «{caso}»"),
                "tabla «Joint Displacements» de ETABS, con los casos estáticos y el de torsión",
            );
        }
    }
    let mut filas = Vec::new();
    for (i, planta) in geo.plantas.iter().enumerate() {
        let factor = t.del_nivel(&planta.piso, d)?;
        for signo in [1.0, -1.0] {
            match fila(geo, (i, d), &campo, (signo, factor)) {
                Some(f) => filas.push(f),
                None => {
                    return r.falta(
                        &dato,
                        format!(
                            "en el nivel «{}» no hay desplazamiento en las esquinas de sus dos \
                             bordes extremos, o el caso no las mueve",
                            planta.piso
                        ),
                        "tabla «Joint Displacements» de ETABS, con todos los nudos",
                    )
                }
            }
        }
    }
    Some(filas)
}
