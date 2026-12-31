//! Números y unidades de los capítulos de edificio.

use serde_json::Value;

use crate::bloques::Campos;
use crate::{ErrorNucleo, Resultado};

pub(super) const FALTA: &str = "—";
/// m/s²
const GRAVEDAD: f64 = 9.80665;

/// Con comas de miles y `decimales` fijos.
pub(super) fn fijo(x: f64, decimales: usize) -> String {
    let texto = format!("{x:.decimales$}");
    let (signo, resto) = match texto.strip_prefix('-') {
        Some(r) => ("-", r),
        None => ("", texto.as_str()),
    };
    let (entero, decimal) = resto.split_at(resto.find('.').unwrap_or(resto.len()));
    let mut con_comas = String::with_capacity(texto.len() + entero.len() / 3);
    for (i, c) in entero.chars().enumerate() {
        if i > 0 && (entero.len() - i) % 3 == 0 {
            con_comas.push(',');
        }
        con_comas.push(c);
    }
    format!("{signo}{con_comas}{decimal}")
}

/// `fijo`, o una raya si no hay dato.
pub(super) fn o_falta(x: Option<f64>, decimales: usize) -> String {
    x.map_or_else(|| FALTA.to_owned(), |x| fijo(x, decimales))
}

/// Los valores de una hoja de cálculo, que pueden faltar o ser un texto.
pub(super) struct Hoja<'a>(pub &'a Campos);

impl Hoja<'_> {
    pub fn numero(&self, clave: &str) -> Option<f64> {
        self.0.get(clave)?.as_f64()
    }

    /// El número con sus decimales; si la hoja escribió un texto, ese texto.
    pub fn fijo(&self, clave: &str, decimales: usize) -> String {
        con_formato(self.0.get(clave), decimales)
    }

    /// Como `fijo`, en la unidad en que se imprime esa magnitud.
    pub fn en(&self, clave: &str, decimales: usize, m: Magnitud) -> String {
        m.de_hoja(self.0.get(clave), decimales)
    }

    pub fn texto(&self, clave: &str) -> String {
        match self.0.get(clave) {
            None | Some(Value::Null) => FALTA.to_owned(),
            Some(Value::String(s)) if s.trim().is_empty() => FALTA.to_owned(),
            Some(Value::String(s)) => s.clone(),
            Some(otro) => otro.to_string(),
        }
    }
}

pub(super) fn con_formato(v: Option<&Value>, decimales: usize) -> String {
    match v {
        Some(Value::String(s)) => s.clone(),
        v => o_falta(v.and_then(Value::as_f64), decimales),
    }
}

/// Las unidades en que se imprime el capítulo de un edificio. Los datos se guardan y se comparan
/// siempre en las técnicas (tonf, m); la conversión se hace aquí, sobre el número completo y en
/// el momento de escribirlo.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Sistema {
    /// tonf, kgf y cm: las de costumbre.
    #[default]
    Tecnico,
    /// kN, MPa y t.
    Si,
}

/// Una magnitud lista para imprimir: su unidad y por cuánto se multiplica el valor guardado.
#[derive(Debug, Clone, Copy)]
pub(super) struct Magnitud {
    pub unidad: &'static str,
    factor: f64,
}

impl Sistema {
    /// El de la clave «unidades» de `memoria.json`; vacía, el técnico.
    pub fn de(nombre: &str) -> Resultado<Self> {
        match nombre.trim().to_lowercase().as_str() {
            "" | "tecnicas" | "técnicas" => Ok(Self::Tecnico),
            "si" => Ok(Self::Si),
            otra => Err(ErrorNucleo::Entrada(format!(
                "memoria.json: no existen las unidades «{otra}»; las hay: tecnicas y SI"
            ))),
        }
    }

    fn magnitud(self, tecnica: &'static str, si: &'static str, factor: f64) -> Magnitud {
        match self {
            Self::Tecnico => Magnitud {
                unidad: tecnica,
                factor: 1.0,
            },
            Self::Si => Magnitud { unidad: si, factor },
        }
    }

    /// Fuerzas y pesos, guardados en tonf.
    pub fn fuerza(self) -> Magnitud {
        self.magnitud("ton", "kN", GRAVEDAD)
    }

    /// Cargas por área, guardadas en tonf/m².
    pub fn carga(self) -> Magnitud {
        self.magnitud("ton/m²", "kN/m²", GRAVEDAD)
    }

    /// Masas, guardadas en tonf·s²/m.
    pub fn masa(self) -> Magnitud {
        self.magnitud("ton·s²/m", "t", GRAVEDAD)
    }

    /// Tensiones de las hojas de cálculo, que van en kgf/cm².
    pub fn tension(self) -> Magnitud {
        self.magnitud("kg/cm²", "MPa", GRAVEDAD / 100.0)
    }

    /// Momentos de las hojas de cálculo, que van en kgf·cm.
    pub fn momento(self) -> Magnitud {
        self.magnitud("kg·cm", "kN·m", GRAVEDAD * 1e-5)
    }
}

impl Magnitud {
    pub fn de(self, x: f64) -> f64 {
        x * self.factor
    }

    pub fn fijo(self, x: f64, decimales: usize) -> String {
        fijo(self.de(x), decimales)
    }

    pub fn o_falta(self, x: Option<f64>, decimales: usize) -> String {
        o_falta(x.map(|x| self.de(x)), decimales)
    }

    /// Un valor de una hoja: convertido si es un número; si la hoja escribió un texto, ese texto.
    pub fn de_hoja(self, v: Option<&Value>, decimales: usize) -> String {
        match v.and_then(Value::as_f64) {
            Some(x) => self.fijo(x, decimales),
            None => con_formato(v, decimales),
        }
    }
}

/// Factores de las unidades del modelo a las de la memoria.
#[derive(Debug, Clone, Copy)]
pub(super) struct Unidades {
    /// A metros.
    pub largo: f64,
    /// Áreas a cm².
    pub area_cm2: f64,
    /// Longitudes a cm.
    pub largo_cm: f64,
    /// Cargas por área a ton/m².
    pub carga: f64,
    /// Masas a su peso, en ton.
    pub peso: f64,
    /// Acero por longitud a cm²/m.
    pub acero_por_metro: f64,
}

impl Unidades {
    /// Las de `unidad_long`: «m», o «mm» en los datos más antiguos.
    pub fn de(unidad: &str) -> Resultado<Self> {
        match unidad {
            "m" => Ok(Self {
                largo: 1.0,
                area_cm2: 1e4,
                largo_cm: 100.0,
                carga: 1.0,
                peso: GRAVEDAD,
                acero_por_metro: 1e4,
            }),
            "mm" => Ok(Self {
                largo: 0.001,
                area_cm2: 0.01,
                largo_cm: 0.1,
                carga: 1e6,
                peso: GRAVEDAD * 1000.0,
                acero_por_metro: 10.0,
            }),
            otra => Err(ErrorNucleo::Entrada(format!(
                "unidad de longitud de ETABS no admitida: «{otra}» (se esperaba «m» o «mm»)"
            ))),
        }
    }

    /// Peso de una masa, en ton.
    pub fn peso_de(&self, masa: f64) -> f64 {
        masa * self.peso
    }

    /// Una masa en ton·s²/m.
    pub fn masa_de(&self, masa: f64) -> f64 {
        masa * self.peso / GRAVEDAD
    }
}

/// Los primeros `MAXIMO` nombres; una lista más larga se corta con puntos suspensivos.
pub(super) fn lista(nombres: &[impl AsRef<str>]) -> String {
    const MAXIMO: usize = 8;
    let primeros: Vec<&str> = nombres.iter().take(MAXIMO).map(AsRef::as_ref).collect();
    let corte = if nombres.len() > MAXIMO { "…" } else { "" };
    format!("{}{corte}", primeros.join(", "))
}

/// Orden de los niveles: por el número con que termina su nombre, de mayor a menor.
pub(super) fn orden_de_nivel(nombre: &str) -> i128 {
    let sin_numero = nombre.trim_end_matches(|c: char| c.is_ascii_digit());
    let cifras = &nombre[sin_numero.len()..];
    cifras.parse::<u64>().map_or(0, |n| -i128::from(n))
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn pone_comas_de_miles_sin_tocar_los_decimales() {
        for (x, decimales, esperado) in [
            (0.0, 2, "0.00"),
            (999.0, 0, "999"),
            (1000.0, 0, "1,000"),
            (1_234_567.891, 2, "1,234,567.89"),
            (-12_345.6, 1, "-12,345.6"),
            (0.123_456_7, 6, "0.123457"),
        ] {
            assert_eq!(fijo(x, decimales), esperado);
        }
        assert_eq!(o_falta(None, 2), "—");
    }

    #[test]
    fn los_niveles_van_de_arriba_abajo() {
        let mut niveles = ["Base", "N2", "N10", "Techo", "N1"];
        niveles.sort_by_key(|n| orden_de_nivel(n));
        assert_eq!(niveles, ["N10", "N2", "N1", "Base", "Techo"]);
    }

    #[test]
    fn la_misma_masa_pesa_lo_mismo_en_las_dos_unidades() {
        let (m, mm) = (Unidades::de("m").unwrap(), Unidades::de("mm").unwrap());
        assert!((m.peso_de(10.0) - mm.peso_de(0.01)).abs() < 1e-9);
        assert!((mm.masa_de(0.01) - 10.0).abs() < 1e-9);
        assert!(Unidades::de("ft").is_err());
    }
}
