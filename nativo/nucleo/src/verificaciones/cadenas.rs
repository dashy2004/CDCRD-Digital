//! `str()` de Python sobre valores JSON escalares, para los textos de salida.

use super::numeros::{malformada, Res};
use serde_json::Value;

/// `str(v)` de Python. Una lista o un objeto no tienen texto portable (Python
/// escribiría su `repr`), así que la entrada se declara malformada.
pub(crate) fn a_texto(v: &Value) -> Res<String> {
    match v {
        Value::String(s) => Ok(s.clone()),
        Value::Null => Ok("None".to_owned()),
        Value::Bool(true) => Ok("True".to_owned()),
        Value::Bool(false) => Ok("False".to_owned()),
        Value::Number(n) => Ok(match n.as_f64() {
            Some(x) if n.is_f64() => repr_flotante(x),
            _ => n.to_string(),
        }),
        Value::Array(_) | Value::Object(_) => {
            malformada("se esperaba un texto o un numero y llego una lista o un objeto")
        }
    }
}

/// `str(v).upper()`.
pub(crate) fn a_texto_mayusculas(v: &Value) -> Res<String> {
    a_texto(v).map(|s| s.to_uppercase())
}

/// `repr(float)` de Python: los dígitos más cortos que releen el mismo valor,
/// en notación fija si el exponente decimal está en [-4, 16) y científica si no.
pub(crate) fn repr_flotante(x: f64) -> String {
    let cientifica = format!("{x:e}");
    let Some((mantisa, exponente)) = cientifica.split_once('e') else {
        return cientifica;
    };
    let Ok(exp) = exponente.parse::<i32>() else {
        return cientifica;
    };
    let (signo, mantisa) = match mantisa.strip_prefix('-') {
        Some(resto) => ("-", resto),
        None => ("", mantisa),
    };
    let digitos = mantisa.replace('.', "");
    let cuerpo = if (-4..16).contains(&exp) {
        notacion_fija(&digitos, exp)
    } else {
        notacion_cientifica(&digitos, exp)
    };
    format!("{signo}{cuerpo}")
}

fn notacion_fija(digitos: &str, exp: i32) -> String {
    if exp < 0 {
        let ceros = "0".repeat(exp.unsigned_abs() as usize - 1);
        return format!("0.{ceros}{digitos}");
    }
    let enteros = exp.unsigned_abs() as usize + 1;
    match digitos.split_at_checked(enteros) {
        Some((entera, decimal)) if !decimal.is_empty() => format!("{entera}.{decimal}"),
        _ => format!("{digitos:0<enteros$}.0"),
    }
}

fn notacion_cientifica(digitos: &str, exp: i32) -> String {
    let (primero, resto) = digitos.split_at_checked(1).unwrap_or((digitos, ""));
    let punto = if resto.is_empty() { "" } else { "." };
    let signo = if exp < 0 { '-' } else { '+' };
    format!("{primero}{punto}{resto}e{signo}{:02}", exp.unsigned_abs())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn repr_flotante_coincide_con_python() {
        let casos = [
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (1.0, "1.0"),
            (1.5, "1.5"),
            (-2.25, "-2.25"),
            (100.0, "100.0"),
            (0.1, "0.1"),
            (0.0001, "0.0001"),
            (0.00001, "1e-05"),
            (1.5e-7, "1.5e-07"),
            (1e15, "1000000000000000.0"),
            (1e16, "1e+16"),
            (1.2345e20, "1.2345e+20"),
            (123456.789, "123456.789"),
            (1e-320, "1e-320"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
        ];
        for (x, esperado) in casos {
            assert_eq!(repr_flotante(x), esperado);
        }
    }

    #[test]
    fn a_texto_sigue_a_str_de_python_en_escalares() {
        assert_eq!(a_texto(&json!("d")).ok().as_deref(), Some("d"));
        assert_eq!(a_texto(&json!(null)).ok().as_deref(), Some("None"));
        assert_eq!(a_texto(&json!(true)).ok().as_deref(), Some("True"));
        assert_eq!(a_texto(&json!(7)).ok().as_deref(), Some("7"));
        assert_eq!(a_texto(&json!(-3)).ok().as_deref(), Some("-3"));
        assert_eq!(a_texto(&json!(2.0)).ok().as_deref(), Some("2.0"));
        assert_eq!(a_texto_mayusculas(&json!("ex")).ok().as_deref(), Some("EX"));
    }

    #[test]
    fn a_texto_rechaza_listas_y_objetos() {
        assert!(a_texto(&json!([1])).is_err());
        assert!(a_texto(&json!({"a": 1})).is_err());
    }
}
