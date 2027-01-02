//! El escalado del cortante dinámico (2.10.8.2.1.6) como comprobación. Que el cortante de la
//! respuesta modal, Vt, sea menor que Vb no es un incumplimiento: es un factor que hay que
//! aplicar a las fuerzas. Lo que se comprueba es si las combinaciones del libro lo llevan.

use super::combinaciones::Combinaciones;
use super::comprobaciones::{comprobacion, Comprobacion, CUMPLE, NO_CUMPLE};
use super::direccion::EnDireccion;
use super::pasos::{cita, Cita};
use super::peso::TOLERANCIA;

/// Veredicto de lo que no cumple ni incumple todavía: el libro no deja ver si se aplicó.
pub const HAY_QUE_APLICAR: &str = "HAY QUE APLICAR";
/// Veredicto de lo que depende de algo que solo puede decidir quien proyecta.
pub const HAY_QUE_DECIDIR: &str = "HAY QUE DECIDIR";
const ESCALADO: Cita = cita("2.10.8.2.1.6", "", 80);
/// Cuántas combinaciones se nombran de las que no llevan el factor.
const NOMBRADAS: usize = 4;

pub(super) fn escalado(direcciones: &[EnDireccion], c: &Combinaciones) -> Vec<Comprobacion> {
    let mut salida = Vec::new();
    for d in direcciones {
        let Some(escala) = &d.escala else { continue };
        let que = format!("Escalado del cortante dinámico en {}", d.direccion);
        let medido = format!(
            "Vt = {:.1} kN del caso «{}» y Vb = {:.1} kN",
            escala.vu_kn, escala.caso, escala.vb_kn
        );
        if escala.factor <= 1.0 + TOLERANCIA {
            let detalle = format!("NO HACE FALTA escalar: {medido}; Vt no es menor que Vb.");
            salida.push(comprobacion(&que, CUMPLE, detalle, ESCALADO));
            continue;
        }
        let esperados = c
            .casos
            .iter()
            .find(|x| x.direccion == d.direccion)
            .map(|x| [x.al_100, x.al_30, x.con_omega_al_100, x.con_omega_al_30]);
        // Las combinaciones del libro que llevan el caso, con el factor que le ponen.
        let suyas: Vec<(&str, f64)> = c
            .del_libro
            .iter()
            .flat_map(|combo| {
                let terminos = combo.terminos.iter().filter(|t| t.0 == escala.caso);
                terminos.map(|t| (combo.nombre.as_str(), t.1.abs()))
            })
            .collect();
        let (Some(esperados), false) = (esperados, suyas.is_empty()) else {
            let detalle = format!(
                "×{:.3} a las fuerzas del caso «{}»: {medido}. El libro no trae combinaciones \
                 con ese caso, o falta ρ para leerlas: no se puede ver si el factor se aplicó.",
                escala.factor, escala.caso
            );
            salida.push(comprobacion(&que, HAY_QUE_APLICAR, detalle, ESCALADO));
            continue;
        };
        let lo_lleva = |factor: f64| {
            // Las de esfuerzos admisibles llevan el sismo con 0.7 o con 0.525 (2.4.3.1.2 y .3).
            esperados.iter().any(|e| {
                let con = |parte: f64| (factor / (parte * e) - 1.0).abs() <= TOLERANCIA;
                [1.0, ADMISIBLE, ADMISIBLE_CON_VIVA].into_iter().any(con)
            })
        };
        let sin_el: Vec<&(&str, f64)> = suyas.iter().filter(|(_, f)| !lo_lleva(*f)).collect();
        if sin_el.is_empty() {
            let detalle = format!(
                "SE APLICA ×{:.3}: {medido}, y las {} combinaciones del libro con «{}» llevan el \
                 factor (con ρ, con el 30 % o con Ω0; las de esfuerzos admisibles, además con 0.7 o \
                 0.525).",
                escala.factor,
                suyas.len(),
                escala.caso
            );
            salida.push(comprobacion(&que, CUMPLE, detalle, ESCALADO));
        } else {
            let nombradas: Vec<String> = sin_el
                .iter()
                .take(NOMBRADAS)
                .map(|(nombre, f)| format!("«{nombre}» ({f:.3})"))
                .collect();
            let detalle =
                format!(
                "FALTA APLICAR ×{:.3}: {medido}, y {} de las {} combinaciones del libro con «{}» \
                 no llevan el factor: {}{}. Con ρ el caso lleva {:.3} al 100 % y {:.3} al 30 %.",
                escala.factor,
                sin_el.len(),
                suyas.len(),
                escala.caso,
                nombradas.join(", "),
                if sin_el.len() > NOMBRADAS { " y otras" } else { "" },
                esperados[0],
                esperados[1]
            );
            salida.push(comprobacion(&que, NO_CUMPLE, detalle, ESCALADO));
        }
    }
    salida
}

/// Lo que multiplica al sismo en las combinaciones de esfuerzos admisibles 8 y 10, y 9.
const ADMISIBLE: f64 = 0.7;
const ADMISIBLE_CON_VIVA: f64 = 0.525;
const COMBINACIONES: Cita = cita("2.4.2.1.2", "combinaciones 6 y 7, y 2.10.7.1.1", 28);

/// Las combinaciones del libro que llevan un caso espectral, contra las del Código: la carga
/// muerta con Ev, una dirección al 100 % y la otra al 30 %, y el factor de cada caso. Una
/// combinación sin sismo no entra. `None` si el libro no trae ninguna con sismo.
pub(super) fn combinaciones_sismicas(c: &Combinaciones) -> Option<Comprobacion> {
    if c.del_libro.is_empty() {
        return None;
    }
    let que = "Combinaciones sísmicas";
    let mal: Vec<String> = c
        .del_libro
        .iter()
        .filter(|combo| !combo.concuerda)
        .map(|combo| format!("«{}»: {}", combo.nombre, combo.desacuerdos.join("; ")))
        .collect();
    if mal.is_empty() {
        let de_mas = c
            .del_libro
            .iter()
            .filter(|combo| combo.las_dos_al_100)
            .count();
        let direcciones = match de_mas {
            0 => "una dirección al 100 % y la otra al 30 %".to_owned(),
            k => format!(
                "una dirección al 100 % y la otra al 30 % ({k} de ellas, las dos al 100 %, que \
                 cubre de más y no es un incumplimiento)"
            ),
        };
        let dicho = format!(
            "Las {} combinaciones del libro con sismo llevan la carga muerta con Ev, \
             {direcciones}, y el factor de cada caso.",
            c.del_libro.len()
        );
        // Sin la 6 y la 7 con cada dirección al 100 %, lo que hay está bien pero no basta.
        return Some(match c.sin_cubrir_en_el_libro.as_slice() {
            [] => comprobacion(que, CUMPLE, dicho, COMBINACIONES),
            faltan => comprobacion(
                que,
                HAY_QUE_APLICAR,
                format!("FALTAN combinaciones: {}. {dicho}", faltan.join(", ")),
                COMBINACIONES,
            ),
        });
    }
    let detalle = format!(
        "{} de las {} combinaciones del libro con sismo no son las del Código. {}{}.",
        mal.len(),
        c.del_libro.len(),
        mal.iter()
            .take(NOMBRADAS)
            .cloned()
            .collect::<Vec<_>>()
            .join(". "),
        if mal.len() > NOMBRADAS {
            ". Y otras"
        } else {
            ""
        }
    );
    Some(comprobacion(que, NO_CUMPLE, detalle, COMBINACIONES))
}
