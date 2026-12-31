//! Cómo se escriben los números de los capítulos propios en el documento.

use crate::config::FormatoDeNumeros;

/// Más decimales no caben en un f64 con sentido.
pub(super) const DECIMALES_MAXIMOS: usize = 10;

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Formato {
    decimal: char,
    miles: Option<char>,
}

impl Default for Formato {
    /// El de la memoria: 1,234.5
    fn default() -> Self {
        Self {
            decimal: '.',
            miles: Some(','),
        }
    }
}

impl Formato {
    /// El que declara `formato_numeros`. El decimal es punto o coma; el de miles, punto, coma,
    /// espacio o ninguno, y distinto del decimal.
    pub fn de(cfg: &FormatoDeNumeros) -> Result<Self, String> {
        let decimal = match cfg.decimal.as_str() {
            "." => '.',
            "," => ',',
            otro => {
                return Err(format!(
                    "formato_numeros: el decimal es «.» o «,», no «{otro}»"
                ))
            }
        };
        let miles = match cfg.miles.as_str() {
            "" => None,
            "." => Some('.'),
            "," => Some(','),
            // Espacio fino que no parte el número entre dos renglones.
            " " => Some('\u{202F}'),
            otro => {
                return Err(format!(
                    "formato_numeros: el separador de miles es «.», «,», un espacio o nada, no «{otro}»"
                ))
            }
        };
        if miles == Some(decimal) {
            return Err(format!(
                "formato_numeros: el decimal y el separador de miles no pueden ser los dos «{decimal}»"
            ));
        }
        Ok(Self { decimal, miles })
    }

    /// Con `decimales` fijos y separador de miles.
    pub fn fijo(&self, x: f64, decimales: usize) -> String {
        let texto = format!("{x:.decimales$}");
        let (negativo, resto) = match texto.strip_prefix('-') {
            // «-0.0» no es un número negativo.
            Some(r) => (r.bytes().any(|b| (b'1'..=b'9').contains(&b)), r),
            None => (false, texto.as_str()),
        };
        let (entero, decimal) = resto.split_at(resto.find('.').unwrap_or(resto.len()));
        let mut s = String::with_capacity(texto.len() + entero.len() / 3 + 1);
        if negativo {
            s.push('-');
        }
        for (i, c) in entero.chars().enumerate() {
            if i > 0 && (entero.len() - i) % 3 == 0 {
                s.extend(self.miles);
            }
            s.push(c);
        }
        if let Some(d) = decimal.strip_prefix('.') {
            s.push(self.decimal);
            s.push_str(d);
        }
        s
    }

    /// Un número tal como venía escrito, con el decimal del documento y sin separar los miles.
    pub fn tal_cual(&self, escrito: &str) -> String {
        escrito.replace('.', &self.decimal.to_string())
    }
}

/// La cuenta con su nombre en singular o en plural: «1 fila», «3 filas».
pub(crate) fn cuantos(n: usize, uno: &str, varios: &str) -> String {
    format!("{n} {}", if n == 1 { uno } else { varios })
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuenta_en_singular_y_en_plural() {
        assert_eq!(cuantos(1, "fila", "filas"), "1 fila");
        assert_eq!(cuantos(2, "fila", "filas"), "2 filas");
        assert_eq!(cuantos(0, "campo", "campos"), "0 campos");
    }

    fn formato(decimal: &str, miles: &str) -> Result<Formato, String> {
        Formato::de(&FormatoDeNumeros {
            decimal: decimal.into(),
            miles: miles.into(),
        })
    }

    #[test]
    fn por_defecto_escribe_como_el_resto_de_la_memoria() {
        let f = Formato::de(&FormatoDeNumeros::default()).unwrap();
        assert_eq!(f, Formato::default());
        for (x, decimales, esperado) in [
            (0.0, 2, "0.00"),
            (999.0, 0, "999"),
            (1000.0, 0, "1,000"),
            (1_234_567.891, 2, "1,234,567.89"),
            (-12_345.6, 1, "-12,345.6"),
            (-0.04, 1, "0.0"),
            (0.806_993, 3, "0.807"),
        ] {
            assert_eq!(f.fijo(x, decimales), esperado);
        }
        assert_eq!(f.tal_cual("1462.2"), "1462.2");
        assert_eq!(f.tal_cual("-3e-5"), "-3e-5");
    }

    #[test]
    fn admite_coma_decimal_y_otros_separadores_de_miles() {
        assert_eq!(formato(",", ".").unwrap().fijo(1234.5, 1), "1.234,5");
        assert_eq!(formato(",", ".").unwrap().tal_cual("0.25"), "0,25");
        assert_eq!(formato(".", "").unwrap().fijo(1234.5, 1), "1234.5");
        assert_eq!(formato(",", " ").unwrap().fijo(1234.5, 1), "1\u{202F}234,5");
    }

    #[test]
    fn rechaza_un_formato_imposible() {
        assert!(formato(";", ",").unwrap_err().contains("«;»"));
        assert!(formato(".", "'").unwrap_err().contains("«'»"));
        assert!(formato(",", ",").unwrap_err().contains("los dos"));
    }
}
