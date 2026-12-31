//! Lo que `memoria.json` declara para los capítulos propios y para la entrega académica.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

use super::{como_texto, Otros};

/// Datos de la portada de una entrega académica.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Academica {
    pub institucion: String,
    pub facultad: String,
    pub asignatura: String,
    pub integrantes: Vec<Integrante>,
    pub profesor: String,
    /// Texto del pie de página; vacío, se arma con la asignatura y la institución.
    pub pie: String,
    /// Conserva la hoja de control, sin firmas.
    pub hoja_de_control: bool,
    #[serde(flatten)]
    pub otros: Otros,
}

/// Nombre y matrícula, escritos como `["Nombre", "2020-0001"]` o solo como `"Nombre"`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value")]
pub struct Integrante(pub String, pub String);

impl From<Value> for Integrante {
    fn from(v: Value) -> Self {
        match v {
            Value::Array(a) => {
                let texto = |i: usize| a.get(i).map(como_texto).unwrap_or_default();
                Self(texto(0), texto(1))
            }
            Value::Object(o) => {
                let texto = |clave: &str| o.get(clave).map(como_texto).unwrap_or_default();
                Self(texto("nombre"), texto("matricula"))
            }
            otro => Self(como_texto(&otro), String::new()),
        }
    }
}

/// Listas que se añaden tras el índice de contenido.
#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Indices {
    pub figuras: bool,
    pub tablas: bool,
}

/// Cómo se escriben los números de los capítulos propios.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatoDeNumeros {
    pub decimal: String,
    /// Separador de miles; vacío, ninguno.
    pub miles: String,
}

impl Default for FormatoDeNumeros {
    /// El que ya usa la memoria: 1,234.5
    fn default() -> Self {
        Self {
            decimal: ".".into(),
            miles: ",".into(),
        }
    }
}

/// Cómo vienen escritos los números en los CSV; vacío, se deduce de cada archivo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct FormatoDeDatos {
    pub decimal: String,
    pub miles: String,
}

/// Un archivo de datos: su ruta sola, o `{"ruta": …, "decimal": ",", "miles": "."}`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Value", into = "Value")]
pub struct FuenteDeDatos {
    pub ruta: String,
    pub decimal: String,
    pub miles: String,
    /// Lo que se escribió, si no era ni una ruta ni un objeto con ella.
    pub ilegible: Option<String>,
}

impl From<Value> for FuenteDeDatos {
    fn from(v: Value) -> Self {
        match v {
            Value::String(ruta) => Self {
                ruta,
                ..Self::default()
            },
            Value::Object(ref o) if o.get("ruta").is_some_and(Value::is_string) => {
                let texto = |clave: &str| o.get(clave).map(como_texto).unwrap_or_default();
                let sobra = o
                    .keys()
                    .find(|k| !matches!(k.as_str(), "ruta" | "decimal" | "miles"));
                Self {
                    ruta: texto("ruta"),
                    decimal: texto("decimal"),
                    miles: texto("miles"),
                    ilegible: sobra.map(|k| format!("no se entiende «{k}»")),
                }
            }
            otro => Self {
                ilegible: Some(format!("se esperaba una ruta y llegó {otro}")),
                ..Self::default()
            },
        }
    }
}

impl From<FuenteDeDatos> for Value {
    fn from(f: FuenteDeDatos) -> Self {
        if f.decimal.is_empty() && f.miles.is_empty() {
            Self::String(f.ruta)
        } else {
            json!({"ruta": f.ruta, "decimal": f.decimal, "miles": f.miles})
        }
    }
}

pub(super) fn por_defecto<T: Default + PartialEq>(valor: &T) -> bool {
    *valor == T::default()
}

#[cfg(test)]
mod pruebas {
    use serde_json::json;

    use crate::config::{Integrante, Memoria};

    #[test]
    fn lo_nuevo_no_aparece_si_no_se_usa() {
        let v = serde_json::to_value(Memoria::default()).unwrap();
        for clave in [
            "tipo_entrega",
            "academica",
            "capitulos",
            "datos_capitulos",
            "formato_datos",
            "formato_numeros",
            "simbolos",
            "omitir_descripcion",
            "indices",
        ] {
            assert!(v.get(clave).is_none(), "sobra «{clave}»");
        }
        assert!(v["portada"].get("titulo_corto").is_none());
        assert!(!Memoria::default().es_academica().unwrap());
    }

    #[test]
    fn lee_y_conserva_los_capitulos_propios_y_la_entrega_academica() {
        let original = json!({
            "tipo_entrega": "academica",
            "academica": {"institucion": "Universidad", "asignatura": "CIV-000",
                          "integrantes": [["Ana", "2020-0001"], "Luis", {"nombre": "Eva", "matricula": 7}],
                          "profesor": "Ing. X", "seccion": "02"},
            "capitulos": ["capitulos/muros.json"],
            "datos_capitulos": {"m": "datos/muros.json", "v": {"ruta": "datos/vigas.csv", "decimal": ","}},
            "formato_numeros": {"decimal": ",", "miles": "."},
            "indices": {"figuras": true}
        });
        let m = Memoria::desde_json(original).unwrap();
        assert!(m.es_academica().unwrap());
        assert_eq!(
            m.academica.integrantes[1],
            Integrante("Luis".into(), String::new())
        );
        assert_eq!(
            m.academica.integrantes[2],
            Integrante("Eva".into(), "7".into())
        );
        assert_eq!(m.datos_capitulos["v"].decimal, ",");
        assert!(m.indices.figuras && !m.indices.tablas);
        let v = serde_json::to_value(&m).unwrap();
        assert_eq!(v["capitulos"][0], "capitulos/muros.json");
        assert_eq!(v["datos_capitulos"]["m"], "datos/muros.json");
        assert_eq!(v["datos_capitulos"]["v"]["ruta"], "datos/vigas.csv");
        assert_eq!(v["academica"]["seccion"], "02");
        assert_eq!(v["academica"]["integrantes"][0][1], "2020-0001");
        assert_eq!(v["formato_numeros"]["miles"], ".");
        assert_eq!(Memoria::desde_json(v).unwrap(), m);
    }

    #[test]
    fn un_tipo_de_entrega_desconocido_o_una_fuente_mal_escrita_se_dicen() {
        let m = Memoria::desde_json(json!({"tipo_entrega": "informal",
            "datos_capitulos": {"a": 5, "b": {"ruta": "x.csv", "separador": ";"}}}))
        .unwrap();
        assert!(m
            .es_academica()
            .unwrap_err()
            .to_string()
            .contains("«informal»"));
        assert!(m.datos_capitulos["a"]
            .ilegible
            .as_deref()
            .unwrap()
            .contains("llegó 5"));
        assert!(m.datos_capitulos["b"]
            .ilegible
            .as_deref()
            .unwrap()
            .contains("«separador»"));
    }

    #[test]
    fn las_rutas_de_capitulos_y_datos_se_cambian_con_las_de_las_imagenes() {
        let m = Memoria::desde_json(
            json!({"capitulos": ["c.json"], "datos_capitulos": {"m": "m.json"}}),
        )
        .unwrap()
        .con_imagenes(|r| format!("X/{r}"));
        assert_eq!(m.capitulos, ["X/c.json"]);
        assert_eq!(m.datos_capitulos["m"].ruta, "X/m.json");
    }
}
