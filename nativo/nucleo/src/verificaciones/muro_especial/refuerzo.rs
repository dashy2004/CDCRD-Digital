//! Refuerzo distribuido (ACI 318-25 SI 18.10.2): cuantías, separaciones, capas y refuerzo en
//! los extremos. Donde el resultado depende del umbral de cortante bajo no se elige lectura.

use super::super::numeros::{menor, num_redondeado, Res};
use super::calculo::{esfuerzo_cortante, no_mayor, rho_extremo_minima, rho_t_minima, Umbral};
use super::cortante::{alfa, MOTIVO_SIN_BARRA};
use super::filas::{clausula, con, dos_lecturas, faltan, fila, sin_conformidad, Geometria};
use super::lectura::{Capas, Objeto};
use super::tipos::Entrada;
use serde_json::json;

const MOTIVO_UMBRAL: &str = "El resultado depende del umbral de cortante bajo: 0.5 phi alfa_c \
    lambda raiz(f'c) Acv en ACI 318-25 11.6.1 (p. 184) y 0.042 phi alfa_c lambda raiz(f'c) Acv en \
    CDCRD T5 5.11.13.1 (p. 422), o falta el cortante de diseno.";
const CLAUSULA_CUANTIA: &str = "18.10.2.1, p. 347";

/// alfa_c para los umbrales: (exigente, favorable). Sin Pu_min, la exigente supone que no
/// aporta.
fn alfas(v: &Entrada, k: &Geometria) -> (f64, f64) {
    let alfa = alfa(v, k, k.razon_vn);
    let exigente = if v.fuerzas.pu_min.is_none() {
        0.0
    } else {
        alfa
    };
    (exigente, alfa)
}

/// Cortante bajo el cual no se exige refuerzo por resistencia: (lectura exigente, favorable),
/// en N.
fn umbrales(v: &Entrada, k: &Geometria) -> (f64, f64) {
    let (exigente, favorable) = alfas(v, k);
    (
        esfuerzo_cortante(0.042 * 0.60 * exigente, v.lambda, v.fc, k.acv),
        esfuerzo_cortante(0.5 * 0.75 * favorable, v.lambda, v.fc, k.acv),
    )
}

/// De dónde sale la cuantía del renglón: calculada con barra, separación, capas y espesor, o
/// declarada.
fn con_origen(fila: Objeto, dato: Option<f64>, calculada: Option<f64>) -> Res<Objeto> {
    let Some(calculada) = calculada else {
        return Ok(fila);
    };
    if dato.is_none() {
        let origen = "calculada con la barra, la separacion, las capas y el espesor";
        return Ok(con(fila, "origen", origen));
    }
    let fila = con(fila, "origen", "declarada");
    Ok(con(fila, "calculada", num_redondeado(calculada, 6)?))
}

/// Mínimo de la cuantía transversal en cada lectura: (exigente, favorable). Sin cortante de
/// diseño o sin diámetro, la exigente no admite la reducción.
fn rho_t_minimas(v: &Entrada, k: &Geometria, ve: Option<f64>) -> (f64, f64) {
    let (alfa_exigente, alfa) = alfas(v, k);
    let (db, medio) = (v.refuerzo.db, (v.lambda, v.fc, k.acv));
    let exigente = match (ve, db) {
        (Some(ve), Some(db)) => {
            let umbral = Umbral {
                alfa: alfa_exigente,
                phi: 0.60,
                coeficiente: 0.042,
            };
            rho_t_minima(ve, medio, &umbral, db * 1000.0, v.fy)
        }
        _ => 0.0025,
    };
    let umbral = Umbral {
        alfa,
        phi: 0.75,
        coeficiente: 0.5,
    };
    let db_mm = db.map_or(0.0, |db| db * 1000.0);
    let favorable = rho_t_minima(ve.unwrap_or(0.0), medio, &umbral, db_mm, v.fy);
    (exigente, favorable)
}

fn cuantias(v: &Entrada, k: &Geometria, ve: Option<f64>) -> Res<Vec<Objeto>> {
    let (r, mut filas) = (&v.refuerzo, Vec::new());
    let sin_barra = r.db.is_none().then_some(MOTIVO_SIN_BARRA);
    let mut clausula = clausula(CLAUSULA_CUANTIA);
    let nombre = "Cuantia longitudinal distribuida";
    filas.push(match r.rho_l {
        None => faltan(nombre, "", &clausula, &[("rho_l", true)]).unwrap_or_default(),
        Some(rho_l) => {
            let fila = fila(nombre, 0.0025, rho_l, "", &clausula)?;
            sin_conformidad(con_origen(fila, r.rho_l_dato, r.rho_l_calc)?, sin_barra)
        }
    });
    if k.razon_segmento <= 2.0 || k.razon_muro <= 2.0 {
        let nombre = "Cuantia longitudinal no menor que la transversal";
        let clausula = super::filas::clausula("18.10.4.3, p. 354");
        filas.push(match (r.rho_l, r.rho_t) {
            (Some(rho_l), Some(rho_t)) => fila(nombre, rho_t, rho_l, "", &clausula)?,
            (l, t) => {
                let lista = [("rho_l", l.is_none()), ("rho_t", t.is_none())];
                faltan(nombre, "", &clausula, &lista).unwrap_or_default()
            }
        });
    }
    let nombre = "Cuantia transversal distribuida";
    clausula.push_str("; Tabla 11.6.1, p. 185; CDCRD T5 5.11.13.1, p. 422");
    let Some(rho_t) = r.rho_t else {
        filas.extend(faltan(nombre, "", &clausula, &[("rho_t", true)]));
        return Ok(filas);
    };
    let (exigente, favorable) = rho_t_minimas(v, k, ve);
    let estricta = fila(nombre, exigente, rho_t, "", &clausula)?;
    let estricta = con_origen(estricta, r.rho_t_dato, r.rho_t_calc)?;
    let amplia = fila(nombre, favorable, rho_t, "", &clausula)?;
    let ch = dos_lecturas(estricta, &amplia, MOTIVO_UMBRAL);
    filas.push(sin_conformidad(ch, sin_barra));
    Ok(filas)
}

/// 450 mm (18.10.2.1) y 3 bw; lw/3 y lw/5 si el cortante exige refuerzo (11.7.2.1 y 11.7.3.1).
fn separaciones(v: &Entrada, k: &Geometria, ve: Option<f64>) -> Res<Vec<Objeto>> {
    let mut filas = Vec::new();
    let (exigente, favorable) = umbrales(v, k);
    let base = menor(0.45, 3.0 * v.bw);
    let sentidos = [
        (
            "s_l",
            v.refuerzo.s_l,
            "Separacion del refuerzo longitudinal",
            3.0,
            "5.11.14.2.1",
        ),
        (
            "s_t",
            v.refuerzo.s_t,
            "Separacion del refuerzo transversal",
            5.0,
            "5.11.14.3.1",
        ),
    ];
    for (clave, separacion, nombre, fraccion, del_codigo) in sentidos {
        let clausula = clausula(&format!(
            "18.10.2.1, p. 347; 11.7.2.1 y 11.7.3.1, p. 185-186; CDCRD T5 {del_codigo}, p. 423"
        ));
        let Some(separacion) = separacion else {
            filas.extend(faltan(nombre, "m", &clausula, &[(clave, true)]));
            continue;
        };
        let corto = menor(base, v.lw / fraccion);
        // Sin cortante de diseño, la lectura exigente supone que el refuerzo sí se exige.
        let estricto = if ve.is_none_or(|ve| ve > exigente) {
            corto
        } else {
            base
        };
        let amplio = if ve.is_some_and(|ve| ve > favorable) {
            corto
        } else {
            base
        };
        filas.push(dos_lecturas(
            fila(nombre, separacion, estricto, "m", &clausula)?,
            &fila(nombre, separacion, amplio, "m", &clausula)?,
            MOTIVO_UMBRAL,
        ));
    }
    Ok(filas)
}

/// Renglón de capas. Python conserva los enteros: las capas exigidas salen como entero y las
/// declaradas, como se escribieron.
fn fila_de_capas(nombre: &str, exigidas: i64, capas: Capas, clausula: &str) -> Res<Objeto> {
    let fila = fila(nombre, exigidas as f64, capas.valor, "capas", clausula)?;
    let fila = con(fila, "demanda", json!(exigidas));
    Ok(if capas.entero {
        con(fila, "capacidad", json!(capas.valor as i64))
    } else {
        fila
    })
}

fn capas(v: &Entrada, k: &Geometria, ve: Option<f64>) -> Res<Objeto> {
    let nombre = "Capas de refuerzo";
    let clausula = clausula("18.10.2.2, p. 347; 11.7.2.3, p. 185; CDCRD T5 5.11.14.2.3, p. 423");
    let Some(capas) = v.refuerzo.capas else {
        return Ok(faltan(nombre, "capas", &clausula, &[("capas", true)]).unwrap_or_default());
    };
    let fijo = !no_mayor(k.bw, 250.0) || k.razon_muro >= 2.0;
    let umbral = esfuerzo_cortante(0.17, v.lambda, v.fc, k.acv);
    let por_cortante = ve.is_some_and(|ve| !no_mayor(ve, umbral));
    let exigente = if fijo || por_cortante || ve.is_none() {
        2
    } else {
        1
    };
    let favorable = if fijo || por_cortante { 2 } else { 1 };
    Ok(dos_lecturas(
        fila_de_capas(nombre, exigente, capas, &clausula)?,
        &fila_de_capas(nombre, favorable, capas, &clausula)?,
        "Sin cortante de diseno no se sabe si Vu supera 0.17 lambda raiz(f'c) Acv.",
    ))
}

/// 18.10.2.4(a): muros con hw/lw >= 2, continuos y con una sola sección crítica.
fn extremos(v: &Entrada, k: &Geometria) -> Res<Option<Objeto>> {
    let a = &v.alcance;
    if k.razon_vn < 2.0
        || a.continuo_base_a_tope == Some(false)
        || a.seccion_critica_unica == Some(false)
    {
        return Ok(None);
    }
    let nombre = "Refuerzo longitudinal en los extremos";
    let clausula = clausula("18.10.2.4(a), p. 350");
    let Some(rho_extremo) = v.refuerzo.rho_extremo else {
        return Ok(faltan(nombre, "", &clausula, &[("rho_extremo", true)]));
    };
    let minima = rho_extremo_minima(v.fc, v.fy);
    fila(nombre, minima, rho_extremo, "", &clausula).map(Some)
}

/// Renglones de 18.10.2.
pub(super) fn refuerzo(v: &Entrada, k: &Geometria, ve: Option<f64>) -> Res<Vec<Objeto>> {
    let mut filas = cuantias(v, k, ve)?;
    filas.extend(separaciones(v, k, ve)?);
    filas.push(capas(v, k, ve)?);
    filas.extend(extremos(v, k)?);
    Ok(filas)
}
