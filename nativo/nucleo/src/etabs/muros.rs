//! Diseño de muros, por pilas.

use std::collections::BTreeSet;

use super::campos::{AREA, ASIG_AREA, ASIG_PILAS, MUROS, MUROS_COMBOS, MUROS_PREF, PILAS, TABLAS};
use super::contrato::{DisenoMuros, Mapa, Muros, MurosDisenados, Pila};
use super::mensajes::mensajes_de;
use super::tablas::{Fila, Tablas};
use crate::hojas::recortar;

const CORTANTE: &str = "Shear force exceeds maximum allowed";
/// Lo que ETABS escribe en un muro sin pila.
const NINGUNA: &str = "None";

/// `None` si el modelo no tiene pilas; si no, el diseño o el motivo de que falte.
pub(super) fn resumir(t: &Tablas) -> Option<Muros> {
    if !t.tiene(PILAS) && !t.tiene(MUROS) {
        return None;
    }
    let mut definidas: Vec<&str> = t.filas(PILAS).map(|f| f.texto("Name")).collect();
    definidas.sort_unstable();
    Some(Muros {
        pilas_definidas: propios(definidas.iter().copied()),
        sin_pila: sin_pila(t),
        diseno: if t.tiene(MUROS) {
            DisenoMuros::Disenado(Box::new(disenados(t, &definidas)))
        } else {
            DisenoMuros::SinDiseno {
                motivo: format!("el libro exportado de ETABS no trae la tabla «{MUROS}»"),
            }
        },
    })
}

fn propios<'a>(textos: impl IntoIterator<Item = &'a str>) -> Vec<String> {
    textos.into_iter().map(str::to_owned).collect()
}

/// Los valores distintos de un campo, ordenados y sin los vacíos.
fn distintos<'a>(filas: &[Fila<'a>], clave: &str) -> BTreeSet<&'a str> {
    let textos = filas.iter().map(|f| f.texto(clave));
    textos.filter(|s| !s.is_empty()).collect()
}

fn es_pila(nombre: &str) -> bool {
    !matches!(nombre, "" | NINGUNA)
}

fn sin_pila(t: &Tablas) -> usize {
    let secciones = t.filas(AREA).filter(|f| f.texto("Type") == "Wall");
    let muros: BTreeSet<&str> = secciones.map(|f| f.texto("Name")).collect();
    let asignadas = t.filas(ASIG_PILAS).filter(|f| es_pila(f.texto("PierName")));
    let con_pila: BTreeSet<&str> = asignadas.map(|f| f.texto("UniqueName")).collect();
    t.filas(ASIG_AREA)
        .filter(|f| {
            muros.contains(f.texto("SectProp")) && !con_pila.contains(f.texto("UniqueName"))
        })
        .count()
}

fn disenados(t: &Tablas, definidas: &[&str]) -> MurosDisenados {
    let mut por_pila: Mapa<Vec<Fila>> = Mapa::new();
    for f in t.filas(MUROS) {
        let pila = f.texto("Pier").to_owned();
        por_pila.entry(pila).or_default().push(f);
    }
    por_pila.sort_unstable_keys();
    let definidas: BTreeSet<&str> = definidas.iter().copied().collect();
    let nombres = t.filas(ASIG_PILAS).map(|f| f.texto("PierName"));
    let asignadas: BTreeSet<&str> = nombres.filter(|n| es_pila(n)).collect();
    // Sin asignaciones leídas no se sabe cuáles se usan: se esperan todas.
    let esperadas = if asignadas.is_empty() {
        &definidas
    } else {
        &asignadas
    };
    let sin_diseno = esperadas.iter().filter(|p| !por_pila.contains_key(**p));
    let sin_asignar = definidas
        .iter()
        .filter(|p| !asignadas.is_empty() && !asignadas.contains(**p));
    let combos = t.filas(MUROS_COMBOS);
    MurosDisenados {
        codigo: t.tabla(MUROS).map(|m| m.codigo.clone()).unwrap_or_default(),
        avisos: Vec::new(),
        preferencias: preferencias(t),
        combinaciones: propios(
            combos
                .filter(|f| f.texto("ComboType") == "Strength")
                .map(|f| f.texto("ComboName")),
        ),
        sin_diseno: propios(sin_diseno.copied()),
        sin_asignar: propios(sin_asignar.copied()),
        pilas: por_pila.iter().map(|(n, f)| (n.clone(), pila(f))).collect(),
    }
}

/// Las que trae el código, en el orden en que las usa la memoria.
fn preferencias(t: &Tablas) -> Mapa<String> {
    let definicion = TABLAS.iter().filter(|d| d.nombre == MUROS_PREF);
    let claves = definicion.flat_map(|d| d.campos).map(|c| c.clave);
    let Some(f) = t.filas(MUROS_PREF).next() else {
        return Mapa::new();
    };
    claves
        .map(|c| (c.to_owned(), f.texto(c).to_owned()))
        .filter(|(_, valor)| !valor.is_empty())
        .collect()
}

/// Envolvente de las estaciones (nivel, arriba o abajo, y tramo) de una pila.
fn pila(filas: &[Fila]) -> Pila {
    let mayor = |clave: &str| {
        let valores = filas.iter().map(|f| f.o_cero(clave));
        valores.reduce(f64::max).unwrap_or_default()
    };
    let niveles: BTreeSet<&str> = filas.iter().map(|f| f.texto("Story")).collect();
    // El tramo es el número del final: «Top Leg 2».
    let tramos: BTreeSet<&str> = filas
        .iter()
        .filter_map(|f| f.texto("PierLeg").split_whitespace().next_back())
        .collect();
    let mut p = Pila {
        secciones: propios(distintos(filas, "PierSec")),
        tipos: propios(distintos(filas, "DesignType")),
        niveles: niveles.len(),
        estaciones: filas.len(),
        tramos: tramos.len().max(1),
        largo: mayor("Length"),
        t: mayor("Thickness"),
        av: mayor("ShearAv"),
        sin_av: filas
            .iter()
            .filter(|f| f.numero("ShearAv").is_none())
            .count(),
        ..Pila::default()
    };
    for f in filas {
        sumar_estacion(&mut p, f);
    }
    p
}

fn sumar_estacion(p: &mut Pila, f: &Fila) {
    let supera = |nuevo: Option<f64>, previo: Option<f64>| {
        nuevo.is_some_and(|x| previo.is_none_or(|y| x > y))
    };
    let dc = f.numero("DCRatio");
    if supera(dc, p.dc) {
        p.dc = dc;
        p.dc_nivel = f.texto("Story").to_owned();
    }
    // Con refuerzo uniforme ETABS da las cuantías requerida y colocada, no una relación D/C.
    let requerida = f.numero("ReinfPcent");
    // La estación de mayor requerida no es siempre la que queda corta.
    let par = requerida.zip(f.numero("CurrPcent"));
    p.rho_insuficiente += usize::from(par.is_some_and(|(pide, hay)| pide > hay));
    if supera(requerida, p.rho_req) {
        p.rho_req = requerida;
        p.rho_act = f.numero("CurrPcent");
        p.rho_nivel = f.texto("Story").to_owned();
    }
    let con_borde = ["BZoneL", "BZoneR"].iter().any(|c| !f.texto(c).is_empty());
    p.zona_borde += usize::from(con_borde);
    let partes = mensajes_de(f).flat_map(|m| m.split(';').map(recortar));
    let (cortante, otros): (Vec<&str>, Vec<&str>) = partes
        .filter(|parte| !parte.is_empty())
        .partition(|parte| parte.contains(CORTANTE));
    p.cortante += usize::from(!cortante.is_empty());
    for mensaje in otros {
        *p.mensajes.entry(mensaje.to_owned()).or_default() += 1;
    }
}
