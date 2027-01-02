//! Varios casos de torsión accidental, cada uno con los niveles cuya torsión lleva.
//!
//! Un momento puesto en la losa no dobla los elementos igual que puesto más arriba, en la
//! cubierta: llevar la torsión de un nivel sin losa a la losa de abajo es una estimación, y
//! puede quedar corta. Lo exacto es un caso aparte con ese momento aplicado en su nivel. El
//! proyecto dice en «torsion_por_niveles» qué pisos cubre cada caso; el que cubre la losa más
//! baja es el principal y los demás se suman a él, con su signo y cada uno con su factor: el
//! momento pedido de sus niveles entre el torsor que el caso deja en el modelo. El sentido de
//! cada caso es arbitrario: se alinean por el signo del torsor que aplican, no por lo que se
//! mueve un nudo, para que sus torsiones siempre sumen.

use super::entrada::Proyecto;
use super::pasos::{n, Registro};
use super::peso::{normal, KN_POR_TONF};
use super::planta::Planta;
use super::torsion::{OtroCaso, Torsion, TorsionDeNivel, TorsionDePiso};
use crate::etabs::Sismica;

/// Diferencia entre los factores de un caso en sus niveles hasta la que es un solo factor.
const MISMO_FACTOR: f64 = 0.01;
/// Parte del mayor torsor del caso por debajo de la cual un piso no tiene torsor.
const SIN_TORSOR: f64 = 1e-6;
const CLAVE: &str = "«torsion_por_niveles» en el proyecto, con «caso» y «pisos» de cada caso de \
                     torsión accidental";

/// Qué caso lleva la torsión de cada nivel.
pub(super) struct Reparto<'a> {
    pub principal: &'a str,
    /// Los demás, con los pisos que cubren.
    pub otros: Vec<(&'a str, &'a [String])>,
}

/// Si alguno de los pisos declarados es el nivel, que puede juntar varios pisos del modelo.
fn cubre(pisos: &[String], nivel: &str) -> bool {
    let suyos = nivel.split(" y ");
    suyos
        .clone()
        .any(|x| pisos.iter().any(|p| normal(p) == normal(x)))
}

impl Reparto<'_> {
    pub(super) fn caso_de(&self, nivel: &str) -> &str {
        let otro = self.otros.iter().find(|(_, pisos)| cubre(pisos, nivel));
        otro.map_or(self.principal, |(caso, _)| caso)
    }
}

/// El caso principal y los demás. El error es lo que falta y lo que lo daría.
pub(super) fn repartir<'a>(
    p: &'a Proyecto,
    casos: &'a [String],
    plantas: &[Planta],
) -> Result<Reparto<'a>, (String, &'static str)> {
    let [primero, resto @ ..] = casos else {
        let falta = "hace falta al menos un caso de torsión accidental: el giro se mide con el \
                     estático más y menos la torsión";
        return Err((
            falta.to_owned(),
            "«casos.torsion_accidental» en el proyecto",
        ));
    };
    if resto.is_empty() {
        return Ok(Reparto {
            principal: primero,
            otros: Vec::new(),
        });
    }
    let mut declarados = Vec::with_capacity(casos.len());
    for caso in casos {
        let suyo = p.torsion_por_niveles.iter().find(|x| x.caso.trim() == caso);
        let Some(suyo) = suyo.filter(|x| !x.pisos.is_empty()) else {
            return Err((
                format!(
                    "hay {} casos de torsión accidental y no se dice qué niveles cubre «{caso}»: \
                     cada uno se multiplica por su factor, que sale de sus niveles",
                    casos.len()
                ),
                CLAVE,
            ));
        };
        declarados.push((caso.as_str(), suyo.pisos.as_slice()));
    }
    let mas_baja = plantas.first().map_or("", |planta| planta.piso.as_str());
    let Some(k) = declarados
        .iter()
        .position(|(_, pisos)| cubre(pisos, mas_baja))
    else {
        let falta =
            format!("ningún caso de torsión accidental cubre la losa más baja, «{mas_baja}»");
        return Err((falta, CLAVE));
    };
    let (principal, _) = declarados.remove(k);
    Ok(Reparto {
        principal,
        otros: declarados,
    })
}

/// Los demás casos con su momento pedido y su factor. `None`, con la falta anotada, si el libro
/// no trae el torsor de alguno.
pub(super) fn otros_casos(
    g: &Sismica,
    reparto: &Reparto,
    por_piso: &[TorsionDePiso],
    pisos_del_modelo: &[&String],
    r: &mut Registro,
) -> Option<Vec<OtroCaso>> {
    let mut salida = Vec::new();
    // El torsor de un caso: el de mayor valor absoluto que deja en los pisos, con su signo.
    let torsor_de = |caso: &str| {
        let suyos = g.fuerzas_de_piso.iter().filter(|f| f.caso == caso);
        let mayor = suyos.max_by(|a, b| a.t.abs().total_cmp(&b.t.abs()));
        mayor.map_or(0.0, |f| f.t * KN_POR_TONF)
    };
    let del_principal = torsor_de(reparto.principal);
    for (caso, pisos) in &reparto.otros {
        en_un_solo_sentido(g, caso, pisos_del_modelo, r)?;
        let con_signo = torsor_de(caso);
        let del_caso = con_signo.abs();
        if del_caso <= 0.0 {
            return r.falta(
                "torsión accidental",
                format!("el libro no trae el torsor que el caso «{caso}» deja en los pisos"),
                "tabla «Story Forces» de ETABS, con todos los casos de torsión",
            );
        }
        let de_sus_niveles = |i: usize| {
            let cubiertos = por_piso
                .iter()
                .filter(|x| cubre(pisos, &x.piso) && x.se_suma_en[i]);
            cubiertos.map(|x| x.momento_knm[i]).sum::<f64>()
        };
        let pedido = [de_sus_niveles(0), de_sus_niveles(1)];
        salida.push(OtroCaso {
            caso: (*caso).to_owned(),
            pisos: pisos.to_vec(),
            momento_pedido_knm: pedido,
            momento_del_caso_knm: del_caso,
            sentido: if con_signo * del_principal < 0.0 {
                -1.0
            } else {
                1.0
            },
            factor: pedido.map(|m| m / del_caso),
        });
    }
    Some(salida)
}

/// Por qué el giro es una estimación en X y en Y: la torsión de un nivel sin losa va en el caso
/// de las losas, o un mismo caso se multiplica por factores distintos en cada nivel.
pub(super) fn estimacion(
    principal: &str,
    niveles: &[TorsionDeNivel],
    por_piso: &[TorsionDePiso],
) -> [Option<String>; 2] {
    [0, 1].map(|i| {
        let llevados: Vec<String> = por_piso
            .iter()
            .filter(|x| {
                !x.con_losa && x.caso == principal && x.se_suma_en[i] && x.momento_knm[i] > 0.0
            })
            .map(|x| format!("«{}»", x.piso))
            .collect();
        let factores = niveles.iter().map(|x| x.factor[i]);
        let (menor, mayor) =
            factores.fold((f64::INFINITY, 0.0_f64), |m, f| (m.0.min(f), m.1.max(f)));
        if !llevados.is_empty() {
            Some(format!(
                "la torsión accidental de {}, que no tiene losa, se lleva a la losa de abajo con \
                 el caso «{principal}», y un momento puesto en la losa no dobla los elementos \
                 igual que puesto en su nivel",
                llevados.join(" y ")
            ))
        } else if mayor - menor > MISMO_FACTOR * mayor {
            Some(format!(
                "el caso «{principal}» se multiplica por un factor distinto en cada nivel, de {} a \
                 {}, y un solo caso no se puede escalar nivel por nivel",
                n(menor),
                n(mayor)
            ))
        } else {
            None
        }
    })
}

impl Torsion {
    /// Los demás casos con su factor para el sismo en esa dirección, ya con el signo que los
    /// alinea con el principal: así el giro, el CIT de la cubierta y las derivas siempre suman.
    pub(super) fn otros_en(&self, i: usize) -> Vec<(String, f64)> {
        let pares = self
            .otros
            .iter()
            .map(|o| (o.caso.clone(), o.sentido * o.factor[i]));
        pares.collect()
    }

    pub(super) fn lectura_que_rige(&self, i: usize) -> String {
        let t = self;
        let sin_losa: Vec<&TorsionDePiso> = t
            .por_piso
            .iter()
            .filter(|x| !x.con_losa && x.momento_knm[i] > 0.0 && x.caso == t.caso)
            .collect();
        let nombres = |suyos: &[&TorsionDePiso]| {
            let dichos: Vec<String> = suyos.iter().map(|x| format!("«{}»", x.piso)).collect();
            dichos.join(" y ")
        };
        let fuera: Vec<&TorsionDePiso> = sin_losa
            .iter()
            .copied()
            .filter(|x| !x.se_suma_en[i])
            .collect();
        if sin_losa.is_empty() {
            "no hay niveles sin losa con fuerza propia: las dos lecturas coinciden".to_owned()
        } else if fuera.is_empty() {
            format!(
                "con la torsión accidental de {}, cada uno con su dimensión: su diafragma no está \
                 clasificado como flexible y rige la lectura más desfavorable",
                nombres(&sin_losa)
            )
        } else {
            format!(
                "sin la torsión accidental de {}: su diafragma es flexible y ahí la torsión no es \
                 aplicable (2.10.8.1.9 y 2.10.8.1.13)",
                nombres(&fuera)
            )
        }
    }
}

/// Un caso de torsión accidental tiene que girar todos los pisos en el mismo sentido: si su
/// momento cambia de signo de un piso a otro, no es un momento del 5 % aplicado en un sentido y
/// sus factores no valen. `None`, con la falta anotada, si cambia.
pub(super) fn en_un_solo_sentido(
    g: &Sismica,
    caso: &str,
    pisos: &[&String],
    r: &mut Registro,
) -> Option<()> {
    // «Story Forces» da el torsor acumulado al pie de cada piso: el momento puesto en un piso
    // es lo que crece de un piso al de abajo. Es ese el que tiene que ir en un solo sentido.
    let mut encima = 0.0;
    let mut momentos: Vec<(&String, f64)> = Vec::new();
    for piso in pisos.iter().rev() {
        let suya =
            |f: &&crate::etabs::FuerzaDePiso| f.caso == caso && normal(&f.piso) == normal(piso);
        if let Some(fila) = g.fuerzas_de_piso.iter().find(suya) {
            momentos.push((*piso, fila.t - encima));
            encima = fila.t;
        }
    }
    let mayor = momentos.iter().map(|(_, m)| m.abs()).fold(0.0, f64::max);
    let pisos_con = |positivo: bool| {
        let con_momento = momentos
            .iter()
            .filter(|(_, m)| m.abs() > SIN_TORSOR * mayor);
        let de_ese_signo = con_momento.filter(|(_, m)| (*m > 0.0) == positivo);
        de_ese_signo
            .map(|(piso, _)| format!("«{piso}»"))
            .collect::<Vec<String>>()
    };
    let (a_favor, en_contra) = (pisos_con(true), pisos_con(false));
    if a_favor.is_empty() || en_contra.is_empty() {
        return Some(());
    }
    let pisos = if a_favor.len() < en_contra.len() {
        a_favor
    } else {
        en_contra
    };
    r.falta(
        "torsión accidental",
        format!(
            "el momento del caso «{caso}» cambia de signo entre pisos: el de {} va al revés que \
             el de los demás (es lo que crece su torsor de un piso al de abajo). Un caso de torsión accidental gira todos los pisos en el mismo sentido",
            pisos.join(", ")
        ),
        "un caso de torsión con el momento del 5 % de cada nivel aplicado en un solo sentido, y \
         su «Story Forces»",
    )
}
