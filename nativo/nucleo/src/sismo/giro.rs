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
//! Los valores van **con su signo**, en el sentido de la esquina que más se mueve: si el borde
//! opuesto retrocede, su deriva resta en el promedio y el giro no se esconde. Si el promedio no
//! queda del mismo lado que el máximo, no hay cociente que valga: la irregularidad es extrema,
//! el CIT se escribe como `CIT_SIN_PROMEDIO` y Ax vale 3.
//!
//! Al lado va la lectura con el promedio de todos los nudos de cada borde, que es la del
//! diafragma rígido que 2.10.8.1.13 permite suponer; para clasificar manda la mayor de las dos.
//! Un nudo de borde sin desplazamiento en alguno de los casos es una falta: no se quita.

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
/// Lo que se escribe como CIT cuando el promedio de los extremos no queda del lado del máximo.
pub const CIT_SIN_PROMEDIO: f64 = 999.0;
const AX_MAXIMO: f64 = 3.0;
const A_MM: f64 = 1000.0;
const TABLA: &str = "tabla «Joint Displacements» de ETABS, con los casos estáticos y el de \
                     torsión y todos los nudos";

/// Una esquina de un borde extremo, con lo que se mueve, con su signo.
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
    /// Con la torsión de los niveles sin losa de encima sumada, y sin sumarla.
    pub cit_con_la_fuerza_de_encima: f64,
    pub cit_sin_la_fuerza_de_encima: f64,
    pub desplazamiento_maximo_mm: f64,
    pub desplazamiento_promedio_mm: f64,
    pub ax: f64,
    pub ax_con_la_torsion_del_modelo: f64,
    pub ax_con_la_fuerza_de_encima: f64,
    pub ax_sin_la_fuerza_de_encima: f64,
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
    /// Las dos lecturas del CIT mayor: con la torsión de los niveles sin losa de encima (una
    /// cubierta) y sin ella.
    pub cit_con_la_fuerza_de_encima: f64,
    pub cit_sin_la_fuerza_de_encima: f64,
    /// Cuál de las dos rige y por qué.
    pub lectura_que_rige: String,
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

    /// El caso en que el nudo no trae desplazamiento, si falta en alguno.
    fn caso_sin(&self, nudo: &str) -> Option<&str> {
        let casos = [self.estatico, self.torsion];
        casos
            .into_iter()
            .find(|caso| self.m.de(caso, nudo).is_none())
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

/// Los nudos de los dos bordes extremos de la planta para esa dirección. El error dice qué
/// nudo de borde no trae desplazamiento y en qué caso.
fn bordes<'a>(
    geo: &'a Geometria,
    i: usize,
    d: Direccion,
    c: &Campo,
) -> Result<[Vec<DeBorde<'a>>; 2], String> {
    let planta = &geo.plantas[i];
    // El sismo en Y separa la planta a lo largo de X: sus extremos son x mínima y x máxima.
    let eje_del_borde = 1 - d.indice();
    let [menor, mayor] = [planta.x, planta.y][eje_del_borde];
    let mut lados = [Vec::new(), Vec::new()];
    for (lado, extremo) in [menor, mayor].into_iter().enumerate() {
        for nudo in &planta.de_la_planta {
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

/// El máximo y el mínimo de unos valores con signo, en el sentido del de mayor magnitud.
fn extremos(valores: &[f64]) -> (f64, f64) {
    let mayor = valores
        .iter()
        .copied()
        .fold(0.0_f64, |m, v| if v.abs() > m.abs() { v } else { m });
    let sentido = if mayor < 0.0 { -1.0 } else { 1.0 };
    let menor = valores
        .iter()
        .map(|v| v * sentido)
        .fold(f64::INFINITY, f64::min);
    (mayor.abs(), menor)
}

/// Máximo entre el promedio de los dos extremos; `CIT_SIN_PROMEDIO` si el promedio no queda
/// del lado del máximo.
fn cociente(maximo: f64, otro: f64) -> f64 {
    let promedio = (maximo + otro) / 2.0;
    if promedio <= f64::EPSILON * maximo {
        CIT_SIN_PROMEDIO
    } else {
        maximo / promedio
    }
}

fn ax_de(maximo: f64, minimo: f64) -> f64 {
    let promedio = (maximo + minimo) / 2.0;
    if promedio <= f64::EPSILON * maximo {
        return AX_MAXIMO;
    }
    (maximo / (1.2 * promedio)).powi(2).clamp(1.0, AX_MAXIMO)
}

/// El giro de un nivel con un factor del caso de torsión.
struct Lectura {
    esquinas: Vec<Esquina>,
    deriva: (f64, f64),
    movido: (f64, f64),
    cit: f64,
    cit_medios: f64,
    ax: f64,
}

struct Nivel<'a> {
    bordes: [Vec<&'a DeBorde<'a>>; 2],
    /// Las esquinas: la primera y la última de cada borde.
    de_los_extremos: Vec<&'a DeBorde<'a>>,
}

fn lectura(n: &Nivel, c: &Campo, signo: f64, factor: f64) -> Option<Lectura> {
    let deriva = |b: &DeBorde| {
        let arriba = c.en(b.nudo, signo, factor)?;
        let abajo = match b.abajo {
            Some(nudo) => c.en(nudo, signo, factor)?,
            None => 0.0,
        };
        Some(arriba - abajo)
    };
    let mut medias = [0.0; 2];
    for (k, borde) in n.bordes.iter().enumerate() {
        let suma: f64 = borde.iter().filter_map(|b| deriva(b)).sum();
        medias[k] = suma / borde.len() as f64;
    }
    let (mut derivas, mut movidos, mut esquinas) = (Vec::new(), Vec::new(), Vec::new());
    for b in &n.de_los_extremos {
        let (propia, movido) = (deriva(b)?, c.en(b.nudo, signo, factor)?);
        derivas.push(propia);
        movidos.push(movido);
        esquinas.push(Esquina {
            x: b.x,
            y: b.y,
            deriva_mm: propia * A_MM,
            desplazamiento_mm: movido * A_MM,
        });
    }
    let (d, u, m) = (extremos(&derivas), extremos(&movidos), extremos(&medias));
    (d.0 > 0.0 && u.0 > 0.0).then(|| Lectura {
        esquinas,
        deriva: d,
        movido: u,
        cit: cociente(d.0, d.1),
        cit_medios: cociente(m.0, m.1),
        ax: ax_de(u.0, u.1),
    })
}

/// Los factores del caso de torsión de un nivel: el que rige, y con y sin la torsión de los
/// niveles sin losa de encima.
#[derive(Clone, Copy)]
pub(super) struct Factores {
    pub rige: f64,
    pub con_lo_de_encima: f64,
    pub sin_lo_de_encima: f64,
}

fn filas_de(
    geo: &Geometria,
    (i, d): (usize, Direccion),
    c: &Campo,
    f: Factores,
) -> Result<Vec<FilaDeGiro>, String> {
    let planta: &Planta = &geo.plantas[i];
    let bordes = bordes(geo, i, d, c)?;
    let a_lo_largo = d.indice();
    // Todos los nudos se miden desde la misma planta de abajo, la de la primera esquina.
    let referencia = bordes[0].first().and_then(|b| b.planta_de_abajo);
    let mut nivel = Nivel {
        bordes: [Vec::new(), Vec::new()],
        de_los_extremos: Vec::new(),
    };
    for (k, borde) in bordes.iter().enumerate() {
        let validos: Vec<&DeBorde> = borde
            .iter()
            .filter(|b| b.planta_de_abajo == referencia)
            .collect();
        let posicion = |b: &&DeBorde| [b.x, b.y][a_lo_largo];
        let primera = validos
            .iter()
            .min_by(|a, b| posicion(a).total_cmp(&posicion(b)));
        let ultima = validos
            .iter()
            .max_by(|a, b| posicion(a).total_cmp(&posicion(b)));
        let (Some(primera), Some(ultima)) = (primera, ultima) else {
            return Err(format!(
                "en «{}» uno de los dos bordes extremos no tiene nudos con la misma losa debajo",
                planta.piso
            ));
        };
        nivel.de_los_extremos.push(primera);
        if primera.nudo != ultima.nudo {
            nivel.de_los_extremos.push(ultima);
        }
        nivel.bordes[k] = validos;
    }
    let mut filas = Vec::new();
    for signo in [1.0, -1.0] {
        let de = |factor: f64| {
            lectura(&nivel, c, signo, factor).ok_or_else(|| {
                format!(
                    "en «{}» el caso estático no mueve las esquinas de sus dos bordes extremos",
                    planta.piso
                )
            })
        };
        let (rige, del_modelo) = (de(f.rige)?, de(1.0)?);
        let (con, sin) = (de(f.con_lo_de_encima)?, de(f.sin_lo_de_encima)?);
        filas.push(FilaDeGiro {
            nivel: planta.piso.clone(),
            desde: referencia.map_or("base".to_owned(), |k| geo.plantas[k].piso.clone()),
            signo: if signo > 0.0 { "+" } else { "−" },
            factor_de_torsion: f.rige,
            deriva_maxima_mm: rige.deriva.0 * A_MM,
            deriva_promedio_mm: (rige.deriva.0 + rige.deriva.1) / 2.0 * A_MM,
            cit: rige.cit,
            cit_con_bordes_medios: rige.cit_medios,
            cit_con_la_torsion_del_modelo: del_modelo.cit,
            cit_con_la_fuerza_de_encima: con.cit.max(con.cit_medios),
            cit_sin_la_fuerza_de_encima: sin.cit.max(sin.cit_medios),
            desplazamiento_maximo_mm: rige.movido.0 * A_MM,
            desplazamiento_promedio_mm: (rige.movido.0 + rige.movido.1) / 2.0 * A_MM,
            ax: rige.ax,
            ax_con_la_torsion_del_modelo: del_modelo.ax,
            ax_con_la_fuerza_de_encima: con.ax,
            ax_sin_la_fuerza_de_encima: sin.ax,
            esquinas: rige.esquinas,
        });
    }
    Ok(filas)
}

/// El giro de una dirección con los desplazamientos de los extremos de cada losa. `omitir`
/// dice qué niveles no entran porque su diafragma se declara flexible (2.10.8.1.13).
pub(super) fn con_extremos(
    geo: &Geometria,
    t: &Torsion,
    d: Direccion,
    omitir: &dyn Fn(&str) -> bool,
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
        if omitir(&planta.piso) {
            continue;
        }
        let factores = t.del_nivel(&planta.piso, d)?;
        match filas_de(geo, (i, d), &campo, factores) {
            Ok(suyas) => filas.extend(suyas),
            Err(falta) => return r.falta(&dato, falta, TABLA),
        }
    }
    Some(filas)
}
