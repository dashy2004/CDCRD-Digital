//! La respuesta espectral modo a modo, rehecha con las tablas del libro.
//!
//! De «Response Spectrum Modal Info» sale la amplitud de cada modo; de «Joint Displacements»,
//! la forma de cada modo en cada nudo. El producto es lo que cada modo mueve el nudo, con su
//! signo, y la combinación (CQC o SRSS) da la respuesta.
//!
//! Dos cosas no se dan por hechas:
//!
//! - **La unidad de las formas modales.** En los libros de ETABS, las formas y las reacciones
//!   modales pueden venir divididas entre una potencia de diez respecto de las amplitudes. Se
//!   mide: el cortante en la base combinado de las reacciones modales tiene que ser el del caso
//!   espectral. El cociente es la escala; si no es una potencia de diez, no se sigue.
//! - **El espectro con que corrió el caso.** Las amplitudes se llevan al espectro de diseño de
//!   este cálculo, Sa(T)·g·Ie/R, con la aceleración que la tabla da para cada modo.

use serde::Serialize;

use super::cqc::Correlacion;
use super::escala::Escala;
use super::parametros::{Diseno, Sitio};
use super::pasos::{n, Registro};
use super::peso::{normal, GRAVEDAD, KN_POR_TONF};
use super::Direccion;
use crate::bloques::{en_mapa, Papel, Papeles};
use crate::etabs::{Etabs, Sismica};

/// Diferencia con que el cortante combinado de las reacciones modales reproduce el del caso.
const TOLERANCIA_DE_LA_ESCALA: f64 = 0.02;
/// Diferencia entre el espectro del modelo y el de diseño desde la que se avisa.
const MISMO_ESPECTRO: f64 = 0.01;
const TABLA_DE_CASOS: &str = "tabla «Load Case Definitions - Response Spectrum» de ETABS";
const TABLA_DE_MODOS: &str = "tabla «Response Spectrum Modal Info» de ETABS";
const TABLA_DE_NUDOS: &str = "tabla «Joint Displacements» de ETABS, con el caso modal";

/// Cómo se rehízo un caso espectral y cuánto se parece al del libro.
#[derive(Debug, Clone, Serialize)]
pub struct Espectral {
    pub caso: String,
    pub caso_modal: String,
    /// «CQC» o «SRSS», como corrió el caso.
    pub combinacion: String,
    pub modos: usize,
    /// Fracción de la dimensión del diafragma con que ETABS suma una torsión estática al caso.
    pub excentricidad_del_caso: f64,
    /// Por lo que se multiplican las formas y las reacciones modales del libro: una potencia de
    /// diez, medida con el cortante en la base.
    pub escala_de_los_modos: f64,
    /// Cortante en la base combinado de las reacciones modales, con esa escala, en kN.
    pub cortante_combinado_kn: f64,
    pub cortante_del_caso_kn: f64,
    /// Uno entre otro, menos uno.
    pub diferencia_del_cortante: f64,
    /// Menor y mayor cociente, entre los modos, de la aceleración con que corrió el modelo y la
    /// del espectro de diseño por g·Ie/R.
    pub espectro_del_modelo_sobre_el_de_diseno: [f64; 2],
    pub notas: Vec<String>,
    /// Amplitud de cada modo, en m, ya con la escala: como corrió el modelo y para el diseño.
    #[serde(skip)]
    pub(super) del_modelo: Vec<f64>,
    #[serde(skip)]
    pub(super) de_diseno: Vec<f64>,
    #[serde(skip)]
    pub(super) correlacion: Correlacion,
}

impl Espectral {
    /// Respuesta combinada de una magnitud que en cada modo vale `forma[k]` por unidad de
    /// amplitud, con las amplitudes de diseño o con las del modelo.
    pub(super) fn combinar(&self, forma: impl Fn(usize) -> f64, de_diseno: bool) -> f64 {
        let amplitudes = if de_diseno {
            &self.de_diseno
        } else {
            &self.del_modelo
        };
        let respuestas: Vec<f64> = amplitudes
            .iter()
            .enumerate()
            .map(|(k, a)| forma(k) * a)
            .collect();
        self.correlacion.combinar(&respuestas)
    }
}

pub(super) fn espectral(
    e: &Etabs,
    g: &Sismica,
    papeles: &Papeles,
    d: Direccion,
    (sitio, diseno): (&Sitio, &Diseno),
    escala: &Escala,
    r: &mut Registro,
) -> Option<Espectral> {
    let dato = format!("respuesta espectral modo a modo en {}", d.letra());
    let caso = escala.caso.as_str();
    let Some(definicion) = g.espectrales.iter().find(|c| c.nombre == caso) else {
        return r.falta(
            &dato,
            format!("el libro no dice cómo corrió el caso «{caso}»"),
            TABLA_DE_CASOS,
        );
    };
    // Los modos son los del caso modal declarado: si el espectral corrió con otro, no se usan.
    if let Some(declarado) = papeles.de(Papel::Modal).first() {
        if normal(declarado) != normal(&definicion.caso_modal) {
            return r.falta(
                &dato,
                format!(
                    "el caso «{caso}» corrió con el caso modal «{}» y el proyecto declara «{}» \
                     como modal: los períodos y la masa salen de uno y los desplazamientos \
                     saldrían del otro",
                    definicion.caso_modal, declarado
                ),
                "«casos.modal» en el proyecto con el caso modal con que corrieron los espectrales",
            );
        }
    }
    let carga = ["U1", "U2"][d.indice()];
    if definicion.cargas != [carga] || definicion.angulo != 0.0 {
        return r.falta(
            &dato,
            format!(
                "el caso «{caso}» carga {} con un ángulo de {}°: para la dirección {} se espera \
                 solo {carga}, sin ángulo",
                definicion.cargas.join(" y "),
                n(definicion.angulo),
                d.letra()
            ),
            "un caso espectral por dirección, con una sola carga",
        );
    }
    let mut modos: Vec<_> = g.modos.iter().filter(|m| m.caso == caso).collect();
    modos.sort_by_key(|m| m.modo);
    let seguidos = modos
        .iter()
        .enumerate()
        .all(|(k, m)| m.modo == k as i64 + 1);
    if modos.is_empty() || !seguidos {
        return r.falta(
            &dato,
            format!("el libro no trae la amplitud de cada modo del caso «{caso}», del 1 al último"),
            TABLA_DE_MODOS,
        );
    }
    let formas = g.movimientos.modales.get(&definicion.caso_modal);
    let con_todos = formas.is_some_and(|f| f.values().all(|u| u.len() == modos.len()));
    if !con_todos {
        return r.falta(
            &dato,
            format!(
                "faltan los desplazamientos de los nudos en los {} modos del caso modal «{}»",
                modos.len(),
                definicion.caso_modal
            ),
            TABLA_DE_NUDOS,
        );
    }
    let reacciones = en_mapa(&e.base, &definicion.caso_modal).map_or(&[][..], Vec::as_slice);
    if reacciones.len() != modos.len() {
        return r.falta(
            &dato,
            format!(
                "«Base Reactions» trae {} filas del caso modal «{}» y el caso «{caso}» combina {} \
                 modos: sin la reacción de cada modo no se puede medir la unidad de las formas",
                reacciones.len(),
                definicion.caso_modal,
                modos.len()
            ),
            "tabla «Base Reactions» de ETABS, con todos los modos del caso modal",
        );
    }
    let periodos: Vec<f64> = modos.iter().map(|m| m.periodo).collect();
    let amortiguamientos: Vec<f64> = modos.iter().map(|m| m.amortiguamiento).collect();
    let correlacion = match definicion.combinacion.to_uppercase().as_str() {
        "CQC" if periodos.iter().all(|t| *t > 0.0) => {
            Correlacion::cqc(&periodos, &amortiguamientos)
        }
        "SRSS" => Correlacion::srss(modos.len()),
        otra => {
            return r.falta(
                &dato,
                format!("el caso «{caso}» combina los modos con «{otra}»: aquí solo CQC y SRSS"),
                "un caso espectral con combinación modal CQC o SRSS",
            )
        }
    };
    let amplitudes: Vec<f64> = modos.iter().map(|m| m.amplitud[d.indice()]).collect();
    let de_la_base: Vec<f64> = reacciones
        .iter()
        .zip(&amplitudes)
        .map(|(x, a)| [x.fx, x.fy][d.indice()] * KN_POR_TONF * a)
        .collect();
    let sin_escala = correlacion.combinar(&de_la_base);
    let del_caso = escala.vu_kn / papeles.factor(caso);
    let medida = del_caso / sin_escala;
    let potencia = 10_f64.powf(medida.log10().round());
    if !medida.is_finite() || (medida / potencia - 1.0).abs() > TOLERANCIA_DE_LA_ESCALA {
        return r.falta(
            &dato,
            format!(
                "el cortante combinado de las reacciones modales por sus amplitudes da {sin_escala:e} \
                 y el del caso «{caso}» es {} kN: el cociente, {medida:e}, no es una potencia de \
                 diez, así que no es un cambio de unidad y las formas modales no se pueden escalar",
                n(del_caso)
            ),
            "las tablas «Base Reactions», «Response Spectrum Modal Info» y «Joint Displacements» \
             de la misma corrida",
        );
    }
    // Aceleración de diseño de cada modo, en m/s², y la del modelo sobre ella.
    let factor = GRAVEDAD * diseno.ie / diseno.r;
    let de_diseno = |t: f64| sitio.parametros.sa(t) * factor;
    let mut cocientes = [f64::INFINITY, f64::NEG_INFINITY];
    let mut a_diseno = Vec::with_capacity(modos.len());
    for m in &modos {
        let (del_modelo, amplitud) = (m.aceleracion[d.indice()], m.amplitud[d.indice()]);
        if del_modelo <= 0.0 {
            if amplitud != 0.0 {
                return r.falta(
                    &dato,
                    format!(
                        "el modo {} del caso «{caso}» tiene amplitud y no aceleración",
                        m.modo
                    ),
                    TABLA_DE_MODOS,
                );
            }
            a_diseno.push(0.0);
            continue;
        }
        let cociente = del_modelo / de_diseno(m.periodo);
        cocientes = [cocientes[0].min(cociente), cocientes[1].max(cociente)];
        a_diseno.push(amplitud * potencia / cociente);
    }
    let mut notas = vec![format!(
        "Las formas y las reacciones modales del libro se multiplican por {}: con esa escala, el \
         cortante en la base combinado de los modos da {} kN y el caso «{caso}» da {} kN ({} %).",
        n(potencia),
        n(sin_escala * potencia),
        n(del_caso),
        n(100.0 * (medida / potencia - 1.0))
    )];
    if (cocientes[0] - 1.0).abs() > MISMO_ESPECTRO || (cocientes[1] - 1.0).abs() > MISMO_ESPECTRO {
        let nota = format!(
            "El caso «{caso}» corrió con una aceleración entre {} y {} veces la del espectro de \
             diseño por g·Ie/R. Las derivas se calculan con el espectro de diseño: la amplitud de \
             cada modo se divide entre su cociente.",
            n(cocientes[0]),
            n(cocientes[1])
        );
        r.avisar(nota.clone());
        notas.push(nota);
    }
    if definicion.excentricidad != 0.0 {
        notas.push(format!(
            "El caso «{caso}» lleva en ETABS una excentricidad de {} de la dimensión del \
             diafragma: sus desplazamientos ya suman una torsión estática. Aquí la respuesta se \
             rehace modo a modo sin ella, y la torsión accidental se añade una sola vez.",
            n(definicion.excentricidad)
        ));
    }
    Some(Espectral {
        caso: caso.to_owned(),
        caso_modal: definicion.caso_modal.clone(),
        combinacion: definicion.combinacion.to_uppercase(),
        modos: modos.len(),
        excentricidad_del_caso: definicion.excentricidad,
        escala_de_los_modos: potencia,
        cortante_combinado_kn: sin_escala * potencia,
        cortante_del_caso_kn: del_caso,
        diferencia_del_cortante: medida / potencia - 1.0,
        espectro_del_modelo_sobre_el_de_diseno: cocientes,
        notas,
        del_modelo: amplitudes.iter().map(|a| a * potencia).collect(),
        de_diseno: a_diseno,
        correlacion,
    })
}
