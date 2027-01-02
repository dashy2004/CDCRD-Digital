//! Irregularidades en planta de la Tabla 12 (2.10.4.1, p. 62 y 63 del PDF): torsional (H-1),
//! esquina reentrante (H-2), discontinuidad del diafragma (H-3) y sistema no paralelo (H-5).
//! El desfase fuera del plano (H-4) está en `irreg_desfase`.

use std::sync::LazyLock;

use serde_json::Value;

use super::giro::{Giro, CIT_EXTREMO, CIT_IRREGULAR};
use super::huella::{self, Aberturas, Entrante};
use super::irreg_desfase::Contexto;
use super::irregularidades::{mayor_que, Fila, Irregularidad, HAY, NO_HAY, SIN_COMPROBAR};
use super::muros::{desvio, PARALELO_GRADOS};
use super::pasos::{cita, n, Registro};
use crate::etabs::Barra;

const CAPA_MAQUINA: &str =
    include_str!("../../../../datos/machine/irregularidades_horizontales.json");
const H1: Fila = fila("H-1", "irregularidad torsional en planta");
const H2: Fila = fila("H-2", "esquina reentrante");
const H3: Fila = fila("H-3", "discontinuidad del diafragma");
const H5: Fila = fila("H-5", "sistema no paralelo");
const TABLAS_DEL_GIRO: &str =
    "«Joint Displacements» de los casos estáticos y del de torsión, «Story Forces»";
const TABLAS_DE_PLANTA: &str = "«Floor Object Connectivity»; sin ella, «Point Object Connectivity» y «Beam Object Connectivity»";
const PANOS: &str = "«Floor Object Connectivity»";

pub(super) const fn fila(id: &'static str, nombre: &'static str) -> Fila {
    Fila {
        id,
        nombre,
        categorias: "C a F",
        cita: cita("2.10.4.1", "Tabla 12", 62),
    }
}

/// Los límites de la Tabla 12 que se miden aquí, de la capa máquina.
struct Limites {
    resistencia_a_un_lado: f64,
    proyeccion: f64,
    abertura: f64,
    cambio_de_rigidez: f64,
}

static LIMITES: LazyLock<Option<Limites>> = LazyLock::new(|| {
    let archivo: Value = serde_json::from_str(CAPA_MAQUINA).ok()?;
    let de = |id: &str, clave: &str| {
        let filas = archivo["valores"].as_array()?;
        let suya = filas.iter().find(|f| f["id"] == id)?;
        suya[clave].as_f64().filter(|x| x.is_finite() && *x > 0.0)
    };
    Some(Limites {
        resistencia_a_un_lado: de("H-1", "resistencia_lateral_un_lado_cm_mayor_que")?,
        proyeccion: de("H-2", "ambas_proyecciones_mayores_que_dimension")?,
        abertura: de("H-3", "abertura_mayor_que_area_bruta")?,
        cambio_de_rigidez: de("H-3", "cambio_rigidez_entre_pisos_mayor_que")?,
    })
});

fn limites(f: &Fila, c: &Contexto) -> Result<&'static Limites, Box<Irregularidad>> {
    LIMITES.as_ref().ok_or_else(|| {
        let falta = "la Tabla 12 de datos/machine no trae sus límites";
        Box::new(f.sin_comprobar(
            c.categoria,
            falta,
            "datos/machine/irregularidades_horizontales.json",
        ))
    })
}

/// H-2: las dos proyecciones más allá de la esquina pasan del 20 % de la dimensión.
pub(super) fn h2(c: &Contexto, r: &mut Registro) -> (Irregularidad, Vec<(String, Entrante)>) {
    let (Some(geo), Ok(limites)) = (c.geo, limites(&H2, c)) else {
        let falta = "no se conoce la planta de ningún nivel con losa";
        return (
            H2.sin_comprobar(c.categoria, falta, TABLAS_DE_PLANTA),
            Vec::new(),
        );
    };
    let entrantes: Vec<(String, Entrante)> = geo
        .plantas
        .iter()
        .filter_map(|p| Some((p.piso.clone(), huella::entrante(p, c.g)?)))
        .collect();
    let medidas = entrantes.iter().map(|(piso, x)| {
        let que = format!(
            "menor de Xp/Dx = {}/{} = {:.4} e Yp/Dy = {}/{} = {:.4}, en la esquina de {}",
            n(x.proyeccion_x_m),
            n(x.dimension_x_m),
            x.parte_x,
            n(x.proyeccion_y_m),
            n(x.dimension_y_m),
            x.parte_y,
            x.esquina
        );
        mayor_que((piso, ""), que, x.menor_parte(), limites.proyeccion, "")
    });
    let mut resultado = H2.medida(c.categoria, medidas.collect(), TABLAS_DE_PLANTA);
    let deducida = geo.plantas.iter().any(|p| p.origen.starts_with("deducida"));
    let origen = if deducida {
        " La planta se dedujo de los nudos con viga, no de los paños: un voladizo de losa sin \
         vigas no se ve."
    } else {
        ""
    };
    resultado.detalle = match resultado.la_que_rige() {
        Some(m) if m.pasa => format!(
            "HAY esquina reentrante en «{}»: {}; las dos proyecciones pasan del {:.0} % de la \
             dimensión de la planta.{origen}",
            m.nivel,
            m.que,
            100.0 * m.limite
        ),
        Some(m) => format!(
            "NO HAY esquina reentrante. La que más entra está en «{}»: {}; no pasan las dos del \
             {:.0} %.{origen}",
            m.nivel,
            m.que,
            100.0 * m.limite
        ),
        None => "NO HAY esquina reentrante: ninguna planta tiene entrante.".to_owned(),
    };
    resultado.avisar_de_lo_cercano(r);
    let resultado = resultado.con_lo_declarado(c.p.irregularidades.get("H-2"), r);
    (resultado, entrantes)
}

/// H-3: una abertura de más del 25 % del área bruta, o un cambio de más del 50 % en la rigidez
/// efectiva del diafragma entre pisos adyacentes.
pub(super) fn h3(c: &Contexto, r: &mut Registro) -> (Irregularidad, Vec<(String, Aberturas)>) {
    let limites = match limites(&H3, c) {
        Ok(limites) => limites,
        Err(sin) => return (*sin, Vec::new()),
    };
    let plantas = c.geo.map_or(&[][..], |geo| geo.plantas.as_slice());
    let aberturas: Vec<(String, Aberturas)> = plantas
        .iter()
        .filter_map(|p| Some((p.piso.clone(), huella::aberturas(p, c.g)?)))
        .collect();
    let medidas = aberturas.iter().map(|(piso, a)| {
        let que = format!(
            "aberturas entre área bruta = {} / {} m² ({} aberturas; la mayor sola, {} m², es el \
             {:.4})",
            n(a.suma_m2),
            n(a.area_bruta_m2),
            a.cuantas,
            n(a.mayor_m2),
            a.mayor_m2 / a.area_bruta_m2
        );
        mayor_que(
            (piso, ""),
            que,
            a.suma_m2 / a.area_bruta_m2,
            limites.abertura,
            "",
        )
    });
    let mut resultado = H3.medida(c.categoria, medidas.collect(), PANOS);
    let medidas_todas = !plantas.is_empty() && aberturas.len() == plantas.len();
    if let Some(m) = resultado.la_que_rige().filter(|m| m.pasa) {
        resultado.detalle = format!(
            "HAY discontinuidad del diafragma en «{}»: {}; pasa del {:.0} % del área bruta.",
            m.nivel,
            m.que,
            100.0 * m.limite
        );
    } else {
        let de_aberturas = match (medidas_todas, resultado.la_que_rige()) {
            (true, Some(m)) => format!(
                "Las aberturas no pasan del {:.0} %: la mayor relación está en «{}», {}.",
                100.0 * m.limite,
                m.nivel,
                m.que
            ),
            _ => "Las aberturas de la losa no se pudieron medir: el libro no trae los paños de \
                  todos los niveles."
                .to_owned(),
        };
        resultado.estado = SIN_COMPROBAR;
        resultado.falta = Some(format!(
            "{de_aberturas} El cambio de más del {:.0} % en la rigidez efectiva del diafragma \
             entre pisos adyacentes no sale de las tablas de ETABS: lo declara quien modeló",
            100.0 * limites.cambio_de_rigidez
        ));
        resultado.detalle =
            format!("NO SE PUDO COMPROBAR la discontinuidad del diafragma. {de_aberturas}");
    }
    resultado.avisar_de_lo_cercano(r);
    let mut resultado = resultado.con_lo_declarado(c.p.irregularidades.get("H-3"), r);
    if let (Some(motivo), true) = (&resultado.declarado, resultado.estado != SIN_COMPROBAR) {
        let dicho = if resultado.estado == HAY {
            "HAY"
        } else {
            "NO HAY"
        };
        if !resultado.detalle.starts_with("HAY") {
            resultado.detalle = format!(
                "{dicho} discontinuidad del diafragma, por lo declarado en lo que no se midió: \
                 {motivo}. {}",
                resultado
                    .detalle
                    .trim_start_matches("NO SE PUDO COMPROBAR la discontinuidad del diafragma. ")
            );
        }
    }
    (resultado, aberturas)
}

/// Cuánto se aparta una barra del eje X o del Y más cercano, en grados, y su largo en planta.
fn desvio_de_barra(c: &Contexto, b: &Barra) -> Option<(f64, f64)> {
    let (i, j) = (c.g.puntos.get(b.i.as_str())?, c.g.puntos.get(b.j.as_str())?);
    let (dx, dy) = ((j.x - i.x).abs(), (j.y - i.y).abs());
    let grados = dy.atan2(dx).to_degrees();
    Some((grados.min(90.0 - grados), dx.hypot(dy)))
}

/// H-5: elementos verticales del sistema que no son paralelos a los ejes principales. Los ejes
/// principales se toman como X e Y del modelo, que son las direcciones del análisis.
pub(super) fn h5(c: &Contexto, r: &mut Registro) -> Irregularidad {
    let tablas = "«Pier Section Properties» (muros); «Beam Object Connectivity» y «Column Object Connectivity» (pórticos)";
    let mut medidas = Vec::new();
    let mut faltan = Vec::new();
    let mut revisados = Vec::new();
    if c.sistema.muros {
        match &c.g.machones {
            Some(machones) => {
                revisados.push(format!("{} machones de muro", machones.len()));
                let girados = machones.iter().filter(|m| desvio(m) > PARALELO_GRADOS);
                medidas.extend(girados.map(|m| {
                    let que = format!("desvío del muro «{}» respecto de X o de Y", m.nombre);
                    mayor_que((&m.piso, ""), que, desvio(m), PARALELO_GRADOS, "°")
                }));
            }
            None => faltan.push("la posición de los muros («Pier Section Properties»)"),
        }
    }
    if c.sistema.porticos {
        let de_columna = |nudo: &String| c.g.columnas.iter().any(|k| &k.i == nudo || &k.j == nudo);
        let vigas =
            c.g.vigas
                .iter()
                .filter(|v| de_columna(&v.i) && de_columna(&v.j));
        let medidos: Vec<(&Barra, f64)> = vigas
            .filter_map(|v| {
                Some((
                    v,
                    desvio_de_barra(c, v).filter(|(_, largo)| *largo > 0.5)?.0,
                ))
            })
            .collect();
        if medidos.is_empty() {
            faltan.push("las vigas entre columnas («Beam Object Connectivity» y «Column Object Connectivity»)");
        } else {
            revisados.push(format!("{} vigas entre columnas", medidos.len()));
            let giradas = medidos
                .iter()
                .filter(|(_, grados)| *grados > PARALELO_GRADOS);
            medidas.extend(giradas.map(|(v, grados)| {
                let que = format!("desvío de la viga «{}» respecto de X o de Y", v.nombre);
                mayor_que((&v.piso, ""), que, *grados, PARALELO_GRADOS, "°")
            }));
        }
    }
    let cuantos = medidas.len();
    let mut resultado = H5.medida(c.categoria, medidas, tablas);
    if let Some(m) = resultado.la_que_rige() {
        resultado.detalle = format!(
            "HAY sistema no paralelo: {cuantos} elementos se apartan más de {PARALELO_GRADOS}° de \
             X y de Y; el que más, {} = {}° en «{}». Se toma como paralelo lo que se aparta hasta \
             {PARALELO_GRADOS}°.",
            m.que,
            n(m.medido),
            m.nivel
        );
    } else if faltan.is_empty() {
        resultado.detalle = format!(
            "NO HAY sistema no paralelo: {} revisados y ninguno se aparta más de \
             {PARALELO_GRADOS}° de X ni de Y, que son las direcciones del análisis.",
            revisados.join(" y ")
        );
    } else {
        resultado.estado = SIN_COMPROBAR;
        resultado.falta = Some(format!("el libro no trae {}", faltan.join(" ni ")));
        resultado.detalle = "NO SE PUDO COMPROBAR si el sistema es paralelo a los ejes.".to_owned();
    }
    resultado.con_lo_declarado(c.p.irregularidades.get("H-5"), r)
}

/// H-1, con el giro ya calculado. `sin_giro` dice por qué no aplica, si todos los diafragmas
/// son flexibles.
pub(super) fn h1(c: &Contexto, giro: [Option<&Giro>; 2], r: &mut Registro) -> Irregularidad {
    let limites = match limites(&H1, c) {
        Ok(limites) => limites,
        Err(sin) => return *sin,
    };
    let medidas = giro
        .iter()
        .flatten()
        .filter(|g| !g.filas.is_empty())
        .map(|g| {
            let que = format!("CIT = Δmáx / Δprom ({})", g.lectura_que_rige);
            mayor_que((&g.nivel, g.direccion), que, g.cit, CIT_IRREGULAR, "")
        });
    let mut resultado = H1.medida(c.categoria, medidas.collect(), TABLAS_DEL_GIRO);
    let flexibles =
        giro.iter().flatten().all(|g| g.filas.is_empty()) && giro.iter().all(Option::is_some);
    if flexibles {
        resultado.estado = NO_HAY;
        resultado.detalle = "NO HAY irregularidad torsional que evaluar: todos los diafragmas se \
                             declaran flexibles y 2.10.8.1.13 dice que entonces no es aplicable."
            .to_owned();
        return resultado;
    }
    let con_h1: Vec<String> = giro
        .iter()
        .flatten()
        .filter(|g| g.h1)
        .map(|g| {
            let grado = if g.cit > CIT_EXTREMO {
                "extrema"
            } else {
                "moderada"
            };
            format!(
                "{grado} en {} (CIT = {:.4} en «{}»)",
                g.direccion, g.cit, g.nivel
            )
        })
        .collect();
    if !con_h1.is_empty() {
        resultado.detalle = format!("HAY irregularidad torsional {}.", con_h1.join(" y "));
        return resultado;
    }
    let del_cit = match giro {
        [Some(x), Some(y)] => format!(
            "El CIT no pasa de {CIT_IRREGULAR:.2}: {:.4} en X y {:.4} en Y.",
            x.cit, y.cit
        ),
        _ => "El giro de la planta no se pudo calcular en las dos direcciones.".to_owned(),
    };
    resultado.estado = SIN_COMPROBAR;
    resultado.falta = Some(format!(
        "{del_cit} La Tabla 12 da otra causa que no sale del libro: que más del {:.0} % de la \
         resistencia a cargas laterales esté a un lado del centro de masa del piso",
        100.0 * limites.resistencia_a_un_lado
    ));
    resultado.detalle =
        format!("NO SE PUDO COMPROBAR del todo la irregularidad torsional. {del_cit}");
    let mut resultado = resultado.con_lo_declarado(c.p.irregularidades.get("H-1"), r);
    if let (Some(motivo), NO_HAY) = (&resultado.declarado, resultado.estado) {
        resultado.detalle = format!(
            "NO HAY irregularidad torsional. {del_cit} Del reparto de la resistencia a los lados \
             del centro de masa se declara: {motivo}."
        );
    } else if let (Some(motivo), HAY) = (&resultado.declarado, resultado.estado) {
        resultado.detalle = format!(
            "HAY irregularidad torsional, declarada por el reparto de la resistencia: {motivo}. {del_cit}"
        );
    }
    resultado
}
