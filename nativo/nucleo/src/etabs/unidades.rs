//! Unidades del libro exportado y su paso a toneladas-fuerza, metros y segundos.
//!
//! ETABS escribe en la tercera fila de cada tabla las unidades con que se exportó: «mm»,
//! «kN/m²», «tonf-s²/m». Aquí están todos los factores del módulo, por su definición exacta:
//! la pulgada son 25.4 mm, la libra-fuerza 4.4482216152605 N y el kilogramo-fuerza 9.80665 N.

/// Exponentes de fuerza, longitud y tiempo.
type Dimension = [i32; 3];

/// Qué mide un campo; decide en qué unidad queda en el contrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Magnitud {
    /// Relaciones, modificadores, derivas y participaciones de masa: sin unidad.
    Adimensional,
    /// Cuantías, en tanto por ciento.
    Porcentaje,
    Tiempo,
    Longitud,
    Area,
    Inercia,
    Fuerza,
    Presion,
    /// En tonf·s²/m, como la da ETABS cuando se le piden toneladas y metros.
    Masa,
    /// Acero transversal por unidad de longitud, en m²/m.
    AreaPorLongitud,
    /// En tonf·m.
    Momento,
    /// En m/s².
    Aceleracion,
}

impl Magnitud {
    fn dimension(self) -> Dimension {
        match self {
            Self::Adimensional | Self::Porcentaje => [0, 0, 0],
            Self::Tiempo => [0, 0, 1],
            Self::Longitud | Self::AreaPorLongitud => [0, 1, 0],
            Self::Area => [0, 2, 0],
            Self::Inercia => [0, 4, 0],
            Self::Fuerza => [1, 0, 0],
            Self::Presion => [1, -2, 0],
            Self::Masa => [1, -1, 2],
            Self::Momento => [1, 1, 0],
            Self::Aceleracion => [0, 1, -2],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Falla {
    SinUnidad,
    Desconocida,
    OtraMagnitud,
}

/// Fracción exacta por la que se multiplica un valor para llevarlo al contrato.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Factor {
    num: u128,
    den: u128,
}

impl Factor {
    pub const UNO: Self = Self { num: 1, den: 1 };

    pub fn aplicar(self, x: f64) -> f64 {
        if self == Self::UNO {
            x
        } else {
            x * self.num as f64 / self.den as f64
        }
    }

    fn por(self, otro: Self) -> Option<Self> {
        let num = self.num.checked_mul(otro.num)?;
        let den = self.den.checked_mul(otro.den)?;
        let d = mcd(num, den);
        Some(Self {
            num: num / d,
            den: den / d,
        })
    }

    fn inverso(self) -> Self {
        Self {
            num: self.den,
            den: self.num,
        }
    }

    fn elevado(self, exponente: i32) -> Option<Self> {
        let base = if exponente < 0 { self.inverso() } else { self };
        (0..exponente.unsigned_abs()).try_fold(Self::UNO, |f, _| f.por(base))
    }
}

fn mcd(a: u128, b: u128) -> u128 {
    if b == 0 {
        a.max(1)
    } else {
        mcd(b, a % b)
    }
}

/// Newtons en una tonelada-fuerza.
const TONELADA: Factor = Factor {
    num: 980_665,
    den: 100,
};

/// `(nombre, numerador, denominador, dimensión)`, en newtons, metros y segundos.
const UNIDADES: [(&str, u128, u128, Dimension); 25] = [
    ("N", 1, 1, [1, 0, 0]),
    ("kN", 1_000, 1, [1, 0, 0]),
    ("MN", 1_000_000, 1, [1, 0, 0]),
    ("kgf", 980_665, 100_000, [1, 0, 0]),
    ("tonf", 980_665, 100, [1, 0, 0]),
    ("lb", LIBRA, 10_000_000_000_000, [1, 0, 0]),
    ("lbf", LIBRA, 10_000_000_000_000, [1, 0, 0]),
    ("kip", LIBRA, 10_000_000_000, [1, 0, 0]),
    ("m", 1, 1, [0, 1, 0]),
    ("cm", 1, 100, [0, 1, 0]),
    ("mm", 1, 1_000, [0, 1, 0]),
    ("in", 254, 10_000, [0, 1, 0]),
    ("ft", 3_048, 10_000, [0, 1, 0]),
    ("s", 1, 1, [0, 0, 1]),
    ("sec", 1, 1, [0, 0, 1]),
    ("Pa", 1, 1, [1, -2, 0]),
    ("kPa", 1_000, 1, [1, -2, 0]),
    ("MPa", 1_000_000, 1, [1, -2, 0]),
    ("GPa", 1_000_000_000, 1, [1, -2, 0]),
    ("psi", LIBRA, 254 * 254 * 100_000, [1, -2, 0]),
    ("ksi", LIBRA, 254 * 254 * 100, [1, -2, 0]),
    ("psf", LIBRA, 3_048 * 3_048 * 100_000, [1, -2, 0]),
    ("ksf", LIBRA, 3_048 * 3_048 * 100, [1, -2, 0]),
    // Un kilogramo es un N·s²/m.
    ("kg", 1, 1, [1, -1, 2]),
    ("1", 1, 1, [0, 0, 0]),
];
/// Newtons en una libra-fuerza, por 10¹³.
const LIBRA: u128 = 44_482_216_152_605;

fn exponente_de(texto: &str) -> Option<i32> {
    let mut cifras = texto.strip_prefix('^').unwrap_or(texto).chars();
    let cifra = match cifras.next() {
        None => return texto.is_empty().then_some(1),
        Some('²') => 2,
        Some('³') => 3,
        Some('⁴') => 4,
        Some('⁶') => 6,
        Some(c) => c.to_digit(10).filter(|d| *d > 0)?,
    };
    let exponente = i32::try_from(cifra).ok()?;
    cifras.next().is_none().then_some(exponente)
}

/// Factor y dimensión de una unidad simple con su exponente, como «m²».
fn simple(texto: &str) -> Option<(Factor, Dimension)> {
    let (nombre, resto) = match texto.find(|c: char| !c.is_ascii_alphabetic()) {
        Some(0) if texto == "1" => (texto, ""),
        Some(corte) => texto.split_at(corte),
        None => (texto, ""),
    };
    let exponente = exponente_de(resto)?;
    let (_, num, den, dimension) = *UNIDADES.iter().find(|u| u.0 == nombre)?;
    let factor = Factor { num, den }.elevado(exponente)?;
    Some((factor, dimension.map(|d| d * exponente)))
}

/// Lee una unidad compuesta: lo que sigue a cada «/» divide.
fn compuesta(texto: &str) -> Option<(Factor, Dimension)> {
    let mut total = (Factor::UNO, [0; 3]);
    for (i, parte) in texto.split('/').enumerate() {
        for unidad in parte.split(['-', '·', '*']) {
            let (factor, dimension) = simple(unidad.trim())?;
            let (factor, signo) = if i == 0 {
                (factor, 1)
            } else {
                (factor.inverso(), -1)
            };
            total.0 = total.0.por(factor)?;
            for (t, d) in total.1.iter_mut().zip(dimension) {
                *t += signo * d;
            }
        }
    }
    Some(total)
}

/// Factor que lleva al contrato un valor de esa magnitud escrito en esa unidad.
pub(super) fn factor(unidad: &str, magnitud: Magnitud) -> Result<Factor, Falla> {
    let unidad = unidad.trim();
    match magnitud {
        Magnitud::Adimensional | Magnitud::Porcentaje if unidad.is_empty() => {
            return Ok(Factor::UNO)
        }
        Magnitud::Porcentaje if unidad == "%" => return Ok(Factor::UNO),
        _ if unidad.is_empty() => return Err(Falla::SinUnidad),
        // En un porcentaje, otra unidad sin dimensión («mm/mm») sería un tanto por uno.
        Magnitud::Porcentaje => return Err(Falla::OtraMagnitud),
        _ if unidad == "%" => return Err(Falla::OtraMagnitud),
        _ => {}
    }
    let (leido, dimension) = compuesta(unidad).ok_or(Falla::Desconocida)?;
    if dimension != magnitud.dimension() {
        return Err(Falla::OtraMagnitud);
    }
    TONELADA
        .elevado(-dimension[0])
        .and_then(|t| leido.por(t))
        .ok_or(Falla::Desconocida)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn convertir(x: f64, unidad: &str, magnitud: Magnitud) -> f64 {
        factor(unidad, magnitud).unwrap().aplicar(x)
    }

    #[test]
    fn las_del_contrato_no_cambian_el_numero() {
        for (unidad, magnitud) in [
            ("", Magnitud::Adimensional),
            ("mm/mm", Magnitud::Adimensional),
            ("", Magnitud::Porcentaje),
            ("%", Magnitud::Porcentaje),
            ("sec", Magnitud::Tiempo),
            ("s", Magnitud::Tiempo),
            ("m", Magnitud::Longitud),
            ("m²", Magnitud::Area),
            ("m⁴", Magnitud::Inercia),
            ("tonf", Magnitud::Fuerza),
            ("tonf/m²", Magnitud::Presion),
            ("tonf-s²/m", Magnitud::Masa),
            ("m²/m", Magnitud::AreaPorLongitud),
        ] {
            assert_eq!(factor(unidad, magnitud), Ok(Factor::UNO), "{unidad}");
        }
    }

    #[test]
    fn conversiones_conocidas() {
        for (x, unidad, magnitud, esperado) in [
            (162.5, "mm", Magnitud::Longitud, 0.1625),
            (10.0, "ft", Magnitud::Longitud, 3.048),
            (1.0, "in²", Magnitud::Area, 0.000_645_16),
            (1.0, "in^4", Magnitud::Inercia, 4.162_314_256e-7),
            (1.0, "cm4", Magnitud::Inercia, 1e-8),
            (9.806_65, "kN", Magnitud::Fuerza, 1.0),
            (1000.0, "kgf", Magnitud::Fuerza, 1.0),
            (1.0, "kip", Magnitud::Fuerza, 0.453_592_37),
            (280.0, "kgf/cm²", Magnitud::Presion, 2800.0),
            (98.0665, "MPa", Magnitud::Presion, 10_000.0),
            (98.0665, "N/mm²", Magnitud::Presion, 10_000.0),
            (1.0, "psi", Magnitud::Presion, 0.703_069_579_639_159_2),
            (1.0, "kip/in²", Magnitud::Presion, 703.069_579_639_159_2),
            (1.0, "ksi", Magnitud::Presion, 703.069_579_639_159_2),
            (1000.0, "psf", Magnitud::Presion, 4.882_427_636_383_05),
            (1000.0, "lb/ft²", Magnitud::Presion, 4.882_427_636_383_05),
            (9806.65, "kg", Magnitud::Masa, 1.0),
            (9.806_65, "kN-s²/m", Magnitud::Masa, 1.0),
            (1.0, "kip-s²/ft", Magnitud::Masa, 1.488_163_943_569_553_8),
            (500.0, "mm²/m", Magnitud::AreaPorLongitud, 0.0005),
            (9.806_65, "kN-m", Magnitud::Momento, 1.0),
            (2.7241, "m/sec2", Magnitud::Aceleracion, 2.7241),
            (1000.0, "mm/sec²", Magnitud::Aceleracion, 1.0),
            (5.0, "cm²/m", Magnitud::AreaPorLongitud, 0.0005),
            (
                1.0,
                "in²/ft",
                Magnitud::AreaPorLongitud,
                0.002_116_666_666_666_667,
            ),
        ] {
            let y = convertir(x, unidad, magnitud);
            assert!((y / esperado - 1.0).abs() < 1e-14, "{x} {unidad}: {y}");
        }
    }

    #[test]
    fn rechaza_lo_que_no_conoce_o_no_corresponde() {
        for (unidad, magnitud, falla) in [
            ("", Magnitud::Longitud, Falla::SinUnidad),
            ("  ", Magnitud::Fuerza, Falla::SinUnidad),
            ("parsec", Magnitud::Longitud, Falla::Desconocida),
            ("KN", Magnitud::Fuerza, Falla::Desconocida),
            ("mm²²", Magnitud::Area, Falla::Desconocida),
            ("m0", Magnitud::Longitud, Falla::Desconocida),
            ("m^", Magnitud::Longitud, Falla::Desconocida),
            ("kN/", Magnitud::Fuerza, Falla::Desconocida),
            ("²", Magnitud::Area, Falla::Desconocida),
            ("lb⁶", Magnitud::Fuerza, Falla::Desconocida),
            ("m²", Magnitud::Longitud, Falla::OtraMagnitud),
            ("kN", Magnitud::Masa, Falla::OtraMagnitud),
            ("%", Magnitud::Adimensional, Falla::OtraMagnitud),
            ("%", Magnitud::Area, Falla::OtraMagnitud),
            ("mm/mm", Magnitud::Porcentaje, Falla::OtraMagnitud),
            ("m", Magnitud::Adimensional, Falla::OtraMagnitud),
        ] {
            assert_eq!(factor(unidad, magnitud), Err(falla), "«{unidad}»");
        }
    }
}
