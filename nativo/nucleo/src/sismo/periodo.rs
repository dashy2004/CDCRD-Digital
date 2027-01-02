//! Período fundamental: el aproximado Ta (2.10.8.1.5), su límite superior Cu·Ta (2.10.8.1.4) y
//! el que se usa en cada dirección, que es el del modelo sin pasar de ese límite (2.10.8.2.1.6).

use serde::Serialize;

use super::entrada::Proyecto;
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::tablas::{self, Cu, EleccionDePeriodo, FilaDePeriodo};
use super::Direccion;
use crate::bloques::{modos_de, Papel, Papeles};
use crate::etabs::Etabs;
use crate::Resultado;

const APROXIMADO: Cita = cita("2.10.8.1.5", "ecuación 25 y Tabla 16", 75);
const LIMITE: Cita = cita("2.10.8.1.4", "Tabla 15", 74);
const DEL_MODELO: Cita = cita("2.10.8.2.1.6", "", 80);
const TABLA_DE_MODOS: &str = "tabla «Modal Participating Mass Ratios» de ETABS";
/// Participación del modo dominante por debajo de la cual se avisa: no es un límite del Código.
const PARTICIPACION_CLARA: f64 = 0.5;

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
    pub pasos: Vec<Paso>,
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
    let cu = coeficiente_cu(p, sd1, r)?;
    let (Some(hn_m), Some(fila), Some((cu, origen_de_cu))) = (hn, fila, cu) else {
        return Ok(None);
    };
    let ta_s = fila.ct * hn_m.powf(fila.x);
    let cu_ta_s = cu * ta_s;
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
        pasos,
    }))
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

/// El período del modelo en una dirección y el que se usa para el cortante en la base.
pub(super) fn de_direccion(
    e: &Etabs,
    papeles: &Papeles,
    d: Direccion,
    periodo: Option<&Periodo>,
    r: &mut Registro,
) -> Option<PeriodoDeDireccion> {
    let caso = papeles.de(Papel::Modal).first();
    let participa = |m: &crate::etabs::Modo| [m.ux, m.uy][d.indice()];
    let modos = modos_de(e, caso);
    let dominante = modos
        .iter()
        .filter(|m| m.periodo > 0.0)
        .max_by(|a, b| participa(a).total_cmp(&participa(b)));
    let Some(modo) = dominante.filter(|m| participa(m) > 0.0) else {
        return r.falta(
            &format!("período del modelo en {}", d.letra()),
            "el caso modal no trae ningún modo con masa en esa dirección",
            TABLA_DE_MODOS,
        );
    };
    let participacion = participa(modo);
    if participacion < PARTICIPACION_CLARA {
        r.avisar(format!(
            "En {}, el modo que más masa mueve es el {} (T = {} s) y mueve solo el {} %: el período \
             fundamental de esa dirección no está concentrado en un modo.",
            d.letra(),
            modo.modo,
            n(modo.periodo),
            n(100.0 * participacion)
        ));
    }
    let limite = periodo?.cu_ta_s;
    let (t_usado_s, rige) = if modo.periodo > limite {
        (limite, "el límite Cu·Ta, menor que el período del modelo")
    } else {
        (modo.periodo, "el período del modelo, que no pasa de Cu·Ta")
    };
    Some(PeriodoDeDireccion {
        caso_modal: caso.cloned().unwrap_or_default(),
        modo: modo.modo,
        participacion,
        t_modelo_s: modo.periodo,
        t_usado_s,
        rige,
        paso: paso(
            &format!("Período usado en {}", d.letra()),
            "T = mín(T del modelo, Cu·Ta)",
            format!(
                "mín({}, {}); modo {} del caso modal",
                n(modo.periodo),
                n(limite),
                modo.modo
            ),
            t_usado_s,
            "s",
            DEL_MODELO,
        ),
    })
}
