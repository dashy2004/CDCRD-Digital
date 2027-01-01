//! Formatos `%g`, `%.nf` y `%s` de Python, para que los textos salgan letra por letra iguales.

use super::super::cadenas::repr_flotante;

/// `"%g" % x`: seis cifras significativas, sin ceros sobrantes.
pub(super) fn g(x: f64) -> String {
    g_con(x, 6)
}

/// `"%.{cifras}g" % x`. `cifras` es al menos 1.
pub(super) fn g_con(x: f64, cifras: usize) -> String {
    let sin_ceros = |t: &str| match t.contains('.') {
        true => t.trim_end_matches('0').trim_end_matches('.').to_owned(),
        false => t.to_owned(),
    };
    let precision = cifras.saturating_sub(1);
    let cientifico = format!("{x:.precision$e}");
    let Some((mantisa, exponente)) = cientifico.split_once('e') else {
        return cientifico;
    };
    let e: i64 = exponente.parse().unwrap_or(0);
    let tope = i64::try_from(cifras).unwrap_or(i64::MAX);
    if (-4..tope).contains(&e) {
        let decimales = usize::try_from(tope - 1 - e).unwrap_or(0);
        return sin_ceros(&format!("{x:.decimales$}"));
    }
    let signo = if e < 0 { '-' } else { '+' };
    format!("{}e{signo}{:02}", sin_ceros(mantisa), e.abs())
}

/// `"%.{decimales}f" % x`.
pub(super) fn f(x: f64, decimales: usize) -> String {
    format!("{x:.decimales$}")
}

/// `"%s" % x` de un decimal: su `repr`.
pub(super) fn s(x: f64) -> String {
    repr_flotante(x)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn g_escribe_como_python() {
        for (x, texto) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (0.1, "0.1"),
            (2200.0, "2200"),
            (-1.5, "-1.5"),
            (0.00012345678, "0.000123457"),
            (0.00001, "1e-05"),
            (999_999.5, "1e+06"),
            (123_456.0, "123456"),
            (1e7, "1e+07"),
            (-12_345_678.0, "-1.23457e+07"),
            (1e-320, "9.99989e-321"),
            (1e308, "1e+308"),
            (0.0025, "0.0025"),
        ] {
            assert_eq!(g(x), texto);
        }
    }

    #[test]
    fn g_con_tres_cifras_y_f_escriben_como_python() {
        for (x, texto) in [
            (2.0, "2"),
            (6.0, "6"),
            (1.23456, "1.23"),
            (0.04999, "0.05"),
            (1234.5, "1.23e+03"),
            (999.6, "1e+03"),
            (0.000012345, "1.23e-05"),
        ] {
            assert_eq!(g_con(x, 3), texto);
        }
        assert_eq!(f(98.425_196_85, 2), "98.43");
        assert_eq!(f(-0.04, 1), "-0.0");
        assert_eq!(f(2.5, 0), "2");
        assert_eq!(f(0.241_46, 3), "0.241");
        assert_eq!(s(0.016), "0.016");
    }
}
