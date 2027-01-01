//! Segmento vertical de muro estructural especial vaciado en sitio.
//!
//! CDCRD T5 5.15.7.1 remite entero a ACI 318-25 18.10. Existe porque el programa de análisis
//! entrega fuerzas y acero, pero no cierra la amplificación del cortante, los topes, la
//! necesidad de elemento de borde ni su detallado. Muro rectangular o con alas, con o sin
//! elementos de borde. Unidades de la entrada: kN, kN m, m, MPa y mm²; cuantías como razón.
//!
//! Mismo contrato JSON que `calculo/verificaciones/verificacion_muro_especial.py`: las mismas
//! claves en el mismo orden, los mismos textos y los mismos números. Donde dos lecturas de la
//! norma no coinciden no se elige: el renglón queda INCOMPLETO y trae `lectura_favorable`.
//!
//! Única diferencia deliberada con el motor en Python, hacia INCOMPLETO: donde Python
//! escribiría NaN o infinito, que JSON no admite, la entrada se declara malformada.

mod alcance;
mod borde;
mod borde_detalle;
mod calculo;
mod campos;
mod campos_partes;
mod claves;
mod coherencia;
mod coherencia_borde;
mod cortante;
mod cortante_mn;
mod cortante_mn_uso;
mod demandas;
mod entrada;
mod entrada_borde;
mod entrada_seccion;
mod extremos;
mod filas;
mod flexion;
mod flexion_datos;
mod formato;
mod huecos;
mod lectura;
mod modelo;
mod necesidad;
mod refuerzo;
mod resolucion;
mod seccion;
mod tipos;

#[cfg(test)]
mod pruebas;

pub(super) use campos::BLOQUES;
pub(super) use huecos::sin_huecos;

use super::numeros::{mayor, num, num_redondeado, Malformada, Res, PREFIJO_MALFORMADA};
use cortante::DatosCortante;
use filas::{redondeo, sin_valores, Geometria, CUMPLE, INCOMPLETO, NO_CUMPLE};
use lectura::Objeto;
use serde_json::{json, Value};
use tipos::Entrada;

/// Lo que esta verificación no comprueba aunque dé CUMPLE.
pub(super) const NO_COMPRUEBA: [&str; 9] = [
    "Desarrollo, empalmes y corte de barras (18.10.2.3) y extension del refuerzo de los extremos \
     (18.10.2.4(b) y (c)).",
    "Estribos traslapados y largo de sus ramas (18.10.6.4(f)), concreto del entrepiso (h), grapas \
     del alma (i), anclaje en el apoyo (j) y anclaje del refuerzo horizontal (k).",
    "Confinamiento (18.10.6.4(g)) de un elemento de borde que abarca ala y alma.",
    "Altura hasta la que sigue el elemento de borde por esfuerzo: hasta que la compresion baje de \
     0.15 f'c (18.10.6.3).",
    "El ala como muro en su propia direccion: su cortante, su refuerzo y sus bordes se revisan \
     aparte.",
    "Flexion biaxial y sismo en direcciones ortogonales combinadas (R18.10.6.4): el momento actua \
     en el plano del alma.",
    "omega_v = Mpr/Mu (18.10.3.3.3): se acepta declarado con su fuente o se usa la tabla; no se \
     calcula Mpr.",
    "Vigas de acople (18.10.7), machones (18.10.8), muros acoplados ductiles (18.10.9), juntas de \
     construccion (18.10.10), muros discontinuos (18.10.11) y prefabricados (18.11).",
    "Limite de altura del sistema estructural (CDCRD T2, tabla de sistemas), esbeltez y cortante \
     fuera del plano.",
];

fn identificador(entrada: &Value) -> Value {
    match entrada {
        Value::Object(e) => e.get("id").cloned().unwrap_or_else(|| json!("muro")),
        _ => json!("muro"),
    }
}

/// Veredicto y resumen de los renglones: (estado, `resumen`).
fn cerrar(chequeos: &[Objeto]) -> Res<(&'static str, Value)> {
    let hay = |estado: &str| chequeos.iter().any(|c| filas::estado(c) == estado);
    let estado = if hay(NO_CUMPLE) {
        NO_CUMPLE
    } else if hay(INCOMPLETO) {
        INCOMPLETO
    } else {
        CUMPLE
    };
    let ratio_maximo = chequeos
        .iter()
        .filter_map(filas::ratio)
        .reduce(mayor)
        .map(num)
        .transpose()?;
    let resumen = json!({
        "estado": estado,
        "cumple_todo": estado == CUMPLE,
        "ratio_maximo": ratio_maximo,
    });
    Ok((estado, resumen))
}

/// Resultado con un solo renglón INCOMPLETO: la entrada no vale o el muro cae fuera del
/// alcance.
fn solo(entrada: &Value, nombre: &str, motivo: &str) -> Value {
    let clausula =
        "CDCRD T5 5.15.7.1, p. 479; ACI 318-25 (SI) 18.10.1 y Tabla R18.10.1, p. 346-347";
    json!({
        "id": identificador(entrada),
        "avisos": [],
        "no_comprueba": NO_COMPRUEBA,
        "chequeos": [sin_valores(nombre, "", clausula, motivo)],
        "veredicto": INCOMPLETO,
        "resumen": {"estado": INCOMPLETO, "cumple_todo": false, "ratio_maximo": null},
    })
}

pub fn verificar(entrada: &Value) -> Value {
    evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        solo(entrada, "Entrada", &format!("{PREFIJO_MALFORMADA}{motivo}"))
    })
}

fn geometria(v: &Entrada, k: &Geometria) -> Res<Value> {
    Ok(json!({
        "lw": num(v.lw)?,
        "bw": num(v.bw)?,
        "Acv_m2": num_redondeado(k.acv / 1e6, 6)?,
        "hw_lw_segmento": num_redondeado(k.razon_segmento, 6)?,
        "hw_lw_muro": num_redondeado(k.razon_muro, 6)?,
        "hwcs_lw": redondeo(k.hwcs_lw)?,
    }))
}

/// Bloque `cortante` de la salida.
fn cortante(k: &Geometria, d: &DatosCortante) -> Res<Value> {
    let en_kn = |valor: Option<f64>| redondeo(valor.map(|x| x / 1000.0));
    let phi = |valor: Option<f64>| valor.map(num).transpose();
    let mut bloque = json!({
        "omega_v": redondeo(d.omega_v)?,
        "omega_dinamico": redondeo(d.omega_dinamico)?,
        "hn_pies": redondeo(d.hn_pies)?,
        "factor": redondeo(d.factor)?,
        "origen_factor": d.origen_factor,
        "Ve_kN": en_kn(d.ve)?,
        "alfa_c": redondeo(d.alfa_c)?,
        "Vn_kN": en_kn(d.vn)?,
        "phi_exigente": phi(d.phis.map(|p| p.0))?,
        "phi_favorable": phi(d.phis.map(|p| p.1))?,
        "alfa_sh": num_redondeado(k.alfa_sh, 6)?,
    });
    for (clave, valor) in cortante_mn_uso::salida(&d.de_mn)? {
        bloque[clave] = valor;
    }
    Ok(bloque)
}

fn evaluar(entrada: &Value) -> Res<Value> {
    let v = entrada::leer(entrada)?;
    let mut k = Geometria::de(&v);
    let fuera = alcance::fuera_de_alcance(&v, &k);
    if !fuera.is_empty() {
        let motivo = format!("Fuera del alcance de este guion: {}.", fuera.join("; "));
        return Ok(solo(entrada, "Alcance", &motivo));
    }

    let m = modelo::Modelo::de(&v, &k)?;
    let flex = flexion::resolver(&v, &k, &m);
    k.alfa_sh = alcance::alfa_sh(&k, &m);
    let (mut d, sin_cortante) = cortante::cortante_diseno(&v, &k);
    d.de_mn = cortante_mn::calcular(&v, &k, &m, flex.as_ref())?;
    let mut chequeos = vec![alcance::materiales(&v)?, alcance::cota(&v)?];
    chequeos.extend(refuerzo::refuerzo(&v, &k, d.ve)?);
    chequeos.extend(sin_cortante);
    chequeos.extend(cortante::cortante_critico(&v, d.ve)?);
    chequeos.extend(cortante::resistencia(&v, &k, &mut d)?);
    let mut avisos = demandas::avisos(&v, &m);
    avisos.extend(cortante_mn_uso::avisos_de_lambda(&d.de_mn, d.vn));
    let (datos_borde, filas_borde) = extremos::borde(&v, &k, d.ve, &m, flex.as_ref(), &mut avisos)?;
    chequeos.extend(filas_borde);
    chequeos.extend(flexion::filas(&v, &m, flex.as_ref(), &mut avisos)?);
    let mut todos = alcance::avisos(&v, &d);
    todos.append(&mut avisos);
    let r = &v.refuerzo;
    let (veredicto, resumen) = cerrar(&chequeos)?;
    Ok(json!({
        "id": identificador(entrada),
        "geometria": geometria(&v, &k)?,
        "cortante": cortante(&k, &d)?,
        "refuerzo": {
            "rho_l": redondeo(r.rho_l)?,
            "rho_t": redondeo(r.rho_t)?,
            "rho_l_calculada": redondeo(r.rho_l_calc)?,
            "rho_t_calculada": redondeo(r.rho_t_calc)?,
        },
        "seccion": flexion_datos::datos(&v, &k, &m, flex.as_ref())?,
        "borde": datos_borde,
        "chequeos": chequeos,
        "avisos": todos,
        "no_comprueba": NO_COMPRUEBA,
        "veredicto": veredicto,
        "resumen": resumen,
    }))
}
