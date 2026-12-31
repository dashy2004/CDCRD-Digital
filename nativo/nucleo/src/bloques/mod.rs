//! Un edificio de la memoria: lo leído de su modelo de ETABS y de sus hojas de cálculo.
//!
//! Es un elemento de `bloques` en `data.json`, con las mismas claves que escribe
//! `calculo/memoria-diseno`.

mod casos;
mod fuente;
mod papeles;

use std::collections::BTreeSet;

use serde::{Deserialize, Deserializer, Serialize};
use serde_json::{Map, Value};

use crate::etabs::Etabs;
use crate::{ErrorNucleo, Resultado};

pub(crate) use casos::como_declarar;
pub use casos::{Asignado, Casos, Papel};
pub(crate) use fuente::{avisos_de, del_manifiesto, leer, nombres_cambiados};
pub use fuente::{leer_bloque, FuenteBloque};
pub use papeles::casos_para;
pub(crate) use papeles::{clase_de, en_mapa, modos_de, tipo_de, Clase, Papeles};

/// Valores de una hoja por su clave; `null` o ausente si la hoja no lo trae.
pub type Campos = Map<String, Value>;

/// Unidades de longitud con que puede venir `etabs`.
const UNIDADES: [&str; 2] = ["m", "mm"];

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Bloque {
    #[serde(default, deserialize_with = "o_vacio")]
    pub nombre: String,
    #[serde(default, deserialize_with = "o_vacio")]
    pub etabs: Etabs,
    /// Parámetros sísmicos; vacío si falta la hoja. Como `cuasi` y `art38`.
    #[serde(default, deserialize_with = "o_vacio")]
    pub espectro: Campos,
    /// Período (s) y aceleración de diseño (m/s²).
    #[serde(default, deserialize_with = "o_vacio")]
    pub tabla_espectro: Vec<(f64, f64)>,
    /// Cortante basal por el método cuasiestático.
    #[serde(default, deserialize_with = "o_vacio")]
    pub cuasi: Campos,
    #[serde(default, deserialize_with = "o_vacio")]
    pub art38: Vec<CasoArt38>,
    /// Los casos del modelo que hacen cada papel, si no llevan los nombres de costumbre.
    #[serde(
        default,
        deserialize_with = "o_vacio",
        skip_serializing_if = "Casos::es_vacio"
    )]
    pub casos: Casos,
    /// Parte del peso sísmico (ton) que cae en el nivel de la base y no da fuerza de piso. La
    /// declara la persona: explica que el sismo estático dé menos que el espectral escalado.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peso_en_la_base: Option<f64>,
    /// Filas de la hoja de torsión en vigas, que solo traen los datos hechos a mano.
    #[serde(default, deserialize_with = "o_vacio")]
    pub torsion: Vec<Campos>,
    /// Lo que conviene revisar de la lectura.
    #[serde(
        default,
        deserialize_with = "o_vacio",
        skip_serializing_if = "Vec::is_empty"
    )]
    pub avisos: Vec<String>,
    /// Claves que este programa no usa; se conservan para no perderlas.
    #[serde(flatten)]
    pub otros: Campos,
}

/// Una hoja «Art.38(n)»: cada caso es una excentricidad accidental.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct CasoArt38 {
    pub caso: String,
    pub hoja: String,
    pub filas: Vec<FilaArt38>,
}

/// Desplazamiento máximo entre promedio en un nivel, para dos pares de esquinas por dirección.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FilaArt38 {
    pub story: i64,
    /// `None`: la hoja trae ahí un texto o un error de fórmula.
    pub rx1: Option<f64>,
    pub rx2: Option<f64>,
    pub ry1: Option<f64>,
    pub ry2: Option<f64>,
    /// Lo que la hoja comenta de cada relación.
    pub ok: Vec<String>,
}

fn o_vacio<'de, D, T>(d: D) -> Result<T, D::Error>
where
    D: Deserializer<'de>,
    T: Deserialize<'de> + Default,
{
    Ok(Option::<T>::deserialize(d)?.unwrap_or_default())
}

/// Lo que impide escribir la memoria: nombres repetidos, un bloque sin modelo o en otra unidad.
pub fn comprobar(bloques: &[Bloque]) -> Resultado<()> {
    let falla = |causa: String| Err(ErrorNucleo::Entrada(causa));
    let mut nombres = BTreeSet::new();
    for b in bloques {
        let nombre = &b.nombre;
        if nombre.trim().is_empty() {
            return falla("hay un bloque sin nombre".into());
        }
        if !nombres.insert(nombre.to_lowercase()) {
            return falla(format!("hay dos bloques con el nombre «{nombre}»"));
        }
        if b.etabs == Etabs::default() {
            return falla(format!(
                "«{nombre}» no trae los datos de su modelo de ETABS (clave «etabs»)"
            ));
        }
        if b.peso_en_la_base.is_some_and(|p| !p.is_finite() || p < 0.0) {
            return falla(format!(
                "«{nombre}» declara un «peso_en_la_base» que no es un número de toneladas mayor o igual que cero"
            ));
        }
        if !UNIDADES.contains(&b.etabs.unidad_long.as_str()) {
            return falla(format!(
                "«{nombre}» trae las longitudes de ETABS en «{}»; se esperaba «m» o «mm»",
                b.etabs.unidad_long
            ));
        }
    }
    Ok(())
}
