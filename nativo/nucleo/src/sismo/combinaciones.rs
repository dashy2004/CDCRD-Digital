//! Los factores de las combinaciones con sismo (2.4.2.1.2 y 2.4.2.1.3): la componente vertical
//! Ev = 0.2·SDS·D (2.10.6.3), el 100 % más el 30 % (2.10.7.1.1), ρ (2.10.6.2) y Ω0 (2.10.6.4).
//!
//! Las combinaciones del libro que llevan un caso espectral se contrastan una a una. Si lo traen
//! dentro de otra combinación, se abre y sus factores se multiplican. Una envolvente de
//! combinaciones no se suma: se revisa cada una de las que nombra. Lo que no se pudo abrir se
//! avisa.

use serde::Serialize;

use super::escala::Escala;
use super::parametros::{Diseno, Sitio};
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::peso::TOLERANCIA;
use super::{Direccion, DIRECCIONES};
use crate::bloques::{Papel, Papeles};
use crate::etabs::{Combinacion, Etabs};

const VERTICAL: Cita = cita("2.10.6.3", "ecuación 17", 72);
const HORIZONTAL: Cita = cita("2.10.6.2", "ecuación 16", 71);
const SOBRERRESISTENCIA: Cita = cita("2.10.6.4", "ecuación 20", 72);
const ORTOGONAL: Cita = cita("2.10.7.1.1", "", 73);
const CON_SISMO: Cita = cita("2.4.2.1.2", "combinaciones 6 y 7", 28);

/// Fracción de SDS que es la componente vertical (ecuación 17).
const FRACCION_VERTICAL: f64 = 0.2;
/// Parte de la dirección ortogonal que acompaña al 100 % (2.10.7.1.1).
const FRACCION_ORTOGONAL: f64 = 0.3;
/// Factores de la carga muerta en las combinaciones 6 y 7 (2.4.2.1.2).
const MUERTA_QUE_CARGA: f64 = 1.2;
const MUERTA_QUE_DESCARGA: f64 = 0.9;
/// Tipo de las combinaciones de ETABS que suman sus términos.
const TIPO_QUE_SUMA: &str = "Linear Add";
/// Profundidad hasta la que se sigue una combinación dentro de otra.
const ANIDAMIENTO_MAXIMO: usize = 8;

/// Los factores de un caso espectral en las combinaciones.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FactoresDelCaso {
    pub direccion: &'static str,
    pub caso: String,
    /// ρ × factor de escala.
    pub al_100: f64,
    /// 0.3 × ρ × factor de escala.
    pub al_30: f64,
    /// Ω0 × factor de escala, con ρ = 1 (2.10.5.1.1, caso 6).
    pub con_omega_al_100: f64,
    pub con_omega_al_30: f64,
}

/// Una combinación del libro que lleva un caso espectral, y cómo se lee.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComboDelLibro {
    pub nombre: String,
    /// Si nombra a otras combinaciones, que se abrieron para leer sus casos.
    pub anidada: bool,
    /// Caso, factor y a qué corresponde; `None` si no corresponde a nada de lo calculado.
    pub terminos: Vec<(String, f64, Option<String>)>,
    pub concuerda: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Combinaciones {
    /// Ev como fracción de la carga muerta: 0.2·SDS.
    pub ev_sobre_d: f64,
    /// Factor final de la carga muerta en la combinación 6: 1.2 + 0.2·SDS.
    pub muerta_con_ev_que_carga: f64,
    /// En la combinación 7: 0.9 − 0.2·SDS.
    pub muerta_con_ev_que_descarga: f64,
    /// `None` si falta ρ: entonces no hay factores de los casos.
    pub rho: Option<f64>,
    pub omega0: f64,
    pub fraccion_ortogonal: f64,
    /// Uno por dirección con factor de escala calculado.
    pub casos: Vec<FactoresDelCaso>,
    pub expresiones: Vec<String>,
    pub del_libro: Vec<ComboDelLibro>,
    pub notas: Vec<String>,
    pub pasos: Vec<Paso>,
    pub citas: Vec<Cita>,
}

pub(super) fn combinaciones(
    e: &Etabs,
    papeles: &Papeles,
    s: &Sitio,
    ds: &Diseno,
    escalas: [Option<&Escala>; 2],
    r: &mut Registro,
) -> Combinaciones {
    let sds = s.parametros.sds;
    let ev = FRACCION_VERTICAL * sds;
    let (carga, descarga) = (MUERTA_QUE_CARGA + ev, MUERTA_QUE_DESCARGA - ev);
    let casos: Vec<FactoresDelCaso> = DIRECCIONES
        .into_iter()
        .filter_map(|d| Some(factores_del_caso(d, escalas[d.indice()]?, ds.rho?, ds)))
        .collect();
    let esperados = esperados(papeles, &casos, carga, descarga);
    let del_libro = del_libro(e, papeles, &esperados, r);
    let mut notas = vec![
        "Para la interfaz entre el suelo y la estructura, 2.10.6.3.1 permite Ev = 0 en las \
         combinaciones 7 y 9."
            .to_owned(),
    ];
    notas.extend(nota_del_contraste(&del_libro, r));
    Combinaciones {
        ev_sobre_d: ev,
        muerta_con_ev_que_carga: carga,
        muerta_con_ev_que_descarga: descarga,
        rho: ds.rho,
        omega0: ds.omega0,
        fraccion_ortogonal: FRACCION_ORTOGONAL,
        expresiones: expresiones(carga, descarga, &casos),
        casos,
        del_libro,
        notas,
        pasos: pasos(sds, ev, carga, descarga),
        citas: vec![CON_SISMO, HORIZONTAL, SOBRERRESISTENCIA, ORTOGONAL],
    }
}

fn factores_del_caso(d: Direccion, escala: &Escala, rho: f64, ds: &Diseno) -> FactoresDelCaso {
    FactoresDelCaso {
        direccion: d.letra(),
        caso: escala.caso.clone(),
        al_100: rho * escala.factor,
        al_30: FRACCION_ORTOGONAL * rho * escala.factor,
        con_omega_al_100: ds.omega0 * escala.factor,
        con_omega_al_30: FRACCION_ORTOGONAL * ds.omega0 * escala.factor,
    }
}

fn pasos(sds: f64, ev: f64, carga: f64, descarga: f64) -> Vec<Paso> {
    vec![
        paso(
            "Componente vertical del sismo",
            "Ev = 0.2·SDS·D",
            format!("0.2 × {} × D", n(sds)),
            ev,
            "·D",
            VERTICAL,
        ),
        paso(
            "Carga muerta en la combinación 6",
            "1.2·D + Ev = (1.2 + 0.2·SDS)·D",
            format!("1.2 + {}", n(ev)),
            carga,
            "·D",
            CON_SISMO,
        ),
        paso(
            "Carga muerta en la combinación 7",
            "0.9·D − Ev = (0.9 − 0.2·SDS)·D",
            format!("0.9 − {}", n(ev)),
            descarga,
            "·D",
            CON_SISMO,
        ),
    ]
}

/// Las cuatro combinaciones con sismo, con los números puestos.
fn expresiones(carga: f64, descarga: f64, casos: &[FactoresDelCaso]) -> Vec<String> {
    let [x, y] = casos else {
        return Vec::new();
    };
    let sismo = |a: f64, b: f64| format!("{}·{} ± {}·{}", n(a), x.caso, n(b), y.caso);
    let pares = [(x.al_100, y.al_30), (x.al_30, y.al_100)];
    let con = |muerta: f64, viva: &str| {
        pares.map(|(a, b)| format!("{}·D{viva} ± ({})", n(muerta), sismo(a, b)))
    };
    let (seis, siete) = (con(carga, " + L"), con(descarga, ""));
    seis.into_iter().chain(siete).collect()
}

/// A qué puede corresponder el factor de cada caso en una combinación con sismo.
fn esperados(
    papeles: &Papeles,
    casos: &[FactoresDelCaso],
    carga: f64,
    descarga: f64,
) -> Vec<(String, String, f64)> {
    let de_muerta = [
        ("1.2 + 0.2·SDS, combinación 6", carga),
        ("0.9 − 0.2·SDS, combinación 7", descarga),
        ("1.2, con Ev = 0", MUERTA_QUE_CARGA),
        ("0.9, con Ev = 0 (2.10.6.3.1)", MUERTA_QUE_DESCARGA),
    ];
    let muertas = papeles.de(Papel::Muerta).iter().flat_map(|caso| {
        let factor = papeles.factor(caso);
        de_muerta.map(|(lectura, valor)| (caso.clone(), lectura.to_owned(), factor * valor))
    });
    let espectrales = casos.iter().flat_map(|c| {
        [
            ("100 %: ρ × escala", c.al_100),
            ("30 %: 0.3 × ρ × escala", c.al_30),
            ("100 % con Ω0: Ω0 × escala", c.con_omega_al_100),
            ("30 % con Ω0: 0.3 × Ω0 × escala", c.con_omega_al_30),
        ]
        .map(|(lectura, valor)| (c.caso.clone(), lectura.to_owned(), valor))
    });
    muertas.chain(espectrales).collect()
}

/// Si la combinación suma sus términos; una envolvente o una raíz de cuadrados no.
fn es_suma(combo: &Combinacion) -> bool {
    let tipo = combo.tipo.trim();
    tipo.is_empty() || tipo.eq_ignore_ascii_case(TIPO_QUE_SUMA)
}

/// Los términos de una combinación con las que nombra ya abiertas: caso y factor acumulado.
/// `None` si dentro hay una que no suma, o si se nombran en círculo o a demasiada profundidad.
fn abrir(e: &Etabs, combo: &Combinacion, factor: f64, nivel: usize) -> Option<Vec<(String, f64)>> {
    if nivel > ANIDAMIENTO_MAXIMO {
        return None;
    }
    let mut terminos: Vec<(String, f64)> = Vec::new();
    for (nombre, propio) in &combo.terms {
        let suyos = match e.combos.get(nombre) {
            Some(otra) if es_suma(otra) => abrir(e, otra, factor * propio, nivel + 1)?,
            Some(_) => return None,
            None => vec![(nombre.clone(), factor * propio)],
        };
        for (caso, valor) in suyos {
            match terminos.iter_mut().find(|(c, _)| *c == caso) {
                Some(ya) => ya.1 += valor,
                None => terminos.push((caso, valor)),
            }
        }
    }
    Some(terminos)
}

fn del_libro(
    e: &Etabs,
    papeles: &Papeles,
    esperados: &[(String, String, f64)],
    r: &mut Registro,
) -> Vec<ComboDelLibro> {
    let espectral = |caso: &str| {
        let de = |papel| papeles.de(papel).iter().any(|c| c == caso);
        de(Papel::EspectralX) || de(Papel::EspectralY)
    };
    let (mut leidas, mut sin_abrir) = (Vec::new(), Vec::new());
    for (nombre, combo) in &e.combos {
        let anidada = combo.terms.iter().any(|(t, _)| e.combos.contains_key(t));
        if anidada && !es_suma(combo) {
            // Una envolvente: cada combinación que nombra se revisa por su cuenta.
            continue;
        }
        let Some(abierta) = abrir(e, combo, 1.0, 0) else {
            sin_abrir.push(nombre.as_str());
            continue;
        };
        if !abierta.iter().any(|(caso, _)| espectral(caso)) {
            continue;
        }
        let terminos: Vec<(String, f64, Option<String>)> = abierta
            .iter()
            .filter(|(caso, _)| esperados.iter().any(|(c, _, _)| c == caso))
            .map(|(caso, factor)| (caso.clone(), *factor, lectura(esperados, caso, *factor)))
            .collect();
        leidas.push(ComboDelLibro {
            nombre: nombre.clone(),
            anidada,
            concuerda: terminos.iter().all(|(_, _, lectura)| lectura.is_some()),
            terminos,
        });
    }
    if !sin_abrir.is_empty() {
        r.avisar(format!(
            "No se revisaron estas combinaciones del libro, porque nombran a otras que no suman \
             sus términos, en círculo o a más de {ANIDAMIENTO_MAXIMO} niveles: {}.",
            sin_abrir.join("; ")
        ));
    }
    leidas
}

/// Lo que ese factor es, si coincide con alguno de los esperados para el caso. El signo no cuenta.
fn lectura(esperados: &[(String, String, f64)], caso: &str, factor: f64) -> Option<String> {
    let suyo = |valor: f64| valor != 0.0 && (factor.abs() / valor - 1.0).abs() <= TOLERANCIA;
    let mut del_caso = esperados.iter().filter(|(c, _, _)| c == caso);
    del_caso
        .find(|(_, _, valor)| suyo(*valor))
        .map(|(_, lectura, _)| lectura.clone())
}

fn nota_del_contraste(del_libro: &[ComboDelLibro], r: &mut Registro) -> Option<String> {
    if del_libro.is_empty() {
        return Some(
            "El libro no trae combinaciones con los casos espectrales en sus términos: no hubo con \
             qué contrastar los factores."
                .to_owned(),
        );
    }
    let distintas: Vec<&str> = del_libro
        .iter()
        .filter(|c| !c.concuerda)
        .map(|c| c.nombre.as_str())
        .collect();
    if distintas.is_empty() {
        return Some(format!(
            "Las {} combinaciones del libro con sismo espectral llevan los factores calculados.",
            del_libro.len()
        ));
    }
    r.avisar(format!(
        "Hay combinaciones del libro cuyos factores de carga muerta o de sismo no son los \
         calculados (tolerancia de 0.5 %): {}. Vea «combinaciones.del_libro».",
        distintas.join("; ")
    ));
    None
}
