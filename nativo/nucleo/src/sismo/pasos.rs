//! Con qué se arma el capítulo: cada paso lleva su fórmula, sus números, su numeral y su página.
//! También lo que faltó, lo que se avisa y lo que se adoptó en vez de lo medido.

use serde::Serialize;

use super::entrada::Adopcion;

/// Dónde está en el CDCRD, Tomo I, Título 2. La página es la del PDF: la impresa más 3.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Cita {
    pub numeral: &'static str,
    /// Ecuación o tabla; vacío si el numeral basta.
    #[serde(skip_serializing_if = "vacia")]
    pub referencia: &'static str,
    pub pagina_pdf: u16,
}

fn vacia(texto: &&str) -> bool {
    texto.is_empty()
}

pub(super) const fn cita(numeral: &'static str, referencia: &'static str, pagina_pdf: u16) -> Cita {
    Cita {
        numeral,
        referencia,
        pagina_pdf,
    }
}

/// Un paso del cálculo, listo para escribirse como ejemplo en la memoria.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Paso {
    pub que: String,
    pub formula: String,
    /// La fórmula con los números puestos, o de qué tabla y fila salió el valor.
    pub sustitucion: String,
    pub valor: f64,
    pub unidad: &'static str,
    pub cita: Cita,
}

pub(super) fn paso(
    que: &str,
    formula: &str,
    sustitucion: String,
    valor: f64,
    unidad: &'static str,
    cita: Cita,
) -> Paso {
    Paso {
        que: que.to_owned(),
        formula: formula.to_owned(),
        sustitucion,
        valor,
        unidad,
        cita,
    }
}

/// Un dato que no se pudo obtener y deja el resultado INCOMPLETO.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Falta {
    pub dato: String,
    pub falta: String,
    /// La tabla de ETABS, la tabla del Código o la clave del proyecto que lo daría.
    pub lo_daria: String,
}

/// Un valor del proyecto que sustituye al que se mide o se deduce.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Adoptado {
    pub dato: String,
    pub unidad: &'static str,
    /// `None` si no hubo de dónde medirlo.
    pub medido: Option<f64>,
    pub origen_del_medido: String,
    pub adoptado: f64,
    pub motivo: String,
}

/// Lo que el cálculo va dejando dicho además de los números.
#[derive(Debug, Default)]
pub(super) struct Registro {
    pub faltas: Vec<Falta>,
    pub avisos: Vec<String>,
    pub adoptados: Vec<Adoptado>,
}

impl Registro {
    /// Anota lo que falta y devuelve `None`, para cortar el cálculo que dependía de ello.
    pub fn falta<T>(&mut self, dato: &str, falta: impl Into<String>, lo_daria: &str) -> Option<T> {
        self.faltas.push(Falta {
            dato: dato.to_owned(),
            falta: falta.into(),
            lo_daria: lo_daria.to_owned(),
        });
        None
    }

    pub fn avisar(&mut self, aviso: impl Into<String>) {
        self.avisos.push(aviso.into());
    }

    /// El valor que rige: el adoptado, que queda anotado junto al medido, o el medido.
    pub fn adoptar(
        &mut self,
        dato: &str,
        unidad: &'static str,
        medido: Option<f64>,
        origen_del_medido: &str,
        adopcion: Option<&Adopcion>,
    ) -> Option<f64> {
        let Some(a) = adopcion else {
            return medido;
        };
        self.adoptados.push(Adoptado {
            dato: dato.to_owned(),
            unidad,
            medido,
            origen_del_medido: origen_del_medido.to_owned(),
            adoptado: a.valor,
            motivo: a.motivo.trim().to_owned(),
        });
        Some(a.valor)
    }
}

/// Una fuerza o un momento como se lee en un texto: con un decimal.
pub(super) fn n1(x: f64) -> String {
    format!("{x:.1}")
}

/// Un número con las cifras que se leen en una memoria, sin ceros de relleno.
/// La cuenta con lo que da y, si el valor que se usa es otro porque lo acota un tope, el tope
/// después: «(3.012 / (1.2 × 2.811))² = 0.7973 → 1».
pub(super) fn acotado(cuenta: String, sale: f64, se_usa: f64) -> String {
    if n(sale) == n(se_usa) {
        format!("{cuenta} = {}", n(sale))
    } else {
        format!("{cuenta} = {} → {}", n(sale), n(se_usa))
    }
}

pub(super) fn n(x: f64) -> String {
    let texto = format!("{x:.4}");
    let texto = texto.trim_end_matches('0').trim_end_matches('.');
    if texto.is_empty() || texto == "-" || texto == "-0" {
        "0".to_owned()
    } else {
        texto.to_owned()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn los_numeros_se_escriben_sin_ceros_de_relleno() {
        assert_eq!(n(0.72), "0.72");
        assert_eq!(n(18500.0), "18500");
        assert_eq!(n(0.390_400_000_1), "0.3904");
        assert_eq!(n(0.0), "0");
        assert_eq!(n(-0.000_01), "0");
    }

    #[test]
    fn lo_adoptado_queda_anotado_junto_a_lo_medido() {
        let mut r = Registro::default();
        assert_eq!(r.adoptar("hn", "m", Some(16.0), "libro", None), Some(16.0));
        assert!(r.adoptados.is_empty());
        let a = Adopcion {
            valor: 14.5,
            motivo: " el último nivel es un cuarto de máquinas ".to_owned(),
        };
        assert_eq!(
            r.adoptar("hn", "m", Some(16.0), "libro", Some(&a)),
            Some(14.5)
        );
        let anotado = &r.adoptados[0];
        assert_eq!((anotado.medido, anotado.adoptado), (Some(16.0), 14.5));
        assert_eq!(anotado.motivo, "el último nivel es un cuarto de máquinas");
    }
}
