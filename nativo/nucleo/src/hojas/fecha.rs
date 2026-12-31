//! Celdas con formato de fecha, hora o duración, como las entrega `openpyxl`.

const MS_POR_DIA: i64 = 86_400_000;
/// Días desde 1970-01-01 del origen de cada calendario de Excel.
const ORIGEN_1900: i64 = -25_569; // 1899-12-30
const ORIGEN_1904: i64 = -24_107; // 1904-01-01

/// Ya formateada: `texto` es `str(valor)` y `corta`, `dd/mm/aaaa`.
#[derive(Debug, Clone, PartialEq)]
pub struct Fecha {
    texto: String,
    corta: String,
}

impl Fecha {
    /// Como lo escribe Python: `2025-09-04 00:00:00`.
    pub fn texto(&self) -> &str {
        &self.texto
    }

    /// `dd/mm/aaaa`.
    pub fn corta(&self) -> &str {
        &self.corta
    }

    /// `None` si el número de serie cae fuera de los años 1 a 9999.
    pub(super) fn desde_serie(serie: f64, desde_1904: bool, duracion: bool) -> Option<Self> {
        if !serie.is_finite() || serie.abs() > 1e8 {
            return None;
        }
        if duracion {
            return Some(Self::duracion(serie));
        }
        let dia = serie.floor();
        let resto = ((serie - dia) * MS_POR_DIA as f64).round_ties_even() as i64;
        let mut dia = dia as i64;
        if (0.0..1.0).contains(&serie) && resto < MS_POR_DIA {
            return Some(Self {
                texto: hora(resto, resto % 1000 * 1000),
                corta: "01/01/1900".into(),
            });
        }
        // Excel cuenta un 29 de febrero de 1900 que no existió.
        if serie > 0.0 && serie < 60.0 && !desde_1904 {
            dia += 1;
        }
        let origen = if desde_1904 { ORIGEN_1904 } else { ORIGEN_1900 };
        let dias = origen + dia + resto.div_euclid(MS_POR_DIA);
        let ms = resto.rem_euclid(MS_POR_DIA);
        let (a, m, d) = civil(dias);
        (1..=9999).contains(&a).then(|| Self {
            texto: format!("{a:04}-{m:02}-{d:02} {}", hora(ms, ms % 1000 * 1000)),
            corta: format!("{d:02}/{m:02}/{a:04}"),
        })
    }

    fn duracion(serie: f64) -> Self {
        let mut us = (serie * (MS_POR_DIA * 1000) as f64).round_ties_even() as i64;
        let fraccion = us.rem_euclid(1_000_000);
        if fraccion != 0 {
            let al_milisegundo = (fraccion as f64 / 1000.0).round_ties_even() as i64 * 1000;
            us += al_milisegundo - fraccion;
        }
        let dia_us = MS_POR_DIA * 1000;
        let (dias, resto) = (us.div_euclid(dia_us), us.rem_euclid(dia_us));
        let reloj = hora(resto / 1000, resto % 1_000_000);
        let reloj = reloj.strip_prefix('0').unwrap_or(&reloj);
        let texto = match dias {
            0 => reloj.to_owned(),
            1 | -1 => format!("{dias} day, {reloj}"),
            _ => format!("{dias} days, {reloj}"),
        };
        Self {
            corta: texto.clone(), // una duración no tiene formato de fecha
            texto,
        }
    }

    /// Fecha escrita en ISO 8601 (celdas `t="d"`): `aaaa-mm-dd`, `hh:mm[:ss[.fff]]` o ambas
    /// unidas por «T». Más estricto que `openpyxl`, que ignora lo que sobre.
    pub(super) fn desde_iso(valor: &str) -> Option<Self> {
        let valor = valor.strip_suffix('Z').unwrap_or(valor);
        let (dia, reloj) = match valor.split_once('T') {
            Some((d, h)) => (Some(d), Some(h).filter(|h| !h.is_empty())),
            None if valor.contains(':') => (None, Some(valor)),
            None => (Some(valor), None),
        };
        let reloj = match reloj {
            Some(r) => Some(hora_iso(r)?),
            None => None,
        };
        let Some(dia) = dia else {
            return reloj.map(|texto| Self {
                texto,
                corta: "01/01/1900".into(),
            });
        };
        let (a, resto) = cifras(dia, 4)?;
        let (m, resto) = cifras(resto.strip_prefix('-')?, 2)?;
        let (d, resto) = cifras(resto.strip_prefix('-')?, 2)?;
        let dias_del_mes = match m {
            4 | 6 | 9 | 11 => 30,
            2 if a % 4 == 0 && (a % 100 != 0 || a % 400 == 0) => 29,
            2 => 28,
            _ => 31,
        };
        if !resto.is_empty() || a == 0 || !(1..=12).contains(&m) || d == 0 || d > dias_del_mes {
            return None;
        }
        let fecha = format!("{a:04}-{m:02}-{d:02}");
        Some(Self {
            texto: match reloj {
                Some(reloj) => format!("{fecha} {reloj}"),
                None => fecha,
            },
            corta: format!("{d:02}/{m:02}/{a:04}"),
        })
    }
}

/// Exactamente `n` cifras al principio, y lo que sigue.
fn cifras(s: &str, n: usize) -> Option<(u32, &str)> {
    let (inicio, resto) = (s.get(..n)?, s.get(n..)?);
    if !inicio.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((inicio.parse().ok()?, resto))
}

fn hora_iso(s: &str) -> Option<String> {
    let (h, resto) = cifras(s, 2)?;
    let (min, mut resto) = cifras(resto.strip_prefix(':')?, 2)?;
    let (mut seg, mut us) = (0, 0);
    if let Some(r) = resto.strip_prefix(':') {
        (seg, resto) = cifras(r, 2)?;
        if let Some(fraccion) = resto.strip_prefix('.') {
            let validas = (1..=3).contains(&fraccion.len());
            if !validas || !fraccion.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            // La misma cuenta en coma flotante que hace openpyxl.
            us = (resto.parse::<f64>().ok()? * 1e6) as i64;
            resto = "";
        }
    }
    let valida = resto.is_empty() && h < 24 && min < 60 && seg < 60;
    valida.then(|| hora(i64::from(h * 3600 + min * 60 + seg) * 1000, us))
}

/// `hh:mm:ss`, con microsegundos solo si los hay.
fn hora(ms: i64, us: i64) -> String {
    let s = ms / 1000;
    let base = format!("{:02}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60);
    if us == 0 {
        base
    } else {
        format!("{base}.{us:06}")
    }
}

/// Año, mes y día de un número de días desde 1970-01-01 (algoritmo de H. Hinnant).
fn civil(dias: i64) -> (i64, i64, i64) {
    let z = dias + 719_468;
    let era = z.div_euclid(146_097);
    let de_era = z.rem_euclid(146_097);
    let anio_era = (de_era - de_era / 1460 + de_era / 36_524 - de_era / 146_096) / 365;
    let de_anio = de_era - (365 * anio_era + anio_era / 4 - anio_era / 100);
    let mp = (5 * de_anio + 2) / 153;
    let dia = de_anio - (153 * mp + 2) / 5 + 1;
    let mes = if mp < 10 { mp + 3 } else { mp - 9 };
    let anio = anio_era + era * 400 + i64::from(mes <= 2);
    (anio, mes, dia)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn de(serie: f64) -> (String, String) {
        let f = Fecha::desde_serie(serie, false, false).unwrap();
        (f.texto, f.corta)
    }

    #[test]
    fn series_de_excel() {
        assert_eq!(de(45904.0).0, "2025-09-04 00:00:00");
        assert_eq!(de(45904.75).0, "2025-09-04 18:00:00");
        assert_eq!(de(1.0).1, "01/01/1900");
        assert_eq!(de(61.0).1, "01/03/1900");
        assert_eq!(de(0.5).0, "12:00:00");
        assert!(Fecha::desde_serie(1e9, false, false).is_none());
    }

    #[test]
    fn calendario_de_1904_y_duraciones() {
        let f = Fecha::desde_serie(0.0 + 44442.0, true, false).unwrap();
        assert_eq!(f.corta, "04/09/2025");
        let d = Fecha::desde_serie(1.5, false, true).unwrap();
        assert_eq!(d.texto, "1 day, 12:00:00");
        assert_eq!(Fecha::desde_iso("2025-09-04").unwrap().texto, "2025-09-04");
        let t = Fecha::desde_iso("2025-09-04T10:00:01.001Z").unwrap();
        assert_eq!(t.texto, "2025-09-04 10:00:01.001000");
        assert_eq!(Fecha::desde_iso("10:30").unwrap().texto, "10:30:00");
        for mala in [
            "2025-02-30",
            "2025-9-4",
            "2025-09-04T1e1:30",
            "2025-09-04x",
            "",
        ] {
            assert!(Fecha::desde_iso(mala).is_none(), "{mala}");
        }
    }
}
