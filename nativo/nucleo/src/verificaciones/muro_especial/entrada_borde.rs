//! Lectura de `borde`: método, eje neutro declarado y detallado de cada extremo.

use super::super::numeros::{malformada, Res};
use super::lectura::{logico, no_negativo, obligatorio, positivo, seccion, texto, Objeto, Signo};
use super::tipos::{Armado, Borde, Detalle, Elemento, Metodo, SinElemento};

fn elemento(padre: &Objeto) -> Res<Option<Elemento>> {
    let Some(bruto) = seccion(padre, "elemento")? else {
        return Ok(None);
    };
    Ok(Some(Elemento {
        l_be: positivo(bruto, "l_be")?,
        b: positivo(bruto, "b")?,
        bc1: positivo(bruto, "bc1")?,
        bc2: positivo(bruto, "bc2")?,
        s: positivo(bruto, "s")?,
        hx: positivo(bruto, "hx")?,
        db_long: positivo(bruto, "db_long")?,
        ancho_en_ala: positivo(bruto, "ancho_en_ala")?,
        ash1: no_negativo(bruto, "Ash1_mm2")?,
        ash2: no_negativo(bruto, "Ash2_mm2")?,
        extension_vertical: no_negativo(bruto, "extension_vertical")?,
    }))
}

fn sin_elemento(padre: &Objeto) -> Res<Option<SinElemento>> {
    let Some(bruto) = seccion(padre, "sin_elemento")? else {
        return Ok(None);
    };
    Ok(Some(SinElemento {
        ganchos_o_estribos_u: logico(bruto, "ganchos_o_estribos_U")?,
        zona_critica: logico(bruto, "zona_critica")?,
        rho_borde: no_negativo(bruto, "rho_borde")?,
        longitud_estribada: no_negativo(bruto, "longitud_estribada")?,
        s_borde: positivo(bruto, "s_borde")?,
        hx: positivo(bruto, "hx")?,
        db_long: positivo(bruto, "db_long")?,
    }))
}

fn detalle(padre: &Objeto) -> Res<Detalle> {
    Ok(Detalle {
        elemento: elemento(padre)?,
        sin_elemento: sin_elemento(padre)?,
    })
}

fn metodo(borde: &Objeto) -> Res<Option<Metodo>> {
    match texto(borde, "metodo")?.as_deref() {
        None => Ok(None),
        Some("desplazamiento") => Ok(Some(Metodo::Desplazamiento)),
        Some("esfuerzo") => Ok(Some(Metodo::Esfuerzo)),
        Some(_) => malformada("borde.metodo debe ser \"desplazamiento\" o \"esfuerzo\""),
    }
}

fn armado(borde: &Objeto) -> Res<Option<Armado>> {
    let Some(bruto) = seccion(borde, "armado_para_c")? else {
        return Ok(None);
    };
    Ok(Some(Armado {
        as_extremo: obligatorio(bruto, "As_extremo_mm2", Signo::NoNegativo)?,
        d_extremo: obligatorio(bruto, "d_extremo", Signo::Positivo)?,
    }))
}

/// `borde.elemento` y `borde.sin_elemento` valen para los dos extremos; `extremo_1` y
/// `extremo_2`, para cada uno. Las dos formas a la vez no se admiten.
pub(super) fn leer_borde(e: &Objeto, vacio: &Objeto) -> Res<Borde> {
    let borde = seccion(e, "borde")?.unwrap_or(vacio);
    let metodo = metodo(borde)?;
    let delta_u = no_negativo(borde, "delta_u")?;
    let c = positivo(borde, "c")?;
    let fuente_c = texto(borde, "fuente_c")?;
    let armado_para_c = armado(borde)?;
    let comun = detalle(borde)?;
    let primero = seccion(borde, "extremo_1")?;
    let segundo = seccion(borde, "extremo_2")?;
    let mut extremos = None;
    if primero.is_some() || segundo.is_some() {
        if comun.elemento.is_some() || comun.sin_elemento.is_some() {
            return malformada(
                "declare borde.elemento y borde.sin_elemento (los dos extremos iguales) o \
                 borde.extremo_1 y borde.extremo_2, no las dos formas",
            );
        }
        extremos = Some([
            detalle(primero.unwrap_or(vacio))?,
            detalle(segundo.unwrap_or(vacio))?,
        ]);
    }
    Ok(Borde {
        metodo,
        delta_u,
        c,
        fuente_c,
        armado_para_c,
        comun,
        extremos,
    })
}
