//! Cortante en una dirección, punzonamiento y flexión con la carga última neta.
//! Sin peso propio: lo resiste el suelo directamente.

use super::super::numeros::{dividir, mayor, menor, num_redondeado, Res};
use super::entrada::{Eje, Posicion, Zapata};
use super::filas::{chk, incompleto, sin_valores};
use super::flexion::{self, Acero};
use super::ubicacion::{
    motivo_momentos, sin_conformidad, Ubicacion, MOTIVO_EXCENTRICA, MOTIVO_TRANSFERENCIA,
};
use super::Objeto;
use serde_json::json;

/// ACI 318-19 Tabla 21.2.1: factor de reducción para cortante.
const PHI_CORTE: f64 = 0.75;
/// ACI 318-19 19.2.4.3: hormigón de peso normal.
const LAMBDA: f64 = 1.0;

const CLAUSULA_CORTE: &str =
    "CDCRD T5 5.6.9.15, Tabla 25 (c), p. 352-353; 5.14.8, p. 450 / phi ACI 318-19 21.2.1";
const CLAUSULA_PUNZONAMIENTO: &str =
    "CDCRD T5 5.6.10.15, Tabla 27, p. 359; ACI 318-19 22.6.5.2 / phi 21.2.1";

pub(super) fn chequear(z: &Zapata, u: &Ubicacion) -> Res<Vec<Objeto>> {
    let qu = dividir(z.pu, z.area)?;
    let (mut cortes, mut flexiones) = (Vec::new(), Vec::new());
    for eje in [Eje::X, Eje::Y] {
        let nombre_corte = format!("Cortante en una direccion {}", eje.nombre());
        let excentrica = u.choca(eje).then_some(MOTIVO_EXCENTRICA);
        if let Some(motivo) = u.sin_ubicar.or(excentrica) {
            let clausula = "CDCRD T5 5.6.9.15; 5.14.10.2";
            cortes.push(sin_valores(&nombre_corte, "kN", clausula, motivo));
            let nombre = flexion::nombre(eje);
            flexiones.push(sin_valores(&nombre, "mm2", "CDCRD T5 5.14.10.1", motivo));
            continue;
        }
        let acero = Acero::calcular(z, eje, qu)?;
        cortes.push(cortante(z, &nombre_corte, &acero, qu)?);
        flexiones.push(flexion::chequear(&acero)?);
    }
    cortes.push(punzonamiento(z, u)?);
    cortes.append(&mut flexiones);
    let motivo = motivo_momentos(z);
    Ok(cortes
        .into_iter()
        .map(|fila| sin_conformidad(fila, motivo.as_deref()))
        .collect())
}

/// phi Vc sin refuerzo de cortante. El factor de tamaño se ignora en cimientos: T5 5.14.8.
fn cortante(z: &Zapata, nombre: &str, a: &Acero, qu: f64) -> Res<Objeto> {
    let xv = a.voladizo - a.d;
    if xv <= 0.0 {
        let motivo = "La seccion critica, a d de la cara de la columna, cae fuera de la zapata; \
                      este modelo no puede verificarla.";
        return Ok(sin_valores(nombre, "kN", CLAUSULA_CORTE, motivo));
    }
    let Some(area) = a.provisto.or(a.requerido()) else {
        let motivo = format!(
            "La seccion no alcanza a flexion y no se declaro As_provisto_{}_mm2: no hay acero \
             con que estimar la cuantia.",
            a.eje.nombre()
        );
        return Ok(sin_valores(nombre, "kN", CLAUSULA_CORTE, &motivo));
    };
    let cuantia = dividir(area, a.ancho * a.d * 1e6)?;
    let vc = menor(0.66 * cuantia.powf(1.0 / 3.0), 0.42) * LAMBDA * z.raiz_fc; // MPa
    let demanda = qu * a.ancho * xv;
    let capacidad = PHI_CORTE * vc * a.ancho * a.d * 1000.0;
    let mut fila = chk(nombre, demanda, capacidad, "kN", CLAUSULA_CORTE)?;
    fila.insert("cuantia".to_owned(), num_redondeado(cuantia, 6)?);
    if a.provisto.is_none() {
        let supuesto = format!(
            "Sin As_provisto_{}_mm2: se usa el acero requerido por flexion.",
            a.eje.nombre()
        );
        fila.insert("supuesto_acero".to_owned(), json!(supuesto));
    }
    Ok(fila)
}

/// Sección a d/2 de la columna: ACI 318-19 22.6.4.1, 22.6.5.2 y 22.6.5.3.
///
/// Hacia un borde el perímetro no pasa de él: el lado mide c + d/2 en vez de c + d, y falta
/// el lado paralelo al borde. El factor de tamaño se omite en cimientos aislados: CDCRD T5
/// 5.14.8 y ACI 318-19 13.2.6.2.
fn punzonamiento(z: &Zapata, u: &Ubicacion) -> Res<Objeto> {
    let nombre = "Punzonamiento";
    let sin = |motivo| Ok(sin_valores(nombre, "kN", CLAUSULA_PUNZONAMIENTO, motivo));
    let alfa_s = match z.posicion {
        Some(Posicion::Interior) => 40_u32,
        Some(Posicion::Borde) => 30,
        _ => 20,
    };
    if let Some(motivo) = u.sin_ubicar {
        return sin(motivo);
    }
    let (en_x, en_y, d) = (u.choca(Eje::X), u.choca(Eje::Y), z.d);
    let bx = z.cx + if en_x { d / 2.0 } else { d };
    let by = z.cy + if en_y { d / 2.0 } else { d };
    if bx >= z.b || by >= z.l {
        return sin("El perimetro critico, a d/2 de la columna, no cabe en la zapata.");
    }
    let lados = |hay_borde: bool| if hay_borde { 1.0 } else { 2.0 };
    let b0 = lados(en_y) * bx + lados(en_x) * by;
    let vu = z.pu - dividir(z.pu, z.area)? * bx * by;
    let beta = dividir(mayor(z.cx, z.cy), menor(z.cx, z.cy))?;
    let vc_a = 0.33 * LAMBDA * z.raiz_fc;
    let vc_b = 0.17 * (1.0 + dividir(2.0, beta)?) * LAMBDA * z.raiz_fc;
    // La Tabla 27 (c) del CDCRD imprime 0.83; ACI 318-19 da 0.083, el menor. Posible errata.
    let vc_c = 0.083 * (2.0 + dividir(f64::from(alfa_s) * d, b0)?) * LAMBDA * z.raiz_fc;
    let vc = menor(menor(vc_a, vc_b), vc_c);
    let phi_vc = PHI_CORTE * vc * (b0 * 1000.0) * (d * 1000.0) / 1000.0;
    let mut fila = chk(nombre, vu, phi_vc, "kN", CLAUSULA_PUNZONAMIENTO)?;
    fila.insert(
        "detalle".to_owned(),
        json!({
            "b0_m": num_redondeado(b0, 3)?,
            "beta": num_redondeado(beta, 2)?,
            "alfa_s": alfa_s,
            "vc_MPa": num_redondeado(vc, 3)?,
            "vc_expresiones_MPa": [
                num_redondeado(vc_a, 3)?,
                num_redondeado(vc_b, 3)?,
                num_redondeado(vc_c, 3)?,
            ],
        }),
    );
    Ok(sin_conformidad(
        fila,
        (en_x || en_y).then_some(MOTIVO_TRANSFERENCIA),
    ))
}

/// 25 db es una regla preliminar: el renglón queda siempre INCOMPLETO hasta
/// verificar ldh y los detalles reales según ACI 318-19 25.4.3.
pub(super) fn espesor_por_desarrollo(z: &Zapata) -> Res<Objeto> {
    /// Regla preliminar del SOP: espesor mínimo de 25 diámetros del arranque.
    const DIAMETROS: f64 = 25.0;
    Ok(incompleto(
        "Espesor por longitud de desarrollo del arranque",
        num_redondeado(DIAMETROS * z.db_columna, 6)?,
        num_redondeado(z.h, 6)?,
        "m",
        "SOP firma 3.4; ACI 318-19 25.4.3",
        "25 db es una regla preliminar del SOP; falta verificar ldh y detalles reales segun ACI.",
    ))
}
