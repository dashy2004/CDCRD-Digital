//! Piezas de lectura de la entrada: tipos, rangos de cordura y claves admitidas.
//!
//! Un dato opcional ausente queda en `None`. Un dato presente pero inválido (texto o lógico
//! donde va un número, no finito, negativo donde no cabe, fuera de rango o clave
//! desconocida) detiene la lectura con su motivo.

use super::super::numeros::{es_espacio_py, malformada, Res};
use super::claves::{claves_de, RANGOS, RANGO_CARGA};
use super::formato::g;
use serde_json::{Map, Value};

pub(super) type Objeto = Map<String, Value>;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Signo {
    Positivo,
    NoNegativo,
    Libre,
}

/// Valor presente: ni ausente ni nulo.
fn presente<'a>(objeto: &'a Objeto, clave: &str) -> Option<&'a Value> {
    objeto.get(clave).filter(|v| !v.is_null())
}

/// Número finito de la entrada, o `None` si falta.
pub(super) fn numero(objeto: &Objeto, clave: &str, signo: Signo) -> Res<Option<f64>> {
    let Some(valor) = presente(objeto, clave) else {
        return Ok(None);
    };
    // Ni un lógico ni un texto son números, aunque Python los convertiría.
    let leido = match valor {
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        _ => f64::NAN,
    };
    if !leido.is_finite() {
        return malformada(format!("{clave} no es un numero finito"));
    }
    if signo == Signo::Positivo && leido <= 0.0 {
        return malformada(format!("{clave} debe ser mayor que cero"));
    }
    if signo == Signo::NoNegativo && leido < 0.0 {
        return malformada(format!("{clave} no puede ser negativo"));
    }
    let (menor, mayor) = RANGOS
        .iter()
        .find(|(nombre, ..)| *nombre == clave)
        .map_or(RANGO_CARGA, |(_, a, b)| (*a, *b));
    if !(menor..=mayor).contains(&leido) {
        return malformada(format!(
            "{clave} = {} esta fuera de {} a {}: revise las unidades (kN, m, MPa, mm2; \
             cuantias como razon, no en porcentaje)",
            g(leido),
            g(menor),
            g(mayor)
        ));
    }
    Ok(Some(leido))
}

/// Número que no puede faltar.
pub(super) fn obligatorio(objeto: &Objeto, clave: &str, signo: Signo) -> Res<f64> {
    match numero(objeto, clave, signo)? {
        Some(valor) => Ok(valor),
        None => malformada(format!("falta {clave}")),
    }
}

/// Número mayor que cero, o `None` si falta.
pub(super) fn positivo(objeto: &Objeto, clave: &str) -> Res<Option<f64>> {
    numero(objeto, clave, Signo::Positivo)
}

/// Número no negativo, o `None` si falta.
pub(super) fn no_negativo(objeto: &Objeto, clave: &str) -> Res<Option<f64>> {
    numero(objeto, clave, Signo::NoNegativo)
}

/// Número con su signo, o `None` si falta.
pub(super) fn libre(objeto: &Objeto, clave: &str) -> Res<Option<f64>> {
    numero(objeto, clave, Signo::Libre)
}

/// `true`, `false` o `None` (desconocido). Cualquier otra cosa es un error.
pub(super) fn logico(objeto: &Objeto, clave: &str) -> Res<Option<bool>> {
    match presente(objeto, clave) {
        None => Ok(None),
        Some(Value::Bool(b)) => Ok(Some(*b)),
        Some(_) => malformada(format!("{clave} debe ser true, false o null")),
    }
}

/// Texto no vacío o `None`.
pub(super) fn texto(objeto: &Objeto, clave: &str) -> Res<Option<String>> {
    match presente(objeto, clave) {
        None => Ok(None),
        Some(Value::String(s)) => {
            let limpio = s.trim_matches(es_espacio_py);
            Ok((!limpio.is_empty()).then(|| limpio.to_owned()))
        }
        Some(_) => malformada(format!("{clave} debe ser un texto")),
    }
}

/// Objeto hijo con claves conocidas; `None` si falta.
pub(super) fn seccion<'a>(padre: &'a Objeto, clave: &str) -> Res<Option<&'a Objeto>> {
    match presente(padre, clave) {
        None => Ok(None),
        Some(Value::Object(hijo)) => {
            claves(hijo, clave)?;
            Ok(Some(hijo))
        }
        Some(_) => malformada(format!("{clave} debe ser un objeto JSON")),
    }
}

/// Objeto hijo que no puede faltar.
pub(super) fn seccion_obligatoria<'a>(padre: &'a Objeto, clave: &str) -> Res<&'a Objeto> {
    match seccion(padre, clave)? {
        Some(hijo) => Ok(hijo),
        None => malformada(format!("falta {clave} o no es un objeto JSON")),
    }
}

/// Lista de objetos con las claves de `nombre_claves`; `None` si falta.
pub(super) fn lista<'a>(
    padre: &'a Objeto,
    clave: &str,
    nombre_claves: &str,
) -> Res<Option<Vec<&'a Objeto>>> {
    let bruta = match presente(padre, clave) {
        None => return Ok(None),
        Some(Value::Array(bruta)) => bruta,
        Some(_) => return malformada(format!("{clave} debe ser una lista")),
    };
    let mut objetos = Vec::with_capacity(bruta.len());
    for valor in bruta {
        let Value::Object(objeto) = valor else {
            return malformada(format!("cada elemento de {clave} debe ser un objeto JSON"));
        };
        claves(objeto, nombre_claves)?;
        objetos.push(objeto);
    }
    Ok(Some(objetos))
}

/// Rechaza las claves que el objeto `nombre` no admite.
pub(super) fn claves(objeto: &Objeto, nombre: &str) -> Res<()> {
    let admitidas = claves_de(nombre);
    let mut sobran: Vec<&str> = objeto
        .keys()
        .map(String::as_str)
        .filter(|clave| !admitidas.contains(clave))
        .collect();
    if sobran.is_empty() {
        return Ok(());
    }
    sobran.sort_unstable();
    let donde = if nombre.is_empty() {
        "la entrada"
    } else {
        nombre
    };
    malformada(format!(
        "clave desconocida en {donde}: {}",
        sobran.join(", ")
    ))
}

/// Número de capas: 1 a 4, escrito como entero o como decimal.
#[derive(Clone, Copy, PartialEq)]
pub(super) struct Capas {
    pub valor: f64,
    /// Python conserva el tipo: un entero sale en la salida como entero.
    pub entero: bool,
}

impl Capas {
    /// `"%s" % capas`.
    pub fn texto(self) -> String {
        if self.entero {
            format!("{:.0}", self.valor)
        } else {
            super::formato::s(self.valor)
        }
    }
}

pub(super) fn capas(objeto: &Objeto, nombre: &str) -> Res<Option<Capas>> {
    let Some(valor) = presente(objeto, "capas") else {
        return Ok(None);
    };
    let leida = match valor {
        Value::Number(n) => n.as_f64().map(|x| Capas {
            valor: x,
            entero: !n.is_f64(),
        }),
        _ => None,
    };
    match leida {
        Some(c) if [1.0, 2.0, 3.0, 4.0].contains(&c.valor) => Ok(Some(c)),
        _ => malformada(format!("{nombre}.capas debe ser un entero de 1 a 4")),
    }
}
