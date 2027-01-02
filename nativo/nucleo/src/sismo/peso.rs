//! Peso sísmico efectivo (2.10.10.7) y cómo se reparte por niveles.
//!
//! W sale de las reacciones verticales de los casos declarados como carga muerta. El peso de
//! cada nivel sale de la masa que el modelo da a cada piso, por la gravedad. Las dos cuentas
//! deben coincidir: una diferencia pequeña se avisa y una grande deja el resultado INCOMPLETO,
//! porque el cortante estático sale de W y el espectral de la masa del modelo.

use serde::Serialize;

use super::entrada::Proyecto;
use super::entrada_comprobar::TOPE_DE_PESO_KN;
use super::niveles::{niveles, peso_en_la_base, Masas};
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::techo::CotaDelTecho;
use super::{Direccion, DIRECCIONES};
use crate::bloques::{en_mapa, Papel, Papeles};
use crate::etabs::Etabs;
use crate::{ErrorNucleo, Resultado};

/// Gravedad normal, en m/s². Es también los kN que hay en una tonelada-fuerza.
pub(super) const GRAVEDAD: f64 = 9.806_65;
pub(super) const KN_POR_TONF: f64 = GRAVEDAD;
/// Diferencia, en tanto por uno, desde la que dos cuentas del mismo peso se avisan. Es la
/// tolerancia con que se aceptan las fuerzas de este cálculo: medio por ciento.
pub(super) const TOLERANCIA: f64 = 0.005;
/// Diferencia entre W y la masa del modelo por la gravedad desde la que el resultado queda
/// INCOMPLETO. El redondeo de las tablas y la masa de los nudos apoyados no llegan al 2 %; por
/// encima falta o sobra un patrón de carga entero (un acabado o una fachada pesan más que eso),
/// y el factor de escala, que divide un cortante que sale de W entre otro que sale de la masa,
/// hereda la diferencia completa.
pub(super) const DESACUERDO_DE_PESO: f64 = 0.02;

const PESO_SISMICO: Cita = cita("2.10.10.7", "", 94);
const TABLA_DE_REACCIONES: &str = "tabla «Base Reactions» de ETABS";
pub(super) const TABLA_DE_MASAS: &str = "tabla «Mass Summary by Story» de ETABS";
pub(super) const TABLA_DE_PISOS: &str = "tabla «Story Definitions» de ETABS";

/// Un nombre de piso o de caso sin mayúsculas ni espacios sobrantes, para compararlo.
pub(super) fn normal(nombre: &str) -> String {
    nombre
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .to_lowercase()
}

/// De masa en tonf·s²/m a peso en kN.
pub(super) fn a_peso(masa: f64) -> f64 {
    masa * GRAVEDAD * KN_POR_TONF
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CasoDePeso {
    pub caso: String,
    /// Fracción del caso que entra en W; 1 si el proyecto no declara otra.
    pub factor: f64,
    pub reaccion_vertical_kn: f64,
}

/// Un nivel que recibe fuerza sísmica.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Nivel {
    pub nombre: String,
    /// Pisos del modelo cuya masa se suma aquí.
    pub pisos: Vec<String>,
    /// Altura sobre la base sísmica, en m.
    pub altura_m: f64,
    pub origen_de_la_altura: String,
    /// Peso en X y en Y, en kN: masa del piso por la gravedad.
    pub peso_kn: [f64; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct Peso {
    pub casos: Vec<CasoDePeso>,
    /// Peso sísmico efectivo W, en kN. `None` si falta la reacción de algún caso.
    pub w_kn: Option<f64>,
    /// De arriba abajo. Vacío si el libro no trae las masas por piso.
    pub niveles: Vec<Nivel>,
    /// Pisos del modelo sin masa: no son nivel y no reciben fuerza.
    pub pisos_sin_masa: Vec<String>,
    /// Peso que el modelo concentra en el nivel de la base, en kN: no recibe fuerza.
    pub peso_en_la_base_kn: Option<f64>,
    pub origen_del_peso_en_la_base: String,
    /// Suma de las masas de todos los pisos y de la base por la gravedad, en X y en Y (kN).
    pub suma_de_masas_kn: Option<[f64; 2]>,
    /// A qué altura están los nudos del nivel más alto, si el libro deja saberlo.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cota_del_nivel_mas_alto: Option<CotaDelTecho>,
    pub pasos: Vec<Paso>,
}

impl Peso {
    /// Peso de los niveles que reciben fuerza, en esa dirección.
    pub(super) fn de_los_niveles(&self, d: Direccion) -> f64 {
        self.niveles
            .iter()
            .map(|nivel| nivel.peso_kn[d.indice()])
            .sum()
    }
}

pub(super) fn peso(
    p: &Proyecto,
    e: &Etabs,
    papeles: &Papeles,
    r: &mut Registro,
) -> Resultado<Peso> {
    let casos = casos_de_peso(p, e, papeles, r)?;
    let w_kn = casos
        .as_ref()
        .map(|c| c.iter().map(|x| x.reaccion_vertical_kn).sum::<f64>());
    let w_kn = w_kn.and_then(|w| {
        if w > 0.0 {
            return Some(w);
        }
        r.falta(
            "peso sísmico W",
            "las reacciones verticales de los casos de carga muerta no suman un peso mayor que cero",
            TABLA_DE_REACCIONES,
        )
    });
    let masas = Masas::leer(p, e, r)?;
    let niveles = match &masas {
        Some(m) => niveles(p, e, m, r)?,
        None => (Vec::new(), Vec::new()),
    };
    let (base, origen_base) = peso_en_la_base(p, masas.as_ref(), r);
    if let (Some(base), Some(w)) = (base, w_kn) {
        if base > w {
            return Err(ErrorNucleo::Entrada(format!(
                "el peso en el nivel de la base, {} kN, es mayor que el peso sísmico W, {} kN: \
                 uno de los dos está mal",
                n(base),
                n(w)
            )));
        }
    }
    let suma = masas.as_ref().map(Masas::suma_kn);
    // Si el libro no trae la fila de la base, el peso adoptado para ella cuenta en el contraste.
    let sin_fila = masas
        .as_ref()
        .is_some_and(|m| m.filas_de_la_base.is_empty());
    let de_la_base = base.filter(|_| sin_fila).unwrap_or(0.0);
    contrastar(e, papeles, w_kn, suma.map(|s| s.map(|x| x + de_la_base)), r);
    let casos = casos.unwrap_or_default();
    Ok(Peso {
        pasos: pasos(&casos, w_kn),
        casos,
        w_kn,
        niveles: niveles.0,
        pisos_sin_masa: niveles.1,
        peso_en_la_base_kn: base,
        origen_del_peso_en_la_base: origen_base,
        suma_de_masas_kn: suma,
        cota_del_nivel_mas_alto: None,
    })
}

/// `Ok(None)` si a algún caso le falta su reacción o la trae de signo contrario.
fn casos_de_peso(
    p: &Proyecto,
    e: &Etabs,
    papeles: &Papeles,
    r: &mut Registro,
) -> Resultado<Option<Vec<CasoDePeso>>> {
    let restan = p.muertas_que_restan.as_ref();
    let aceptado = |caso: &str| {
        restan.is_some_and(|x| {
            x.nombres
                .iter()
                .any(|nombre| normal(nombre) == normal(caso))
        })
    };
    let mut casos = Vec::new();
    let mut completo = true;
    for caso in papeles.de(Papel::Muerta) {
        let reacciones = en_mapa(&e.base, caso).map_or(&[][..], Vec::as_slice);
        let [reaccion] = reacciones else {
            completo = false;
            let _: Option<()> = r.falta(
                "peso sísmico W",
                format!(
                    "el caso «{caso}» tiene {} reacciones en la base y debe tener una sola",
                    reacciones.len()
                ),
                TABLA_DE_REACCIONES,
            );
            continue;
        };
        let factor = papeles.factor(caso);
        let kn = factor * reaccion.fz * KN_POR_TONF;
        if !kn.is_finite() || kn.abs() > TOPE_DE_PESO_KN {
            return Err(ErrorNucleo::Entrada(format!(
                "la reacción vertical del caso «{caso}» es {kn} kN: no es un peso posible"
            )));
        }
        if kn < 0.0 && !aceptado(caso) {
            completo = false;
            let _: Option<()> = r.falta(
                "peso sísmico W",
                format!(
                    "la reacción vertical del caso «{caso}» es {} kN, de signo contrario al peso: \
                     restaría de W",
                    n(kn)
                ),
                "el caso correcto en «casos.muerta», o «muertas_que_restan» en el proyecto, con su \
                 motivo, si de verdad descarga",
            );
            continue;
        }
        if kn < 0.0 {
            r.avisar(format!(
                "El caso «{caso}» resta {} kN del peso sísmico, como declara «muertas_que_restan»: {}",
                n(-kn),
                restan.map_or("", |x| x.motivo.trim())
            ));
        }
        if kn == 0.0 {
            r.avisar(format!(
                "El caso «{caso}», declarado como carga muerta, no tiene reacción vertical: no \
                 aporta peso sísmico."
            ));
        }
        casos.push(CasoDePeso {
            caso: caso.clone(),
            factor,
            reaccion_vertical_kn: kn,
        });
    }
    Ok(completo.then_some(casos))
}

fn pasos(casos: &[CasoDePeso], w_kn: Option<f64>) -> Vec<Paso> {
    let Some(w) = w_kn else {
        return Vec::new();
    };
    let sumandos: Vec<String> = casos
        .iter()
        .map(|c| format!("{} ({})", n(c.reaccion_vertical_kn), c.caso))
        .collect();
    vec![paso(
        "Peso sísmico efectivo",
        "W = Σ reacción vertical de las cargas muertas",
        sumandos.join(" + "),
        w,
        "kN",
        PESO_SISMICO,
    )]
}

/// Compara W con la masa del modelo por la gravedad y con su fuente de masa. Una diferencia de
/// más del 0.5 % se avisa; de más del 2 %, deja el resultado INCOMPLETO.
fn contrastar(
    e: &Etabs,
    papeles: &Papeles,
    w_kn: Option<f64>,
    suma: Option<[f64; 2]>,
    r: &mut Registro,
) {
    if let (Some(w), Some(suma)) = (w_kn, suma) {
        for d in DIRECCIONES {
            let de_masas = suma[d.indice()];
            let diferencia = de_masas / w - 1.0;
            let dicho = format!(
                "el peso sísmico de los casos declarados, {} kN, y la masa del modelo en {} por la \
                 gravedad, {} kN, difieren un {} %",
                n(w),
                d.letra(),
                n(de_masas),
                n(100.0 * diferencia)
            );
            if diferencia.abs() > DESACUERDO_DE_PESO {
                let _: Option<()> = r.falta(
                    "peso sísmico W",
                    format!(
                        "{dicho}, más del {} %: falta o sobra un patrón de carga entre las \
                         muertas declaradas (el peso propio, lo primero), o la fuente de masa del \
                         modelo no es la del peso sísmico. Con W menor que la masa, el factor de \
                         escala sale 1.000 y parece que todo está bien",
                        n(100.0 * DESACUERDO_DE_PESO)
                    ),
                    "«casos.muerta» con todos los patrones de la fuente de masa de ETABS, peso \
                     propio incluido",
                );
            } else if diferencia.abs() > TOLERANCIA {
                r.avisar(format!(
                    "Revise la fuente de masa de ETABS: {dicho}. Hasta el {} % se toma por \
                     redondeo o por masa en nudos apoyados y el cálculo sigue.",
                    n(100.0 * DESACUERDO_DE_PESO)
                ));
            }
        }
    }
    let muertas = papeles.de(Papel::Muerta);
    for (patron, multiplicador) in &e.mass_source {
        let declarado = muertas.iter().find(|c| c.eq_ignore_ascii_case(patron));
        match declarado {
            None => r.avisar(format!(
                "La fuente de masa de ETABS incluye el patrón «{patron}», que el proyecto no \
                 declara entre las cargas muertas del peso sísmico."
            )),
            Some(caso) if (papeles.factor(caso) - multiplicador).abs() > 1e-9 => r.avisar(format!(
                "La fuente de masa de ETABS toma «{patron}» con factor {} y el proyecto lo \
                 declara con {}.",
                n(*multiplicador),
                n(papeles.factor(caso))
            )),
            Some(_) => {}
        }
    }
}
