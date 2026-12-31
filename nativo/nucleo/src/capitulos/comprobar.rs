//! La comparación de un valor con su límite. El veredicto lo da el programa, no el texto.

pub(crate) const CUMPLE: &str = "CUMPLE";
pub(crate) const NO_CUMPLE: &str = "NO CUMPLE";

/// Si un texto escrito a mano da un veredicto. No lo decide quien escribe: una frase puede
/// seguir diciendo «cumple» cuando los datos ya cambiaron.
pub(super) fn afirma_que_cumple(texto: &str) -> bool {
    let palabras = texto.split(|c: char| !c.is_alphanumeric());
    palabras
        .map(str::to_lowercase)
        .any(|p| matches!(p.as_str(), "cumple" | "cumplen"))
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Operador {
    MenorOIgual,
    Menor,
    MayorOIgual,
    Mayor,
}

impl Operador {
    pub(crate) const ADMITIDOS: &'static str = "<=, <, >= y >";

    pub(crate) fn de(texto: &str) -> Option<Self> {
        match texto.trim() {
            "<=" | "≤" => Some(Self::MenorOIgual),
            "<" => Some(Self::Menor),
            ">=" | "≥" => Some(Self::MayorOIgual),
            ">" => Some(Self::Mayor),
            _ => None,
        }
    }

    pub fn signo(self) -> &'static str {
        match self {
            Self::MenorOIgual => "≤",
            Self::Menor => "<",
            Self::MayorOIgual => "≥",
            Self::Mayor => ">",
        }
    }

    pub(crate) fn cumple(self, valor: f64, limite: f64) -> bool {
        match self {
            Self::MenorOIgual => valor <= limite,
            Self::Menor => valor < limite,
            Self::MayorOIgual => valor >= limite,
            Self::Mayor => valor > limite,
        }
    }
}

pub(crate) fn veredicto(cumple: bool) -> &'static str {
    if cumple {
        CUMPLE
    } else {
        NO_CUMPLE
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn compara_segun_el_operador() {
        let casos = [
            ("<=", 1.0, 1.0, true),
            ("≤", 1.1, 1.0, false),
            ("<", 1.0, 1.0, false),
            (">=", 1.0, 1.0, true),
            ("≥", 0.9, 1.0, false),
            (">", 1.0, 1.0, false),
            (" > ", 2.0, 1.0, true),
        ];
        for (texto, valor, limite, esperado) in casos {
            let o = Operador::de(texto).unwrap();
            assert_eq!(
                o.cumple(valor, limite),
                esperado,
                "{valor} {texto} {limite}"
            );
        }
        assert!(Operador::de("==").is_none());
        assert_eq!(Operador::de(">=").unwrap().signo(), "≥");
        assert_eq!((veredicto(true), veredicto(false)), ("CUMPLE", "NO CUMPLE"));
    }
}
