//! Qué tiene el modelo: niveles, materiales, secciones, cargas y combinaciones.

use std::collections::{BTreeSet, HashSet};

use super::campos::{
    AREA, ASIG_AREA, ASIG_PORTICO, CARGAS_LOSA, CASOS, COMBOS, CONCRETOS, FUENTE_MASA, MATERIALES,
    PATRONES, PISOS, PORTICO,
};
use super::contrato::{Combinacion, Etabs, Mapa, Patron, SeccionArea, SeccionPortico};
use super::tablas::{Fila, Tablas};

pub(super) fn completar(e: Etabs, t: &Tablas) -> Etabs {
    let patterns: Vec<Patron> = t.filas(PATRONES).map(patron).collect();
    let concretos = t
        .filas(MATERIALES)
        .filter(|f| f.texto("Type") == "Concrete");
    let fuentes = t
        .filas(FUENTE_MASA)
        .filter(|f| f.crudo("LoadPattern").is_some());
    Etabs {
        stories: t
            .filas(PISOS)
            .map(|f| (propio(&f, "Story"), f.o_cero("Height")))
            .collect(),
        concretos: concretos.map(|f| propio(&f, "Material")).collect(),
        fc: t
            .filas(CONCRETOS)
            .map(|f| (propio(&f, "Material"), f.o_cero("Fc")))
            .collect(),
        frame: t
            .filas(PORTICO)
            .map(|f| (propio(&f, "Name"), seccion_portico(f)))
            .collect(),
        area: t.filas(AREA).map(seccion_area).collect(),
        frame_en_uso: en_uso(t, ASIG_PORTICO, PORTICO),
        area_en_uso: en_uso(t, ASIG_AREA, AREA),
        tiene_viento: tiene_viento(t, &patterns),
        patterns,
        loadsets: t
            .arrastrando(CARGAS_LOSA, "Name")
            .map(|(n, f)| {
                (
                    n.to_owned(),
                    propio(&f, "LoadPattern"),
                    f.o_cero("LoadValue"),
                )
            })
            .collect(),
        mass_source: fuentes
            .map(|f| (propio(&f, "LoadPattern"), f.o_cero("Multiplier")))
            .collect(),
        cases: t
            .filas(CASOS)
            .map(|f| (propio(&f, "Name"), propio(&f, "Type")))
            .collect(),
        combos: combinaciones(t),
        ..e
    }
}

/// Si el modelo define viento. Sin la tabla de patrones no se sabe, y tampoco si hay patrones de
/// tipo «Other», que es como se cargan a mano muchos vientos.
fn tiene_viento(t: &Tablas, patrones: &[Patron]) -> Option<bool> {
    let de_tipo = |tipo: &str| patrones.iter().any(|p| p.tipo.to_lowercase() == tipo);
    if !t.tiene(PATRONES) {
        None
    } else if de_tipo("wind") {
        Some(true)
    } else if de_tipo("other") {
        None
    } else {
        Some(false)
    }
}

fn propio(f: &Fila, clave: &str) -> String {
    f.texto(clave).to_owned()
}

fn patron(f: Fila) -> Patron {
    Patron {
        name: propio(&f, "Name"),
        auto: propio(&f, "IsAuto"),
        tipo: propio(&f, "Type"),
        sw: propio(&f, "SelfWtMult"),
        autoload: propio(&f, "AutoLoad"),
    }
}

fn seccion_portico(f: Fila) -> SeccionPortico {
    SeccionPortico {
        mat: propio(&f, "Material"),
        shape: propio(&f, "Shape"),
        area: f.o_cero("Area"),
        i33: f.o_cero("I33"),
        i22: f.o_cero("I22"),
        m_j: f.numero("JMod"),
        m_i33: f.numero("I3Mod"),
        m_i22: f.numero("I2Mod"),
    }
}

fn seccion_area(f: Fila) -> SeccionArea {
    SeccionArea {
        name: propio(&f, "Name"),
        tipo: propio(&f, "Type"),
        elem: propio(&f, "AnalType"),
        mat: propio(&f, "Material"),
        t: f.o_cero("TotalThick"),
    }
}

/// Secciones definidas que aparecen en alguna asignación. Como en el Python, vale el nombre en
/// cualquier columna de la fila.
fn en_uso(t: &Tablas, asignaciones: &str, secciones: &str) -> Option<Vec<String>> {
    if !t.tiene(asignaciones) {
        return None;
    }
    let definidas: HashSet<&str> = t.filas(secciones).map(|f| f.texto("Name")).collect();
    let usadas: BTreeSet<&str> = t
        .filas(asignaciones)
        .flat_map(|f| f.textos())
        .filter(|v| definidas.contains(v))
        .collect();
    Some(usadas.into_iter().map(str::to_owned).collect())
}

fn combinaciones(t: &Tablas) -> Mapa<Combinacion> {
    let mut combos = Mapa::new();
    for (nombre, f) in t.arrastrando(COMBOS, "Name") {
        let combo = combos
            .entry(nombre.to_owned())
            .or_insert_with(|| Combinacion {
                tipo: propio(&f, "Type"),
                terms: Vec::new(),
                nota: propio(&f, "Notes"),
            });
        if f.crudo("LoadName").is_some() {
            combo.terms.push((propio(&f, "LoadName"), f.o_cero("SF")));
        }
    }
    combos
}
