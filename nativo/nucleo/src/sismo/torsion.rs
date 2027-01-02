//! La torsión accidental que pide el Código y la que lleva el caso de torsión del modelo.
//!
//! 2.10.8.1.11: el momento de torsión accidental es la fuerza sísmica de piso por la
//! excentricidad accidental, el 5 % de la dimensión de la planta perpendicular al sismo
//! (2.10.8.1.10). La torsión de un entrepiso es la suma, de ese nivel hacia arriba, de la
//! fuerza de cada nivel por el 5 % de la dimensión de **ese** nivel. Un nivel sin losa (una
//! cubierta de correas) entra con su propia dimensión, que sale de sus barras o se declara; si
//! su diafragma es flexible no entra, porque ahí la torsión no es aplicable (2.10.8.1.9).
//!
//! Todo sale de «Story Forces»: la fuerza de cada nivel es la diferencia de cortante del caso
//! estático entre su pie y el del nivel de encima, y el torsor que el caso de torsión deja al
//! pie de cada nivel es el acumulado de ese caso. El factor por el que se multiplica el caso de
//! torsión en un nivel es el torsor acumulado pedido entre el del caso, al pie de ese nivel.
//! Para las derivas, que cruzan niveles, se usa el del pie del nivel con losa más bajo.

use serde::Serialize;

use super::cortante::Reparto;
use super::entrada::Proyecto;
use super::giro::Factores;
use super::pasos::{n, Registro};
use super::peso::{normal, Nivel, KN_POR_TONF};
use super::planta::Planta;
use super::sin_losa::dimension_de;
use super::torsion_casos::{en_un_solo_sentido, estimacion, otros_casos, repartir};
use super::torsion_sin_fila::separar_lo_que_falta;
use super::{Direccion, DIRECCIONES};
use crate::bloques::{Papel, Papeles};
use crate::etabs::{Etabs, FuerzaDePiso, Sismica};

/// Parte de la dimensión en planta que es la excentricidad accidental (2.10.8.1.10).
pub(super) const EXCENTRICIDAD: f64 = 0.05;
/// Diferencia del factor con 1 desde la que se dice que el caso se hizo con otra dimensión.
const MISMA_DIMENSION: f64 = 0.01;
/// Parte del cortante en la base por debajo de la cual un nivel no tiene fuerza propia.
const SIN_FUERZA: f64 = 1e-6;
const TABLA: &str = "tabla «Story Forces» de ETABS, con los casos estáticos y el de torsión";
const DE_LA_TABLA: &str = "diferencia de cortantes al pie de los pisos, de «Story Forces»";

/// La torsión accidental de un piso del modelo, tenga losa o no, en X y en Y.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorsionDePiso {
    pub piso: String,
    /// El caso de torsión del modelo que lleva la torsión de este nivel.
    pub caso: String,
    pub con_losa: bool,
    /// Fuerza que el caso estático de cada dirección deja en el nivel, en kN, y de dónde sale.
    pub fuerza_kn: [f64; 2],
    pub origen_de_la_fuerza: String,
    /// Dimensión del nivel perpendicular al sismo de cada dirección, en m, y de dónde sale.
    pub dimension_m: [f64; 2],
    pub origen_de_la_dimension: String,
    /// 0.05 × dimensión × fuerza, en kN·m.
    pub momento_knm: [f64; 2],
    /// Si su torsión se suma en las dos direcciones: no, si su diafragma es flexible en alguna.
    pub se_suma: bool,
    /// Lo mismo, para el sismo en X y en Y: un diafragma puede ser flexible en una sola.
    pub se_suma_en: [bool; 2],
    /// Suma de los momentos de este nivel y de los de encima que se suman, en kN·m.
    pub torsor_acumulado_pedido_knm: [f64; 2],
    /// Torsor que el caso de torsión del modelo deja al pie del nivel, en kN·m.
    pub torsor_acumulado_del_caso_knm: f64,
}

/// La torsión accidental de un nivel con losa, en X y en Y.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorsionDeNivel {
    pub piso: String,
    /// Fuerza que el caso estático de cada dirección deja en el nivel y en los niveles sin
    /// losa que tiene encima, en kN.
    pub fuerza_kn: [f64; 2],
    /// Momento que el caso de torsión deja en ese mismo grupo de niveles, en kN·m.
    pub momento_knm: f64,
    /// Dimensión de la planta perpendicular al sismo de cada dirección, en m.
    pub dimension_m: [f64; 2],
    /// 5 % de esa dimensión, en m.
    pub excentricidad_pedida_m: [f64; 2],
    /// Momento del caso entre la fuerza de la dirección, en m.
    pub excentricidad_del_caso_m: [f64; 2],
    /// Por lo que se multiplica el caso de torsión en este nivel: torsor acumulado pedido entre
    /// torsor acumulado del caso, al pie del nivel.
    pub factor: [f64; 2],
    /// El mismo factor sumando la torsión de todos los niveles sin losa de encima, y sin sumar
    /// la de ninguno.
    pub factor_con_la_fuerza_de_encima: [f64; 2],
    pub factor_sin_la_fuerza_de_encima: [f64; 2],
    pub torsor_acumulado_pedido_knm: [f64; 2],
    pub torsor_acumulado_del_caso_knm: f64,
}

/// Otro caso de torsión accidental, con los niveles cuya torsión lleva.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OtroCaso {
    pub caso: String,
    pub pisos: Vec<String>,
    /// Suma de 0.05 × dimensión × fuerza de sus niveles, en X y en Y, en kN·m.
    pub momento_pedido_knm: [f64; 2],
    /// Torsor que el caso deja en el modelo, en kN·m.
    pub momento_del_caso_knm: f64,
    /// Por lo que se multiplica el caso, en X y en Y.
    pub factor: [f64; 2],
    /// 1 si el caso gira como el principal y −1 si gira al revés: el sentido de un caso es
    /// arbitrario y se alinean por el torsor que aplican, para que siempre sumen.
    pub sentido: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Torsion {
    pub caso: String,
    /// Casos estáticos de X y de Y.
    pub estaticos: [String; 2],
    /// Los niveles con losa, de abajo arriba.
    pub niveles: Vec<TorsionDeNivel>,
    /// Todos los pisos del modelo, de abajo arriba, con su fuerza, su dimensión y su momento.
    pub por_piso: Vec<TorsionDePiso>,
    /// Los demás casos de torsión, cada uno con los niveles que cubre.
    pub otros: Vec<OtroCaso>,
    /// Por qué el resultado es una estimación, en X y en Y; `None` si no lo es.
    pub estimacion: [Option<String>; 2],
    /// El factor de todo el caso, en X y en Y: el del pie del nivel con losa más bajo.
    pub factor_del_conjunto: [f64; 2],
    pub notas: Vec<String>,
}

impl Torsion {
    /// Cuál de las dos lecturas de la torsión de los niveles sin losa rige, y por qué.
    pub(super) fn del_nivel(&self, piso: &str, d: Direccion) -> Option<Factores> {
        let suyo = self.niveles.iter().find(|x| x.piso == piso)?;
        let i = d.indice();
        Some(Factores {
            rige: suyo.factor[i],
            con_lo_de_encima: suyo.factor_con_la_fuerza_de_encima[i],
            sin_lo_de_encima: suyo.factor_sin_la_fuerza_de_encima[i],
        })
    }
}

/// El único caso de un papel.
pub(super) fn unico(papeles: &Papeles, papel: Papel) -> Option<&str> {
    match papeles.de(papel) {
        [uno] => Some(uno.as_str()),
        _ => None,
    }
}

/// Lo que hace falta del modelo y del proyecto.
pub(super) struct Entrada<'a> {
    pub p: &'a Proyecto,
    pub e: &'a Etabs,
    pub g: &'a Sismica,
    pub papeles: &'a Papeles,
    pub plantas: &'a [Planta],
    /// Si el diafragma de un nivel sin losa es flexible.
    pub es_flexible: &'a dyn Fn(&str, usize) -> bool,
    /// Los niveles que reciben fuerza y la fuerza calculada de cada uno, en X y en Y: con ellos
    /// se separa la fuerza de un nivel sin losa que «Story Forces» no trae.
    pub niveles: &'a [Nivel],
    pub reparto: [Option<&'a Reparto>; 2],
}

/// Cortantes de los estáticos y torsor del caso de torsión al pie de un piso, en kN y kN·m.
pub(super) fn al_pie(g: &Sismica, piso: &str, casos: [&str; 3]) -> Option<[f64; 3]> {
    let de = |caso: &str| {
        let suya = |f: &&FuerzaDePiso| f.caso == caso && normal(&f.piso) == normal(piso);
        g.fuerzas_de_piso.iter().find(suya)
    };
    // El caso de torsión puede no dejar nada en un nivel: sin fila, su torsor ahí es cero.
    let (x, y, t) = (
        de(casos[0])?,
        de(casos[1])?,
        de(casos[2]).map_or(0.0, |f| f.t),
    );
    Some([x.vx * KN_POR_TONF, y.vy * KN_POR_TONF, t * KN_POR_TONF])
}

pub(super) fn torsion(en: &Entrada, r: &mut Registro) -> Option<Torsion> {
    let dato = "torsión accidental";
    let estaticos = (
        unico(en.papeles, Papel::EstaticoX),
        unico(en.papeles, Papel::EstaticoY),
    );
    let (Some(ex), Some(ey)) = estaticos else {
        return r.falta(
            dato,
            "hace falta un caso estático en cada dirección, uno solo de cada uno: el giro se mide \
             con el estático más y menos la torsión",
            "«casos.qx» y «casos.qy» en el proyecto",
        );
    };
    let de_torsion = en.papeles.de(Papel::TorsionAccidental);
    let reparto = match repartir(en.p, de_torsion, en.plantas) {
        Ok(reparto) => reparto,
        Err((falta, lo_daria)) => return r.falta(dato, falta, lo_daria),
    };
    let caso = reparto.principal;
    let planta_de = |piso: &str| en.plantas.iter().find(|p| normal(&p.piso) == normal(piso));
    // De abajo arriba, desde el nivel con losa más bajo.
    let pisos: Vec<&String> = en.e.stories.iter().rev().map(|(p, _)| p).collect();
    en_un_solo_sentido(en.g, caso, &pisos, r)?;
    let desde = pisos.iter().position(|p| planta_de(p).is_some())?;
    let mut acumulado: Vec<Option<[f64; 3]>> = Vec::new();
    for piso in &pisos[desde..] {
        let fila = al_pie(en.g, piso, [ex, ey, caso]);
        if fila.is_none() && planta_de(piso).is_some() {
            return r.falta(
                dato,
                format!(
                    "falta el cortante o el torsor al pie del nivel «{piso}» en alguno de los \
                     casos «{ex}», «{ey}» y «{caso}»"
                ),
                TABLA,
            );
        }
        acumulado.push(fila);
    }
    // Un nivel sin losa que no está en la tabla no se puede separar: su fuerza queda en el de abajo.
    let al_pie_de = |k: usize| acumulado.get(k).copied().flatten();
    let siguiente = |k: usize| {
        (k + 1..acumulado.len())
            .find_map(al_pie_de)
            .unwrap_or([0.0; 3])
    };
    let en_la_base = al_pie_de(0).map_or(0.0, |v| v[0].abs().max(v[1].abs()));
    let mut por_piso: Vec<TorsionDePiso> = Vec::new();
    for (k, piso) in pisos[desde..].iter().enumerate() {
        let Some(suyo) = al_pie_de(k) else { continue };
        let encima = siguiente(k);
        let fuerza = [(suyo[0] - encima[0]).abs(), (suyo[1] - encima[1]).abs()];
        let planta = planta_de(piso);
        let con_fuerza = fuerza.iter().any(|f| *f > SIN_FUERZA * en_la_base);
        let medida = match planta {
            Some(p) => Some((
                DIRECCIONES.map(|d| p.perpendicular_a(d.indice())),
                format!("planta de la losa: {}", p.origen),
            )),
            None => dimension_de(en.p, en.g, piso)
                .map(|m| (DIRECCIONES.map(|d| m.perpendicular_a(d.indice())), m.origen)),
        };
        let (dimension, origen) = match medida {
            Some(medida) => medida,
            None if !con_fuerza => ([0.0; 2], "sin fuerza propia: no hace falta".to_owned()),
            None => return r.falta(
                dato,
                format!(
                    "el nivel «{piso}» no tiene losa y recibe {} kN en X y {} kN en Y, pero \
                         no tiene vigas ni riostras ni nudos con masa de los que sacar su \
                         dimensión en planta: sin ella no se sabe su excentricidad accidental",
                    n(fuerza[0]),
                    n(fuerza[1])
                ),
                "«diafragmas» en el proyecto, con «dimension_x_m», «dimension_y_m» y su «motivo»",
            ),
        };
        por_piso.push(TorsionDePiso {
            piso: (*piso).clone(),
            caso: caso.to_owned(),
            con_losa: planta.is_some(),
            fuerza_kn: fuerza,
            origen_de_la_fuerza: DE_LA_TABLA.to_owned(),
            dimension_m: dimension,
            origen_de_la_dimension: origen,
            momento_knm: [0, 1].map(|i| EXCENTRICIDAD * dimension[i] * fuerza[i]),
            se_suma: planta.is_some() || !(0..2).any(|i| (en.es_flexible)(piso, i)),
            se_suma_en: [0, 1].map(|i| planta.is_some() || !(en.es_flexible)(piso, i)),
            torsor_acumulado_pedido_knm: [0.0; 2],
            torsor_acumulado_del_caso_knm: suyo[2].abs(),
        });
    }
    separar_lo_que_falta(en, &pisos[desde..], &mut por_piso, r);
    for x in &mut por_piso {
        x.caso = reparto.caso_de(&x.piso).to_owned();
    }
    // Acumulados de arriba abajo, con las tres lecturas: la que rige, con todo y sin lo de encima.
    let mut sumas = [[0.0; 2]; 3];
    let mut lecturas = vec![[[0.0; 2]; 3]; por_piso.len()];
    for (k, x) in por_piso.iter_mut().enumerate().rev() {
        let suyo = x.caso == caso;
        let entra = |i: usize| [x.se_suma_en[i] && suyo, suyo, x.con_losa && suyo];
        for (lectura, suma) in sumas.iter_mut().enumerate() {
            for i in 0..2 {
                suma[i] += if entra(i)[lectura] {
                    x.momento_knm[i]
                } else {
                    0.0
                };
            }
        }
        x.torsor_acumulado_pedido_knm = sumas[0];
        lecturas[k] = sumas;
    }
    let mut niveles = Vec::with_capacity(en.plantas.len());
    for planta in en.plantas {
        let k = por_piso
            .iter()
            .position(|x| normal(&x.piso) == normal(&planta.piso))?;
        let hasta = (k + 1..por_piso.len()).find(|j| por_piso[*j].con_losa);
        let grupo = &por_piso[k..hasta.unwrap_or(por_piso.len())];
        let del_caso = por_piso[k].torsor_acumulado_del_caso_knm;
        let encima = hasta.map_or(0.0, |j| por_piso[j].torsor_acumulado_del_caso_knm);
        let momento = (del_caso - encima).abs();
        let fuerza = [0, 1].map(|i| grupo.iter().map(|x| x.fuerza_kn[i]).sum::<f64>());
        if del_caso <= 0.0 || fuerza.iter().any(|f| *f <= 0.0) {
            return r.falta(
                dato,
                format!(
                    "al pie del nivel «{}» el caso de torsión deja {} kN·m y los estáticos {} y \
                     {} kN: sin momento y sin fuerza no se sabe con qué excentricidad se hizo",
                    planta.piso,
                    n(del_caso),
                    n(fuerza[0]),
                    n(fuerza[1])
                ),
                TABLA,
            );
        }
        let dimension = por_piso[k].dimension_m;
        let factor = |lectura: usize| lecturas[k][lectura].map(|pedido| pedido / del_caso);
        niveles.push(TorsionDeNivel {
            piso: planta.piso.clone(),
            fuerza_kn: fuerza,
            momento_knm: momento,
            dimension_m: dimension,
            excentricidad_pedida_m: dimension.map(|l| EXCENTRICIDAD * l),
            excentricidad_del_caso_m: fuerza.map(|f| momento / f),
            factor: factor(0),
            factor_con_la_fuerza_de_encima: factor(1),
            factor_sin_la_fuerza_de_encima: factor(2),
            torsor_acumulado_pedido_knm: lecturas[k][0],
            torsor_acumulado_del_caso_knm: del_caso,
        });
    }
    let del_conjunto = niveles.first().map_or([1.0; 2], |x| x.factor);
    let mut notas = Vec::new();
    for d in DIRECCIONES {
        let i = d.indice();
        let distintos: Vec<String> = niveles
            .iter()
            .filter(|x| (x.factor[i] - 1.0).abs() > MISMA_DIMENSION)
            .map(|x| {
                format!(
                    "al pie de «{}» el caso deja {} kN·m y hacen falta {} kN·m: factor {}",
                    x.piso,
                    n(x.torsor_acumulado_del_caso_knm),
                    n(x.torsor_acumulado_pedido_knm[i]),
                    n(x.factor[i])
                )
            })
            .collect();
        if !distintos.is_empty() {
            let partes: Vec<String> = por_piso
                .iter()
                .rev()
                .filter(|x| x.momento_knm[i] > 0.0)
                .map(|x| {
                    format!(
                        "«{}», 0.05 × {} m × {} kN = {} kN·m{}",
                        x.piso,
                        n(x.dimension_m[i]),
                        n(x.fuerza_kn[i]),
                        n(x.momento_knm[i]),
                        if x.se_suma_en[i] {
                            ""
                        } else {
                            " (no se suma: diafragma flexible)"
                        }
                    )
                })
                .collect();
            notas.push(format!(
                "Para el sismo en {}, el caso «{caso}» no lleva la torsión accidental que pide \
                 2.10.8.1.11, la suma de la fuerza de cada nivel por el 5 % de su dimensión \
                 perpendicular ({}): {}. El giro de cada nivel se calcula con su factor y las \
                 derivas con el del pie del nivel más bajo, {}.",
                d.letra(),
                partes.join("; "),
                distintos.join("; "),
                n(del_conjunto[i])
            ));
        }
    }
    r.avisos.extend(notas.iter().cloned());
    let estimacion = estimacion(caso, &niveles, &por_piso);
    let otros = otros_casos(en.g, &reparto, &por_piso, &pisos, r)?;
    Some(Torsion {
        caso: caso.to_owned(),
        estaticos: [ex.to_owned(), ey.to_owned()],
        niveles,
        estimacion,
        otros,
        por_piso,
        factor_del_conjunto: del_conjunto,
        notas,
    })
}
