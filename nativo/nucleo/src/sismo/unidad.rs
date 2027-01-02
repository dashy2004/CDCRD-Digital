//! La unidad declarada de los desplazamientos que vienen en archivos, contrastada con el libro.
//!
//! Un CSV no trae la fila de unidades y la unidad se declara en el proyecto. Si se declara mal,
//! todos los desplazamientos salen mil veces menores o mayores y el giro y las derivas cumplen
//! o incumplen sin razón. Se cruza con la tabla «Story Max Over Avg Displacements» del libro,
//! que sí trae su unidad: el mayor desplazamiento de los nudos de cada piso, en cada caso y
//! dirección, tiene que ser el que da el libro. Decide la mediana de todas las filas.

use super::pasos::Registro;
use super::peso::normal;
use crate::etabs::Sismica;
use crate::{ErrorNucleo, Resultado};

/// Entre estos cocientes las dos fuentes dicen lo mismo: un cambio de unidad da 2.54 o más.
const MISMA_UNIDAD: [f64; 2] = [0.5, 2.0];
const TABLA: &str = "tabla «Story Max Over Avg Displacements» de ETABS, con los casos estáticos";

pub(super) fn contrastar(g: &Sismica, r: &mut Registro) -> Resultado<()> {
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
    cocientes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let contrastados = cocientes.len();
    if let Some((cociente, caso, piso, letra)) = cocientes.get(contrastados / 2).copied() {
        if cociente < MISMA_UNIDAD[0] || cociente > MISMA_UNIDAD[1] {
            return Err(ErrorNucleo::Entrada(format!(
                "la unidad declarada en «desplazamientos», «{unidad}», no cuadra con el libro: en \
                 {contrastados} filas de la tabla «Story Max Over Avg Displacements», el mayor \
                 desplazamiento de los nudos del piso en los archivos, con esa unidad, es en \
                 mediana {cociente:.4} veces el máximo que da el libro (así en el caso «{caso}», \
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
