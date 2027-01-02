//! Lo que dicen las lecturas de la ecuación 13 de un nivel: si pasan de 2, si no, o si no
//! coinciden; con el aviso de lo que queda pegado al límite y del nudo que se mueve solo.

use super::diafragma_flecha::Ecuacion13;
use super::irregularidades::CERCA_DEL_LIMITE;
use super::pasos::Registro;

/// Límite de 2.10.3.2.1.
pub(super) const COCIENTE_FLEXIBLE: f64 = 2.0;
/// Parte de la mediana de su línea desde la que lo que un nudo se aparta de ella es un
/// movimiento local del que se avisa.
const NUDO_LOCAL: f64 = 0.5;

/// Lo que dice la ecuación 13: `Some(true)` si todas las lecturas pasan de 2, `Some(false)`
/// si ninguna, `None` si no coinciden o no se midió.
pub(super) fn por_la_ecuacion(
    e13: Option<&Ecuacion13>,
    donde: &str,
    r: &mut Registro,
) -> (Option<bool>, String) {
    let Some(e13) = e13 else {
        return (
            None,
            "La ecuación 13 no se pudo medir: faltan los desplazamientos del caso \
                       estático en los nudos del nivel, o hay menos de tres líneas de nudos."
                .to_owned(),
        );
    };
    let lecturas: Vec<String> = e13
        .lecturas()
        .map(|f| {
            format!(
                "entre {}, δMD / ΔPD = {:.3} / {:.3} mm = {:.4}",
                f.entre, f.deflexion_mm, f.promedio_mm, f.cociente
            )
        })
        .collect();
    for f in e13.lecturas() {
        if (f.cociente / COCIENTE_FLEXIBLE - 1.0).abs() <= CERCA_DEL_LIMITE {
            r.avisar(format!(
                "Diafragma de {donde}: δMD / ΔPD = {:.4} entre {}, a menos del 2 % del límite de \
                 {COCIENTE_FLEXIBLE}. El resultado cambia de lado con una diferencia muy pequeña.",
                f.cociente, f.entre
            ));
        }
    }
    let pasan = e13
        .lecturas()
        .filter(|f| f.cociente > COCIENTE_FLEXIBLE)
        .count();
    let todas = e13.lecturas().count();
    let mut dicho = format!(
        "Ecuación 13 con el caso «{}»: {}.",
        e13.caso,
        lecturas.join("; ")
    );
    if let (Some(voladizo), Some(fuera)) = (&e13.voladizo, &e13.fuera_del_cuerpo) {
        dicho.push_str(&format!(" Aparte: {voladizo}."));
        r.avisar(format!(
            "Diafragma de {donde}: {voladizo}, {:.4} veces ΔPD. Es el vuelo de un alero o de un \
             ala, no la flexión del diafragma entre sus apoyos, y no decide su clase.",
            fuera.cociente
        ));
    }
    if let Some(local) = &e13.nudo_local_mayor {
        let aparte = (local.movido_mm - local.mediana_de_su_linea_mm).abs();
        if aparte > NUDO_LOCAL * local.mediana_de_su_linea_mm.abs() {
            r.avisar(format!(
                "Diafragma de {donde}: el nudo de x = {}, y = {} se mueve {:.3} mm y la mediana \
                 de su línea es {:.3} mm. Es un movimiento local, de una correa o de un alero, y \
                 no entra en la deflexión del diafragma, que se mide con la mediana de cada línea.",
                local.x, local.y, local.movido_mm, local.mediana_de_su_linea_mm
            ));
        }
    }
    if todas == 0 {
        return (None, format!("{dicho} No queda ninguna lectura que valga."));
    }
    match pasan {
        0 => (Some(false), dicho),
        k if k == todas => (Some(true), dicho),
        _ => (
            None,
            format!(
                "{dicho} Una lectura pasa de {COCIENTE_FLEXIBLE} y la otra no: el Código no dice \
             entre qué puntos se mide y no se decide."
            ),
        ),
    }
}
