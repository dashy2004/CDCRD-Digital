//! Qué casos del modelo hacen cada papel en la memoria: la carga muerta, el sismo en X…
//!
//! Cada bloque puede declararlos; los que no declara se buscan por su nombre de costumbre.

use serde::de::Error as _;
use serde::{Deserialize, Deserializer, Serialize, Serializer};

/// Un caso asignado a un papel. El factor, si el proyecto lo declara, multiplica lo leído de él.
#[derive(Debug, Clone, PartialEq)]
pub struct Asignado {
    pub caso: String,
    pub factor: Option<f64>,
}

/// Como se escribe un caso con factor; sin él basta su nombre.
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConFactor {
    caso: String,
    #[serde(default)]
    factor: Option<f64>,
}

impl Serialize for Asignado {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        match self.factor {
            None => s.serialize_str(&self.caso),
            Some(_) => ConFactor {
                caso: self.caso.clone(),
                factor: self.factor,
            }
            .serialize(s),
        }
    }
}

#[derive(Deserialize)]
#[serde(untagged)]
enum Escrito {
    Nombre(String),
    ConFactor(ConFactor),
}

#[derive(Deserialize)]
#[serde(untagged)]
enum UnoOVarios {
    Uno(Escrito),
    Varios(Vec<Escrito>),
}

fn asignado(escrito: Escrito) -> Asignado {
    let (caso, factor) = match escrito {
        Escrito::Nombre(caso) => (caso, None),
        Escrito::ConFactor(c) => (c.caso, c.factor),
    };
    Asignado {
        caso: caso.trim().to_owned(),
        factor,
    }
}

fn uno_o_varios<'de, D: Deserializer<'de>>(d: D) -> Result<Vec<Asignado>, D::Error> {
    let escritos = match Option::<UnoOVarios>::deserialize(d)? {
        None => Vec::new(),
        Some(UnoOVarios::Uno(e)) => vec![e],
        Some(UnoOVarios::Varios(v)) => v,
    };
    let asignados = escritos.into_iter().map(asignado);
    let asignados: Vec<Asignado> = asignados.filter(|a| !a.caso.is_empty()).collect();
    let invalido = |f: f64| !f.is_finite() || f <= 0.0;
    match asignados.iter().find(|a| a.factor.is_some_and(invalido)) {
        Some(a) => Err(D::Error::custom(format!(
            "el factor del caso «{}» debe ser un número mayor que cero",
            a.caso
        ))),
        None => Ok(asignados),
    }
}

/// Los nombres que el modelo da a los casos de cada papel. En el JSON, uno o una lista; y cada
/// uno, su nombre o `{"caso": …, "factor": …}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
#[rustfmt::skip]
pub struct Casos {
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub muerta: Vec<Asignado>,
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub viva: Vec<Asignado>,
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub viva_techo: Vec<Asignado>,
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub viento: Vec<Asignado>,
    /// Sismo espectral en X y en Y.
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub ex: Vec<Asignado>,
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub ey: Vec<Asignado>,
    /// Sismo estático por coeficiente, en X y en Y: su patrón, que da nombre a su caso.
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub qx: Vec<Asignado>,
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub qy: Vec<Asignado>,
    /// Los casos que aplican el momento de la excentricidad accidental.
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub torsion_accidental: Vec<Asignado>,
    #[serde(deserialize_with = "uno_o_varios", skip_serializing_if = "Vec::is_empty")]
    pub modal: Vec<Asignado>,
}

impl Casos {
    pub fn es_vacio(&self) -> bool {
        *self == Self::default()
    }

    /// Los declarados para un papel, con su factor; vacío si se deja el nombre de costumbre.
    pub fn asignados(&self, papel: Papel) -> &[Asignado] {
        match papel {
            Papel::Muerta => &self.muerta,
            Papel::Viva => &self.viva,
            Papel::VivaTecho => &self.viva_techo,
            Papel::Viento => &self.viento,
            Papel::EspectralX => &self.ex,
            Papel::EspectralY => &self.ey,
            Papel::EstaticoX => &self.qx,
            Papel::EstaticoY => &self.qy,
            Papel::TorsionAccidental => &self.torsion_accidental,
            Papel::Modal => &self.modal,
        }
    }

    /// Los nombres declarados para un papel.
    pub fn de(&self, papel: Papel) -> Vec<&str> {
        let asignados = self.asignados(papel).iter();
        asignados.map(|a| a.caso.as_str()).collect()
    }

    /// Si lleva lo que las aplicaciones anteriores no entienden: un factor o un papel nuevo.
    pub fn es_ampliado(&self) -> bool {
        let con_factor = |papel: &Papel| self.asignados(*papel).iter().any(|a| a.factor.is_some());
        !self.viento.is_empty()
            || !self.torsion_accidental.is_empty()
            || Papel::TODOS.iter().any(con_factor)
    }
}

/// Lo que un caso hace en la memoria.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Papel {
    Muerta,
    Viva,
    VivaTecho,
    Viento,
    EspectralX,
    EspectralY,
    EstaticoX,
    EstaticoY,
    TorsionAccidental,
    Modal,
}

impl Papel {
    /// En el orden de las tablas.
    pub const TODOS: [Self; 10] = [
        Self::Muerta,
        Self::Viva,
        Self::VivaTecho,
        Self::Viento,
        Self::EspectralX,
        Self::EspectralY,
        Self::EstaticoX,
        Self::EstaticoY,
        Self::TorsionAccidental,
        Self::Modal,
    ];

    /// Clave en «casos», nombre del papel y nombre de costumbre del caso, si lo tiene.
    fn ficha(self) -> [&'static str; 3] {
        match self {
            Self::Muerta => ["muerta", "carga muerta", "Dead"],
            Self::Viva => ["viva", "carga viva", "Live"],
            Self::VivaTecho => ["viva_techo", "carga viva de techo", "LiveT"],
            Self::Viento => ["viento", "viento", ""],
            Self::EspectralX => ["ex", "sismo espectral en X", "Ex"],
            Self::EspectralY => ["ey", "sismo espectral en Y", "Ey"],
            Self::EstaticoX => ["qx", "sismo estático en X", "Qx"],
            Self::EstaticoY => ["qy", "sismo estático en Y", "QY"],
            Self::TorsionAccidental => ["torsion_accidental", "torsión accidental", ""],
            Self::Modal => ["modal", "caso modal", "Modal"],
        }
    }

    pub fn clave(self) -> &'static str {
        self.ficha()[0]
    }

    pub fn nombre(self) -> &'static str {
        self.ficha()[1]
    }

    /// Vacío si el papel no tiene nombre de costumbre: solo se asigna declarándolo.
    pub fn de_costumbre(self) -> &'static str {
        self.ficha()[2]
    }

    pub(super) fn es_espectral(self) -> bool {
        matches!(self, Self::EspectralX | Self::EspectralY)
    }

    pub(super) fn es_estatico(self) -> bool {
        matches!(self, Self::EstaticoX | Self::EstaticoY)
    }
}

/// Cómo declarar en el bloque los casos de esos papeles.
pub(crate) fn como_declarar(papeles: &[Papel]) -> String {
    let claves: Vec<String> = papeles
        .iter()
        .map(|p| format!("\"{}\": \"…\"", p.clave()))
        .collect();
    format!(
        "Si el modelo los llama de otro modo, declárelos en el bloque, así: \"casos\": {{{}}}",
        claves.join(", ")
    )
}
