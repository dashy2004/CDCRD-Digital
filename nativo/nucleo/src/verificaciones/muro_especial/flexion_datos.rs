//! Resumen de la sección y del diagrama de interacción para la salida.

use super::super::numeros::{num, num_redondeado, Res};
use super::demandas::Demanda;
use super::filas::Geometria;
use super::flexion::Flexion;
use super::modelo::Modelo;
use super::resolucion::Punto;
use super::seccion::propiedades;
use super::tipos::Entrada;
use serde_json::{json, Value};

/// Cada demanda con su momento declarado, el trasladado al centroide y, si hay diagrama, su
/// razón.
fn demanda(d: &Demanda, m: &Modelo, flex: Option<&Flexion>) -> Res<Value> {
    let mut caso = json!({
        "origen": d.origen,
        "sentido": d.sentido,
        "comprime": format!("extremo {}", d.sentido),
        "Pu_kN": num(d.pu)?,
        "Mu_declarado_kNm": num_redondeado(d.mu, 3)?,
        "excentricidad_m": num_redondeado(m.excentricidad, 6)?,
        "Mu_centroide_kNm": num_redondeado(d.mu_centroide, 3)?,
    });
    let punto = flex
        .and_then(|flex| flex.punto(d.sentido, d.pu * 1000.0))
        .and_then(|p| p.aci);
    if let Some(p) = punto.filter(|p| p.phi_mn > 0.0) {
        caso["phiMn_kNm"] = num_redondeado(p.phi_mn / 1e6, 3)?;
        caso["ratio"] = num_redondeado(d.mu_centroide.abs() * 1e6 / p.phi_mn, 6)?;
    }
    Ok(caso)
}

fn alas(k: &Geometria, m: &Modelo) -> Res<Vec<Value>> {
    let mut lista = Vec::new();
    for (i, ala) in m.alas.iter().enumerate() {
        let Some(ala) = ala else { continue };
        lista.push(json!({
            "extremo": i + 1,
            "espesor_m": num_redondeado(ala.tf / 1000.0, 6)?,
            "vuelo_efectivo_a_m": num_redondeado(ala.vuelo_a / 1000.0, 6)?,
            "vuelo_efectivo_b_m": num_redondeado(ala.vuelo_b / 1000.0, 6)?,
            "ancho_efectivo_total_m": num_redondeado((k.bw + ala.vuelo) / 1000.0, 6)?,
        }));
    }
    Ok(lista)
}

/// Un axial de un sentido: phi y phi Mn en las dos lecturas, eje neutro y Mn.
fn caso(punto: &Punto) -> Res<Value> {
    let mut caso = json!({"Pu_kN": num_redondeado(punto.pu / 1000.0, 3)?});
    for (diseno, sufijo) in [(punto.aci, ""), (punto.codigo, "_codigo")] {
        if let Some(p) = diseno {
            caso[format!("phi{sufijo}")] = num_redondeado(p.phi, 6)?;
            caso[format!("phiMn{sufijo}_kNm")] = num_redondeado(p.phi_mn / 1e6, 3)?;
        }
    }
    if let Some(p) = punto.aci {
        caso["c_m"] = num_redondeado(p.c / 1000.0, 6)?;
        caso["et"] = num_redondeado(p.et, 6)?;
    }
    if let Some(n) = punto.nominal {
        caso["Mn_kNm"] = num_redondeado(n.mn / 1e6, 3)?;
        caso["c_nominal_m"] = num_redondeado(n.c / 1000.0, 6)?;
    }
    Ok(caso)
}

fn sentidos(flex: &Flexion) -> Res<Vec<Value>> {
    let mut lista = Vec::new();
    for (i, puntos) in flex.puntos.iter().enumerate() {
        let casos = puntos.iter().map(caso).collect::<Res<Vec<Value>>>()?;
        lista.push(json!({
            "sentido": i + 1,
            "comprime": format!("extremo {}", i + 1),
            "dt_m": num_redondeado(flex.dt[i] / 1000.0, 6)?,
            "casos": casos,
        }));
    }
    Ok(lista)
}

/// Bloque `seccion` de la salida.
pub(super) fn datos(v: &Entrada, k: &Geometria, m: &Modelo, flex: Option<&Flexion>) -> Res<Value> {
    let demandas = m
        .demandas
        .iter()
        .map(|d| demanda(d, m, flex))
        .collect::<Res<Vec<Value>>>()?;
    let mut r = json!({
        "calculada": flex.is_some(),
        "alas": alas(k, m)?,
        "sentidos": [],
        "demandas": demandas,
        "x_referencia_momentos_m": v.x_referencia.map(num).transpose()?,
        "excentricidad_m": num_redondeado(m.excentricidad, 6)?,
    });
    if let Some(geometria) = &m.geometria {
        let (area, xg, inercia) = propiedades(geometria);
        r["area_m2"] = num_redondeado(area / 1e6, 6)?;
        r["centroide_desde_extremo_1_m"] = num_redondeado(xg / 1000.0, 6)?;
        r["inercia_m4"] = num_redondeado(inercia / 1e12, 6)?;
    }
    let Some(flex) = flex else {
        return Ok(r);
    };
    r["sentidos"] = Value::Array(sentidos(flex)?);
    r["Mn_max_kNm"] = match flex.mn_max {
        Some(mn) => num_redondeado(mn / 1e6, 3)?,
        None => Value::Null,
    };
    Ok(r)
}
