//! Giro de la planta y derivas de diseño: reúne la planta de cada nivel, el caso de torsión, la
//! respuesta espectral modo a modo y los tramos de columna, y da lo que resulta con su veredicto.
//! Lo que falta para una parte deja INCOMPLETA solo esa parte.

use std::collections::HashSet;

use serde::Serialize;

use super::columnas::{self, Columnas};
use super::comprobaciones::{comprobacion, Comprobacion, CUMPLE, NO_CUMPLE};
use super::derivas::Datos;
use super::derivas_resumen::{derivas, Derivas, ADMISIBLE};
use super::diafragma::{self, ClaseDeSistema, Diafragma, FLEXIBLE};
use super::entrada::Proyecto;
use super::escala::Escala;
use super::espectral::{espectral, Espectral};
use super::giro::{self, FilaDeGiro, Giro, AX, CIT, CIT_EXTREMO};
use super::giro_resumen::resumir;
use super::limite::limite;
use super::parametros::{Diseno, Sitio};
use super::pasos::{cita, n, Cita, Registro};
use super::peso::normal;
use super::planta::{Geometria, Planta};
use super::torsion::{self, torsion, unico, Torsion};
use super::{giro_de_cubierta, giro_de_losa_flexible};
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
    /// El diafragma de cada nivel sin losa que tiene barras o está declarado, en X y en Y.
    pub diafragmas: Vec<Diafragma>,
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
    /// Los niveles que reciben fuerza y su reparto calculado en X y en Y.
    pub niveles: &'a [super::peso::Nivel],
    pub reparto: [Option<&'a super::cortante::Reparto>; 2],
    /// Factor de escala de las derivas de 2.10.8.2.1.7 en X y en Y; 1 si no aplica.
    pub factores_de_derivas: [f64; 2],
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
            cit_con_la_fuerza_de_encima: m.cociente,
            cit_sin_la_fuerza_de_encima: m.cociente,
            desplazamiento_maximo_mm: 0.0,
            desplazamiento_promedio_mm: 0.0,
            ax: (de_desplazamientos / 1.2).powi(2).clamp(1.0, 3.0),
            ax_con_la_torsion_del_modelo: (de_desplazamientos / 1.2).powi(2).clamp(1.0, 3.0),
            ax_con_la_fuerza_de_encima: (de_desplazamientos / 1.2).powi(2).clamp(1.0, 3.0),
            ax_sin_la_fuerza_de_encima: (de_desplazamientos / 1.2).powi(2).clamp(1.0, 3.0),
        });
    }
    (!filas.is_empty()).then_some(filas)
}

fn giro_de(
    en: &Entrada,
    geo: Option<&Geometria>,
    t: Option<&Torsion>,
    (d, cubiertas): (Direccion, &[Diafragma]),
    r: &mut Registro,
) -> Option<Giro> {
    // Un nivel con losa declarado flexible no entra (2.10.8.1.13), pero solo si la ecuación 13
    // lo confirma: la declaración sola no quita un CIT.
    let omitir = |piso: &str| {
        let suyo = |x: &&Diafragma| x.con_losa && x.nivel == piso && x.direccion == d.letra();
        cubiertas
            .iter()
            .find(suyo)
            .is_some_and(|x| x.clase == FLEXIBLE)
    };
    let lectura = t.map_or(String::new(), |t| t.lectura_que_rige(d.indice()));
    let categoria = en.diseno.categoria_de_diseno_sismico.as_deref();
    let aplica_ax = matches!(categoria, Some("C" | "D" | "E" | "F"));
    // Con los desplazamientos de los nudos se miden los extremos, aunque el diafragma sea
    // rígido; las tablas de ETABS solo se usan si faltan y el proyecto lo declara rígido.
    let con_nudos = t.is_some_and(|t| en.g.movimientos.tiene(&t.estaticos[d.indice()]));
    if en.p.diafragma_rigido.is_none() || (geo.is_some() && con_nudos) {
        let filas = match (geo, t) {
            (Some(geo), Some(t)) => giro::con_extremos(geo, t, d, &omitir, r),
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
        let estimacion = t.and_then(|t| t.estimacion[d.indice()].clone());
        let mut giro = resumir(d, CON_EXTREMOS, filas?, aplica_ax, lectura, estimacion, r)?;
        if let (Some(geo), Some(t)) = (geo, t) {
            giro.de_cubierta = giro_de_cubierta::medir(geo, t, d, cubiertas, r);
            giro.de_losa_flexible = giro_de_losa_flexible::medir(geo, t, d, cubiertas, r);
        }
        return Some(giro);
    }
    let filas = filas_de_las_tablas(en, d, r).or_else(|| {
        r.falta(
            &format!("giro de la planta en {}", d.letra()),
            "el diafragma se declara rígido y el libro no trae el cociente de derivas de los \
             casos estáticos de esa dirección",
            "tabla «Story Max Over Avg Drifts» de ETABS, con los casos estáticos",
        )
    })?;
    resumir(d, CON_TABLAS, filas, aplica_ax, lectura, None, r)
}

/// Lo que el giro de una dirección dice contra el Código. El veredicto es de lo permitido, no
/// de la irregularidad: el texto empieza por lo que pasa.
fn comprobar_giro(g: &Giro, categoria: Option<&str>) -> Comprobacion {
    let que = format!("Irregularidad torsional en {}", g.direccion);
    if g.filas.is_empty() {
        let detalle = "NO APLICA: todos los diafragmas se declaran flexibles (2.10.8.1.13).";
        return comprobacion(&que, CUMPLE, detalle.to_owned(), CIT);
    }
    let medido = format!(
        "CIT = {:.4} en el nivel «{}» ({}). Ax mayor = {:.4}; se aplica {:.4}.",
        g.cit, g.nivel, g.lectura_que_rige, g.ax_mayor, g.ax_que_se_aplica
    );
    let en_la_categoria = categoria.map_or(String::new(), |c| format!(" en la categoría {c}"));
    if g.cit > CIT_TOPE {
        let detalle = format!(
            "HAY irregularidad torsional extrema y NO SE PERMITE: el CIT no puede pasar de 1.60 \
             en ningún caso. {medido}"
        );
        return comprobacion(&que, NO_CUMPLE, detalle, TOPE_DEL_CIT);
    }
    if g.cit > CIT_EXTREMO && matches!(categoria, Some("D" | "E" | "F")) {
        let detalle = format!(
            "HAY irregularidad torsional extrema y NO SE PERMITE{en_la_categoria}, salvo en \
             viviendas unifamiliares de hasta dos niveles. {medido}"
        );
        return comprobacion(&que, NO_CUMPLE, detalle, EXTREMA_PROHIBIDA);
    }
    let detalle = if g.cit > CIT_EXTREMO {
        format!(
            "HAY irregularidad torsional extrema, permitida{en_la_categoria}; exige amplificar la \
             torsión accidental con Ax (2.10.8.1.14), medir la deriva en los bordes \
             (2.10.8.1.19) y un 25 % más en las conexiones del diafragma y los colectores \
             (2.10.4.1.1). {medido}"
        )
    } else if g.h1 {
        format!(
            "HAY irregularidad torsional moderada, permitida{en_la_categoria}; exige amplificar \
             la torsión accidental con Ax (2.10.8.1.14), medir la deriva en los bordes \
             (2.10.8.1.19) y un 25 % más en las conexiones del diafragma y los colectores \
             (2.10.4.1.1). {medido}"
        )
    } else {
        format!("NO HAY irregularidad torsional por el CIT, que no pasa de 1.20. {medido}")
    };
    comprobacion(&que, CUMPLE, detalle, if g.h1 { AX } else { CIT })
}

pub(super) fn calcular(
    en: &Entrada,
    r: &mut Registro,
) -> Resultado<(GiroYDerivas, Vec<Comprobacion>)> {
    let geo = Geometria::de(en.e, en.g, en.p.planta_por_vigas.is_some(), r);
    let sistema = ClaseDeSistema::de(&en.diseno.sistema, &en.diseno.sistema_nombre);
    let estaticos = [Papel::EstaticoX, Papel::EstaticoY].map(|papel| unico(en.papeles, papel));
    let diafragmas = geo.as_ref().map_or(Vec::new(), |geo| {
        let entrada = diafragma::Entrada {
            p: en.p,
            e: en.e,
            g: en.g,
            geo,
            sistema: (&en.diseno.sistema, sistema),
            estaticos,
        };
        let mut todos = entrada.de_cubiertas(r);
        todos.extend(entrada.de_losas_declaradas_flexibles(r));
        todos
    });
    let mut comprobaciones = diafragma::de_las_declaraciones(&diafragmas, r);
    // Sin declaración en «diafragmas» rige la lectura más desfavorable: la torsión de un nivel
    // sin losa solo deja de sumarse si el proyecto lo declara y resulta flexible.
    let es_flexible = |piso: &str, i: usize| {
        en.p.diafragma_de(piso).is_some() && diafragma::es_flexible(&diafragmas, piso, i)
    };
    let torsion = geo.as_ref().and_then(|geo| {
        let entrada = torsion::Entrada {
            p: en.p,
            e: en.e,
            g: en.g,
            papeles: en.papeles,
            plantas: &geo.plantas,
            es_flexible: &es_flexible,
            niveles: en.niveles,
            reparto: en.reparto,
        };
        torsion(&entrada, r)
    });
    for d in diafragmas.iter().filter(|d| !d.con_losa) {
        let declarado = en.p.diafragma_de(&d.nivel).is_some();
        let dicho = match (d.clase == FLEXIBLE, declarado) {
            (true, true) => continue,
            (true, false) => {
                "resulta flexible, pero no está declarado en «diafragmas»: sin \
                              declaración rige la lectura más desfavorable y su torsión \
                              accidental se suma"
            }
            (false, _) => "no se clasifica como flexible y su torsión accidental se suma",
        };
        r.avisar(format!(
            "El nivel sin losa «{}», con el sismo en {}, {dicho}. {}",
            d.nivel, d.direccion, d.por_que
        ));
    }
    let mut salida = GiroYDerivas {
        plantas: geo.as_ref().map_or(Vec::new(), |x| x.plantas.clone()),
        diafragmas: diafragmas.iter().filter(|d| !d.con_losa).cloned().collect(),
        ..GiroYDerivas::default()
    };
    let categoria = en.diseno.categoria_de_diseno_sismico.as_deref();
    for d in DIRECCIONES {
        if let Some(giro) = giro_de(en, geo.as_ref(), torsion.as_ref(), (d, &diafragmas), r) {
            comprobaciones.push(comprobar_giro(&giro, categoria));
            let estimacion = torsion
                .as_ref()
                .and_then(|t| t.estimacion[d.indice()].as_deref());
            let de_cubierta =
                giro_de_cubierta::comprobar(&giro, &diafragmas, (categoria, estimacion), r);
            comprobaciones.extend(de_cubierta);
            let de_losa = giro_de_losa_flexible::comprobar(&giro, &diafragmas, categoria, r);
            comprobaciones.extend(de_losa);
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
        let de_la_direccion = diafragmas.iter().filter(|x| x.direccion == d.letra());
        let locales: HashSet<String> = de_la_direccion
            .filter_map(|x| x.ecuacion_13.as_ref())
            .flat_map(|e13| e13.locales.iter().cloned())
            .collect();
        let datos = Datos {
            geo,
            espectral: &modos,
            torsion: torsion.as_ref(),
            d,
            cd_sobre_ie: en.diseno.cd / en.diseno.ie,
            ax: giro.map(|x| x.ax_que_se_aplica),
            ax_con_la_torsion_del_modelo: giro.map(|x| x.ax_con_la_torsion_del_modelo),
            limite: limite.fraccion,
            factor_de_escala: en.factores_de_derivas[d.indice()],
            pisos: &en.e.stories,
            locales: &locales,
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
                    "{:.5} en x = {}, y = {}, de {} m a {} m ({}, h = {} m, en {}): el {:.1} % \
                     del límite, {}·h.{}",
                    mayor.la_que_rige(),
                    n(mayor.x),
                    n(mayor.y),
                    n(mayor.z_abajo_m),
                    n(mayor.z_arriba_m),
                    mayor.piso,
                    n(mayor.altura_m),
                    mayor.donde,
                    100.0 * mayor.la_que_rige() / resultado.limite.fraccion,
                    resultado.limite.fraccion,
                    resultado
                        .mayor_no_local
                        .as_ref()
                        .map_or(String::new(), |otra| format!(
                            " Ese nudo tiene un movimiento local, según la medida del diafragma; \
                         fuera de esos nudos la mayor es {:.5}, en x = {}, y = {} ({}).",
                            otra.la_que_rige(),
                            n(otra.x),
                            n(otra.y),
                            otra.piso
                        ))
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
