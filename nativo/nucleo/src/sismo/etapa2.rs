//! Giro de la planta y derivas de diseño: reúne la planta de cada nivel, el caso de torsión, la
//! respuesta espectral modo a modo y los tramos de columna, y da lo que resulta con su veredicto.
//! Lo que falta para una parte deja INCOMPLETA solo esa parte.

use serde::Serialize;

use super::columnas::{self, Columnas};
use super::comprobaciones::{comprobacion, Comprobacion, CUMPLE, NO_CUMPLE};
use super::derivas::Datos;
use super::derivas_resumen::{derivas, Derivas, ADMISIBLE};
use super::entrada::Proyecto;
use super::escala::Escala;
use super::espectral::{espectral, Espectral};
use super::giro::{self, FilaDeGiro, Giro, AX, CIT, CIT_EXTREMO};
use super::giro_resumen::resumir;
use super::limite::limite;
use super::parametros::{Diseno, Sitio};
use super::pasos::{cita, Cita, Registro};
use super::peso::normal;
use super::planta::{Geometria, Planta};
use super::torsion::{torsion, Torsion};
use super::{Direccion, DIRECCIONES};
use crate::bloques::{Papel, Papeles};
use crate::etabs::{Etabs, Sismica};
use crate::Resultado;

const EXTREMA_PROHIBIDA: Cita = cita("2.10.4.1.2.2", "", 66);
const TOPE_DEL_CIT: Cita = cita("2.10.4.1.2.1", "", 66);
/// El CIT no puede pasar de aquí en ningún caso (2.10.4.1.2.1).
const CIT_TOPE: f64 = 1.60;
const CON_EXTREMOS: &str = "desplazamientos de las esquinas de los dos bordes extremos de la losa \
                            de cada nivel, con el caso estático más y menos la torsión accidental";
const CON_TABLAS: &str = "tablas «Story Max Over Avg» de ETABS, que valen porque el proyecto \
                          declara el diafragma rígido; la torsión accidental es la que lleven los \
                          casos estáticos";

#[derive(Debug, Clone, Default, Serialize)]
pub struct GiroYDerivas {
    /// Los niveles con losa y su planta, de abajo arriba.
    pub plantas: Vec<Planta>,
    /// Con qué excentricidad se hizo el caso de torsión del modelo.
    pub torsion_accidental: Option<Torsion>,
    /// Uno por dirección en que se pudo calcular.
    pub giro: Vec<Giro>,
    pub espectral: Vec<Espectral>,
    pub derivas: Vec<Derivas>,
}

impl GiroYDerivas {
    pub(super) fn giro_en(&self, d: Direccion) -> Option<&Giro> {
        self.giro.iter().find(|x| x.direccion == d.letra())
    }
}

pub(super) struct Entrada<'a> {
    pub p: &'a Proyecto,
    pub e: &'a Etabs,
    pub g: &'a Sismica,
    pub papeles: &'a Papeles,
    pub sitio: &'a Sitio,
    pub diseno: &'a Diseno,
    pub escalas: [Option<&'a Escala>; 2],
}

/// Las filas de giro que dan las tablas de ETABS para los casos estáticos de una dirección.
fn filas_de_las_tablas(en: &Entrada, d: Direccion, r: &mut Registro) -> Option<Vec<FilaDeGiro>> {
    let papel = [Papel::EstaticoX, Papel::EstaticoY][d.indice()];
    let casos = en.papeles.de(papel);
    let de = |de_derivas: bool, piso: &str, caso: &str| {
        let suya = en.g.max_sobre_promedio.iter().find(|m| {
            m.de_derivas == de_derivas
                && m.caso == caso
                && m.direccion == d.letra()
                && normal(&m.piso) == normal(piso)
        });
        suya.map(|m| m.cociente)
    };
    let mut filas = Vec::new();
    for m in en.g.max_sobre_promedio.iter().filter(|m| m.de_derivas) {
        if m.direccion != d.letra() || !casos.contains(&m.caso) {
            continue;
        }
        let Some(de_desplazamientos) = de(false, &m.piso, &m.caso) else {
            return r.falta(
                &format!("giro de la planta en {}", d.letra()),
                format!(
                    "falta el cociente de desplazamientos del piso «{}» en el caso «{}»: Ax se \
                     calcula con desplazamientos, no con derivas",
                    m.piso, m.caso
                ),
                "tabla «Story Max Over Avg Displacements» de ETABS",
            );
        };
        filas.push(FilaDeGiro {
            nivel: m.piso.clone(),
            desde: "el piso de abajo, según ETABS".to_owned(),
            signo: "el del caso",
            factor_de_torsion: 1.0,
            esquinas: Vec::new(),
            deriva_maxima_mm: 0.0,
            deriva_promedio_mm: 0.0,
            cit: m.cociente,
            cit_con_bordes_medios: m.cociente,
            cit_con_la_torsion_del_modelo: m.cociente,
            desplazamiento_maximo_mm: 0.0,
            desplazamiento_promedio_mm: 0.0,
            ax: (de_desplazamientos / 1.2).powi(2).clamp(1.0, 3.0),
            ax_con_la_torsion_del_modelo: (de_desplazamientos / 1.2).powi(2).clamp(1.0, 3.0),
        });
    }
    (!filas.is_empty()).then_some(filas)
}

fn giro_de(
    en: &Entrada,
    geo: Option<&Geometria>,
    t: Option<&Torsion>,
    d: Direccion,
    r: &mut Registro,
) -> Option<Giro> {
    let categoria = en.diseno.categoria_de_diseno_sismico.as_deref();
    let aplica_ax = matches!(categoria, Some("C" | "D" | "E" | "F"));
    // Con los desplazamientos de los nudos se miden los extremos, aunque el diafragma sea
    // rígido; las tablas de ETABS solo se usan si faltan y el proyecto lo declara rígido.
    let con_nudos = t.is_some_and(|t| en.g.movimientos.tiene(&t.estaticos[d.indice()]));
    if en.p.diafragma_rigido.is_none() || (geo.is_some() && con_nudos) {
        let filas = match (geo, t) {
            (Some(geo), Some(t)) => giro::con_extremos(geo, t, d, r),
            _ => None,
        };
        if filas.is_none() && !en.g.max_sobre_promedio.is_empty() {
            let _: Option<()> = r.falta(
                &format!("giro de la planta en {}", d.letra()),
                "el libro solo trae las tablas «Max Over Avg» de ETABS, que promedian todos los \
                 puntos del diafragma y no sus dos extremos: con un diafragma que no es rígido dan \
                 una irregularidad que no existe, y no se usan",
                "tabla «Joint Displacements» con los casos estáticos y el de torsión, o \
                 «diafragma_rigido» en el proyecto, con su motivo",
            );
        }
        return resumir(d, CON_EXTREMOS, filas?, aplica_ax, r);
    }
    let filas = filas_de_las_tablas(en, d, r).or_else(|| {
        r.falta(
            &format!("giro de la planta en {}", d.letra()),
            "el diafragma se declara rígido y el libro no trae el cociente de derivas de los \
             casos estáticos de esa dirección",
            "tabla «Story Max Over Avg Drifts» de ETABS, con los casos estáticos",
        )
    })?;
    resumir(d, CON_TABLAS, filas, aplica_ax, r)
}

/// Lo que el giro de una dirección dice contra el Código.
fn comprobar_giro(g: &Giro, categoria: Option<&str>) -> Comprobacion {
    let que = format!("Irregularidad torsional en {}", g.direccion);
    let dicho = format!(
        "CIT = {:.4} en el nivel «{}»: {}. Ax mayor = {:.4}; se aplica {:.4}.",
        g.cit, g.nivel, g.clasificacion, g.ax_mayor, g.ax_que_se_aplica
    );
    if g.cit > CIT_TOPE {
        let detalle = format!("{dicho} El CIT no puede pasar de 1.60 en ningún caso.");
        return comprobacion(&que, NO_CUMPLE, detalle, TOPE_DEL_CIT);
    }
    if g.cit > CIT_EXTREMO && matches!(categoria, Some("D" | "E" | "F")) {
        let detalle = format!(
            "{dicho} La irregularidad torsional extrema no se permite en las categorías de diseño \
             sísmico D, E y F, salvo en viviendas unifamiliares de hasta dos niveles."
        );
        return comprobacion(&que, NO_CUMPLE, detalle, EXTREMA_PROHIBIDA);
    }
    comprobacion(&que, CUMPLE, dicho, if g.h1 { AX } else { CIT })
}

pub(super) fn calcular(
    en: &Entrada,
    r: &mut Registro,
) -> Resultado<(GiroYDerivas, Vec<Comprobacion>)> {
    let geo = Geometria::de(en.e, en.g, r);
    let torsion = geo
        .as_ref()
        .and_then(|geo| torsion(en.g, en.papeles, &geo.plantas, r));
    let mut salida = GiroYDerivas {
        plantas: geo.as_ref().map_or(Vec::new(), |x| x.plantas.clone()),
        ..GiroYDerivas::default()
    };
    let mut comprobaciones = Vec::new();
    let categoria = en.diseno.categoria_de_diseno_sismico.as_deref();
    for d in DIRECCIONES {
        if let Some(giro) = giro_de(en, geo.as_ref(), torsion.as_ref(), d, r) {
            comprobaciones.push(comprobar_giro(&giro, categoria));
            salida.giro.push(giro);
        }
    }
    let limite = limite(en.p, en.diseno, r)?;
    let columnas = geo.as_ref().map(|geo| tramos_de(geo, r));
    for d in DIRECCIONES {
        let (Some(geo), Some(columnas), Some(escala)) = (&geo, &columnas, en.escalas[d.indice()])
        else {
            continue;
        };
        let modos = espectral(en.e, en.g, en.papeles, d, (en.sitio, en.diseno), escala, r);
        let (Some(modos), Some(limite)) = (modos, limite.clone()) else {
            continue;
        };
        let giro = salida.giro_en(d);
        let datos = Datos {
            geo,
            espectral: &modos,
            torsion: torsion.as_ref(),
            d,
            cd_sobre_ie: en.diseno.cd / en.diseno.ie,
            ax: giro.map(|x| x.ax_que_se_aplica),
            ax_con_la_torsion_del_modelo: giro.map(|x| x.ax_con_la_torsion_del_modelo),
            limite: limite.fraccion,
        };
        let resultado = derivas(&datos, columnas, limite, giro.map(|x| x.h1), r);
        if let Some(mayor) = resultado
            .mayor
            .as_ref()
            .filter(|_| resultado.veredicto != super::INCOMPLETO)
        {
            comprobaciones.push(comprobacion(
                &format!("Deriva de diseño en {}", d.letra()),
                resultado.veredicto,
                format!(
                    "{:.5} en x = {}, y = {}, de {} m a {} m ({}, h = {} m): el {:.1} % del \
                     límite, {}·h.",
                    mayor.la_que_rige(),
                    mayor.x,
                    mayor.y,
                    mayor.z_abajo_m,
                    mayor.z_arriba_m,
                    mayor.piso,
                    mayor.altura_m,
                    100.0 * mayor.la_que_rige() / resultado.limite.fraccion,
                    resultado.limite.fraccion
                ),
                ADMISIBLE,
            ));
        }
        salida.espectral.push(modos);
        salida.derivas.push(resultado);
    }
    salida.torsion_accidental = torsion;
    Ok((salida, comprobaciones))
}

/// Los tramos de columna. Sin la sección de cada pieza no se sabe dónde acaba la de hormigón.
fn tramos_de(geo: &Geometria, r: &mut Registro) -> Columnas {
    if geo.g.columnas.is_empty() {
        let _: Option<()> = r.falta(
            "derivas",
            "el libro no dice qué nudos une cada columna",
            "tabla «Column Object Connectivity» de ETABS",
        );
    } else if geo.g.columnas.iter().all(|c| c.seccion.is_empty()) {
        let _: Option<()> = r.falta(
            "derivas",
            "el libro no trae la sección de cada columna: no se sabe dónde acaba la de hormigón y \
             empieza un poste apoyado encima, que cambia la altura del tramo",
            "tabla «Frame Assignments - Section Properties» de ETABS",
        );
    }
    columnas::tramos(geo)
}
