//! Avisos sobre lo que el libro no trae: la memoria saldría sin ello y conviene saberlo antes.

use std::collections::BTreeSet;

use super::campos::{
    AREA, ASIG_AREA, ASIG_PILAS, ASIG_PORTICO, CARGAS_LOSA, CASOS, COLUMNAS, COMBOS, CONCRETOS,
    FUENTE_MASA, MASA, MATERIALES, MUROS, MUROS_COMBOS, MUROS_PREF, NUDOS, PATRONES, PILAS,
    PORTICO, PROGRAMA, SISMO_AUTO, VIGAS,
};
use super::contrato::Mapa;
use super::diseno::EXCEDE;
use super::incompletas;
use super::mensajes::mensajes_de;
use super::tablas::{Fila, Tablas};
use super::vacias::PROPIEDADES;

/// Tablas sin las que la memoria sale con huecos.
#[rustfmt::skip]
const ESPERADAS: [&str; 17] = [
    PROGRAMA, MATERIALES, CONCRETOS, PORTICO, AREA, PATRONES, CARGAS_LOSA, FUENTE_MASA, CASOS,
    COMBOS, ASIG_PORTICO, ASIG_AREA, MASA, SISMO_AUTO, COLUMNAS, VIGAS, NUDOS,
];

pub(super) fn revisar(tablas: &mut Tablas) {
    let faltan: Vec<&str> = ESPERADAS
        .into_iter()
        .filter(|t| !tablas.tiene(t) && (*t != SISMO_AUTO || con_sismo_estatico(tablas)))
        .collect();
    if !faltan.is_empty() {
        tablas.avisar(format!(
            "El libro no trae estas tablas, o están vacías, y sus datos faltan: {}.",
            faltan.join(", ")
        ));
    }
    revisar_secciones(tablas);
    revisar_diseno(tablas);
    revisar_nudos(tablas);
    revisar_muros(tablas);
    incompletas::revisar(tablas);
}

/// Si algún patrón es de sismo automático. Un modelo con solo sismo espectral no los tiene, y
/// entonces el libro no trae su tabla.
fn con_sismo_estatico(tablas: &Tablas) -> bool {
    let automatico = |f: Fila| {
        let carga = f.texto("AutoLoad");
        f.texto("Type").contains("Seismic") && !carga.is_empty() && carga != "None"
    };
    !tablas.tiene(PATRONES) || tablas.filas(PATRONES).any(automatico)
}

/// Los primeros nombres de una lista que puede ser larga.
pub(super) fn ejemplos<'a>(nombres: impl IntoIterator<Item = &'a String>) -> String {
    const MAXIMO: usize = 5;
    let mut nombres = nombres.into_iter().map(String::as_str);
    let mut primeros: Vec<&str> = nombres.by_ref().take(MAXIMO).collect();
    primeros.extend(nombres.next().map(|_| "…"));
    primeros.join(", ")
}

fn revisar_secciones(tablas: &mut Tablas) {
    let de = |tabla, criterio: fn(&Fila) -> bool| -> Vec<String> {
        let filas = tablas.filas(tabla).filter(criterio);
        filas.map(|f| f.texto("Name").to_owned()).collect()
    };
    let sin_propiedades = de(PORTICO, |f| {
        PROPIEDADES.iter().all(|p| f.numero(p).is_none())
    });
    let con_columna = tablas.tabla(AREA).is_some_and(|t| t.trae("TotalThick"));
    let sin_espesor = de(AREA, |f| f.numero("TotalThick").is_none());
    if !sin_propiedades.is_empty() {
        tablas.avisar(format!(
            "Secciones de pórtico sin propiedades propias (área e inercias), que salen como «—»: {}.",
            ejemplos(&sin_propiedades)
        ));
    }
    if con_columna && !sin_espesor.is_empty() {
        tablas.avisar(format!(
            "Secciones de la tabla «{AREA}» sin «Total Thickness», que sale como «—»: {}.",
            ejemplos(&sin_espesor)
        ));
    }
}

/// Las filas de cada elemento, por su nombre y su nivel: «10 (N2)».
fn por_elemento<'a>(tablas: &'a Tablas, tabla: &str) -> Mapa<Vec<Fila<'a>>> {
    let mut elementos: Mapa<Vec<Fila>> = Mapa::new();
    let mut nombres: Mapa<String> = Mapa::new();
    for (nombre, f) in tablas.arrastrando(tabla, "UniqueName") {
        let completo = nombres
            .entry(nombre.to_owned())
            .or_insert_with(|| format!("{nombre} ({})", f.texto("Story")));
        elementos.entry(completo.clone()).or_default().push(f);
    }
    elementos
}

/// Datos de diseño que pueden venir vacíos y no deben pasar por cero.
const DE_DISENO: [(&str, &[&str]); 2] = [
    (COLUMNAS, &["PMMRatio", "As"]),
    (VIGAS, &["AsTop", "AsBot", "VRebar"]),
];

fn revisar_diseno(tablas: &mut Tablas) {
    let mut avisos = Vec::new();
    for (nombre, claves) in DE_DISENO {
        let Some(tabla) = tablas.tabla(nombre) else {
            continue;
        };
        let elementos = por_elemento(tablas, nombre);
        for clave in claves.iter().filter(|c| tabla.trae(c)) {
            let con_vacias = elementos
                .iter()
                .filter(|(_, filas)| filas.iter().any(|f| f.numero(clave).is_none()));
            let nombres: Vec<&String> = con_vacias.map(|(n, _)| n).collect();
            if !nombres.is_empty() {
                avisos.push(format!(
                    "En la tabla «{}», {} de {} elementos traen «{clave}» vacía en alguna estación: {}. La memoria \
                     pone «—» si falta en todo el grupo; si no, el máximo de las estaciones que lo tienen.",
                    tabla.titulo(),
                    nombres.len(),
                    elementos.len(),
                    ejemplos(nombres.iter().copied())
                ));
            }
        }
    }
    tablas.avisos.extend(avisos);
}

/// Nudos a los que ETABS no da alguna de las dos relaciones ni dice que la excedan.
fn revisar_nudos(tablas: &mut Tablas) {
    let Some(tabla) = tablas.tabla(NUDOS) else {
        return;
    };
    let falta = |filas: &[Fila], claves: [&str; 2]| {
        claves.iter().any(|c| tabla.trae(c))
            && filas
                .iter()
                .all(|f| claves.iter().all(|c| f.numero(c).is_none()))
    };
    let excede = |filas: &[Fila]| {
        let mut mensajes = filas.iter().flat_map(mensajes_de);
        mensajes.any(|m| m.contains(EXCEDE))
    };
    let nudos = por_elemento(tablas, NUDOS);
    let sin_verificar = nudos.iter().filter(|(_, filas)| {
        let sin_capacidad = falta(filas, ["BCMajRatio", "BCMinRatio"]) && !excede(filas);
        sin_capacidad || falta(filas, ["JSMajRatio", "JSMinRatio"])
    });
    let nombres: BTreeSet<&String> = sin_verificar.map(|(n, _)| n).collect();
    if nombres.is_empty() {
        return;
    }
    let aviso = format!(
        "En la tabla «{}», {} de {} nudos no traen la relación de capacidad o la de cortante, y ETABS no los da por \
         verificados: {}.",
        tabla.titulo(),
        nombres.len(),
        nudos.len(),
        ejemplos(nombres)
    );
    tablas.avisar(aviso);
}

fn revisar_muros(tablas: &mut Tablas) {
    if !tablas.tiene(PILAS) && !tablas.tiene(MUROS) {
        if tablas.filas(AREA).any(|f| f.texto("Type") == "Wall") {
            tablas.avisar(format!(
                "El modelo define secciones de muro y el libro no trae «{PILAS}»: si los muros tienen pilas, la memoria sale sin ellos."
            ));
        }
        return;
    }
    if !tablas.tiene(ASIG_PILAS) {
        tablas.avisar(format!(
            "El libro no trae «{ASIG_PILAS}»: todos los muros se cuentan como si no tuvieran pila asignada."
        ));
    }
    if !tablas.tiene(MUROS) {
        return;
    }
    for t in [PILAS, MUROS_PREF, MUROS_COMBOS] {
        if !tablas.tiene(t) {
            tablas.avisar(format!(
                "El libro no trae «{t}», del diseño de muros: ese dato queda vacío."
            ));
        }
    }
    let sin_flexion = |f: Fila| f.numero("DCRatio").is_none() && f.numero("ReinfPcent").is_none();
    if tablas.filas(MUROS).all(sin_flexion) {
        tablas.avisar(format!(
            "La tabla «{MUROS}» no trae ni la relación D/C ni la cuantía requerida de ninguna pila."
        ));
    }
}
