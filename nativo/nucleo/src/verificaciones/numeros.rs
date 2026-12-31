//! Aritmética con la semántica de Python, para que el resultado coincida con
//! `calculo/verificaciones` cifra por cifra.

use serde_json::Value;

/// Entrada que el motor no puede evaluar. Donde el Python lanzaría una
/// excepción, aquí se devuelve INCOMPLETO con este motivo.
#[derive(Debug)]
pub(crate) struct Malformada(pub(crate) String);

pub(crate) type Res<T> = Result<T, Malformada>;

pub(crate) fn malformada<T>(motivo: impl Into<String>) -> Res<T> {
    Err(Malformada(motivo.into()))
}

/// Prefijo que identifica en la salida una entrada que no se pudo evaluar.
pub(crate) const PREFIJO_MALFORMADA: &str = "Entrada malformada: ";

/// Con más decimales que estos, un `f64` ya no cambia (el mismo tope de CPython).
const DECIMALES_MAXIMOS: u32 = 323;

/// `round(x, decimales)` de Python: redondeo correcto del valor decimal exacto
/// del binario, con los empates al dígito par.
///
/// El formateo de Rust con precisión fija es exacto y resuelve los empates al
/// par, igual que `_Py_dg_dtoa` en CPython; por eso basta formatear y releer.
pub fn redondear(x: f64, decimales: u32) -> f64 {
    if !x.is_finite() || decimales > DECIMALES_MAXIMOS {
        return x;
    }
    let texto = format!("{x:.prec$}", prec = decimales as usize);
    texto.parse().unwrap_or(x)
}

/// `float(v)` de Python sobre un valor JSON. `None` equivale a `TypeError` o
/// `ValueError`.
///
/// Divergencia deliberada: un booleano no es un número (en Python
/// `float(True)` vale 1.0 y un `false` en una deriva daría CUMPLE).
pub(crate) fn a_flotante(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => texto_a_flotante(s),
        _ => None,
    }
}

/// Como `a_flotante`, pero para una clave que puede faltar (`KeyError`).
pub(crate) fn flotante_de(v: Option<&Value>) -> Option<f64> {
    v.and_then(a_flotante)
}

/// Número JSON (no booleano, no texto) finito y mayor que cero.
pub(crate) fn positivo(v: Option<&Value>) -> Option<f64> {
    match v {
        Some(Value::Number(n)) => n.as_f64().filter(|x| x.is_finite() && *x > 0.0),
        _ => None,
    }
}

/// Espacio en blanco según `str.isspace()` y `str.strip()` de Python, que
/// además de los de Unicode incluyen los separadores U+001C a U+001F.
pub(crate) fn es_espacio_py(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

fn texto_a_flotante(s: &str) -> Option<f64> {
    // `float()` recorta los espacios de Unicode, pero no U+001C a U+001F.
    let t = s.trim();
    let cuerpo = t.strip_prefix(['+', '-']).unwrap_or(t);
    let minusculas = cuerpo.to_ascii_lowercase();
    if matches!(minusculas.as_str(), "inf" | "infinity" | "nan") {
        return t.parse().ok();
    }
    if !cuerpo.starts_with(|c: char| c.is_ascii_digit() || c == '.') {
        return None;
    }
    if !cuerpo
        .bytes()
        .all(|b| b.is_ascii_digit() || b"_.eE+-".contains(&b))
    {
        return None;
    }
    if !guiones_bajos_validos(cuerpo) {
        return None;
    }
    t.replace('_', "").parse().ok()
}

/// Python admite `1_000.5`: un guion bajo solo entre dos dígitos.
fn guiones_bajos_validos(cuerpo: &str) -> bool {
    let b = cuerpo.as_bytes();
    b.iter().enumerate().all(|(i, c)| {
        *c != b'_'
            || (i > 0
                && b.get(i - 1).is_some_and(u8::is_ascii_digit)
                && b.get(i + 1).is_some_and(u8::is_ascii_digit))
    })
}

/// División de Python: dividir entre cero es un error, no un infinito.
pub(crate) fn dividir(a: f64, b: f64) -> Res<f64> {
    if b == 0.0 {
        return malformada("division entre cero con los datos recibidos");
    }
    Ok(a / b)
}

/// `min(a, b)` de Python: conserva el primero salvo que el segundo sea menor.
pub(crate) fn menor(a: f64, b: f64) -> f64 {
    if b < a {
        b
    } else {
        a
    }
}

/// `max(a, b)` de Python: conserva el primero salvo que el segundo sea mayor.
pub(crate) fn mayor(a: f64, b: f64) -> f64 {
    if b > a {
        b
    } else {
        a
    }
}

/// `math.isclose(a, b, rel_tol=rel, abs_tol=abs)`.
pub(crate) fn es_cercano(a: f64, b: f64, rel: f64, abs: f64) -> bool {
    if a == b {
        return true;
    }
    if a.is_infinite() || b.is_infinite() {
        return false;
    }
    let diferencia = (b - a).abs();
    diferencia <= (rel * b).abs() || diferencia <= (rel * a).abs() || diferencia <= abs
}

/// Mayor entero que `sum()` acumula por su camino rápido: el `long` de C, que
/// en el Python de Windows es de 32 bits.
const LONG_MAX_C: i128 = i32::MAX as i128;

/// Estado de `sum()`: un entero exacto hasta que aparece el primer decimal.
enum Suma {
    Entera(i128),
    Decimal(f64),
}

/// `sum()` de Python 3.12 o posterior sobre números JSON. Los enteros se suman
/// exactos; desde el primer decimal, todo lo que sigue se acumula con la
/// compensación de Neumaier. Si la parte entera no cabe en el `long` de C,
/// Python abandona ese camino y aquí el resto se suma sin compensar.
pub(crate) fn suma_py(valores: &[&Value]) -> f64 {
    let cabe = |n: i128| (-LONG_MAX_C - 1..=LONG_MAX_C).contains(&n);
    let (mut suma, mut compensacion, mut compensa) = (Suma::Entera(0), 0.0_f64, true);
    for valor in valores {
        let entero = valor
            .as_i64()
            .map(i128::from)
            .or_else(|| valor.as_u64().map(i128::from));
        let Some(x) = valor.as_f64() else { continue };
        suma = match (suma, entero) {
            (Suma::Entera(a), Some(b)) => {
                compensa &= cabe(b) && cabe(a + b);
                Suma::Entera(a + b)
            }
            (Suma::Entera(a), None) => Suma::Decimal(a as f64 + x),
            (Suma::Decimal(a), _) if compensa => {
                let total = a + x;
                compensacion += if a.abs() >= x.abs() {
                    (a - total) + x
                } else {
                    (x - total) + a
                };
                Suma::Decimal(total)
            }
            (Suma::Decimal(a), _) => Suma::Decimal(a + x),
        };
    }
    match suma {
        Suma::Entera(a) => a as f64,
        Suma::Decimal(a) if compensacion != 0.0 && compensacion.is_finite() => a + compensacion,
        Suma::Decimal(a) => a,
    }
}

/// Número de salida. JSON no representa NaN ni infinito: si el cálculo los
/// produce, el resultado no es evaluable.
pub(crate) fn num(x: f64) -> Res<Value> {
    serde_json::Number::from_f64(x)
        .map(Value::Number)
        .ok_or_else(|| {
            Malformada("el calculo produce un valor no finito con los datos recibidos".to_owned())
        })
}

/// `num(round(x, decimales))`.
pub(crate) fn num_redondeado(x: f64, decimales: u32) -> Res<Value> {
    num(redondear(x, decimales))
}

/// `bool(v)` de Python sobre un valor JSON.
pub(crate) fn es_verdadero(v: &Value) -> bool {
    match v {
        Value::Null => false,
        Value::Bool(b) => *b,
        Value::Number(n) => n.as_f64().is_some_and(|x| x != 0.0),
        Value::String(s) => !s.is_empty(),
        Value::Array(a) => !a.is_empty(),
        Value::Object(o) => !o.is_empty(),
    }
}

/// Copia de un campo de entrada; ausente equivale a `None` (`dict.get`).
pub(crate) fn copia(v: Option<&Value>) -> Value {
    v.cloned().unwrap_or(Value::Null)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn redondea_los_empates_al_par() {
        assert_eq!(redondear(0.5, 0), 0.0);
        assert_eq!(redondear(1.5, 0), 2.0);
        assert_eq!(redondear(2.5, 0), 2.0);
        assert_eq!(redondear(0.125, 2), 0.12);
        assert_eq!(redondear(0.375, 2), 0.38);
    }

    #[test]
    fn redondea_segun_el_binario_exacto_y_no_segun_el_decimal_escrito() {
        // 2.675 se guarda como 2.67499999999999982236431605997495353221893310546875.
        assert_eq!(redondear(2.675, 2), 2.67);
        assert_eq!(redondear(1.005, 2), 1.0);
        assert_eq!(redondear(0.048 / 1.3, 6), 0.036923);
    }

    #[test]
    fn redondear_conserva_signo_no_finitos_y_valores_grandes() {
        assert!(redondear(-0.3, 0).is_sign_negative());
        assert_eq!(redondear(-0.3, 0), 0.0);
        assert!(redondear(f64::NAN, 3).is_nan());
        assert_eq!(redondear(f64::INFINITY, 3), f64::INFINITY);
        assert_eq!(redondear(1e300, 6), 1e300);
        assert_eq!(redondear(5e-324, 6), 0.0);
    }

    #[test]
    fn a_flotante_lee_texto_como_python() {
        assert_eq!(a_flotante(&json!(" 3.5\t")), Some(3.5));
        assert_eq!(a_flotante(&json!("\u{a0}1.5\u{3000}")), Some(1.5));
        assert_eq!(a_flotante(&json!("1.5\u{1f}")), None);
        assert_eq!(a_flotante(&json!("1_000.5")), Some(1000.5));
        assert_eq!(a_flotante(&json!("-1e3")), Some(-1000.0));
        assert_eq!(a_flotante(&json!(".5")), Some(0.5));
        assert_eq!(a_flotante(&json!("5.")), Some(5.0));
        assert_eq!(a_flotante(&json!("-Infinity")), Some(f64::NEG_INFINITY));
        assert!(a_flotante(&json!("nan")).is_some_and(f64::is_nan));
        for malo in [
            "", " ", "1__0", "_1", "1_", "1_.5", "--1", "+-1", "0x10", "1e", "abc", "1,5",
        ] {
            assert_eq!(a_flotante(&json!(malo)), None, "{malo:?}");
        }
    }

    #[test]
    fn a_flotante_rechaza_lo_que_no_es_numero() {
        for v in [
            json!(null),
            json!(true),
            json!(false),
            json!([1]),
            json!({"a": 1}),
        ] {
            assert_eq!(a_flotante(&v), None, "{v}");
        }
        assert_eq!(a_flotante(&json!(7)), Some(7.0));
    }

    #[test]
    fn positivo_solo_acepta_numeros_finitos_mayores_que_cero() {
        assert_eq!(positivo(Some(&json!(2))), Some(2.0));
        for v in [json!(0), json!(-1.5), json!("2"), json!(true), json!(null)] {
            assert_eq!(positivo(Some(&v)), None, "{v}");
        }
        assert_eq!(positivo(None), None);
    }

    #[test]
    fn minimo_maximo_y_division_siguen_a_python() {
        assert!(menor(3.0, f64::NAN) == 3.0 && mayor(1.0, f64::NAN) == 1.0);
        assert!(dividir(1.0, 0.0).is_err() && dividir(1.0, -0.0).is_err());
        assert!(num(f64::NAN).is_err() && num(f64::INFINITY).is_err());
    }

    #[test]
    fn suma_py_compensa_como_sum_de_python() {
        let suma = |v: Value| suma_py(&v.as_array().expect("lista").iter().collect::<Vec<_>>());
        // sum([93.7, 86.9, 68.4]) da 249.0 en Python; la suma simple, 249.00000000000003.
        assert_eq!(suma(json!([93.7, 86.9, 68.4])), 249.0);
        assert_eq!(suma(json!([0.1, 0.2, 0.3])), 0.6);
        assert_eq!(suma(json!([100, 250, 1000])), 1350.0);
        assert_eq!(suma(json!([100, 86.9, 68.4])), 100.0 + 86.9 + 68.4);
        // Tras el primer decimal también los enteros se compensan, del tamaño que sean.
        assert_eq!(
            suma(json!([0.1, 0.2, 2147483648u64, 0.3, 0.4])),
            2147483649.0
        );
        assert_eq!(suma(json!([0.1, 0.2, 2147483647, 0.3, 0.4])), 2147483648.0);
        // Con la parte entera fuera del long de C ya no hay compensación.
        assert_eq!(
            suma(json!([958, 2147483647, 0.1, 0.2, 0.3, 0.7])),
            2147484606.2999997
        );
        assert_eq!(redondear(1.5, 4_000_000), 1.5);
    }

    #[test]
    fn es_cercano_replica_math_isclose() {
        assert!(es_cercano(1.0, 1.0 + 5e-7, 1e-6, 1e-9));
        assert!(!es_cercano(1.0, 1.0 + 5e-6, 1e-6, 1e-9));
        assert!(es_cercano(0.0, 5e-10, 1e-6, 1e-9));
        assert!(!es_cercano(f64::INFINITY, 1e308, 1e-6, 1e-9));
        assert!(es_cercano(1.4, 1.4 + 2.2e-16, 0.0, 1e-12));
    }
}
