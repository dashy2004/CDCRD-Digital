//! Período fundamental: el aproximado Ta (2.10.8.1.5), su límite superior Cu·Ta (2.10.8.1.4) y
//! el que se usa en cada dirección, que es el del modelo sin pasar de ese límite (2.10.8.2.1.6).

use serde::Serialize;

use super::entrada::Proyecto;
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::tablas::{self, Cu, EleccionDePeriodo, FilaDePeriodo};
use super::Direccion;
use crate::bloques::{modos_de, Papel, Papeles};
use crate::etabs::{Etabs, Modo};
use crate::{ErrorNucleo, Resultado};

const APROXIMADO: Cita = cita("2.10.8.1.5", "ecuación 25 y Tabla 16", 75);
const LIMITE: Cita = cita("2.10.8.1.4", "Tabla 15", 74);
const DEL_MODELO: Cita = cita("2.10.8.2.1.6", "", 80);
const TABLA_DE_MODOS: &str = "tabla «Modal Participating Mass Ratios» de ETABS";
/// Participación del modo dominante por debajo de la cual se avisa: no es un límite del Código.
const PARTICIPACION_CLARA: f64 = 0.5;
/// Parte de la mayor participación desde la que otro modo se le parece: el período fundamental
/// de la dirección no puede salir de un empate. Tampoco es un límite del Código.
const PARTICIPACION_PARECIDA: f64 = 0.9;
/// Período, en s, por encima del cual el dato no es posible en un edificio. Tope físico.
const TOPE_DE_PERIODO_S: f64 = 100.0;
/// Período, en s, por debajo del cual un modo con período no es creíble. Un cero es otra cosa:
/// el modo no tiene período y no se mira.
const PISO_DE_PERIODO_S: f64 = 1e-4;

/// Ta y su límite superior, iguales para las dos direcciones.
#[derive(Debug, Clone, Serialize)]
pub struct Periodo {
    /// Altura sísmica total, en m.
    pub hn_m: f64,
    pub fila_de_la_tabla_16: String,
    pub ct: f64,
    pub x: f64,
    pub ta_s: f64,
    pub cu: f64,
    pub origen_de_cu: String,
    pub cu_ta_s: f64,
    /// Lo que daría la tabla del Código en vez de lo declarado, si no es lo mismo.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub sin_lo_declarado: Vec<SinLoDeclarado>,
    pub pasos: Vec<Paso>,
}

/// El límite del período con el valor de la tabla en lugar del que el proyecto declara.
#[derive(Debug, Clone, Serialize)]
pub struct SinLoDeclarado {
    pub que: String,
    pub cu_ta_s: f64,
}

/// Un modo que mueve casi tanta masa como el que más en una dirección.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ModoParecido {
    pub modo: i64,
    pub participacion: f64,
    pub t_modelo_s: f64,
    pub t_usado_s: f64,
    /// Ordenada del espectro con que se calcularía el cortante, en g.
    pub sa_g: f64,
}

/// El período de una dirección: el del modo que más masa mueve en ella, y el que se usa.
#[derive(Debug, Clone, Serialize)]
pub struct PeriodoDeDireccion {
    pub caso_modal: String,
    pub modo: i64,
    /// Fracción de la masa que ese modo mueve en la dirección.
    pub participacion: f64,
    pub t_modelo_s: f64,
    pub t_usado_s: f64,
    /// Si rige el del modelo o el límite Cu·Ta.
    pub rige: &'static str,
    /// Los modos con participación parecida, el elegido incluido; vacío si hay uno solo.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub modos_parecidos: Vec<ModoParecido>,
    pub paso: Paso,
}

pub(super) fn periodo(
    p: &Proyecto,
    e: &Etabs,
    sistema: &str,
    sd1: f64,
    r: &mut Registro,
) -> Resultado<Option<Periodo>> {
    let hn = altura_sismica(p, e, r);
    let fila = fila_de_la_tabla_16(p, sistema, r)?;
    if let (Some(hn_m), Some(fila)) = (hn, &fila) {
        super::periodo_fila::revisar_la_fila_declarada(p, sistema, hn_m, fila, r)?;
    }
    let cu = coeficiente_cu(p, sd1, r)?;
    let (Some(hn_m), Some(fila), Some((cu, origen_de_cu))) = (hn, fila, cu) else {
        return Ok(None);
    };
    let ta_s = fila.ct * hn_m.powf(fila.x);
    let cu_ta_s = cu * ta_s;
    let sin_lo_declarado = sin_lo_declarado(p, sistema, sd1, hn_m, (cu, ta_s))?;
    let pasos = vec![
        paso(
            "Período fundamental aproximado",
            "Ta = Ct·hn^x",
            format!("{} × {}^{} ({})", n(fila.ct), n(hn_m), n(fila.x), fila.tipo),
            ta_s,
            "s",
            APROXIMADO,
        ),
        paso(
            "Límite superior del período",
            "T = Cu·Ta",
            format!("{} × {}; {origen_de_cu}", n(cu), n(ta_s)),
            cu_ta_s,
            "s",
            LIMITE,
        ),
    ];
    Ok(Some(Periodo {
        hn_m,
        fila_de_la_tabla_16: fila.tipo,
        ct: fila.ct,
        x: fila.x,
        ta_s,
        cu,
        origen_de_cu,
        cu_ta_s,
        sin_lo_declarado,
        pasos,
    }))
}

/// Cu·Ta con el Cu de la Tabla 15 o con la fila de la Tabla 16 del sistema, cuando el proyecto
/// declara otra cosa.
fn sin_lo_declarado(
    p: &Proyecto,
    sistema: &str,
    sd1: f64,
    hn_m: f64,
    (cu, ta_s): (f64, f64),
) -> Resultado<Vec<SinLoDeclarado>> {
    let mut otros = Vec::new();
    let de_tabla = match tablas::cu(sd1)? {
        Cu::DeFila(x) | Cu::Interpolado(x) => Some(x),
        Cu::NoConsta { .. } => None,
    };
    if let (Some(_), Some(tabla)) = (&p.cu, de_tabla) {
        if (tabla - cu).abs() > 1e-9 {
            otros.push(SinLoDeclarado {
                que: format!(
                    "Cu = {} de la Tabla 15 en vez del {} declarado",
                    n(tabla),
                    n(cu)
                ),
                cu_ta_s: tabla * ta_s,
            });
        }
    }
    if let Some(declarada) = p.tabla_16.as_deref() {
        let propia = match tablas::fila_de_periodo(sistema, None)? {
            EleccionDePeriodo::Deducida(fila) => Some(fila),
            _ => None,
        };
        if let Some(fila) = propia.filter(|f| f.clave != declarada.trim()) {
            otros.push(SinLoDeclarado {
                que: format!(
                    "la fila «{}» de la Tabla 16, que es la del sistema {sistema}, en vez de la \
                     «{}» declarada",
                    fila.tipo,
                    declarada.trim()
                ),
                cu_ta_s: cu * fila.ct * hn_m.powf(fila.x),
            });
        }
    }
    Ok(otros)
}

fn altura_sismica(p: &Proyecto, e: &Etabs, r: &mut Registro) -> Option<f64> {
    let del_libro: f64 = e.stories.iter().map(|(_, altura)| altura).sum();
    let medido = (del_libro > 0.0).then_some(del_libro);
    let origen = "tabla «Story Definitions» de ETABS: suma de «Height» de todos los pisos";
    let hn = r.adoptar("hn", "m", medido, origen, p.hn.as_ref());
    if hn.is_none() {
        return r.falta(
            "altura sísmica hn",
            "el libro no trae los pisos del modelo",
            "tabla «Story Definitions» de ETABS, o «hn» en el proyecto",
        );
    }
    if p.hn.is_none() {
        r.avisar(format!(
            "hn = {} m es la altura del piso más alto del modelo. Si el sistema resistente no \
             llega hasta ahí, o la base sísmica no es la del modelo, declare «hn» con su motivo.",
            n(del_libro)
        ));
    }
    hn
}

fn fila_de_la_tabla_16(
    p: &Proyecto,
    sistema: &str,
    r: &mut Registro,
) -> Resultado<Option<FilaDePeriodo>> {
    Ok(
        match tablas::fila_de_periodo(sistema, p.tabla_16.as_deref())? {
            EleccionDePeriodo::Declarada(fila) | EleccionDePeriodo::Deducida(fila) => Some(fila),
            EleccionDePeriodo::PideDeclarar(fila) => r.falta(
                "coeficientes Ct y x de la Tabla 16",
                format!(
                "el sistema {sistema} es de pórticos a momento, y la fila «{}» solo vale si se \
                 cumple la nota (a): que aporten toda la rigidez y la resistencia lateral y no \
                 tengan elementos rígidos adosados. Eso no sale del libro",
                fila.tipo
            ),
                &format!(
                    "«tabla_16» en el proyecto: «{}» si la nota (a) se cumple, u «otros» si no",
                    fila.clave
                ),
            ),
        },
    )
}

fn coeficiente_cu(p: &Proyecto, sd1: f64, r: &mut Registro) -> Resultado<Option<(f64, String)>> {
    let de_tabla = tablas::cu(sd1)?;
    let medido = match de_tabla {
        Cu::DeFila(cu) | Cu::Interpolado(cu) => Some(cu),
        Cu::NoConsta { .. } => None,
    };
    if let Some(a) = &p.cu {
        let origen = format!("Tabla 15 con SD1 = {} g", n(sd1));
        let _ = r.adoptar("Cu", "", medido, &origen, Some(a));
        return Ok(Some((a.valor, format!("Cu adoptado: {}", a.motivo.trim()))));
    }
    Ok(match de_tabla {
        Cu::DeFila(cu) => Some((cu, format!("Tabla 15, fila de SD1 = {} g", n(sd1)))),
        Cu::Interpolado(cu) => Some((
            cu,
            format!(
                "Tabla 15, interpolación lineal entre sus dos filas para SD1 = {} g",
                n(sd1)
            ),
        )),
        Cu::NoConsta { sd1_minimo } => r.falta(
            "coeficiente Cu",
            format!(
                "la Tabla 15 no da Cu para SD1 = {} g: empieza en {} g",
                n(sd1),
                n(sd1_minimo)
            ),
            "«cu» en el proyecto, con su motivo; el Código no lo da",
        ),
    })
}

/// Los modos del caso modal, con sus números comprobados: un período o una participación que
/// no pueden ser son errores.
fn modos_comprobados<'a>(e: &'a Etabs, caso: Option<&String>) -> Resultado<Vec<&'a Modo>> {
    let modos = modos_de(e, caso);
    for m in &modos {
        let posible =
            m.periodo == 0.0 || (PISO_DE_PERIODO_S..=TOPE_DE_PERIODO_S).contains(&m.periodo);
        if !posible {
            return Err(ErrorNucleo::Entrada(format!(
                "el período del modo {} en «Modal Participating Mass Ratios» es {:e} s: debe estar \
                 entre {PISO_DE_PERIODO_S} s y {TOPE_DE_PERIODO_S} s, que son topes físicos y no \
                 del Código",
                m.modo, m.periodo
            )));
        }
        for (eje, parte) in [("UX", m.ux), ("UY", m.uy)] {
            if !(0.0..=1.0 + 1e-9).contains(&parte) {
                return Err(ErrorNucleo::Entrada(format!(
                    "la participación {eje} del modo {} en «Modal Participating Mass Ratios» es \
                     {parte}: es una fracción de la masa y debe estar entre 0 y 1",
                    m.modo
                )));
            }
        }
    }
    Ok(modos)
}

/// El período del modelo en una dirección y el que se usa para el cortante en la base. `sa` da
/// la ordenada del espectro con que se calcula el cortante para un período usado.
pub(super) fn de_direccion(
    e: &Etabs,
    papeles: &Papeles,
    d: Direccion,
    periodo: Option<&Periodo>,
    sa: &dyn Fn(f64) -> f64,
    r: &mut Registro,
) -> Resultado<Option<PeriodoDeDireccion>> {
    let caso = papeles.de(Papel::Modal).first();
    let participa = |m: &Modo| [m.ux, m.uy][d.indice()];
    let modos = modos_comprobados(e, caso)?;
    let con_periodo: Vec<&Modo> = modos.into_iter().filter(|m| m.periodo > 0.0).collect();
    let mayor = con_periodo.iter().map(|m| participa(m)).fold(0.0, f64::max);
    if mayor <= 0.0 {
        return Ok(r.falta(
            &format!("período del modelo en {}", d.letra()),
            "el caso modal no trae ningún modo con masa en esa dirección",
            TABLA_DE_MODOS,
        ));
    }
    let Some(limite) = periodo.map(|t| t.cu_ta_s) else {
        return Ok(None);
    };
    let usado = |t: f64| t.min(limite);
    let mut parecidos: Vec<ModoParecido> = con_periodo
        .iter()
        .filter(|m| participa(m) >= PARTICIPACION_PARECIDA * mayor)
        .map(|m| ModoParecido {
            modo: m.modo,
            participacion: participa(m),
            t_modelo_s: m.periodo,
            t_usado_s: usado(m.periodo),
            sa_g: sa(usado(m.periodo)),
        })
        .collect();
    // El que da más cortante; con la misma ordenada, el que más masa mueve.
    parecidos.sort_by(|a, b| {
        let por_sa = b.sa_g.total_cmp(&a.sa_g);
        por_sa.then(b.participacion.total_cmp(&a.participacion))
    });
    let Some(elegido) = parecidos.first().cloned() else {
        return Ok(None);
    };
    if parecidos.len() > 1 {
        let lista: Vec<String> = parecidos
            .iter()
            .map(|m| {
                format!(
                    "modo {} (T = {} s, {} % de la masa, Sa = {} g)",
                    m.modo,
                    n(m.t_modelo_s),
                    n(100.0 * m.participacion),
                    n(m.sa_g)
                )
            })
            .collect();
        r.avisar(format!(
            "En {}, varios modos mueven una masa parecida: {}. El período fundamental no sale de \
             un empate: se usa el modo {}, que es el que da más cortante en la base.",
            d.letra(),
            lista.join("; "),
            elegido.modo
        ));
    } else if elegido.participacion < PARTICIPACION_CLARA {
        r.avisar(format!(
            "En {}, el modo que más masa mueve es el {} (T = {} s) y mueve solo el {} %: el período \
             fundamental de esa dirección no está concentrado en un modo.",
            d.letra(),
            elegido.modo,
            n(elegido.t_modelo_s),
            n(100.0 * elegido.participacion)
        ));
    }
    let rige = if elegido.t_modelo_s > limite {
        "el límite Cu·Ta, menor que el período del modelo"
    } else {
        "el período del modelo, que no pasa de Cu·Ta"
    };
    Ok(Some(PeriodoDeDireccion {
        caso_modal: caso.cloned().unwrap_or_default(),
        modo: elegido.modo,
        participacion: elegido.participacion,
        t_modelo_s: elegido.t_modelo_s,
        t_usado_s: elegido.t_usado_s,
        rige,
        paso: paso(
            &format!("Período usado en {}", d.letra()),
            "T = mín(T del modelo, Cu·Ta)",
            format!(
                "mín({}, {}); modo {} del caso modal",
                n(elegido.t_modelo_s),
                n(limite),
                elegido.modo
            ),
            elegido.t_usado_s,
            "s",
            DEL_MODELO,
        ),
        modos_parecidos: if parecidos.len() > 1 {
            parecidos
        } else {
            Vec::new()
        },
    }))
}
