//! Lectura y validación de la entrada. Sin cálculo normativo.
//!
//! El orden de las lecturas es el del motor en Python: decide qué error se informa primero.
//! Alas, acero concentrado, cotas, combinaciones y nivel se leen en `entrada_seccion`; el
//! borde, en `entrada_borde`.

use super::super::numeros::{malformada, mayor, Res};
use super::claves::ALCANCE;
use super::coherencia::incoherencia;
use super::entrada_borde::leer_borde;
use super::entrada_seccion::{cuantia_de_barras, leer_cotas_y_nivel, leer_seccion};
use super::lectura::{
    capas, claves, libre, lista, logico, no_negativo, numero, obligatorio, positivo, seccion,
    seccion_obligatoria, texto, Objeto, Signo,
};
use super::tipos::{Alcance, Analisis, Conjunto, Cortante, Entrada, Fuerzas, Otro, Refuerzo};
use serde_json::Value;

fn alcance(e: &Objeto, vacio: &Objeto) -> Res<Alcance> {
    let bruto = seccion(e, "alcance")?.unwrap_or(vacio);
    let mut leidos = [None; 5];
    for (leido, clave) in leidos.iter_mut().zip(ALCANCE) {
        *leido = logico(bruto, clave)?;
    }
    let [continuo_base_a_tope, seccion_critica_unica, seccion_rectangular, vaciado_en_sitio, vigas_de_acople] =
        leidos;
    Ok(Alcance {
        vaciado_en_sitio,
        seccion_rectangular,
        vigas_de_acople,
        continuo_base_a_tope,
        seccion_critica_unica,
    })
}

/// Geometría del muro, en el orden lw, bw, hw, hw_muro, lw_muro, hwcs, hn, hu.
struct Muro {
    lw: f64,
    bw: f64,
    hw: f64,
    opcionales: [Option<f64>; 5],
}

fn muro(bruto: &Objeto) -> Res<Muro> {
    let lw = obligatorio(bruto, "lw", Signo::Positivo)?;
    let bw = obligatorio(bruto, "bw", Signo::Positivo)?;
    let hw = obligatorio(bruto, "hw", Signo::Positivo)?;
    let mut opcionales = [None; 5];
    for (leido, clave) in opcionales
        .iter_mut()
        .zip(["hw_muro", "lw_muro", "hwcs", "hn", "hu"])
    {
        *leido = positivo(bruto, clave)?;
    }
    let (hw_muro, lw_muro) = (opcionales[0], opcionales[1]);
    if hw_muro.is_none() != lw_muro.is_none() {
        return malformada(
            "hw_muro y lw_muro van juntos: son la altura y la longitud del muro entero",
        );
    }
    if let (Some(alto), Some(largo)) = (hw_muro, lw_muro) {
        if alto < hw || largo < lw {
            return malformada(
                "el muro entero (hw_muro, lw_muro) no puede ser menor que el segmento (hw, lw)",
            );
        }
    }
    if bw > lw {
        return malformada("bw es mayor que lw: el espesor no puede superar la longitud");
    }
    Ok(Muro {
        lw,
        bw,
        hw,
        opcionales,
    })
}

/// Cuantías declaradas y calculadas con barra, separación, capas y espesor; la barra puede
/// cambiar por dirección.
fn refuerzo(e: &Objeto, vacio: &Objeto, bw: f64) -> Res<Refuerzo> {
    let bruto = seccion(e, "refuerzo")?.unwrap_or(vacio);
    let rho_l_dato = no_negativo(bruto, "rho_l")?;
    let rho_t_dato = no_negativo(bruto, "rho_t")?;
    let rho_extremo = no_negativo(bruto, "rho_extremo")?;
    let s_l = positivo(bruto, "s_l")?;
    let s_t = positivo(bruto, "s_t")?;
    let comun = positivo(bruto, "db")?;
    let capas = capas(bruto, "refuerzo")?;
    let db_l = positivo(bruto, "db_l")?.or(comun);
    let rho_l_calc = cuantia_de_barras(db_l, s_l, capas, bw);
    let db_t = positivo(bruto, "db_t")?.or(comun);
    let rho_t_calc = cuantia_de_barras(db_t, s_t, capas, bw);
    Ok(Refuerzo {
        rho_l_dato,
        rho_t_dato,
        rho_extremo,
        s_l,
        s_t,
        capas,
        db_l,
        db_t,
        rho_l_calc,
        rho_t_calc,
        rho_l: rho_l_dato.or(rho_l_calc),
        rho_t: rho_t_dato.or(rho_t_calc),
        db: db_l.zip(db_t).map(|(l, t)| mayor(l, t)),
    })
}

/// Otros segmentos verticales que comparten la fuerza lateral (18.10.4.4).
fn conjunto(cortante: &Objeto) -> Res<Option<Conjunto>> {
    let Some(bruto) = seccion(cortante, "conjunto")? else {
        return Ok(None);
    };
    let brutos = lista(bruto, "otros", "otros")?.unwrap_or_default();
    if brutos.is_empty() {
        return malformada("conjunto.otros debe ser una lista con al menos un segmento");
    }
    let mut otros = Vec::with_capacity(brutos.len());
    for otro in brutos {
        otros.push(Otro {
            lw: obligatorio(otro, "lw", Signo::Positivo)?,
            bw: obligatorio(otro, "bw", Signo::Positivo)?,
            hw: obligatorio(otro, "hw", Signo::Positivo)?,
            rho_t: obligatorio(otro, "rho_t", Signo::NoNegativo)?,
            pu_min: libre(otro, "Pu_min")?,
        });
    }
    let ve_total = obligatorio(bruto, "Ve_total", Signo::NoNegativo)?;
    Ok(Some(Conjunto { ve_total, otros }))
}

fn cortante(e: &Objeto, vacio: &Objeto) -> Res<Cortante> {
    let bruto = seccion(e, "cortante")?.unwrap_or(vacio);
    let analisis = match texto(bruto, "analisis")?.as_deref() {
        None => None,
        Some("lineal") => Some(Analisis::Lineal),
        Some("no_lineal") => Some(Analisis::NoLineal),
        Some(_) => return malformada("cortante.analisis debe ser \"lineal\" o \"no_lineal\""),
    };
    let vu_eh = no_negativo(bruto, "VuEh")?;
    let vu_no_sismico = libre(bruto, "Vu_no_sismico")?;
    let ve_no_lineal = no_negativo(bruto, "Ve_no_lineal")?;
    let omega_v_dato = positivo(bruto, "omega_v")?;
    let omega_0 = positivo(bruto, "omega_0")?;
    let fuente_omega_v = texto(bruto, "fuente_omega_v")?;
    let fuente_mn = texto(bruto, "fuente_Mn")?;
    let fuente_ve = texto(bruto, "fuente_Ve")?;
    let vn_menor = logico(bruto, "Vn_menor_que_cortante_de_Mn")?;
    if omega_v_dato.is_some() && omega_0.is_some() {
        return malformada("declare cortante.omega_v o cortante.omega_0, no los dos");
    }
    Ok(Cortante {
        analisis,
        vu_eh,
        vu_no_sismico,
        ve_no_lineal,
        omega_v_dato,
        omega_0,
        fuente_omega_v,
        fuente_mn,
        fuente_ve,
        vn_menor,
        conjunto: conjunto(bruto)?,
    })
}

fn fuerzas_criticas(critica: &Objeto) -> Res<Fuerzas> {
    let mu = no_negativo(critica, "Mu")?;
    let vu = positivo(critica, "Vu")?;
    let pu = libre(critica, "Pu")?;
    let pu_min = libre(critica, "Pu_min")?;
    if let (Some(mayor), Some(menor)) = (pu, pu_min) {
        if menor > mayor {
            return malformada("Pu_min no puede ser mayor que Pu (compresion positiva)");
        }
    }
    Ok(Fuerzas { mu, vu, pu, pu_min })
}

/// `flexocompresion`: (dc, fuente).
fn flexocompresion(e: &Objeto) -> Res<(Option<f64>, Option<String>)> {
    match seccion(e, "flexocompresion")? {
        None => Ok((None, None)),
        Some(flexo) => Ok((
            numero(flexo, "dc", Signo::NoNegativo)?,
            texto(flexo, "fuente")?,
        )),
    }
}

/// Valida la entrada y la aplana. El error dice el dato que falla.
pub(super) fn leer(entrada: &Value) -> Res<Entrada> {
    let Value::Object(e) = entrada else {
        return malformada("la entrada debe ser un objeto JSON");
    };
    claves(e, "")?;
    let vacio = Objeto::new();
    let alcance = alcance(e, &vacio)?;
    let bruto = seccion_obligatoria(e, "muro")?;
    let m = muro(bruto)?;
    let [hw_muro, lw_muro, hwcs, hn, hu] = m.opcionales;

    let materiales = seccion_obligatoria(e, "materiales")?;
    let fc = obligatorio(materiales, "fc", Signo::Positivo)?;
    let fy = obligatorio(materiales, "fy", Signo::Positivo)?;
    let fyt = obligatorio(materiales, "fyt", Signo::Positivo)?;
    let lambda = positivo(materiales, "lambda")?.unwrap_or(1.0);
    let refuerzo = refuerzo(e, &vacio, m.bw)?;
    let cortante = cortante(e, &vacio)?;
    let critica = seccion(e, "seccion_critica")?.unwrap_or(&vacio);
    let fuerzas = fuerzas_criticas(critica)?;
    let borde = leer_borde(e, &vacio)?;
    let seccion = leer_seccion(e, &vacio, (m.lw, m.bw), &alcance, &borde)?;
    let cotas = leer_cotas_y_nivel(e, bruto, critica, (m.lw, hwcs), fuerzas)?;
    let (dc, fuente_dc) = flexocompresion(e)?;
    let v = Entrada {
        alcance,
        lw: m.lw,
        bw: m.bw,
        hw: m.hw,
        hw_muro,
        lw_muro,
        hwcs,
        hn,
        hu,
        fc,
        fy,
        fyt,
        lambda,
        refuerzo,
        cortante,
        fuerzas: cotas.fuerzas,
        borde,
        alas: seccion.alas,
        area_bruta: seccion.area_bruta,
        barras: seccion.barras,
        cota_arranque: cotas.cota_arranque,
        cota_critica: cotas.cota_critica,
        combinaciones: cotas.combinaciones,
        x_referencia: cotas.x_referencia,
        critica: cotas.critica,
        nivel: cotas.nivel,
        altura_sobre: cotas.altura_sobre,
        dc,
        fuente_dc,
    };
    match incoherencia(&v) {
        Some(motivo) => malformada(motivo),
        None => Ok(v),
    }
}
