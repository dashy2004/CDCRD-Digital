//! El modelo de acero de Tekla Structures, tal como lo escribe la herramienta `tekla_memoria`
//! (contrato `tekla-memoria/1`), y el índice de sus fotos (contrato `vistas/1`).
//!
//! Aquí no se calcula ni se corrige nada: se lee, se agrupa y se comprueba que las sumas cierren.
//! Una lista en `None` no se leyó; una lista vacía se leyó y el modelo no tiene.

mod comprobar;

use std::path::Path;

use indexmap::IndexMap;
use serde::Deserialize;
use serde_json::Value;

use crate::datos::leer_json;
use crate::{ErrorNucleo, Resultado};

pub use comprobar::exceso_admitido;

const CONTRATO: &str = "tekla-memoria/1";
const CONTRATO_DE_VISTAS: &str = "vistas/1";
/// Lo que Tekla pone en un proyecto nuevo: no lo escribió nadie.
const DE_FABRICA: [(&str, &str); 2] = [("nombre", "Trimble"), ("numero", "1")];

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tekla {
    pub contrato: String,
    pub generado: Option<String>,
    pub programa: Programa,
    pub modelo: Modelo,
    /// Las propiedades del proyecto en Tekla, por su clave.
    pub proyecto: IndexMap<String, Option<String>>,
    pub niveles: Option<Vec<Value>>,
    pub ejes: Option<Vec<Value>>,
    pub resumen: Resumen,
    pub perfiles: Option<Vec<Perfil>>,
    pub placas: Option<Vec<Placa>>,
    pub materiales: Option<Vec<Material>>,
    pub fases: Option<Vec<Fase>>,
    pub tornillos: Option<Vec<Tornillo>>,
    pub soldaduras: Option<Vec<Soldadura>>,
    pub conjuntos: Option<Vec<Conjunto>>,
    pub planos: Option<Vec<Plano>>,
    /// Nombre del índice de fotos, en la misma carpeta.
    pub vistas: Option<String>,
    pub calculo: Option<Value>,
    pub avisos: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Programa {
    pub nombre: Option<String>,
    pub version: Option<String>,
    pub puente: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Modelo {
    pub nombre: Option<String>,
    pub numeracion_al_dia: Option<bool>,
    pub fase_actual: Option<i64>,
}

/// Las cuentas siguen a su lista: `None` si no se leyó y cero si el modelo no tiene.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Resumen {
    pub piezas: Option<u64>,
    pub conjuntos: Option<u64>,
    pub tornillos: Option<u64>,
    pub soldaduras: Option<u64>,
    pub planos: Option<u64>,
    pub peso_kg: Option<f64>,
    pub peso_neto_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Perfil {
    pub perfil: Option<String>,
    pub material: Option<String>,
    /// La letra de Tekla: `I`, `L`, `U`, `RO`…
    pub tipo_perfil: Option<String>,
    /// `None` si la lectura no la trae: no es cero.
    pub cantidad: Option<u64>,
    pub longitud_m: Option<f64>,
    /// El de catálogo: sección por longitud.
    pub peso_kg: Option<f64>,
    /// El del sólido que Tekla dibuja, con sus cortes.
    pub peso_neto_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Placa {
    pub perfil: Option<String>,
    pub espesor_mm: Option<f64>,
    pub material: Option<String>,
    pub cantidad: Option<u64>,
    pub area_m2: Option<f64>,
    pub peso_kg: Option<f64>,
    pub peso_neto_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Material {
    pub material: Option<String>,
    pub cantidad: Option<u64>,
    pub peso_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Fase {
    pub numero: Option<i64>,
    pub nombre: Option<String>,
    pub comentario: Option<String>,
    pub cantidad: Option<u64>,
    pub peso_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Tornillo {
    pub norma: Option<String>,
    pub diametro_mm: Option<f64>,
    pub calidad: Option<String>,
    pub longitud_mm: Option<f64>,
    /// `taller` u `obra`.
    pub montaje: Option<String>,
    pub grupos: Option<u64>,
    /// `None` si no se sabe cuántos tienen los grupos de la fila.
    pub cantidad: Option<u64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Soldadura {
    pub tipo: Option<String>,
    pub tipo_tekla: Option<String>,
    pub tamano_mm: Option<f64>,
    pub tipo_inferior: Option<String>,
    pub tipo_inferior_tekla: Option<String>,
    pub tamano_inferior_mm: Option<f64>,
    pub montaje: Option<String>,
    pub cantidad: Option<u64>,
    /// La del lado superior; cada lado lleva la suya.
    pub longitud_m: Option<f64>,
    pub longitud_inferior_m: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Conjunto {
    /// A qué cercha, pórtico o tramo pertenece; sale del modelo, nunca de la geometría.
    pub grupo: Option<String>,
    pub origen_del_grupo: Option<String>,
    /// Provisional si la numeración no está al día.
    pub marca: Option<String>,
    pub nombre: Option<String>,
    pub cantidad: Option<u64>,
    pub perfil_principal: Option<String>,
    pub material_principal: Option<String>,
    pub fase: Option<i64>,
    pub peso_unitario_kg: Option<f64>,
    pub peso_total_kg: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Plano {
    pub tipo: Option<String>,
    pub marca: Option<String>,
    pub nombre: Option<String>,
    pub titulo: Option<String>,
    pub estado: Option<String>,
    pub al_dia: Option<bool>,
    pub emitido: Option<bool>,
    pub creado: Option<String>,
    pub modificado: Option<String>,
}

/// El índice de las fotos del modelo.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Vistas {
    pub contrato: String,
    pub vistas: Vec<Vista>,
    pub no_hechas: Vec<NoHecha>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct Vista {
    /// Nombre del PNG, sin carpeta.
    pub archivo: Option<String>,
    pub titulo: Option<String>,
    pub tipo: Option<String>,
    pub contenido: Option<String>,
    pub grupo: Option<String>,
    pub conjunto: Option<String>,
    pub detalle: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
#[serde(default)]
pub struct NoHecha {
    pub titulo: Option<String>,
    pub motivo: Option<String>,
}

/// El peso y la cuenta de los conjuntos de un grupo, o de un nombre o una marca.
#[derive(Debug, Clone, PartialEq)]
pub struct Agrupado {
    /// `None`: los conjuntos que el modelo no asigna a ninguno.
    pub clave: Option<String>,
    /// Filas de la lectura que reúne.
    pub filas: usize,
    /// `None` si a alguna fila le falta la cantidad.
    pub conjuntos: Option<u64>,
    /// `None` si a alguno le falta el peso: una suma a medias no se da por total.
    pub peso_kg: Option<f64>,
}

fn del_contrato<T: serde::de::DeserializeOwned>(
    ruta: &Path,
    contrato: &str,
    que: &str,
) -> Resultado<T> {
    let v = leer_json(ruta)?;
    if v["contrato"] != contrato {
        return Err(ErrorNucleo::formato(
            ruta,
            format!("no es {que}: su clave «contrato» debe decir «{contrato}»"),
        ));
    }
    serde_json::from_value(v).map_err(|e| ErrorNucleo::formato(ruta, e))
}

/// Lee el `tekla.json` de un modelo.
pub fn leer(ruta: &Path) -> Resultado<Tekla> {
    del_contrato(ruta, CONTRATO, "una lectura de Tekla para la memoria")
}

/// Lee el índice de fotos que acompaña a la lectura.
pub fn leer_vistas(ruta: &Path) -> Resultado<Vistas> {
    del_contrato(ruta, CONTRATO_DE_VISTAS, "un índice de fotos del modelo")
}

/// Suma de los que hay; `None` si falta alguno.
pub(crate) fn suma(valores: impl Iterator<Item = Option<f64>>) -> Option<f64> {
    valores.sum()
}

/// Suma de cantidades; `None` si falta alguna o si el total no cabe en un entero.
pub(crate) fn suma_de_cuentas(mut valores: impl Iterator<Item = Option<u64>>) -> Option<u64> {
    valores.try_fold(0_u64, |total, cantidad| total.checked_add(cantidad?))
}

impl Tekla {
    /// Los datos del proyecto que alguien escribió, sin los que Tekla trae de fábrica.
    pub fn proyecto_escrito(&self) -> Vec<(&str, &str)> {
        // «1» puede ser un número de verdad: solo se descarta junto al nombre de fábrica.
        let es =
            |clave: &str, valor: &str| DE_FABRICA.iter().any(|(c, v)| *c == clave && *v == valor);
        let intacto = self
            .proyecto
            .iter()
            .any(|(c, v)| es(c, v.as_deref().unwrap_or_default()) && c == "nombre");
        let de_fabrica = |clave: &str, valor: &str| intacto && es(clave, valor);
        self.proyecto
            .iter()
            .filter_map(|(clave, valor)| Some((clave.as_str(), valor.as_deref()?.trim())))
            .filter(|(clave, valor)| !valor.is_empty() && !de_fabrica(clave, valor))
            .collect()
    }

    /// Si las marcas son definitivas. Sin el dato no se dan por buenas.
    pub fn marcas_al_dia(&self) -> bool {
        self.modelo.numeracion_al_dia == Some(true)
    }

    /// Los conjuntos reunidos por `clave`, en el orden en que aparecen; `None` si no se leyeron.
    pub fn agrupados(&self, clave: fn(&Conjunto) -> Option<&str>) -> Option<Vec<Agrupado>> {
        let mut grupos: IndexMap<Option<&str>, Vec<&Conjunto>> = IndexMap::new();
        for c in self.conjuntos.as_ref()? {
            grupos.entry(clave(c)).or_default().push(c);
        }
        let agrupados = grupos.into_iter().map(|(clave, suyos)| Agrupado {
            clave: clave.map(str::to_owned),
            filas: suyos.len(),
            conjuntos: suma_de_cuentas(suyos.iter().map(|c| c.cantidad)),
            peso_kg: suma(suyos.iter().map(|c| c.peso_total_kg)),
        });
        Some(agrupados.collect())
    }

    /// Los conjuntos por el grupo que les da el modelo.
    pub fn por_grupo(&self) -> Option<Vec<Agrupado>> {
        self.agrupados(|c| c.grupo.as_deref())
    }

    /// Los conjuntos por su marca o, si la numeración no está al día, por su nombre.
    pub fn por_marca_o_nombre(&self) -> Option<Vec<Agrupado>> {
        if self.marcas_al_dia() {
            self.agrupados(|c| c.marca.as_deref())
        } else {
            self.agrupados(|c| c.nombre.as_deref())
        }
    }
}
