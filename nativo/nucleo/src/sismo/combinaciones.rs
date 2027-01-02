//! Los factores de las combinaciones con sismo (2.4.2.1.2 y 2.4.2.1.3): la componente vertical
//! Ev = 0.2·SDS·D (2.10.6.3), el 100 % más el 30 % (2.10.7.1.1), ρ (2.10.6.2) y Ω0 (2.10.6.4).
//!
//! Las combinaciones del libro que llevan un caso espectral se contrastan una a una. Si lo traen
//! dentro de otra combinación, se abre y sus factores se multiplican. Una envolvente de
//! combinaciones no se suma: se revisa cada una de las que nombra. Lo que no se pudo abrir se
//! avisa.

use serde::Serialize;

pub use super::combinaciones_libro::ComboDelLibro;
use super::combinaciones_libro::{sin_cubrir, Esperado};
use super::escala::Escala;
use super::parametros::{Diseno, Sitio};
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::{Direccion, DIRECCIONES};
use crate::bloques::{Papel, Papeles};
use crate::etabs::{Combinacion, DisenoMuros, Etabs};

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
    /// Las combinaciones 6 y 7 que el Código pide y ninguna del libro cubre.
    pub sin_cubrir_en_el_libro: Vec<String>,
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
    let factor_de = |d: Direccion| {
        let papel = match d {
            Direccion::X => Papel::EspectralX,
            Direccion::Y => Papel::EspectralY,
        };
        papeles.de(papel).first().map_or(1.0, |c| papeles.factor(c))
    };
    let esperado = Esperado {
        muertas: papeles
            .de(Papel::Muerta)
            .iter()
            .map(|caso| (caso.as_str(), papeles.factor(caso)))
            .collect(),
        carga,
        descarga,
        casos: &casos,
        declarados: [factor_de(Direccion::X), factor_de(Direccion::Y)],
    };
    let del_libro = del_libro(e, papeles, &esperado, r);
    let mut notas = vec![
        "Para la interfaz entre el suelo y la estructura, 2.10.6.3.1 permite Ev = 0 en las \
         combinaciones 7 y 9 (p. 72 del PDF); en la 6 y en la 8 no."
            .to_owned(),
    ];
    let (del_contraste, sin_cubrir_en_el_libro) = notas_del_contraste(&del_libro, r);
    notas.extend(del_contraste);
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
        sin_cubrir_en_el_libro,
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

/// Las combinaciones que suman a esta dentro de sí con un factor distinto de cero. Vacío si
/// ninguna la usa, o si está entre las de diseño de los muros: entonces se juzga sola.
fn padres_de<'a>(e: &'a Etabs, nombre: &str) -> Vec<&'a str> {
    let de_diseno = match e.muros.as_ref().map(|m| &m.diseno) {
        Some(DisenoMuros::Disenado(d)) => d.combinaciones.iter().any(|c| c == nombre),
        _ => false,
    };
    if de_diseno {
        return Vec::new();
    }
    let la_usa = |otra: &Combinacion| {
        es_suma(otra) && otra.terms.iter().any(|(t, f)| t == nombre && *f != 0.0)
    };
    let padres = e.combos.iter().filter(|(_, otra)| la_usa(otra));
    padres.map(|(padre, _)| padre.as_str()).collect()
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
    esperado: &Esperado,
    r: &mut Registro,
) -> Vec<ComboDelLibro> {
    let espectral = |caso: &str| {
        let de = |papel| papeles.de(papel).iter().any(|c| c == caso);
        de(Papel::EspectralX) || de(Papel::EspectralY)
    };
    let (mut leidas, mut sin_abrir) = (Vec::new(), Vec::new());
    let mut piezas: Vec<(&str, &Combinacion, Vec<&str>)> = Vec::new();
    for (nombre, combo) in &e.combos {
        let anidada = combo.terms.iter().any(|(t, _)| e.combos.contains_key(t));
        // Una pieza que otra combinación suma dentro de sí se juzga ya abierta, en esa otra. No
        // es pieza si quien la nombra la lleva con factor 0, ni si el diseño la usa sola.
        let padres = padres_de(e, nombre);
        if !padres.is_empty() {
            piezas.push((nombre.as_str(), combo, padres));
            continue;
        }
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
        let mut leida = esperado.leer(nombre, anidada, &abierta);
        if !es_suma(combo) {
            // Una suma de valores absolutos o un rango de casos no es una combinación lineal.
            leida.concuerda = false;
            leida.lectura = None;
            leida.cubre = None;
            leida.desacuerdos.insert(
                0,
                format!(
                    "es de tipo «{}», que no suma sus términos con su signo: las del Código son \
                     combinaciones lineales",
                    combo.tipo.trim()
                ),
            );
        }
        if leida
            .lectura
            .as_ref()
            .is_some_and(|l| l.contains("no se reconoce"))
        {
            r.avisar(format!(
                "La combinación «{nombre}» no se reconoce entre las que se contrastan: tiene la \
                 forma de una de esfuerzos admisibles con Ω0 (2.4.3.1.3, combinaciones 11 a 13), \
                 que este cálculo no comprueba. No cuenta como incumplimiento."
            ));
        }
        leidas.push(leida);
    }
    // Una pieza mal armada se dice, con quien la usa: lleva carga muerta y sismo, y sola no es
    // una combinación del Código.
    for (nombre, combo, padres) in piezas {
        let Some(abierta) = abrir(e, combo, 1.0, 0) else {
            continue;
        };
        let con_muerta = abierta.iter().any(|(caso, _)| {
            let de_muerta = papeles.de(Papel::Muerta);
            de_muerta.iter().any(|c| c == caso)
        });
        if !con_muerta || !abierta.iter().any(|(caso, _)| espectral(caso)) {
            continue;
        }
        let leida = esperado.leer(nombre, true, &abierta);
        if !leida.concuerda {
            r.avisar(format!(
                "La combinación «{nombre}», que {} suma dentro de sí, no es por sí sola una del \
                 Código ({}). Se juzga ya abierta, dentro de quien la usa; si además se usa sola \
                 para diseñar, no vale.",
                padres
                    .iter()
                    .map(|p| format!("«{p}»"))
                    .collect::<Vec<_>>()
                    .join(" y "),
                leida.desacuerdos.join("; ")
            ));
        }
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

/// Dice si las combinaciones del libro son las calculadas y si cubren las que pide el Código.
fn notas_del_contraste(
    del_libro: &[ComboDelLibro],
    r: &mut Registro,
) -> (Vec<String>, Vec<String>) {
    if del_libro.is_empty() {
        let nota = "El libro no trae combinaciones con los casos espectrales en sus términos: no \
                    hubo con qué contrastar los factores.";
        return (vec![nota.to_owned()], Vec::new());
    }
    let mut notas = Vec::new();
    let distintas: Vec<String> = del_libro
        .iter()
        .filter(|c| !c.concuerda)
        .map(|c| format!("{} ({})", c.nombre, c.desacuerdos.join("; ")))
        .collect();
    if distintas.is_empty() {
        notas.push(format!(
            "Las {} combinaciones del libro con sismo espectral son, enteras, las calculadas.",
            del_libro.len()
        ));
    } else {
        r.avisar(format!(
            "Hay combinaciones del libro con sismo que no son las calculadas (tolerancia de \
             0.5 %): {}. Vea «combinaciones.del_libro».",
            distintas.join(" · ")
        ));
    }
    let faltan = sin_cubrir(del_libro);
    if !faltan.is_empty() {
        r.avisar(format!(
            "Las combinaciones del libro no cubren todas las que pide el Código con Ev (2.4.2.1.2 \
             y 2.10.7.1.1): falta {}.",
            faltan.join(", ")
        ));
    }
    (notas, faltan)
}
