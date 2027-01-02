//! La unidad declarada de los desplazamientos que vienen en archivos, contrastada con el libro.
//!
//! Un CSV no trae la fila de unidades y la unidad se declara en el proyecto. Si se declara mal,
//! todos los desplazamientos salen mil veces menores o mayores y el giro y las derivas cumplen
//! o incumplen sin razón. Se cruza con la tabla «Story Max Over Avg Displacements» del libro,
//! que sí trae su unidad: el mayor desplazamiento de los nudos de cada piso, en cada caso y
//! dirección, tiene que ser el que da el libro. Decide la mediana de todas las filas.

use super::pasos::Registro;
use super::peso::normal;
use crate::etabs::{Etabs, Sismica};
use crate::{ErrorNucleo, Resultado};

/// Entre estos cocientes las dos fuentes dicen lo mismo: un cambio de unidad da 2.54 o más.
const MISMA_UNIDAD: [f64; 2] = [0.5, 2.0];
const TABLA: &str = "tabla «Story Max Over Avg Displacements» o «Story Drifts» de ETABS, con los \
                     casos estáticos";
const DE_MAXIMOS: &str = "«Story Max Over Avg Displacements» (el mayor desplazamiento de los \
                          nudos de cada piso)";
const DE_DERIVAS: &str = "«Story Drifts» (la mayor deriva de las columnas de cada piso)";

pub(super) fn contrastar(e: &Etabs, g: &Sismica, r: &mut Registro) -> Resultado<()> {
    let Some(unidad) = &g.unidad_declarada else {
        return Ok(());
    };
    // Un cociente por cada fila de la tabla: el mayor desplazamiento de los nudos de ese piso
    // en los archivos entre el máximo que el libro da para el piso.
    let mut cocientes: Vec<(f64, &str, &str, &str)> = Vec::new();
    for fila in g.max_sobre_promedio.iter().filter(|m| !m.de_derivas) {
        let (Some(del_libro), Some(nudos)) = (fila.maximo, g.movimientos.de_caso.get(&fila.caso))
        else {
            continue;
        };
        let Some(eje) = ["X", "Y"].iter().position(|letra| *letra == fila.direccion) else {
            continue;
        };
        let del_piso = nudos.iter().filter(|(nudo, _)| {
            g.puntos
                .get(nudo.as_str())
                .is_some_and(|p| normal(&p.piso) == normal(&fila.piso))
        });
        let de_los_archivos = del_piso.map(|(_, u)| u[eje].abs()).fold(0.0, f64::max);
        if del_libro > 0.0 && de_los_archivos > 0.0 {
            cocientes.push((
                de_los_archivos / del_libro,
                &fila.caso,
                &fila.piso,
                &fila.direccion,
            ));
        }
    }
    let con_maximos = !cocientes.is_empty();
    if !con_maximos {
        cocientes = con_las_derivas(e, g);
    }
    let tabla = if con_maximos { DE_MAXIMOS } else { DE_DERIVAS };
    cocientes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let contrastados = cocientes.len();
    if let Some((cociente, caso, piso, letra)) = cocientes.get(contrastados / 2).copied() {
        if cociente < MISMA_UNIDAD[0] || cociente > MISMA_UNIDAD[1] {
            return Err(ErrorNucleo::Entrada(format!(
                "la unidad declarada en «desplazamientos», «{unidad}», no cuadra con el libro: en \
                 {contrastados} filas de la tabla {tabla}, lo que sale de los archivos con esa \
                 unidad es en mediana {cociente:.4} veces lo que da el libro (así en el caso «{caso}», \
                 piso «{piso}», dirección {letra}). Revise la unidad"
            )));
        }
    }
    if contrastados == 0 {
        let _: Option<()> = r.falta(
            "unidad de los desplazamientos",
            format!(
                "los desplazamientos vienen de archivos con la unidad declarada «{unidad}» y el \
                 libro no trae con qué contrastarla: si está mal, el giro y las derivas salen \
                 con otra escala"
            ),
            TABLA,
        );
    }
    Ok(())
}

/// Un cociente por cada fila de «Story Drifts»: la mayor deriva de las columnas del piso con
/// los desplazamientos de los archivos, entre la deriva máxima que el libro da para el piso.
fn con_las_derivas<'a>(e: &'a Etabs, g: &'a Sismica) -> Vec<(f64, &'a str, &'a str, &'a str)> {
    let mut cocientes = Vec::new();
    for (clave, del_libro) in &e.drift {
        let mut partes = clave.split('|');
        let (Some(piso), Some(caso), Some(letra)) = (partes.next(), partes.next(), partes.next())
        else {
            continue;
        };
        let (Some(nudos), Some(eje)) = (
            g.movimientos.de_caso.get(caso),
            ["X", "Y"].iter().position(|x| *x == letra),
        ) else {
            continue;
        };
        let del_piso = g
            .columnas
            .iter()
            .filter(|c| normal(&c.piso) == normal(piso));
        let derivas = del_piso.filter_map(|c| {
            let (i, j) = (g.puntos.get(c.i.as_str())?, g.puntos.get(c.j.as_str())?);
            let (ui, uj) = (nudos.get(c.i.as_str())?, nudos.get(c.j.as_str())?);
            let alto = (j.z - i.z).abs();
            (alto > 0.0).then(|| (uj[eje] - ui[eje]).abs() / alto)
        });
        let de_los_archivos = derivas.fold(0.0, f64::max);
        if *del_libro > 0.0 && de_los_archivos > 0.0 {
            cocientes.push((de_los_archivos / del_libro, caso, piso, letra));
        }
    }
    cocientes
}
