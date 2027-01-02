//! Que las tablas sueltas y el libro sean del mismo modelo, y de la misma versión.
//!
//! Todo nudo que nombra un paño o una barra tiene que estar en «Point Object Connectivity», y
//! el largo que la tabla da a cada columna, viga o riostra tiene que ser la distancia entre sus
//! nudos. Si todas las distancias son el largo por un mismo factor de unidades, lo que está mal
//! es la unidad declarada.

use crate::{ErrorNucleo, Resultado};

use super::{Barra, Sismica, COLUMNAS, LOSAS, PUNTOS, RIOSTRAS, VIGAS};

/// Diferencia entre el largo y la distancia hasta la que casan: 10 mm o el 0.2 %.
const CASA_M: f64 = 0.010;
const CASA_RELATIVA: f64 = 0.002;
/// Cocientes entre distancia y largo que delatan una unidad mal declarada: mm, cm, pulgadas y
/// pies contra metros, y al revés.
const DE_UNIDADES: [f64; 10] = [
    1000.0, 100.0, 39.3701, 25.4, 12.0, 3.28084, 0.3048, 0.0254, 0.01, 0.001,
];

fn error(mensaje: String) -> ErrorNucleo {
    ErrorNucleo::Entrada(mensaje)
}

/// Un número de metros sin ceros de más.
fn corto(x: f64) -> String {
    let texto = format!("{x:.3}");
    texto.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// Comprueba que las tablas sueltas nombran nudos que existen y barras que miden lo que
/// separa a sus nudos. Si los nudos son los sueltos, se comprueban todas las tablas.
pub(super) fn del_mismo_modelo(s: &Sismica, sueltas: &[&'static str]) -> Resultado<()> {
    if sueltas.is_empty() || s.puntos.is_empty() {
        return Ok(());
    }
    let entra = |tabla: &str| sueltas.contains(&tabla) || sueltas.contains(&PUNTOS);
    let de_barras = |barras: &[Barra]| {
        let extremos = barras.iter().flat_map(|b| [b.i.clone(), b.j.clone()]);
        extremos.collect::<Vec<String>>()
    };
    let de_losas = s.losas.iter().flatten();
    let nombrados = [
        (
            LOSAS,
            de_losas.flat_map(|l| l.puntos.iter().cloned()).collect(),
        ),
        (COLUMNAS, de_barras(&s.columnas)),
        (VIGAS, de_barras(&s.vigas)),
        (RIOSTRAS, de_barras(&s.riostras)),
    ];
    for (tabla, nudos) in nombrados {
        if !entra(tabla) {
            continue;
        }
        let mut ajenos: Vec<&String> = nudos
            .iter()
            .filter(|n| !s.puntos.contains_key(*n))
            .collect();
        ajenos.sort();
        ajenos.dedup();
        if let Some(primero) = ajenos.first() {
            return Err(error(format!(
                "la tabla «{tabla}» nombra {} nudo(s) que no están en «{PUNTOS}», por ejemplo \
                 «{primero}»: las tablas sueltas y el libro no son del mismo modelo",
                ajenos.len()
            )));
        }
    }
    // El largo de cada barra contra la distancia entre sus nudos.
    let barras = [
        (COLUMNAS, &s.columnas),
        (VIGAS, &s.vigas),
        (RIOSTRAS, &s.riostras),
    ];
    let medidas: Vec<(&str, &Barra, f64, f64)> = barras
        .into_iter()
        .filter(|(tabla, _)| entra(tabla))
        .flat_map(|(tabla, suyas)| suyas.iter().map(move |barra| (tabla, barra)))
        .filter_map(|(tabla, barra)| {
            let largo = *s.largos_de_barra.get(&barra.nombre)?;
            let (a, b) = (s.puntos.get(&barra.i)?, s.puntos.get(&barra.j)?);
            let distancia =
                ((a.x - b.x).powi(2) + (a.y - b.y).powi(2) + (a.z - b.z).powi(2)).sqrt();
            (largo > 0.0).then_some((tabla, barra, largo, distancia))
        })
        .collect();
    let no_casa = |(_, _, largo, distancia): &&(&str, &Barra, f64, f64)| {
        (largo - distancia).abs() > CASA_M.max(CASA_RELATIVA * largo)
    };
    let mal: Vec<&(&str, &Barra, f64, f64)> = medidas.iter().filter(no_casa).collect();
    let Some((tabla, barra, largo, distancia)) = mal.first() else {
        return Ok(());
    };
    // Todas las barras con el mismo cociente, y de unidades: la unidad declarada está mal.
    let cociente = distancia / largo;
    let de_unidad = DE_UNIDADES
        .iter()
        .find(|u| (cociente / **u - 1.0).abs() <= 0.01);
    let todas = mal.len() == medidas.len()
        && mal
            .iter()
            .all(|(_, _, l, d)| ((d / l) / cociente - 1.0).abs() <= 0.01);
    if let (Some(veces), true) = (de_unidad, todas) {
        let dicho = if *veces >= 1.0 {
            format!("{veces:.0} veces")
        } else {
            format!("1/{:.0} de", 1.0 / veces)
        };
        return Err(error(format!(
            "las distancias entre los nudos son {dicho} el largo de sus barras, en las {} que \
             se pueden medir: la «unidad_de_longitud» declarada en «tablas_sueltas» no es la de \
             los archivos",
            medidas.len()
        )));
    }
    Err(error(format!(
        "la barra «{}» mide {} m en «{tabla}» y sus nudos están a {} m; no casan {} de las {} \
         barras que se pueden medir: las tablas sueltas son de otra versión del modelo que el \
         libro",
        barra.nombre,
        corto(*largo),
        corto(*distancia),
        mal.len(),
        medidas.len()
    )))
}
