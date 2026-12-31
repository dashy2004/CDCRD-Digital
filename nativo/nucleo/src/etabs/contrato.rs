//! La clave `etabs` de un bloque de `data.json`, tal como la escribe `fuentes_etabs.py`: las
//! mismas claves, en tonf y metros. Los mapas conservan el orden de las tablas.
//!
//! Las claves `sin_valor` y `sin_av` son de aquí: el Python da un cero donde ETABS no
//! da nada, y con ellas la memoria puede decir que falta. Se omiten cuando no falta nada. También
//! `casos_modales`, para no mezclar los modos de dos casos, y `estado_diseno`, para no imprimir
//! una tabla de diseño que no dice nada.

use indexmap::IndexMap;
use serde::{Deserialize, Serialize};

pub type Mapa<T> = IndexMap<String, T>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Etabs {
    pub modelo: String,
    pub archivo: String,
    pub version: String,
    pub codigo_concreto: String,
    pub origen_diseno: String,
    /// «m» o «mm»; lo que lee este módulo va siempre en metros.
    pub unidad_long: String,
    /// Nivel y altura (m).
    pub stories: Vec<(String, f64)>,
    pub concretos: Vec<String>,
    /// f'c de cada material (tonf/m²).
    pub fc: Mapa<f64>,
    pub frame: Mapa<SeccionPortico>,
    pub area: Vec<SeccionArea>,
    /// Secciones asignadas a algún elemento; `None` si no se leyó la tabla de asignaciones.
    pub frame_en_uso: Option<Vec<String>>,
    pub area_en_uso: Option<Vec<String>>,
    pub patterns: Vec<Patron>,
    /// `None` si los datos no lo dicen, que no es lo mismo que no tener viento.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tiene_viento: Option<bool>,
    /// Conjunto de cargas, patrón y valor (tonf/m²).
    pub loadsets: Vec<(String, String, f64)>,
    /// Patrón y multiplicador.
    pub mass_source: Vec<(String, f64)>,
    /// Caso y tipo.
    pub cases: Vec<(String, String)>,
    pub combos: Mapa<Combinacion>,
    /// Nivel y masa en X y en Y (tonf·s²/m).
    pub mass_story: Vec<(String, f64, f64)>,
    pub auto_seis: Mapa<SismoEstatico>,
    /// Reacciones en la base, por caso.
    pub base: Mapa<Vec<Reaccion>>,
    /// Deriva máxima por «nivel|caso|dirección».
    pub drift: Mapa<f64>,
    /// Cortantes máximos en X y en Y, al pie del nivel, por «nivel|caso» (tonf).
    pub shear: Mapa<[f64; 2]>,
    pub modal: Vec<Modo>,
    /// El caso de cada modo de `modal`; vacío si los datos no lo dicen.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub casos_modales: Vec<String>,
    /// Columnas por «nivel|sección».
    pub col: Mapa<Columnas>,
    /// Vigas por «nivel|sección».
    pub beam: Mapa<Vigas>,
    /// Nudos por nivel.
    pub joint: Mapa<Nudos>,
    /// Veces que sale cada mensaje de diseño, por «elemento: mensaje».
    pub msgs: Mapa<usize>,
    pub n_col: usize,
    pub n_beam: usize,
    pub n_joint: usize,
    /// Lo que ETABS dice del diseño de las columnas («col»), las vigas («viga») y los nudos
    /// («nudo»). Solo los que tienen algo que decir.
    #[serde(skip_serializing_if = "Mapa::is_empty")]
    pub estado_diseno: Mapa<EstadoDiseno>,
    /// `None` si el modelo no tiene pilas.
    pub muros: Option<Muros>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeccionPortico {
    pub mat: String,
    pub shape: String,
    /// m²
    #[serde(rename = "A")]
    pub area: f64,
    /// m⁴
    #[serde(rename = "I33")]
    pub i33: f64,
    #[serde(rename = "I22")]
    pub i22: f64,
    /// Modificadores de rigidez; `None` si no constan.
    #[serde(rename = "mJ")]
    pub m_j: Option<f64>,
    #[serde(rename = "mI33")]
    pub m_i33: Option<f64>,
    #[serde(rename = "mI22")]
    pub m_i22: Option<f64>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SeccionArea {
    pub name: String,
    #[serde(rename = "type")]
    pub tipo: String,
    pub elem: String,
    pub mat: String,
    /// Espesor (m).
    pub t: f64,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Patron {
    pub name: String,
    pub auto: String,
    #[serde(rename = "type")]
    pub tipo: String,
    /// Multiplicador de peso propio, como lo escribe ETABS.
    pub sw: String,
    pub autoload: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Combinacion {
    pub tipo: String,
    /// Caso y factor.
    pub terms: Vec<(String, f64)>,
    pub nota: String,
}

/// Patrón sísmico por coeficiente; falta lo que ETABS no da.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SismoEstatico {
    #[serde(rename = "C", skip_serializing_if = "Option::is_none")]
    pub c: Option<f64>,
    /// Peso (tonf).
    #[serde(rename = "W", skip_serializing_if = "Option::is_none")]
    pub w: Option<f64>,
    /// Cortante en la base (tonf).
    #[serde(rename = "V", skip_serializing_if = "Option::is_none")]
    pub v: Option<f64>,
}

/// En tonf.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Reaccion {
    pub step: String,
    #[serde(rename = "FX")]
    pub fx: f64,
    #[serde(rename = "FY")]
    pub fy: f64,
    #[serde(rename = "FZ")]
    pub fz: f64,
}

type FilaModal = (i64, f64, f64, f64, f64, f64, f64, f64, f64, f64, f64);

/// Un modo de vibración: período (s) y participaciones. En el JSON es una lista.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "FilaModal", into = "FilaModal")]
pub struct Modo {
    pub modo: i64,
    pub periodo: f64,
    pub ux: f64,
    pub uy: f64,
    pub uz: f64,
    pub suma_ux: f64,
    pub suma_uy: f64,
    pub suma_uz: f64,
    pub rx: f64,
    pub ry: f64,
    pub rz: f64,
}

#[rustfmt::skip]
impl From<FilaModal> for Modo {
    fn from(f: FilaModal) -> Self {
        let (modo, periodo, ux, uy, uz, suma_ux, suma_uy, suma_uz, rx, ry, rz) = f;
        Self { modo, periodo, ux, uy, uz, suma_ux, suma_uy, suma_uz, rx, ry, rz }
    }
}

#[rustfmt::skip]
impl From<Modo> for FilaModal {
    fn from(m: Modo) -> Self {
        (m.modo, m.periodo, m.ux, m.uy, m.uz, m.suma_ux, m.suma_uy, m.suma_uz, m.rx, m.ry, m.rz)
    }
}

/// Cuántos elementos de una tabla de diseño no dan un resultado que se pueda usar.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct EstadoDiseno {
    /// Elementos de la tabla.
    pub n: usize,
    /// Con error de diseño, según su `Status`.
    pub con_error: usize,
    /// Que ETABS no revisó, según su `Status`.
    pub sin_revisar: usize,
    /// Sin ninguno de los datos que la memoria muestra.
    pub sin_dato: usize,
    /// Columnas en modo «Design»: ETABS calcula su acero y no da la relación P-M-M.
    pub en_modo_diseno: usize,
}

impl EstadoDiseno {
    fn dice_algo(&self) -> bool {
        self.con_error + self.sin_revisar + self.sin_dato + self.en_modo_diseno > 0
    }

    /// `None` si todos los elementos traen su resultado sin error.
    pub(super) fn si_dice_algo(self) -> Option<Self> {
        self.dice_algo().then_some(self)
    }
}

/// Envolvente de las columnas de un nivel y una sección.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Columnas {
    pub n: usize,
    /// Relación demanda/capacidad y la combinación que la da.
    pub pmm: f64,
    pub combo: String,
    /// m²
    #[serde(rename = "As")]
    pub area_acero: f64,
    #[serde(rename = "AsMin")]
    pub acero_minimo: f64,
    /// Columnas con algún mensaje.
    pub warn: usize,
    /// Columnas en que ETABS no da el dato, por su clave (`PMMRatio`, `As`).
    #[serde(skip_serializing_if = "Mapa::is_empty")]
    pub sin_valor: Mapa<usize>,
}

/// Envolvente de las vigas de un nivel y una sección.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Vigas {
    pub n: usize,
    /// m²
    #[serde(rename = "AsTop")]
    pub superior: f64,
    #[serde(rename = "AsBot")]
    pub inferior: f64,
    /// Estribos (m²/m).
    #[serde(rename = "Av")]
    pub cortante: f64,
    /// Vigas con algún mensaje.
    pub err: usize,
    /// Vigas en que ETABS no da el dato, por su clave (`AsTop`, `AsBot`, `VRebar`).
    #[serde(skip_serializing_if = "Mapa::is_empty")]
    pub sin_valor: Mapa<usize>,
}

/// Envolvente de los nudos de un nivel: relación viga/columna (`bc`) y cortante (`js`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nudos {
    pub n: usize,
    pub bc: f64,
    pub js: f64,
    pub bc_gt1: usize,
    pub js_gt1: usize,
    /// Nudos en que ETABS no da la relación ni dice que exceda.
    pub sin_bc: usize,
    /// Nudos que exceden el límite sin que ETABS dé el valor.
    pub bc_sin_valor: usize,
    pub err: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Muros {
    #[serde(default)]
    pub pilas_definidas: Vec<String>,
    /// Áreas con sección de muro y sin pila asignada: ETABS no las diseña.
    #[serde(default)]
    pub sin_pila: usize,
    #[serde(flatten)]
    pub diseno: DisenoMuros,
}

/// En el JSON se distinguen por la clave `estado`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "estado")]
pub enum DisenoMuros {
    #[serde(rename = "sin diseño")]
    SinDiseno {
        #[serde(default)]
        motivo: String,
    },
    #[serde(rename = "diseñado")]
    Disenado(Box<MurosDisenados>),
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct MurosDisenados {
    pub codigo: String,
    pub avisos: Vec<String>,
    /// Por su clave en la API: `Ductility`, `SDC`, `R`…
    pub preferencias: Mapa<String>,
    /// Combinaciones de resistencia.
    pub combinaciones: Vec<String>,
    pub pilas: Mapa<Pila>,
    /// Pilas asignadas que no salen en el resumen de diseño.
    pub sin_diseno: Vec<String>,
    /// Pilas definidas que ningún muro usa.
    pub sin_asignar: Vec<String>,
}

/// Envolvente de las estaciones de una pila.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Pila {
    pub secciones: Vec<String>,
    pub tipos: Vec<String>,
    pub niveles: usize,
    pub estaciones: usize,
    pub tramos: usize,
    /// m
    #[serde(rename = "L")]
    pub largo: f64,
    pub t: f64,
    /// Relación D/C, con sección de Section Designer.
    pub dc: Option<f64>,
    pub dc_nivel: String,
    /// Cuantías requerida y colocada (%), con refuerzo uniforme.
    pub rho_req: Option<f64>,
    pub rho_act: Option<f64>,
    pub rho_nivel: String,
    /// Estaciones en que la cuantía colocada es menor que la requerida.
    #[serde(skip_serializing_if = "es_cero")]
    pub rho_insuficiente: usize,
    /// Refuerzo de cortante (m²/m).
    pub av: f64,
    /// Estaciones en que el cortante excede el máximo.
    pub cortante: usize,
    /// Estaciones que piden elemento de borde.
    pub zona_borde: usize,
    pub mensajes: Mapa<usize>,
    /// Estaciones en que ETABS no da el refuerzo de cortante.
    #[serde(skip_serializing_if = "es_cero")]
    pub sin_av: usize,
}

fn es_cero(n: &usize) -> bool {
    *n == 0
}
