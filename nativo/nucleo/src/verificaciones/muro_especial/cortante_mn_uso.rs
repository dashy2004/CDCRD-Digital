//! Lo que se hace con el cortante asociado a Mn ya calculado: decidir phi, avisar si lo
//! gobierna un sismo pequeño en el plano y escribir su parte de la salida.

use super::super::numeros::{num_redondeado, redondear, Res};
use super::calculo::no_mayor;
use super::cortante::DatosCortante;
use super::cortante_mn::{Caso, DeMn};
use super::formato::{f, g};
use super::tipos::Entrada;
use serde_json::{json, Value};

const METODO: &str = "Axial de la combinacion fijo (ACI 318-25 21.2.4.1, p. 435; CDCRD T5 \
    5.5.5.1, p. 344-345). El contraste, con el axial creciendo con el sismo, no es de norma. En \
    los dos, V = |V_g| + lambda |V_E|: el cortante de gravedad se suma siempre, por decision \
    nuestra y del lado seguro.";
const MOTIVO_MN: &str = "El cortante asociado a Mn calculado y \
    cortante.Vn_menor_que_cortante_de_Mn no concuerdan: se usa la lectura exigente. ";

/// Si Vn es menor que el cortante asociado a Mn (21.2.4.1): calculado si se puede; si no, el
/// declarado. Si se calcula y además se declara, y no concuerdan, vale la lectura exigente y
/// se deja dicho en `d.aviso_mn`.
pub(super) fn vn_menor(v: &Entrada, d: &mut DatosCortante, vn: f64) -> Option<bool> {
    let declarado = v.cortante.vn_menor;
    if let Some(pendiente) = d.de_mn.no_concluyente.as_deref().filter(|p| !p.is_empty()) {
        // Datos correctos con los que algún caso no se puede calcular: no se aprueba con 0.75.
        d.aviso_contraste = Some(format!(
            "El cortante asociado a Mn (21.2.4.1, p. 435) no se puede establecer {pendiente}: se \
             toma phi = 0.60."
        ));
        return Some(true);
    }
    let Some(v_de_mn) = d.de_mn.v else {
        return declarado;
    };
    let mut calculado = !no_mayor(v_de_mn, vn);
    // Contraste con el axial creciendo con el sismo (no es de norma): solo puede endurecer.
    let contraste = d.de_mn.v_contraste;
    if d.de_mn.contraste_fallido {
        d.aviso_contraste = Some(
            "El contraste del cortante asociado a Mn con el axial creciendo con el sismo no \
             encuentra cruce con la curva nominal: no se aprueba con phi = 0.75; se toma 0.60."
                .to_owned(),
        );
        calculado = true;
    } else if let Some(contraste) = contraste.filter(|c| !no_mayor(*c, vn) != calculado) {
        d.aviso_contraste = Some(format!(
            "El cortante asociado a Mn con el axial de la combinacion fijo (21.2.4.1), {} kN, y \
             el contraste con el axial creciendo con el sismo, {} kN, caen a lados distintos de \
             Vn = {} kN: se toma phi = 0.60.",
            f(v_de_mn / 1000.0, 1),
            f(contraste / 1000.0, 1),
            f(vn / 1000.0, 1)
        ));
        calculado = true;
    }
    if declarado.is_none_or(|dato| dato == calculado) {
        return Some(calculado);
    }
    let relacion = if calculado {
        "es menor que"
    } else {
        "no es menor que"
    };
    d.aviso_mn = Some(format!(
        "{MOTIVO_MN}Calculado: Vn = {} kN {relacion} el cortante asociado a Mn, {} kN.",
        f(vn / 1000.0, 1),
        f(v_de_mn / 1000.0, 1)
    ));
    Some(true)
}

/// Número de la salida de un caso: redondeado a seis cifras, o nulo.
fn cifra(valor: Option<f64>) -> Res<Value> {
    valor.map_or(Ok(Value::Null), |x| num_redondeado(x, 6))
}

/// Como `cifra`, con el redondeo previo a tres cifras de los momentos y los cortantes.
fn cifra_corta(valor: Option<f64>) -> Res<Value> {
    cifra(valor.map(|x| redondear(x, 3)))
}

fn salida_de_caso(c: &Caso) -> Res<Value> {
    Ok(json!({
        "origen": c.origen,
        "sentido": c.sentido,
        "Pu_kN": cifra(Some(c.pu))?,
        "Pu_Eh_kN": cifra(Some(c.p_e))?,
        "Mn_kNm": cifra_corta(c.mn)?,
        "M_g_centroide_kNm": cifra_corta(Some(c.m_g))?,
        "M_E_centroide_kNm": cifra_corta(Some(c.m_e))?,
        "V_g_kN": cifra(Some(c.v_g))?,
        "V_E_kN": cifra(Some(c.v_e))?,
        "lambda": cifra(c.lambda)?,
        "V_kN": cifra_corta(c.v)?,
        "lambda_contraste": cifra(c.lambda_contraste)?,
        "V_contraste_kN": cifra_corta(c.v_contraste)?,
        "gobierna": c.gobierna,
        "motivo": c.motivo,
    }))
}

/// Claves del bloque `cortante` de la salida: (clave, valor), en su orden.
pub(super) fn salida(r: &DeMn) -> Res<Vec<(&'static str, Value)>> {
    let casos = r
        .casos
        .iter()
        .map(salida_de_caso)
        .collect::<Res<Vec<Value>>>()?;
    let en_kn = |valor: Option<f64>| match valor {
        Some(x) => num_redondeado(x / 1000.0, 3),
        None => Ok(Value::Null),
    };
    let metodo = if casos.is_empty() {
        Value::Null
    } else {
        json!(METODO)
    };
    Ok(vec![
        ("cortante_de_Mn_kN", en_kn(r.v)?),
        ("cortante_de_Mn_contraste_kN", en_kn(r.v_contraste)?),
        ("cortante_de_Mn_metodo", metodo),
        ("cortante_de_Mn_casos", Value::Array(casos)),
    ])
}

/// Criterio nuestro, no de norma: por encima se avisa; nada más cambia.
const LAMBDA_ALTA: f64 = 3.0;

/// El primero de los casos con mayor cortante, como `max(..., key=...)` de Python.
fn el_de_mayor_cortante<'a>(casos: &[(&'a Caso, f64, f64)]) -> Option<(&'a Caso, f64, f64)> {
    let mut elegido: Option<(&Caso, f64, f64)> = None;
    for caso in casos {
        if elegido.is_none_or(|e| caso.2 > e.2) {
            elegido = Some(*caso);
        }
    }
    elegido
}

/// Texto del aviso si el caso de mayor cortante tiene lambda mayor que `LAMBDA_ALTA`. Cada
/// caso resuelto va con su lambda y su cortante: los de la norma o los del contraste.
fn aviso(resueltos: &[(&Caso, f64, f64)], encabezado: &str) -> Option<String> {
    let (gobierna, lambda, v) = el_de_mayor_cortante(resueltos)?;
    if lambda <= LAMBDA_ALTA {
        return None;
    }
    let bajos: Vec<(&Caso, f64, f64)> = resueltos
        .iter()
        .copied()
        .filter(|caso| caso.1 <= LAMBDA_ALTA)
        .collect();
    let resto = match el_de_mayor_cortante(&bajos) {
        Some((otro, _, v_otro)) => format!(
            "Entre los casos con lambda <= {} el mayor es {} kN ({}).",
            g(LAMBDA_ALTA),
            f(v_otro, 1),
            otro.origen
        ),
        None => format!("No hay ningun caso con lambda <= {}.", g(LAMBDA_ALTA)),
    };
    Some(format!(
        "{encabezado} lo gobierna {} con lambda = {}, mayor que {} (criterio nuestro, no de \
         norma), y V = {} kN. Su momento sismico en el plano del muro es pequeno ({} kN m en el \
         centroide) y hay que multiplicarlo mucho para llegar a Mn: el valor es conservador y se \
         mantiene. {resto}",
        gobierna.origen,
        f(lambda, 2),
        g(LAMBDA_ALTA),
        f(v, 1),
        f(gobierna.m_e.abs(), 1)
    ))
}

/// Aviso informativo, uno como mucho: no cambia V, phi, filas ni veredicto. Avisa del método
/// de la norma si su caso que gobierna pasa de `LAMBDA_ALTA`. Si no, avisa del contraste
/// cuando es el que decide phi (los dos cortantes caen a lados distintos de Vn, en N) y el
/// suyo pasa.
pub(super) fn avisos_de_lambda(r: &DeMn, vn: Option<f64>) -> Vec<String> {
    let de_norma: Vec<(&Caso, f64, f64)> = r
        .casos
        .iter()
        .filter_map(|c| Some((c, c.lambda?, c.v?)))
        .collect();
    let mut texto = aviso(&de_norma, "El cortante asociado a Mn");
    let sin_aviso = texto.is_none();
    if let (true, Some(vn), Some(v), Some(v_contraste)) = (sin_aviso, vn, r.v, r.v_contraste) {
        if (v_contraste > vn) != (v > vn) {
            let de_contraste: Vec<(&Caso, f64, f64)> = r
                .casos
                .iter()
                .filter_map(|c| Some((c, c.lambda_contraste?, c.v_contraste?)))
                .collect();
            texto = aviso(
                &de_contraste,
                "El cortante asociado a Mn del contraste con el axial creciente, que es el que \
                 decide phi,",
            );
        }
    }
    texto.into_iter().collect()
}
