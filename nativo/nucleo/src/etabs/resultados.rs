//! Qué dio el análisis: masas, sismo estático, reacciones, derivas, cortantes y modos.

use super::campos::{BASE, CORTANTES, DERIVAS, MASA, MODAL, SISMO_AUTO};
use super::contrato::{Etabs, Mapa, Modo, Reaccion, SismoEstatico};
use super::tablas::{Fila, Tablas};

pub(super) fn completar(e: Etabs, t: &Tablas) -> Etabs {
    Etabs {
        mass_story: t
            .filas(MASA)
            .map(|f| (f.texto("Story").to_owned(), f.o_cero("UX"), f.o_cero("UY")))
            .collect(),
        auto_seis: sismo_estatico(t),
        base: reacciones(t),
        drift: derivas(t),
        shear: cortantes(t),
        modal: t.filas(MODAL).map(modo).collect(),
        casos_modales: casos_modales(t),
        ..e
    }
}

fn casos_modales(t: &Tablas) -> Vec<String> {
    let casos = t.filas(MODAL).map(|f| f.texto("Case").to_owned());
    let casos: Vec<String> = casos.collect();
    let completos = casos.iter().all(|c| !c.is_empty());
    casos.into_iter().filter(|_| completos).collect()
}

/// ETABS reparte un patrón en variantes, «Qx(1/2)»; de cada dato vale el primero que aparezca.
fn sismo_estatico(t: &Tablas) -> Mapa<SismoEstatico> {
    let mut sismos: Mapa<SismoEstatico> = Mapa::new();
    for f in t.filas(SISMO_AUTO) {
        let nombre = sin_variante(f.texto("Name"));
        let s = sismos.entry(nombre.to_owned()).or_default();
        s.c = s.c.or(f.numero("C"));
        s.w = s.w.or(f.numero("WeightUsed"));
        s.v = s.v.or(f.numero("BaseShear"));
    }
    sismos
}

/// El patrón de una variante: «Qx» de «Qx(1/2)». Otro paréntesis es parte del nombre: «S(X)» y
/// «S(Y)» son dos patrones.
fn sin_variante(nombre: &str) -> &str {
    let cifras = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let partes = nombre.rsplit_once('(').filter(|(base, _)| !base.is_empty());
    let variante =
        partes.and_then(|(base, resto)| Some((base, resto.strip_suffix(')')?.split_once('/')?)));
    match variante {
        Some((base, (n, de))) if cifras(n) && cifras(de) => base,
        _ => nombre,
    }
}

fn reacciones(t: &Tablas) -> Mapa<Vec<Reaccion>> {
    let mut base: Mapa<Vec<Reaccion>> = Mapa::new();
    for f in t.filas(BASE) {
        let caso = base.entry(f.texto("OutputCase").to_owned()).or_default();
        caso.push(Reaccion {
            step: f.texto("StepType").to_owned(),
            fx: f.o_cero("FX"),
            fy: f.o_cero("FY"),
            fz: f.o_cero("FZ"),
        });
    }
    base
}

fn derivas(t: &Tablas) -> Mapa<f64> {
    let mut derivas = Mapa::new();
    for f in t.filas(DERIVAS) {
        let clave = [
            f.texto("Story"),
            f.texto("OutputCase"),
            f.texto("Direction"),
        ]
        .join("|");
        let maxima: &mut f64 = derivas.entry(clave).or_default();
        *maxima = maxima.max(f.o_cero("Drift").abs());
    }
    derivas
}

fn cortantes(t: &Tablas) -> Mapa<[f64; 2]> {
    let mut cortantes = Mapa::new();
    let al_pie = |f: &Fila| f.texto("Location") == "Bottom";
    for f in t.filas(CORTANTES).filter(al_pie) {
        let clave = [f.texto("Story"), f.texto("OutputCase")].join("|");
        let maximos: &mut [f64; 2] = cortantes.entry(clave).or_default();
        for (maximo, campo) in maximos.iter_mut().zip(["VX", "VY"]) {
            *maximo = maximo.max(f.o_cero(campo).abs());
        }
    }
    cortantes
}

fn modo(f: Fila) -> Modo {
    Modo {
        modo: f.o_cero("Mode") as i64,
        periodo: f.o_cero("Period"),
        ux: f.o_cero("UX"),
        uy: f.o_cero("UY"),
        uz: f.o_cero("UZ"),
        suma_ux: f.o_cero("SumUX"),
        suma_uy: f.o_cero("SumUY"),
        suma_uz: f.o_cero("SumUZ"),
        rx: f.o_cero("RX"),
        ry: f.o_cero("RY"),
        rz: f.o_cero("RZ"),
    }
}
