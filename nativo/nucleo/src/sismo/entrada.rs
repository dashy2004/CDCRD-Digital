//! El `proyecto.json` de la orden `cdcrd sismo`: lo poco que el libro de ETABS no puede decir.
//!
//! Lo opcional que sustituye a un valor medido o deducido va siempre como
//! `{"valor": …, "motivo": "…"}`: sin motivo escrito es un error.

use std::collections::BTreeSet;

use serde::Deserialize;

use crate::bloques::{Casos, Papel};
use crate::{ErrorNucleo, Resultado};

/// Un valor que el proyecto adopta en lugar del medido, con su porqué.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Adopcion {
    pub valor: f64,
    pub motivo: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SitioDeclarado {
    /// Grados decimales; la longitud, negativa al oeste.
    pub lat: f64,
    pub lon: f64,
    /// Clase de sitio, de la A a la E.
    pub clase: String,
    /// Aceleraciones de referencia adoptadas, en g, en vez de las leídas del mapa.
    #[serde(default)]
    pub ss: Option<Adopcion>,
    #[serde(default)]
    pub s1: Option<Adopcion>,
}

/// Un nivel que recibe fuerza: uno o varios pisos del modelo a una altura.
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NivelDeclarado {
    pub nombre: String,
    /// Pisos de «Story Definitions» cuya masa se suma en este nivel.
    pub pisos: Vec<String>,
    /// Altura sobre la base sísmica, en m; sin ella vale la del libro, si el piso es uno solo.
    #[serde(default)]
    pub altura_m: Option<f64>,
    #[serde(default)]
    pub motivo: String,
}

#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Proyecto {
    #[serde(default)]
    pub nombre: String,
    /// Ruta del libro de tablas de ETABS, relativa a la carpeta del proyecto.
    #[serde(default)]
    pub etabs_xlsx: Option<String>,
    pub sitio: SitioDeclarado,
    /// I, II, III o IV (Tabla 3).
    pub categoria_de_riesgo: String,
    /// Clave del sistema en la Tabla 11, como «M-1».
    pub sistema: String,
    /// Fila de la Tabla 16, por su clave en `datos/machine/periodo_aproximado.json`.
    #[serde(default)]
    pub tabla_16: Option<String>,
    /// Qué caso del modelo hace cada papel. `muerta` son las cargas del peso sísmico.
    pub casos: Casos,
    /// Altura sísmica total, en m.
    #[serde(default)]
    pub hn: Option<Adopcion>,
    /// Coeficiente Cu, cuando la Tabla 15 no lo da.
    #[serde(default)]
    pub cu: Option<Adopcion>,
    /// Factor de redundancia ρ: 1.0 o 1.3.
    #[serde(default)]
    pub redundancia: Option<Adopcion>,
    /// Peso sísmico que cae en el nivel de la base, en kN.
    #[serde(default)]
    pub peso_en_la_base: Option<Adopcion>,
    /// Los niveles que son piso; sin declararlos, lo es cada piso del modelo que tenga masa.
    #[serde(default)]
    pub niveles: Vec<NivelDeclarado>,
    /// Tomar Sa = SDS, que 2.10.8.1.2 permite, en vez de leer el espectro en el período.
    #[serde(default)]
    pub sa_igual_a_sds: bool,
}

/// Papeles sin los cuales no hay cortante en la base ni factor de escala.
const PAPELES_EXIGIDOS: [Papel; 4] = [
    Papel::Muerta,
    Papel::EspectralX,
    Papel::EspectralY,
    Papel::Modal,
];
const REDUNDANCIAS: [f64; 2] = [1.0, 1.3];

fn error<T>(mensaje: impl Into<String>) -> Resultado<T> {
    Err(ErrorNucleo::Entrada(mensaje.into()))
}

impl Proyecto {
    /// Lee el proyecto de un JSON ya abierto. Una clave desconocida o un texto donde va un
    /// número son errores, con el sitio en que están.
    pub fn de_json(valor: serde_json::Value) -> Resultado<Self> {
        let proyecto: Self = serde_json::from_value(valor)
            .map_err(|e| ErrorNucleo::Entrada(format!("el proyecto no se entiende: {e}")))?;
        proyecto.comprobar()?;
        Ok(proyecto)
    }

    /// Lo que se puede rechazar sin abrir el libro.
    pub fn comprobar(&self) -> Resultado<()> {
        let adopciones = [
            ("sitio.ss", &self.sitio.ss, true),
            ("sitio.s1", &self.sitio.s1, true),
            ("hn", &self.hn, true),
            ("cu", &self.cu, true),
            ("redundancia", &self.redundancia, true),
            ("peso_en_la_base", &self.peso_en_la_base, false),
        ];
        for (clave, adopcion, mayor_que_cero) in adopciones {
            if let Some(a) = adopcion {
                comprobar_adopcion(clave, a, mayor_que_cero)?;
            }
        }
        if let Some(rho) = &self.redundancia {
            if !REDUNDANCIAS.contains(&rho.valor) {
                return error(format!(
                    "«redundancia» vale {}: el factor ρ solo puede ser 1.0 o 1.3 (CDCRD 2.10.5.1.1 y 2.10.5.1.2)",
                    rho.valor
                ));
            }
        }
        for papel in PAPELES_EXIGIDOS {
            if self.casos.asignados(papel).is_empty() {
                return error(format!(
                    "falta declarar en «casos» el papel «{}» ({}): el cálculo no lo deduce del nombre",
                    papel.clave(),
                    papel.nombre()
                ));
            }
        }
        self.comprobar_niveles()
    }

    fn comprobar_niveles(&self) -> Resultado<()> {
        let mut nombres = BTreeSet::new();
        let mut pisos = BTreeSet::new();
        for nivel in &self.niveles {
            let nombre = nivel.nombre.trim();
            if nombre.is_empty() || !nombres.insert(nombre.to_lowercase()) {
                return error(format!(
                    "en «niveles», el nombre «{nombre}» está vacío o repetido"
                ));
            }
            if nivel.pisos.is_empty() {
                return error(format!(
                    "el nivel «{nombre}» no dice qué pisos del modelo lo forman"
                ));
            }
            for piso in &nivel.pisos {
                if !pisos.insert(piso.trim().to_owned()) {
                    return error(format!(
                        "el piso «{piso}» está en dos niveles o dos veces en uno"
                    ));
                }
            }
            if nivel.altura_m.is_some_and(|h| !h.is_finite() || h <= 0.0) {
                return error(format!(
                    "la altura del nivel «{nombre}» debe ser un número de metros mayor que cero"
                ));
            }
            let adopta = nivel.altura_m.is_some() || nivel.pisos.len() > 1;
            if adopta && nivel.motivo.trim().is_empty() {
                return error(format!(
                    "el nivel «{nombre}» adopta una altura o junta varios pisos: falta su «motivo»"
                ));
            }
            if nivel.altura_m.is_none() && nivel.pisos.len() > 1 {
                return error(format!(
                    "el nivel «{nombre}» junta varios pisos: falta su «altura_m»"
                ));
            }
        }
        Ok(())
    }
}

fn comprobar_adopcion(clave: &str, a: &Adopcion, mayor_que_cero: bool) -> Resultado<()> {
    let valido = a.valor.is_finite() && (a.valor > 0.0 || (!mayor_que_cero && a.valor == 0.0));
    if !valido {
        let limite = if mayor_que_cero {
            "mayor que cero"
        } else {
            "mayor o igual que cero"
        };
        return error(format!("«{clave}» debe ser un número {limite}"));
    }
    if a.motivo.trim().is_empty() {
        return error(format!(
            "«{clave}» adopta un valor sin decir por qué: escriba su «motivo», que va a la memoria"
        ));
    }
    Ok(())
}
