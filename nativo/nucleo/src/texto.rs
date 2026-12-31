//! Lectura de texto y formato de números con el mismo criterio que el motor en Python.

/// Caracteres de Windows-1252 entre 0x80 y 0x9F; los cinco sin asignar quedan como U+FFFD.
const CP1252_ALTOS: [char; 32] = [
    '€', '\u{FFFD}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{FFFD}', 'Ž',
    '\u{FFFD}', '\u{FFFD}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{FFFD}',
    'ž', 'Ÿ',
];

/// Decodifica UTF-8 y, si no lo es, Windows-1252 (la codificación de los listados de Losas.exe).
pub fn decodificar(bytes: &[u8]) -> String {
    match std::str::from_utf8(bytes) {
        Ok(s) => s.to_owned(),
        Err(_) => bytes.iter().map(|&b| desde_cp1252(b)).collect(),
    }
}

fn desde_cp1252(b: u8) -> char {
    match b {
        0x80..=0x9F => CP1252_ALTOS[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

/// Parte en líneas también en los saltos de página que dejan las impresoras.
pub fn lineas(texto: &str) -> impl Iterator<Item = &str> {
    texto.split([
        '\n', '\r', '\x0B', '\x0C', '\x1C', '\x1D', '\x1E', '\u{85}', '\u{2028}', '\u{2029}',
    ])
}

/// Une las palabras con un solo espacio.
pub fn compactar(linea: &str) -> String {
    linea.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Número decimal simple: signo opcional, dígitos y parte decimal opcional.
pub fn es_numero(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let digitos = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    match s.split_once('.') {
        Some((entero, decimal)) => digitos(entero) && digitos(decimal),
        None => digitos(s),
    }
}

/// Seis cifras significativas sin ceros sobrantes, como `%g`.
///
/// Solo cubre las magnitudes de los materiales; fuera de ese rango devuelve el número tal cual.
pub fn compacto(x: f64) -> String {
    if x == 0.0 {
        return "0".into();
    }
    let orden = x.abs().log10().floor();
    if !(-4.0..6.0).contains(&orden) {
        return x.to_string();
    }
    let decimales = (5.0 - orden).max(0.0) as usize;
    let s = format!("{x:.decimales$}");
    if s.contains('.') {
        s.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        s
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn decodifica_utf8_y_windows_1252() {
        assert_eq!(decodificar("cálculo".as_bytes()), "cálculo");
        assert_eq!(decodificar(b"C\xC1LCULO \x93X\x94"), "CÁLCULO “X”");
    }

    #[test]
    fn parte_en_saltos_de_pagina() {
        let l: Vec<_> = lineas("a\r\nb\x0Cc").filter(|l| !l.is_empty()).collect();
        assert_eq!(l, ["a", "b", "c"]);
    }

    #[test]
    fn reconoce_solo_decimales_simples() {
        for s in ["1", "-1", "0.250", "12.0"] {
            assert!(es_numero(s), "{s}");
        }
        for s in ["", "-", ".5", "5.", "1e3", "1,5", "1.2.3", "3/8\""] {
            assert!(!es_numero(s), "{s}");
        }
    }

    #[test]
    fn numero_compacto_sin_ceros_sobrantes() {
        assert_eq!(compacto(4.2), "4.2");
        assert_eq!(compacto(0.21 * 1000.0), "210");
        assert_eq!(compacto(0.28 * 1000.0), "280");
        assert_eq!(compacto(4200.0), "4200");
        assert_eq!(compacto(0.0), "0");
    }
}
