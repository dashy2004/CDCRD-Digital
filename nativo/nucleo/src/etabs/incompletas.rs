//! Señales de que el libro se exportó a medias: casos definidos sin resultados y elementos de
//! hormigón sin diseño.

use std::collections::BTreeSet;

use super::avisos::ejemplos;
use super::campos::{
    ASIG_PORTICO, BASE, CASOS, COLUMNAS, COMBOS, CORTANTES, DERIVAS, MATERIALES, PORTICO, VIGAS,
};
use super::contrato::Mapa;
use super::tablas::Tablas;

/// Los tipos de caso que no dan reacciones ni cortantes. Un «Linear Modal History» sí los da.
fn da_reacciones(tipo: &str) -> bool {
    !tipo.starts_with("Modal") && !tipo.contains("Buckling") && !tipo.contains("Hyperstatic")
}

/// ETABS no escribe las derivas nulas. Solo se echan de menos las de un caso cuyo cortante
/// llegue a esta parte del mayor: por debajo, el movimiento es el de una carga de gravedad.
const CORTANTE_APRECIABLE: f64 = 0.01;

pub(super) fn revisar(tablas: &mut Tablas) {
    let avisos = [
        casos_sin_filas(tablas),
        elementos_sin_diseno(tablas).into_iter().collect(),
    ];
    tablas.avisos.extend(avisos.concat());
}

/// Los casos y combinaciones con filas en una tabla de resultados.
fn con_filas<'a>(t: &'a Tablas, tabla: &str) -> BTreeSet<&'a str> {
    t.filas(tabla).map(|f| f.texto("OutputCase")).collect()
}

fn casos_sin_filas(t: &Tablas) -> Vec<String> {
    let casos = t.filas(CASOS).filter(|f| da_reacciones(f.texto("Type")));
    // Las combinaciones no hacen falta para la memoria: solo importa que no estén a medias.
    let combinaciones: BTreeSet<&str> = t.filas(COMBOS).map(|f| f.texto("Name")).collect();
    let en_resultados: BTreeSet<&str> = [BASE, DERIVAS, CORTANTES]
        .iter()
        .flat_map(|tabla| con_filas(t, tabla))
        .collect();
    let esperados: Vec<&str> = casos
        .map(|f| f.texto("Name"))
        .chain(combinaciones.intersection(&en_resultados).copied())
        .filter(|n| !n.is_empty())
        .collect();
    let laterales = con_cortante(t);
    [BASE, CORTANTES, DERIVAS]
        .into_iter()
        .filter(|tabla| t.tiene(tabla))
        .filter_map(|tabla| {
            let hay = con_filas(t, tabla);
            let faltan: Vec<String> = esperados
                .iter()
                .filter(|n| !hay.contains(**n) && (tabla != DERIVAS || laterales.contains(**n)))
                .map(|n| (*n).to_owned())
                .collect();
            (!faltan.is_empty()).then(|| {
                format!(
                    "La tabla «{tabla}» no trae filas de {} caso(s) que el modelo define o usa en otra tabla: {}. Si \
                     se exportó sin seleccionar todos los casos de carga, expórtela de nuevo.",
                    faltan.len(),
                    ejemplos(&faltan)
                )
            })
        })
        .collect()
}

/// Casos con un cortante de piso apreciable.
fn con_cortante(t: &Tablas) -> BTreeSet<&str> {
    let mut maximos: Mapa<f64> = Mapa::new();
    for f in t.filas(CORTANTES) {
        let maximo = maximos.entry(f.texto("OutputCase").to_owned()).or_default();
        *maximo = maximo.max(f.o_cero("VX").abs()).max(f.o_cero("VY").abs());
    }
    let mayor = maximos.values().copied().fold(0.0, f64::max);
    let apreciable = |caso: &str| {
        let suyo = maximos.get(caso).copied().unwrap_or_default();
        suyo > 0.0 && suyo >= mayor * CORTANTE_APRECIABLE
    };
    let casos = con_filas(t, CORTANTES).into_iter();
    casos.filter(|c| apreciable(c)).collect()
}

/// Elementos con sección de hormigón que no están en el diseño de columnas ni en el de vigas.
fn elementos_sin_diseno(t: &Tablas) -> Option<String> {
    // Si falta una de las dos tablas ya hay un aviso, y no se sabe cuáles serían suyos.
    if !t.tiene(COLUMNAS) || !t.tiene(VIGAS) {
        return None;
    }
    let nombres = |tabla, clave, valor: &dyn Fn(&str) -> bool, nombre| -> BTreeSet<&str> {
        let filas = t.filas(tabla).filter(|f| valor(f.texto(clave)));
        filas.map(|f| f.texto(nombre)).collect()
    };
    let hormigones = nombres(MATERIALES, "Type", &|x| x == "Concrete", "Material");
    let secciones = nombres(PORTICO, "Material", &|x| hormigones.contains(x), "Name");
    let disenados: BTreeSet<&str> = [COLUMNAS, VIGAS]
        .iter()
        .flat_map(|tabla| t.arrastrando(tabla, "UniqueName"))
        .map(|(nombre, _)| nombre)
        .collect();
    let de_hormigon = t
        .filas(ASIG_PORTICO)
        .filter(|f| secciones.contains(f.texto("SectProp")) && !f.texto("UniqueName").is_empty());
    let (hechos, faltan): (Vec<_>, Vec<_>) =
        de_hormigon.partition(|f| disenados.contains(f.texto("UniqueName")));
    if faltan.is_empty() {
        return None;
    }
    let faltan: Vec<String> = faltan
        .iter()
        .map(|f| format!("{} ({})", f.texto("UniqueName"), f.texto("Story")))
        .collect();
    Some(format!(
        "{} de {} elementos con sección de hormigón no están en las tablas de diseño de columnas ni de vigas: {}. \
         Compruebe si están excluidos del diseño o si falta correrlo.",
        faltan.len(),
        faltan.len() + hechos.len(),
        ejemplos(&faltan)
    ))
}
