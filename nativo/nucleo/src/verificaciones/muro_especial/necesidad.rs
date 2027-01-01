//! Necesidad de elemento especial de borde en un nivel por encima de la sección crítica, y
//! aviso cuando 18.10.6.2(a) se decide por poco margen.

use super::borde::{esfuerzo_extremo, Decision, Extremo, Necesidad};
use super::calculo::{altura_confinada_minima, no_mayor};
use super::demandas::mayor_momento;
use super::extremos::Medio;
use super::filas::Geometria;
use super::formato::{f, g};
use super::tipos::Metodo;

/// 18.10.6.2(a): demanda y límite más cerca que esto, y la respuesta depende del armado.
const MARGEN_NECESIDAD: f64 = 0.05;

/// Necesidad de elemento especial en un nivel sobre la sección crítica, y si el nivel queda
/// dentro de la zona crítica cuando se sabe.
///
/// Por desplazamiento (18.10.6.2(b)(i)) el elemento sigue hasta el mayor de lw y Mu/(4 Vu)
/// sobre la sección crítica. Por esfuerzo (18.10.6.3) hace falta sobre 0.2 f'c y puede
/// dejarse bajo 0.15 f'c.
pub(super) fn en_nivel(medio: &Medio, ext: &Extremo) -> (Necesidad, Option<bool>) {
    let (v, k, m) = (medio.v, medio.k, medio.m);
    let (Some(nivel), Some(critica)) = (&v.nivel, &v.critica) else {
        return (Err("Falta nivel.".to_owned()), None);
    };
    let declarado = nivel.fuente.as_ref().and(nivel.especial_abajo);
    let falta = "Declare nivel.elemento_especial_en_seccion_critica con nivel.fuente: sale de \
                 revisar la seccion critica, y de ello depende si el elemento sigue en este nivel.";
    if v.borde.metodo == Some(Metodo::Desplazamiento) {
        let axiales = [critica.pu, critica.pu_min];
        let mayor = mayor_momento(critica.mu, axiales, m.excentricidad);
        let (Some(mayor), Some(vu)) = (mayor, critica.vu) else {
            let motivo = "Faltan seccion_critica.Mu y seccion_critica.Vu: con ellos se sabe si \
                          el nivel queda dentro de la altura confinada.";
            return (Err(motivo.to_owned()), None);
        };
        let zona = altura_confinada_minima(k.lw, mayor * 1e6, vu * 1000.0) / 1000.0;
        let dentro = no_mayor(nivel.altura, zona);
        let Some(declarado) = declarado else {
            return (Err(falta.to_owned()), Some(dentro));
        };
        let decision = Decision {
            requiere: declarado && dentro,
            demanda: nivel.altura,
            limite: zona,
        };
        return (Ok(decision), Some(dentro));
    }
    let Some(esfuerzo) = esfuerzo_extremo(v, k, m, ext) else {
        let motivo = "Faltan nivel.Pu o nivel.Mu de la combinacion con sismo.";
        return (Err(motivo.to_owned()), None);
    };
    let decidido = |requiere: bool, limite: f64| Decision {
        requiere,
        demanda: esfuerzo,
        limite,
    };
    if !no_mayor(esfuerzo, 0.2 * v.fc) {
        return (Ok(decidido(true, 0.2 * v.fc)), None);
    }
    let sobre_el_menor = no_mayor(0.15 * v.fc, esfuerzo);
    match declarado {
        None if sobre_el_menor => {
            let motivo = format!("La compresion del nivel esta entre 0.15 f'c y 0.2 f'c. {falta}");
            (Err(motivo), None)
        }
        _ => {
            let requiere = sobre_el_menor && declarado == Some(true);
            (Ok(decidido(requiere, 0.15 * v.fc)), None)
        }
    }
}

/// Aviso si 18.10.6.2(a) se decide por menos de `MARGEN_NECESIDAD`: el resultado depende del
/// armado supuesto. `c` en mm.
pub(super) fn al_borde(k: &Geometria, sufijo: &str, c: f64, d: Decision) -> Option<String> {
    let (demanda, limite) = (d.demanda, d.limite);
    if (demanda - limite).abs() > MARGEN_NECESIDAD * limite {
        return None;
    }
    let c_limite = k.lw / (600.0 * demanda) / 1000.0;
    let (hace, relacion) = if d.requiere {
        ("Hace falta", "menor que")
    } else {
        ("No hace falta", "mayor o igual que")
    };
    Some(format!(
        "Necesidad de elemento de borde{sufijo}: 1.5 du/hwcs = {} y lw/(600 c) = {} difieren {} \
         %, menos del margen de {} %. {hace} elemento especial con c = {} m y dejaria de ser asi \
         con c {relacion} {} m ({} % de diferencia): c sale del armado supuesto, revise el del \
         extremo traccionado y el del ala.",
        f(demanda, 5),
        f(limite, 5),
        f(100.0 * (demanda - limite).abs() / limite, 1),
        g(100.0 * MARGEN_NECESIDAD),
        f(c / 1000.0, 3),
        f(c_limite, 3),
        f(100.0 * (c_limite - c / 1000.0).abs() / (c / 1000.0), 1)
    ))
}
