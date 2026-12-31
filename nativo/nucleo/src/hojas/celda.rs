//! El valor de una celda y su paso a texto y a JSON con el mismo criterio que Python.

use serde_json::Value;

use super::fecha::Fecha;

/// Las filas pueden tener distinto ancho: cada una llega hasta su última celda escrita.
pub type Hoja = Vec<Vec<Celda>>;

#[derive(Debug, Clone, Default, PartialEq)]
pub enum Celda {
    #[default]
    Vacia,
    /// Un error de fórmula (`#N/A`, `#DIV/0!`…): no tiene valor, pero la celda no está en blanco.
    Error,
    Entero(i64),
    Real(f64),
    Texto(String),
    Logico(bool),
    Fecha(Fecha),
}

impl From<&str> for Celda {
    fn from(texto: &str) -> Self {
        Self::Texto(texto.to_owned())
    }
}

impl From<f64> for Celda {
    fn from(numero: f64) -> Self {
        Self::Real(numero)
    }
}

impl Celda {
    /// Fecha a partir de su número de serie de Excel (calendario de 1900).
    pub fn fecha(serie: f64) -> Self {
        Fecha::desde_serie(serie, false, false).map_or(Self::Vacia, Self::Fecha)
    }

    /// Un valor lógico no es un número.
    pub(super) fn numero(&self) -> Option<f64> {
        match self {
            Self::Entero(i) => Some(*i as f64),
            Self::Real(x) => Some(*x),
            _ => None,
        }
    }

    pub(super) fn texto(&self) -> Option<&str> {
        match self {
            Self::Texto(s) => Some(s),
            _ => None,
        }
    }

    /// Sin valor o con solo espacios. Un error de fórmula tampoco tiene valor.
    pub(super) fn vacia(&self) -> bool {
        match self {
            Self::Vacia | Self::Error => true,
            Self::Texto(s) => recortar(s).is_empty(),
            _ => false,
        }
    }

    /// Lo que daría `str(valor)` en Python.
    pub(super) fn como_texto(&self) -> String {
        match self {
            Self::Vacia | Self::Error => "None".into(),
            Self::Entero(i) => i.to_string(),
            Self::Real(x) => real_como_texto(*x),
            Self::Texto(s) => s.clone(),
            Self::Logico(true) => "True".into(),
            Self::Logico(false) => "False".into(),
            Self::Fecha(f) => f.texto().to_owned(),
        }
    }

    /// El valor tal como va a `data.json`; una fecha no tiene forma de ir.
    pub(super) fn a_json(&self) -> Option<Value> {
        Some(match self {
            Self::Vacia | Self::Error => Value::Null,
            Self::Entero(i) => Value::from(*i),
            Self::Real(x) => Value::from(*x),
            Self::Texto(s) => Value::from(s.as_str()),
            Self::Logico(b) => Value::from(*b),
            Self::Fecha(_) => return None,
        })
    }
}

/// Lo que Python considera espacio en blanco.
pub(super) fn es_espacio(c: char) -> bool {
    c.is_whitespace() || ('\x1c'..='\x1f').contains(&c)
}

pub(crate) fn recortar(s: &str) -> &str {
    s.trim_matches(es_espacio)
}

/// `str()` de un decimal en Python: las cifras más cortas que lo identifican, con «.0» si es
/// entero y notación científica fuera de 1e-4 a 1e16.
pub(crate) fn real_como_texto(x: f64) -> String {
    let cientifica = format!("{x:e}");
    let Some((cifras, exponente)) = cientifica.split_once('e') else {
        return cientifica; // infinito o no numérico
    };
    let exponente: i32 = exponente.parse().unwrap_or(0);
    if (-4..16).contains(&exponente) {
        let s = x.to_string();
        if s.contains('.') {
            s
        } else {
            format!("{s}.0")
        }
    } else {
        let signo = if exponente < 0 { '-' } else { '+' };
        format!("{cifras}e{signo}{:02}", exponente.unsigned_abs())
    }
}

/// `str(int(x))`: trunca hacia cero.
pub(super) fn entero_como_texto(x: f64) -> String {
    format!("{:.0}", x.trunc() + 0.0) // «+ 0.0» convierte -0 en 0
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn decimales_como_en_python() {
        for (x, texto) in [
            (5.0, "5.0"),
            (-0.0, "-0.0"),
            (0.1, "0.1"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.5e-7, "1.5e-07"),
        ] {
            assert_eq!(real_como_texto(x), texto);
        }
    }

    #[test]
    fn enteros_truncados() {
        assert_eq!(entero_como_texto(2.9), "2");
        assert_eq!(entero_como_texto(-0.5), "0");
        assert_eq!(entero_como_texto(-1.5), "-1");
    }
}
