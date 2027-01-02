//! Las irregularidades de 2.10.4, Tablas 12 y 14: qué es cada resultado y cómo se cuenta.
//!
//! Cada una queda en **hay**, **no hay** o **no se pudo comprobar**, con lo que se midió, el
//! límite, el nivel, las tablas de ETABS de las que salió y el numeral. «No se pudo comprobar»
//! no es «no hay»: dice qué dato falta y deja el cálculo INCOMPLETO. Lo que solo puede afirmar
//! una persona se declara en el proyecto, con su motivo.

use serde::Serialize;

use super::diafragma::Diafragma;
use super::entrada_irregular::IrregularidadDeclarada;
use super::huella::{Aberturas, Entrante};
use super::muros::Discontinuidad;
use super::pasos::{Cita, Registro};
use super::rigidez::RigidezDePiso;

pub const HAY: &str = "hay";
pub const NO_HAY: &str = "no hay";
pub const SIN_COMPROBAR: &str = "no se pudo comprobar";
/// Cercanía a un límite, en tanto por uno, con que se avisa de que el resultado cambia de lado.
pub(super) const CERCA_DEL_LIMITE: f64 = 0.02;

/// Una medida contra su límite.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Medida {
    pub nivel: String,
    /// «X», «Y» o vacío si no depende de la dirección.
    pub direccion: &'static str,
    pub que: String,
    pub medido: f64,
    pub limite: f64,
    pub unidad: &'static str,
    /// Si la medida pasa el límite en el sentido que hace la irregularidad.
    pub pasa: bool,
    /// Medido entre límite, puesto de modo que más de 1 es irregular.
    #[serde(skip)]
    pub(super) razon: f64,
}

/// Una medida que es irregular por pasar de su límite.
pub(super) fn mayor_que(
    (nivel, direccion): (&str, &'static str),
    que: String,
    medido: f64,
    limite: f64,
    unidad: &'static str,
) -> Medida {
    Medida {
        nivel: nivel.to_owned(),
        direccion,
        que,
        medido: medido + 0.0,
        limite,
        unidad,
        pasa: medido > limite,
        razon: medido / limite,
    }
}

/// Una medida que es irregular por quedar por debajo de su límite.
pub(super) fn menor_que(
    (nivel, direccion): (&str, &'static str),
    que: String,
    medido: f64,
    limite: f64,
) -> Medida {
    Medida {
        nivel: nivel.to_owned(),
        direccion,
        que,
        medido: medido + 0.0,
        limite,
        unidad: "",
        pasa: medido < limite,
        razon: limite / medido,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Irregularidad {
    /// «H-1» a «H-5», «V-1» a «V-6» o «masa».
    pub id: &'static str,
    pub nombre: &'static str,
    /// «hay», «no hay» o «no se pudo comprobar».
    pub estado: &'static str,
    /// Si la tabla la aplica en la categoría de diseño sísmico del proyecto.
    pub aplica: bool,
    pub categorias_en_que_aplica: &'static str,
    /// Empieza por lo que pasa.
    pub detalle: String,
    /// De la medida que rige: la más cercana a su límite o la que más lo pasa.
    pub medido: Option<f64>,
    pub limite: Option<f64>,
    pub nivel: Option<String>,
    pub direccion: Option<&'static str>,
    pub medidas: Vec<Medida>,
    pub tablas_de_etabs: String,
    /// Qué falta para comprobarla, si no se pudo.
    pub falta: Option<String>,
    /// El motivo de lo declarado en el proyecto, si entró en el resultado.
    pub declarado: Option<String>,
    /// Si lo que falta solo lo dan las tablas: declararla no la cierra.
    #[serde(skip)]
    pub(super) solo_con_tablas: bool,
    pub cita: Cita,
}

/// Lo fijo de una irregularidad: su fila de la tabla.
#[derive(Debug, Clone, Copy)]
pub(super) struct Fila {
    pub id: &'static str,
    pub nombre: &'static str,
    pub categorias: &'static str,
    pub cita: Cita,
}

impl Fila {
    pub(super) fn aplica(&self, categoria: Option<&str>) -> bool {
        // Sin categoría conocida se revisa como si aplicara: la falta ya está anotada.
        categoria.is_none_or(|c| match self.categorias {
            "C a F" => matches!(c, "C" | "D" | "E" | "F"),
            "D a F" => matches!(c, "D" | "E" | "F"),
            _ => false,
        })
    }

    /// El resultado de lo medido: hay si alguna medida pasa su límite.
    pub(super) fn medida(
        &self,
        categoria: Option<&str>,
        medidas: Vec<Medida>,
        tablas: &str,
    ) -> Irregularidad {
        let rige = medidas.iter().max_by(|a, b| a.razon.total_cmp(&b.razon));
        let estado = if medidas.iter().any(|m| m.pasa) {
            HAY
        } else {
            NO_HAY
        };
        Irregularidad {
            id: self.id,
            nombre: self.nombre,
            estado,
            aplica: self.aplica(categoria),
            categorias_en_que_aplica: self.categorias,
            detalle: String::new(),
            medido: rige.map(|m| m.medido),
            limite: rige.map(|m| m.limite),
            nivel: rige.map(|m| m.nivel.clone()).filter(|n| !n.is_empty()),
            direccion: rige.map(|m| m.direccion).filter(|d| !d.is_empty()),
            medidas,
            tablas_de_etabs: tablas.to_owned(),
            falta: None,
            declarado: None,
            solo_con_tablas: false,
            cita: self.cita,
        }
    }

    /// Lo que no se pudo comprobar, con lo que falta.
    pub(super) fn sin_comprobar(
        &self,
        categoria: Option<&str>,
        falta: impl Into<String>,
        tablas: &str,
    ) -> Irregularidad {
        let mut resultado = self.medida(categoria, Vec::new(), tablas);
        resultado.estado = SIN_COMPROBAR;
        resultado.falta = Some(falta.into());
        resultado
    }
}

impl Irregularidad {
    /// La medida que rige, para escribirla.
    pub(super) fn la_que_rige(&self) -> Option<&Medida> {
        self.medidas
            .iter()
            .max_by(|a, b| a.razon.total_cmp(&b.razon))
    }

    /// Avisa, con cuatro cifras, de las medidas que quedan a menos del 2 % de su límite.
    pub(super) fn avisar_de_lo_cercano(&self, r: &mut Registro) {
        for m in &self.medidas {
            if (m.razon - 1.0).abs() <= CERCA_DEL_LIMITE {
                let donde = [m.nivel.as_str(), m.direccion].join(" ");
                r.avisar(format!(
                    "{} ({}), {}: {} = {:.4} y el límite es {:.4}. Está a un {:.2} % y el resultado \
                     cambia de lado con una diferencia muy pequeña; no se lea como un sí o un no \
                     a secas.",
                    self.id,
                    self.nombre,
                    donde.trim(),
                    m.que,
                    m.medido,
                    m.limite,
                    100.0 * (m.medido / m.limite - 1.0)
                ));
            }
        }
    }

    /// Junta lo medido con lo declarado en el proyecto. Lo declarado decide lo que no se pudo
    /// medir. Si contradice a lo medido, manda lo más desfavorable: un «no hay» declarado
    /// contra un «hay» medido deja el cálculo INCOMPLETO.
    pub(super) fn con_lo_declarado(
        mut self,
        declarada: Option<&IrregularidadDeclarada>,
        r: &mut Registro,
    ) -> Self {
        let Some(d) = declarada else {
            return self;
        };
        let motivo = d.motivo.trim().to_owned();
        match (self.estado, d.hay) {
            (SIN_COMPROBAR, hay) => {
                self.estado = if hay { HAY } else { NO_HAY };
                self.falta = None;
                self.detalle = format!(
                    "{} {}, según lo declarado en el proyecto: {motivo}. No se midió.",
                    if hay { "HAY" } else { "NO HAY" },
                    self.nombre
                );
            }
            (NO_HAY, true) => self.estado = HAY,
            (HAY, false) => {
                let _: Option<()> = r.falta(
                    &format!("{}, {}", self.id, self.nombre),
                    format!(
                        "el proyecto declara que no la hay ({motivo}) y lo medido dice que sí: {}",
                        self.detalle
                    ),
                    "revisar la declaración de «irregularidades» o el modelo",
                );
            }
            _ => {}
        }
        self.declarado = Some(motivo);
        self
    }
}

/// Cuántas hay, cuántas no y cuántas quedaron sin comprobar, por su clave.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
pub struct Recuento {
    pub hay: Vec<&'static str>,
    pub no_hay: Vec<&'static str>,
    pub sin_comprobar: Vec<&'static str>,
    /// Las que la tabla no aplica en la categoría del proyecto.
    pub no_aplican: Vec<&'static str>,
}

/// Algo que el Código exige o prohíbe a este edificio por sus irregularidades.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Exigencia {
    /// Las irregularidades de las que sale.
    pub por: Vec<&'static str>,
    pub que: String,
    pub cita: Cita,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct Irregularidades {
    /// El diafragma de cada nivel con losa, en X y en Y. Los de los niveles sin losa están en
    /// `giro_y_derivas.diafragmas`.
    pub diafragmas: Vec<Diafragma>,
    /// H-1 a H-5, Tabla 12.
    pub en_planta: Vec<Irregularidad>,
    /// V-1 a V-6, Tabla 14, y la de masa, que el CDCRD no trae.
    pub verticales: Vec<Irregularidad>,
    pub recuento: Recuento,
    /// Lo que el Código exige por lo hallado, según la categoría de diseño sísmico.
    pub exigencias: Vec<Exigencia>,
    /// Lecturas del Código que admiten otra interpretación, con su efecto.
    pub lecturas: Vec<String>,
    /// Lo medido, para la memoria.
    pub entrantes: Vec<(String, Entrante)>,
    pub aberturas: Vec<(String, Aberturas)>,
    pub muros_discontinuos: Vec<Discontinuidad>,
    pub rigideces: Vec<RigidezDePiso>,
}

impl Irregularidades {
    pub(super) fn todas(&self) -> impl Iterator<Item = &Irregularidad> {
        self.en_planta.iter().chain(&self.verticales)
    }

    pub(super) fn de(&self, id: &str) -> Option<&Irregularidad> {
        self.todas().find(|i| i.id == id)
    }

    /// Si la hay y la tabla la aplica en la categoría del proyecto.
    pub(super) fn cuenta(&self, id: &str) -> bool {
        self.de(id).is_some_and(|i| i.estado == HAY && i.aplica)
    }

    /// Cuenta cada resultado y anota como falta lo que no se pudo comprobar.
    pub(super) fn contar(&mut self, r: &mut Registro) {
        let mut recuento = Recuento::default();
        for i in self.todas().filter(|i| i.id != "masa") {
            let lista = match (i.aplica, i.estado) {
                (false, _) => &mut recuento.no_aplican,
                (true, HAY) => &mut recuento.hay,
                (true, NO_HAY) => &mut recuento.no_hay,
                _ => &mut recuento.sin_comprobar,
            };
            lista.push(i.id);
            if i.aplica && i.estado == SIN_COMPROBAR {
                let _: Option<()> = r.falta(
                    &format!("{}, {}", i.id, i.nombre),
                    i.falta.clone().unwrap_or_default(),
                    &if i.solo_con_tablas {
                        i.tablas_de_etabs.clone()
                    } else {
                        format!(
                            "{}; o «irregularidades.{}» en el proyecto, con «hay» y su «motivo»",
                            i.tablas_de_etabs, i.id
                        )
                    },
                );
            }
        }
        self.recuento = recuento;
    }
}
