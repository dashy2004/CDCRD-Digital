//! Con qué excentricidad se hizo el caso de torsión accidental del modelo y por cuánto hay que
//! multiplicarlo para que sea la de 2.10.8.1.10: el 5 % de la dimensión de la planta
//! perpendicular al sismo.
//!
//! Sale de «Story Forces»: el momento torsor que el caso de torsión deja en cada nivel, entre
//! la fuerza que el caso estático de la dirección deja en ese mismo nivel, es la excentricidad
//! con que se hizo. El factor es la pedida entre esa. Un solo caso de torsión no se puede
//! escalar nivel por nivel: para el giro de cada nivel se usa el factor de ese nivel, y para
//! las derivas, que cruzan niveles, el del conjunto. Los dos se informan.

use serde::Serialize;

use super::pasos::{n, Registro};
use super::peso::{normal, KN_POR_TONF};
use super::planta::Planta;
use super::{Direccion, DIRECCIONES};
use crate::bloques::{Papel, Papeles};
use crate::etabs::Sismica;

/// Parte de la dimensión en planta que es la excentricidad accidental (2.10.8.1.10).
pub(super) const EXCENTRICIDAD: f64 = 0.05;
/// Diferencia del factor con 1 desde la que se dice que el caso se hizo con otra dimensión.
const MISMA_DIMENSION: f64 = 0.01;
const TABLA: &str = "tabla «Story Forces» de ETABS, con los casos estáticos y el de torsión";

/// La torsión accidental de un nivel, en X y en Y.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct TorsionDeNivel {
    pub piso: String,
    /// Fuerza que el caso estático de cada dirección deja en el nivel, en kN.
    pub fuerza_kn: [f64; 2],
    /// Momento que el caso de torsión deja en el nivel, en kN·m.
    pub momento_knm: f64,
    /// Dimensión de la planta perpendicular al sismo de cada dirección, en m.
    pub dimension_m: [f64; 2],
    /// 5 % de esa dimensión, en m.
    pub excentricidad_pedida_m: [f64; 2],
    /// Momento del caso entre la fuerza de la dirección, en m.
    pub excentricidad_del_caso_m: [f64; 2],
    /// Por lo que se multiplica el caso de torsión en este nivel.
    pub factor: [f64; 2],
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Torsion {
    pub caso: String,
    /// Casos estáticos de X y de Y.
    pub estaticos: [String; 2],
    /// De abajo arriba.
    pub niveles: Vec<TorsionDeNivel>,
    /// Σ 0.05·L·F / Σ M: el factor de todo el caso, en X y en Y.
    pub factor_del_conjunto: [f64; 2],
    pub notas: Vec<String>,
}

impl Torsion {
    pub(super) fn del_nivel(&self, piso: &str, d: Direccion) -> Option<f64> {
        let suyo = self.niveles.iter().find(|x| x.piso == piso);
        suyo.map(|x| x.factor[d.indice()])
    }
}

/// El único caso de un papel.
pub(super) fn unico(papeles: &Papeles, papel: Papel) -> Option<&str> {
    match papeles.de(papel) {
        [uno] => Some(uno.as_str()),
        _ => None,
    }
}

pub(super) fn torsion(
    g: &Sismica,
    papeles: &Papeles,
    plantas: &[Planta],
    r: &mut Registro,
) -> Option<Torsion> {
    let dato = "torsión accidental";
    let casos = (
        unico(papeles, Papel::TorsionAccidental),
        unico(papeles, Papel::EstaticoX),
        unico(papeles, Papel::EstaticoY),
    );
    let (Some(caso), Some(ex), Some(ey)) = casos else {
        return r.falta(
            dato,
            "hace falta un caso de torsión accidental y un caso estático en cada dirección, uno \
             solo de cada uno: el giro se mide con el estático más y menos la torsión",
            "«casos.torsion_accidental», «casos.qx» y «casos.qy» en el proyecto",
        );
    };
    // Cortantes y torsor al pie de cada planta, de abajo arriba.
    let al_pie = |piso: &str, de: &str| {
        let suya =
            |f: &&crate::etabs::FuerzaDePiso| f.caso == de && normal(&f.piso) == normal(piso);
        g.fuerzas_de_piso.iter().find(suya)
    };
    let mut acumulado = Vec::with_capacity(plantas.len());
    for planta in plantas {
        let filas = (
            al_pie(&planta.piso, ex),
            al_pie(&planta.piso, ey),
            al_pie(&planta.piso, caso),
        );
        let (Some(x), Some(y), Some(t)) = filas else {
            return r.falta(
                dato,
                format!(
                    "falta el cortante o el torsor al pie del nivel «{}» en alguno de los casos \
                     «{ex}», «{ey}» y «{caso}»",
                    planta.piso
                ),
                TABLA,
            );
        };
        acumulado.push([x.vx * KN_POR_TONF, y.vy * KN_POR_TONF, t.t * KN_POR_TONF]);
    }
    let mut niveles = Vec::with_capacity(plantas.len());
    for (i, planta) in plantas.iter().enumerate() {
        let encima = acumulado.get(i + 1).copied().unwrap_or([0.0; 3]);
        let propio = |k: usize| (acumulado[i][k] - encima[k]).abs();
        let (fuerza, momento) = ([propio(0), propio(1)], propio(2));
        if momento <= 0.0 || fuerza.iter().any(|f| *f <= 0.0) {
            return r.falta(
                dato,
                format!(
                    "en el nivel «{}» el caso de torsión deja {} kN·m y los estáticos {} y {} kN: \
                     sin momento y sin fuerza no se sabe con qué excentricidad se hizo",
                    planta.piso,
                    n(momento),
                    n(fuerza[0]),
                    n(fuerza[1])
                ),
                TABLA,
            );
        }
        let dimension = DIRECCIONES.map(|d| planta.perpendicular_a(d.indice()));
        let pedida = dimension.map(|l| EXCENTRICIDAD * l);
        let del_caso = fuerza.map(|f| momento / f);
        niveles.push(TorsionDeNivel {
            piso: planta.piso.clone(),
            fuerza_kn: fuerza,
            momento_knm: momento,
            dimension_m: dimension,
            excentricidad_pedida_m: pedida,
            excentricidad_del_caso_m: del_caso,
            factor: [pedida[0] / del_caso[0], pedida[1] / del_caso[1]],
        });
    }
    let suma_de_momentos: f64 = niveles.iter().map(|x| x.momento_knm).sum();
    let del_conjunto = DIRECCIONES.map(|d| {
        let pedido =
            |x: &TorsionDeNivel| x.excentricidad_pedida_m[d.indice()] * x.fuerza_kn[d.indice()];
        niveles.iter().map(pedido).sum::<f64>() / suma_de_momentos
    });
    let mut notas = Vec::new();
    for d in DIRECCIONES {
        let i = d.indice();
        let distintos: Vec<String> = niveles
            .iter()
            .filter(|x| (x.factor[i] - 1.0).abs() > MISMA_DIMENSION)
            .map(|x| {
                format!(
                    "en «{}», {} kN·m / {} kN = {} m y hacen falta 0.05 × {} = {} m: factor {}",
                    x.piso,
                    n(x.momento_knm),
                    n(x.fuerza_kn[i]),
                    n(x.excentricidad_del_caso_m[i]),
                    n(x.dimension_m[i]),
                    n(x.excentricidad_pedida_m[i]),
                    n(x.factor[i])
                )
            })
            .collect();
        if !distintos.is_empty() {
            notas.push(format!(
                "Para el sismo en {}, el caso «{caso}» no lleva el 5 % de la dimensión \
                 perpendicular: {}. El giro de cada nivel se calcula con su factor y las derivas \
                 con el del conjunto, {}.",
                d.letra(),
                distintos.join("; "),
                n(del_conjunto[i])
            ));
        }
    }
    r.avisos.extend(notas.iter().cloned());
    Some(Torsion {
        caso: caso.to_owned(),
        estaticos: [ex.to_owned(), ey.to_owned()],
        niveles,
        factor_del_conjunto: del_conjunto,
        notas,
    })
}
