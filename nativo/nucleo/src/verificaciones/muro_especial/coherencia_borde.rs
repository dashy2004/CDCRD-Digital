//! Contraste de lo declarado para el borde con el muro: el elemento cabe, deja recubrimiento
//! y sus ramas no pasan de lo que admite su núcleo.

use super::formato::g;
use super::tipos::{Elemento, Entrada};

/// m por cara, cordura: el núcleo nunca llega a la cara.
const RECUBRIMIENTO: f64 = 0.020;
/// Cordura: Ash/(s bc); lo exigido ronda 0.01.
const CONFINAMIENTO_MAXIMO: f64 = 0.04;

fn elemento(v: &Entrada, el: &Elemento, media: f64, alto: f64) -> Option<String> {
    if el.b.is_some_and(|b| b < v.bw) {
        return Some("borde.elemento.b es menor que bw".to_owned());
    }
    if let Some(l_be) = el.l_be.filter(|l| *l > media) {
        return Some(format!(
            "l_be = {} m pasa de lw/2: no caben los dos bordes",
            g(l_be)
        ));
    }
    if el.extension_vertical.is_some_and(|x| x > alto) {
        return Some("extension_vertical pasa de la altura del muro".to_owned());
    }
    let nucleos = [
        ("bc1", el.bc1, "l_be", el.l_be, 1.0),
        ("bc2", el.bc2, "b", el.b, 2.0),
    ];
    for (nucleo, interior, exterior, cara, caras) in nucleos {
        if let (Some(interior), Some(cara)) = (interior, cara) {
            if interior > cara - caras * RECUBRIMIENTO + 1e-12 {
                return Some(format!(
                    "{nucleo} = {} m no deja recubrimiento dentro de {exterior} = {} m",
                    g(interior),
                    g(cara)
                ));
            }
        }
    }
    let ramas = [
        ("Ash1_mm2", el.ash1, "bc1", el.bc1),
        ("Ash2_mm2", el.ash2, "bc2", el.bc2),
    ];
    for (nombre, area, nucleo, lado) in ramas {
        if let (Some(area), Some(lado), Some(sep)) = (area, lado, el.s) {
            if area > CONFINAMIENTO_MAXIMO * sep * lado * 1e6 {
                return Some(format!(
                    "{nombre} = {} mm2 no cabe en s x {nucleo}: revise las unidades",
                    g(area)
                ));
            }
        }
    }
    None
}

/// Primer dato del borde que se contradice con los demás.
pub(super) fn borde(v: &Entrada) -> Option<String> {
    let (media, alto) = (v.lw / 2.0, v.altura_del_muro());
    if let Some(c) = v.borde.c.filter(|c| *c > v.lw) {
        return Some(format!("c = {} m pasa de lw", g(c)));
    }
    let armado = v.borde.armado_para_c.as_ref();
    if armado.is_some_and(|a| a.d_extremo >= media) {
        return Some("d_extremo debe quedar en su mitad del muro".to_owned());
    }
    for (numero, detalle) in v.borde.bordes() {
        let el = detalle.elemento.as_ref();
        let motivo = el.and_then(|el| elemento(v, el, media, alto));
        if motivo.is_some() {
            return motivo;
        }
        let ala = numero.and_then(|n| v.alas[n - 1].as_ref());
        if let Some(ancho) = el.and_then(|el| el.ancho_en_ala) {
            let Some(ala) = ala else {
                return Some(
                    "ancho_en_ala se declara solo en el extremo que tiene ala (borde.extremo_1 o \
                     borde.extremo_2)"
                        .to_owned(),
                );
            };
            if ancho > v.bw + ala.vuelo[0] + ala.vuelo[1] + 1e-12 {
                return Some(format!(
                    "ancho_en_ala = {} m pasa del ancho del ala",
                    g(ancho)
                ));
            }
        }
        let sin = detalle.sin_elemento.as_ref();
        if sin.is_some_and(|sin| sin.longitud_estribada.is_some_and(|l| l > media)) {
            return Some("longitud_estribada pasa de lw/2: no caben los dos bordes".to_owned());
        }
    }
    None
}
