//! Lo que sale de lo declarado en «diafragmas»: la clase que no respalda la medida y la
//! consulta de si un nivel es flexible en una dirección.

use super::comprobaciones::{comprobacion, Comprobacion, NO_CUMPLE};
use super::diafragma::{Diafragma, EXCEPCION, FLEXIBLE};
use super::pasos::Registro;
use super::peso::normal;

/// Lo que resulta de una clase declarada que la medida no respalda: NO CUMPLE con las cifras,
/// o falta si no se pudo medir.
pub(super) fn de_las_declaraciones(
    diafragmas: &[Diafragma],
    r: &mut Registro,
) -> Vec<Comprobacion> {
    let mut salida = Vec::new();
    for d in diafragmas {
        let Some(rechazo) = &d.declaracion_rechazada else {
            continue;
        };
        let que = format!("Diafragma declarado de «{}» en {}", d.nivel, d.direccion);
        if d.declaracion_sin_medir {
            let _: Option<()> = r.falta(
                &format!("diafragma declarado de «{}» en {}", d.nivel, d.direccion),
                format!("{rechazo}. No se pudo medir: la declaración no se aplica"),
                "«Joint Displacements» del caso estático con los nudos del nivel, con al menos \
                 tres líneas de nudos entre sus apoyos",
            );
        } else {
            let detalle = format!(
                "NO SE ACEPTA la clase declarada: {rechazo}. Se trata como {}.",
                d.clase
            );
            salida.push(comprobacion(&que, NO_CUMPLE, detalle, EXCEPCION));
        }
    }
    salida
}

/// Si el diafragma del nivel es flexible con el sismo en esa dirección (0 es X y 1 es Y). La
/// ecuación 13 se mide en cada dirección, y la torsión accidental también: el Código no pide
/// que lo sea en las dos.
pub(super) fn es_flexible(diafragmas: &[Diafragma], piso: &str, direccion: usize) -> bool {
    let letra = ["X", "Y"][direccion];
    let suyo = |x: &&Diafragma| normal(&x.nivel) == normal(piso) && x.direccion == letra;
    diafragmas
        .iter()
        .find(suyo)
        .is_some_and(|x| x.clase == FLEXIBLE)
}
