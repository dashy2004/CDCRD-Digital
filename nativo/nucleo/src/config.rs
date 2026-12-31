//! Lo editable de la memoria (`memoria.json`): portada, responsable, control, firmas y textos.

mod propios;

use std::path::Path;

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::datos::leer_json;
use crate::{ErrorNucleo, Resultado};

use propios::por_defecto;
pub use propios::{
    Academica, FormatoDeDatos, FormatoDeNumeros, FuenteDeDatos, Indices, Integrante,
};

/// Puntos por pulgada por debajo de los cuales una figura impresa se ve borrosa.
pub const PPP_MINIMO: f64 = 200.0;

/// Claves que este programa no usa; se conservan para no perderlas al volver a guardar.
type Otros = Map<String, Value>;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Memoria {
    pub portada: Portada,
    pub responsable: Responsable,
    pub control: Control,
    pub revisiones: Vec<Revision>,
    pub firmas: Vec<Firma>,
    pub proyecto: Vec<Par>,
    pub materiales: Vec<Par>,
    pub normas: Vec<String>,
    /// Imagen que abre el capítulo de cada bloque, por el nombre del bloque.
    pub vistas_bloque: IndexMap<String, String>,
    /// La lectura del modelo de acero (`tekla.json`); con ella sale su capítulo. Sus fotos van
    /// en la misma carpeta, con el índice que la lectura nombra.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tekla: String,
    /// Unidades en que se imprimen los capítulos de edificio: «SI» (kN, MPa, t) o, vacío, las
    /// técnicas de costumbre (ton, kg/cm²). Lo que declara el usuario no cambia de unidad.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub unidades: String,
    /// Puntos por pulgada por debajo de los cuales se avisa de que una figura saldrá borrosa.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub ppp_minimo: Option<f64>,
    pub fundaciones: Fundaciones,
    pub anexo_figuras: Vec<Figura>,
    pub observaciones_extra: Vec<String>,
    pub observaciones_omitir: Vec<String>,
    /// «academica» cambia la portada y quita la hoja de control; vacío, la entrega profesional.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub tipo_entrega: String,
    #[serde(skip_serializing_if = "por_defecto")]
    pub academica: Academica,
    /// Archivos de los capítulos propios, en el orden en que se escriben.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub capitulos: Vec<String>,
    /// Archivos de datos de esos capítulos, por el nombre con que se citan en `{{nombre.…}}`.
    #[serde(skip_serializing_if = "IndexMap::is_empty")]
    pub datos_capitulos: IndexMap<String, FuenteDeDatos>,
    #[serde(skip_serializing_if = "por_defecto")]
    pub formato_datos: FormatoDeDatos,
    #[serde(skip_serializing_if = "por_defecto")]
    pub formato_numeros: FormatoDeNumeros,
    /// Símbolos, como «S_DS», cuyo subíndice se escribe como tal en los capítulos propios.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub simbolos: Vec<String>,
    /// No escribe «Descripción del proyecto»: la trae uno de los capítulos propios.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub omitir_descripcion: bool,
    #[serde(skip_serializing_if = "por_defecto")]
    pub indices: Indices,
    #[serde(flatten)]
    pub otros: Otros,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Portada {
    pub titulo: String,
    /// El título para el encabezado de las páginas, si el completo es largo.
    #[serde(skip_serializing_if = "String::is_empty")]
    pub titulo_corto: String,
    pub subtitulo: String,
    pub documento: String,
    pub alcance: String,
    pub imagen: String,
    pub logo: String,
    pub lugar_fecha: String,
    #[serde(flatten)]
    pub otros: Otros,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Responsable {
    pub nombre: String,
    pub credencial: String,
    pub contacto: String,
    pub diseno: String,
    #[serde(flatten)]
    pub otros: Otros,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Control {
    pub codigo: String,
    pub revision: String,
    pub fecha: String,
    pub estado: String,
    pub origen: String,
    pub marca_de_agua: String,
    #[serde(flatten)]
    pub otros: Otros,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Revision {
    pub rev: String,
    pub fecha: String,
    pub descripcion: String,
    pub elaboro: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Firma {
    pub rol: String,
    pub nombre: String,
    pub credencial: String,
    pub imagen: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Figura {
    pub titulo: String,
    pub ruta: String,
}

/// Texto y figuras del capítulo de fundaciones. Lo demás lo usa el motor que lee SAFE.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Fundaciones {
    pub texto: String,
    pub figuras: Vec<Figura>,
    #[serde(flatten)]
    pub otros: Otros,
}

/// Fila de dos columnas, escrita en el JSON como `["Uso", "Residencial"]`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "Vec<Value>")]
pub struct Par(pub String, pub String);

impl From<Vec<Value>> for Par {
    fn from(v: Vec<Value>) -> Self {
        let texto = |i: usize| v.get(i).map(como_texto).unwrap_or_default();
        Self(texto(0), texto(1))
    }
}

pub(crate) fn como_texto(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        otro => otro.to_string(),
    }
}

impl Default for Portada {
    fn default() -> Self {
        Self {
            titulo: "Nombre del proyecto".into(),
            titulo_corto: String::new(),
            subtitulo: String::new(),
            documento: "MEMORIA DE CÁLCULOS ESTRUCTURALES".into(),
            alcance: String::new(),
            imagen: String::new(),
            logo: String::new(),
            lugar_fecha: String::new(),
            otros: Otros::new(),
        }
    }
}

impl Default for Control {
    fn default() -> Self {
        Self {
            codigo: String::new(),
            revision: "A".into(),
            fecha: String::new(),
            estado: "Borrador para revisión".into(),
            origen: String::new(),
            marca_de_agua: "BORRADOR".into(),
            otros: Otros::new(),
        }
    }
}

impl Default for Memoria {
    fn default() -> Self {
        let firma = |rol: &str| Firma {
            rol: rol.into(),
            ..Firma::default()
        };
        Self {
            portada: Portada::default(),
            responsable: Responsable::default(),
            control: Control::default(),
            revisiones: vec![Revision {
                rev: "A".into(),
                descripcion: "Emisión para revisión.".into(),
                ..Revision::default()
            }],
            firmas: vec![
                firma("Elaboró"),
                firma("Revisó"),
                firma("Responsable del diseño estructural"),
            ],
            proyecto: Vec::new(),
            materiales: Vec::new(),
            normas: Vec::new(),
            vistas_bloque: IndexMap::new(),
            tekla: String::new(),
            unidades: String::new(),
            ppp_minimo: None,
            fundaciones: Fundaciones::default(),
            anexo_figuras: Vec::new(),
            observaciones_extra: Vec::new(),
            observaciones_omitir: Vec::new(),
            tipo_entrega: String::new(),
            academica: Academica::default(),
            capitulos: Vec::new(),
            datos_capitulos: IndexMap::new(),
            formato_datos: FormatoDeDatos::default(),
            formato_numeros: FormatoDeNumeros::default(),
            simbolos: Vec::new(),
            omitir_descripcion: false,
            indices: Indices::default(),
            otros: Otros::new(),
        }
    }
}

impl Memoria {
    /// La misma memoria con las rutas de sus imágenes, de sus capítulos propios y de los datos
    /// de estos cambiadas por `f`; las vacías se dejan.
    #[must_use]
    pub fn con_imagenes(mut self, f: impl Fn(&str) -> String) -> Self {
        let figuras = self.anexo_figuras.iter_mut();
        let figuras = figuras.chain(self.fundaciones.figuras.iter_mut());
        let rutas = [
            &mut self.portada.imagen,
            &mut self.portada.logo,
            &mut self.tekla,
        ]
        .into_iter()
        .chain(self.firmas.iter_mut().map(|x| &mut x.imagen))
        .chain(self.vistas_bloque.values_mut())
        .chain(figuras.map(|x| &mut x.ruta))
        .chain(self.capitulos.iter_mut())
        .chain(self.datos_capitulos.values_mut().map(|x| &mut x.ruta));
        for ruta in rutas.filter(|r| !r.is_empty()) {
            *ruta = f(ruta);
        }
        self
    }

    /// Con la ruta completa de las imágenes que estén en `carpeta`: así se siguen encontrando
    /// al guardar en otro sitio.
    pub fn con_imagenes_de(self, carpeta: &Path) -> Self {
        self.con_imagenes(|imagen| {
            let junto = std::path::absolute(carpeta.join(imagen)).unwrap_or_default();
            if junto.is_file() {
                junto.to_string_lossy().into_owned()
            } else {
                imagen.to_owned()
            }
        })
    }

    /// Los puntos por pulgada que se piden a una figura; sin declararlos, los de costumbre.
    pub fn resolucion_minima(&self) -> Resultado<f64> {
        match self.ppp_minimo {
            None => Ok(PPP_MINIMO),
            Some(ppp) if ppp.is_finite() && ppp > 0.0 => Ok(ppp),
            Some(ppp) => Err(ErrorNucleo::Entrada(format!(
                "memoria.json: «ppp_minimo» debe ser un número mayor que cero, y es {ppp}"
            ))),
        }
    }

    /// Si la entrega es académica: portada de asignatura, sin hoja de control ni firmas.
    pub fn es_academica(&self) -> Resultado<bool> {
        match self.tipo_entrega.trim().to_lowercase().as_str() {
            "" | "profesional" => Ok(false),
            "academica" | "académica" => Ok(true),
            otra => Err(ErrorNucleo::Entrada(format!(
                "memoria.json: no existe el tipo de entrega «{otra}»; los hay: profesional y academica"
            ))),
        }
    }

    pub fn leer(ruta: &Path) -> Resultado<Self> {
        Self::desde_json(leer_json(ruta)?).map_err(|e| ErrorNucleo::formato(ruta, e))
    }

    /// Los campos ausentes o en `null` toman su valor por defecto.
    pub fn desde_json(v: Value) -> serde_json::Result<Self> {
        serde_json::from_value(sin_nulos(v))
    }
}

fn sin_nulos(v: Value) -> Value {
    match v {
        Value::Object(o) => o
            .into_iter()
            .filter(|(_, x)| !x.is_null())
            .map(|(k, x)| (k, sin_nulos(x)))
            .collect(),
        // Dentro de una fila el hueco se conserva: quitarlo correría las columnas.
        Value::Array(a) => a
            .into_iter()
            .map(|x| {
                if x.is_null() {
                    Value::String(String::new())
                } else {
                    sin_nulos(x)
                }
            })
            .collect(),
        otro => otro,
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn completa_lo_ausente_y_lo_nulo() {
        let m = Memoria::desde_json(
            json!({"portada": {"titulo": "Edificio", "documento": null}, "firmas": null}),
        )
        .unwrap();
        assert_eq!(m.portada.titulo, "Edificio");
        assert_eq!(m.portada.documento, "MEMORIA DE CÁLCULOS ESTRUCTURALES");
        assert_eq!(m.firmas.len(), 3);
        assert_eq!(m.control.marca_de_agua, "BORRADOR");
    }

    #[test]
    fn respeta_lo_vacio_a_proposito() {
        let m =
            Memoria::desde_json(json!({"control": {"marca_de_agua": ""}, "firmas": []})).unwrap();
        assert!(m.control.marca_de_agua.is_empty());
        assert!(m.firmas.is_empty());
    }

    #[test]
    fn conserva_las_claves_que_no_usa() {
        let original = json!({"fundaciones": {"texto": "x", "combinaciones": ["Comb2"]}, "portada": {"nota": 1}});
        let v = serde_json::to_value(Memoria::desde_json(original).unwrap()).unwrap();
        assert_eq!(v["fundaciones"]["texto"], "x");
        assert_eq!(v["fundaciones"]["combinaciones"][0], "Comb2");
        assert_eq!(v["portada"]["nota"], 1);
    }

    #[test]
    fn las_filas_admiten_numeros() {
        let m = Memoria::desde_json(json!({"proyecto": [["Niveles", 3], ["Uso", null]]})).unwrap();
        assert_eq!(
            m.proyecto,
            [
                Par("Niveles".into(), "3".into()),
                Par("Uso".into(), String::new())
            ]
        );
    }
}
