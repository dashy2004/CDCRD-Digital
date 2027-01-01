//! Renglones de los elementos de borde (ACI 318-25 SI 18.10.6): si hace falta elemento
//! especial, por desplazamiento (18.10.6.2) o por esfuerzo (18.10.6.3), y la geometría de
//! 18.10.6.4. Cada función recibe el extremo que se comprime; el reparto por extremos está en
//! `extremos` y el refuerzo transversal y lo que se exige sin elemento especial, en
//! `borde_detalle`.

use super::super::numeros::{mayor, num_redondeado, Res};
use super::calculo::{
    altura_confinada_minima, ancho_minimo_por_estabilidad, capacidad_deriva, deriva_de_diseno,
    esfuerzo_fibra_extrema, limite_por_desplazamiento, longitud_borde_minima, no_mayor,
};
use super::demandas::Demanda;
use super::filas::{clausula, con, faltan, fila, sin_valores, Geometria};
use super::lectura::Objeto;
use super::modelo::{AlaEfectiva, Modelo};
use super::seccion::{ancho_medio, ancho_minimo, esfuerzos_extremos, Pieza};
use super::tipos::{Elemento, Entrada, SinElemento};
use serde_json::json;

/// El extremo que se comprime: su eje neutro, lo declarado para él, su ala y la sección
/// vista desde él.
pub(super) struct Extremo<'a> {
    /// 1 o 2; `None` si el muro es simétrico y se revisa una sola vez.
    pub n: Option<usize>,
    /// Eje neutro en mm.
    pub c: Option<f64>,
    pub origen: String,
    pub elemento: Option<&'a Elemento>,
    pub sin: Option<&'a SinElemento>,
    pub ala: Option<AlaEfectiva>,
    pub vista: Option<Vec<Pieza>>,
    pub sufijo: String,
    /// La sección con ala no quedó definida.
    pub indefinido: bool,
}

/// Si hace falta elemento especial, con la demanda y el límite que lo deciden.
#[derive(Clone, Copy)]
pub(super) struct Decision {
    pub requiere: bool,
    pub demanda: f64,
    pub limite: f64,
}

/// La decisión, o el motivo por el que no se puede tomar.
pub(super) type Necesidad = Result<Decision, String>;

/// 18.10.6.2(a).
pub(super) fn por_desplazamiento(
    v: &Entrada,
    k: &Geometria,
    c: Option<f64>,
    origen: &str,
) -> Necesidad {
    let a = &v.alcance;
    let (Some(hwcs), Some(hwcs_lw), Some(continuo), Some(unica)) = (
        v.hwcs,
        k.hwcs_lw,
        a.continuo_base_a_tope,
        a.seccion_critica_unica,
    ) else {
        return Err(
            "Faltan hwcs, alcance.continuo_base_a_tope o alcance.seccion_critica_unica: son las \
             condiciones de 18.10.6.2."
                .to_owned(),
        );
    };
    if hwcs_lw < 2.0 || !continuo || !unica {
        return Err(
            "18.10.6.2 solo vale con hwcs/lw >= 2, muro continuo de la base al tope y una sola \
             seccion critica: use borde.metodo = \"esfuerzo\" (18.10.6.3)."
                .to_owned(),
        );
    }
    let (Some(delta_u), Some(c)) = (v.borde.delta_u, c) else {
        return Err(format!(
            "Faltan delta_u o el eje neutro c; c no se supone. {origen}"
        ));
    };
    let demanda = 1.5 * deriva_de_diseno(delta_u, hwcs);
    let limite = limite_por_desplazamiento(k.lw, c);
    Ok(Decision {
        requiere: no_mayor(limite, demanda),
        demanda,
        limite,
    })
}

/// Mayor compresión (MPa) en la fibra extrema de `ext` con la sección bruta, o `None` si
/// faltan datos. En un muro con ala la sección lleva el ancho efectivo de 18.10.5.2, como
/// pide 18.10.6.3.
pub(super) fn esfuerzo_extremo(
    v: &Entrada,
    k: &Geometria,
    m: &Modelo,
    ext: &Extremo,
) -> Option<f64> {
    if v.combinaciones.is_none() {
        let (pu, mu) = (v.fuerzas.pu?, v.fuerzas.mu?);
        if ext.vista.is_none() && m.excentricidad == 0.0 {
            let (pu, mu) = (pu * 1000.0, mu * 1e6);
            return Some(esfuerzo_fibra_extrema(pu, mu, k.lw, k.bw));
        }
    }
    // Cada demanda con su momento en el centroide y su signo: con Pu_min la compresión no es
    // mayor, pero no estorba.
    let geometria = m.geometria.as_ref()?;
    let de = |d: &Demanda| {
        let par = esfuerzos_extremos(d.pu * 1000.0, d.mu_centroide * 1e6, geometria, k.lw);
        match ext.n {
            None => mayor(par.0, par.1),
            Some(1) => par.0,
            Some(_) => par.1,
        }
    };
    m.demandas.iter().map(de).reduce(mayor)
}

/// 18.10.6.3: hace falta si la compresión en la fibra extrema supera 0.2 f'c.
pub(super) fn por_esfuerzo(v: &Entrada, k: &Geometria, m: &Modelo, ext: &Extremo) -> Necesidad {
    let Some(esfuerzo) = esfuerzo_extremo(v, k, m, ext) else {
        return Err(
            "Faltan seccion_critica.Pu o seccion_critica.Mu de la combinacion con sismo."
                .to_owned(),
        );
    };
    let limite = 0.2 * v.fc;
    Ok(Decision {
        requiere: !no_mayor(esfuerzo, limite),
        demanda: esfuerzo,
        limite,
    })
}

/// 18.10.6.2(b)(ii) o (iii): basta con una de las dos. En el extremo con ala, b es el ancho
/// medio de la zona comprimida (R18.10.6.2). `c` en mm y `demanda` = 1.5 du/hwcs.
pub(super) fn deriva_o_ancho(
    v: &Entrada,
    k: &Geometria,
    ext: &Extremo,
    ve: Option<f64>,
    (c, demanda): (f64, f64),
) -> Res<Objeto> {
    let nombre = format!("Borde: ancho o capacidad de deriva{}", ext.sufijo);
    let clausula = clausula("18.10.6.2(b)(ii) y (iii), p. 356");
    let b = match (&ext.ala, &ext.vista, ext.elemento.and_then(|el| el.b)) {
        (Some(_), Some(vista), _) => ancho_medio(vista, c),
        (None, _, Some(b)) => b * 1000.0,
        _ => {
            let motivo = "Falta borde.elemento.b.";
            return Ok(sin_valores(&nombre, "", &clausula, motivo));
        }
    };
    let minimo = ancho_minimo_por_estabilidad(c, k.lw);
    let detalle = json!({
        "b_minimo_ii_m": num_redondeado(minimo / 1000.0, 6)?,
        "b_m": num_redondeado(b / 1000.0, 6)?,
    });
    if no_mayor(minimo, b) {
        let fila = fila(&nombre, minimo / 1000.0, b / 1000.0, "m", &clausula)?;
        return Ok(con(con(fila, "detalle", detalle), "via", "(ii)"));
    }
    let Some(ve) = ve else {
        return Ok(sin_valores(
            &nombre,
            "",
            &clausula,
            "b no alcanza por (ii) y sin cortante de diseno no se puede evaluar la capacidad de \
             deriva de (iii).",
        ));
    };
    let capacidad = capacidad_deriva(k.lw, b, c, ve, v.fc, k.acv);
    let fila = fila(&nombre, demanda, capacidad, "", &clausula)?;
    Ok(con(con(fila, "detalle", detalle), "via", "(iii)"))
}

/// 18.10.6.2(b)(i). Mu y Vu son los de la combinación en la sección crítica, sin amplificar
/// (Fig. R18.10.3.3).
pub(super) fn altura_confinada(
    v: &Entrada,
    k: &Geometria,
    m: &Modelo,
    ext: &Extremo,
    ve: Option<f64>,
) -> Res<Objeto> {
    let nombre = format!("Borde: altura confinada{}", ext.sufijo);
    let clausula = clausula("18.10.6.2(b)(i), p. 356");
    let vu = v.fuerzas.vu;
    let concuerda = ve.is_some_and(|ve| vu.is_none_or(|vu| no_mayor(vu * 1000.0, ve)));
    if !concuerda {
        let cierre = if ve.is_some() { "." } else { ", que falta." };
        let motivo = format!(
            "seccion_critica.Vu no concuerda con el cortante del muro: es el de la combinacion, \
             sin amplificar, y no puede pasar del cortante de diseno amplificado{cierre}"
        );
        return Ok(sin_valores(&nombre, "m", &clausula, &motivo));
    }
    let extension = ext.elemento.and_then(|el| el.extension_vertical);
    // Mu en el centroide; si el traslado desde el eje de referencia da dos valores, el mayor.
    let (Some(_), Some(vu), Some(extension), Some(mu_mayor)) =
        (v.fuerzas.mu, vu, extension, m.mu_mayor)
    else {
        return Ok(sin_valores(
            &nombre,
            "m",
            &clausula,
            "Faltan seccion_critica.Mu, seccion_critica.Vu o borde.elemento.extension_vertical.",
        ));
    };
    let minima = altura_confinada_minima(k.lw, mu_mayor * 1e6, vu * 1000.0);
    fila(&nombre, minima / 1000.0, extension, "m", &clausula)
}

/// b de 18.10.6.4(b) y (c), en m: el del elemento o, con ala, el menor ancho en la longitud
/// de 18.10.6.4(a).
fn ancho_de_la_zona(k: &Geometria, ext: &Extremo, el: &Elemento) -> Option<f64> {
    if ext.ala.is_none() {
        return el.b;
    }
    let (c, vista) = (ext.c?, ext.vista.as_ref()?);
    Some(ancho_minimo(vista, longitud_borde_minima(c, k.lw)) / 1000.0)
}

/// 18.10.6.4(d): el elemento abarca el ancho efectivo del ala comprimida y entra 300 mm en
/// el alma.
fn ala_en_el_elemento(
    k: &Geometria,
    sufijo: &str,
    el: &Elemento,
    ala: &AlaEfectiva,
) -> Res<Vec<Objeto>> {
    let clausula = clausula("18.10.6.4(d), p. 357");
    let nombre = format!("Borde: el elemento entra 300 mm en el alma{sufijo}");
    let entra = match el.l_be {
        Some(l_be) => fila(&nombre, ala.tf / 1000.0 + 0.300, l_be, "m", &clausula)?,
        None => faltan(&nombre, "m", &clausula, &[("l_be", true)]).unwrap_or_default(),
    };
    let nombre = format!("Borde: el elemento abarca el ancho efectivo del ala{sufijo}");
    let abarca = match el.ancho_en_ala {
        Some(ancho) => fila(&nombre, (k.bw + ala.vuelo) / 1000.0, ancho, "m", &clausula)?,
        None => faltan(&nombre, "m", &clausula, &[("ancho_en_ala", true)]).unwrap_or_default(),
    };
    Ok(vec![entra, abarca])
}

/// 18.10.6.4(a), (b), (c) y, con ala, (d).
pub(super) fn geometria_especial(
    v: &Entrada,
    k: &Geometria,
    ext: &Extremo,
    el: &Elemento,
) -> Res<Vec<Objeto>> {
    let (mut filas, c, sufijo) = (Vec::new(), ext.c, ext.sufijo.as_str());
    let nombre = format!("Borde: longitud del elemento{sufijo}");
    let de_a = clausula("18.10.6.4(a), p. 357");
    filas.push(match (c, el.l_be) {
        (Some(c), Some(l_be)) => {
            let minima = longitud_borde_minima(c, k.lw) / 1000.0;
            fila(&nombre, minima, l_be, "m", &de_a)?
        }
        _ => {
            let motivo = "Faltan el eje neutro c o borde.elemento.l_be.";
            sin_valores(&nombre, "m", &de_a, motivo)
        }
    });
    let b = ancho_de_la_zona(k, ext, el);
    let nombre = format!("Borde: ancho por altura libre{sufijo}");
    let de_b = clausula("18.10.6.4(b), p. 357");
    filas.push(match (v.hu, b) {
        (Some(hu), Some(b)) => fila(&nombre, hu / 16.0, b, "m", &de_b)?,
        _ => sin_valores(&nombre, "m", &de_b, "Faltan muro.hu o borde.elemento.b."),
    });
    // 18.10.6.4(c): con una condición sin declarar se aplica, que es lo exigente.
    let a = &v.alcance;
    if k.razon_vn >= 2.0
        && a.continuo_base_a_tope != Some(false)
        && a.seccion_critica_unica != Some(false)
    {
        let nombre = format!("Borde: ancho minimo de 300 mm{sufijo}");
        let de_c = clausula("18.10.6.4(c), p. 357");
        match (c, b) {
            (Some(c), Some(b)) => {
                if no_mayor(0.375 * k.lw, c) {
                    filas.push(fila(&nombre, 0.300, b, "m", &de_c)?);
                }
            }
            _ => {
                let motivo = "Faltan el eje neutro c o borde.elemento.b.";
                filas.push(sin_valores(&nombre, "m", &de_c, motivo));
            }
        }
    }
    if let Some(ala) = &ext.ala {
        filas.extend(ala_en_el_elemento(k, sufijo, el, ala)?);
    }
    Ok(filas)
}
