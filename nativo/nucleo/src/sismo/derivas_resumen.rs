//! Las derivas de una dirección: la mayor, la tabla por piso, el veredicto y el contraste del
//! CQC propio con el caso espectral del libro.

use serde::Serialize;

use super::bordes::tramos_de_borde;
use super::columnas::{Columnas, Tramo};
use super::comprobaciones::{CUMPLE, NO_CUMPLE};
use super::comprobar_escala::HAY_QUE_DECIDIR;
use super::derivas::{Datos, FilaDeDeriva};
use super::derivas_centro::{entre_centros, DerivaEntreCentros};
use super::derivas_pasos::pasos_de;
use super::limite::Limite;
use super::pasos::{cita, n, Cita, Paso, Registro};
use super::INCOMPLETO;

pub(super) const ADMISIBLE: Cita = cita("2.10.11", "Tabla 19", 95);
/// Parte del mayor desplazamiento por debajo de la cual un nudo no entra en el contraste.
const NUDO_QUE_CUENTA: f64 = 0.10;
/// Diferencia con que el CQC propio reproduce un caso espectral sin excentricidad.
const TOLERANCIA_DEL_CQC: f64 = 0.02;

/// El CQC propio frente a los desplazamientos del caso espectral del libro.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Contraste {
    pub nudos: usize,
    /// Cociente CQC propio / caso del libro: mediana, menor y mayor.
    pub mediana: f64,
    pub menor: f64,
    pub mayor: f64,
    pub lectura: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Derivas {
    pub direccion: &'static str,
    /// CUMPLE, NO CUMPLE o INCOMPLETO.
    pub veredicto: &'static str,
    pub cd_sobre_ie: f64,
    pub limite: Limite,
    /// El Ax con que se amplificó la torsión; `None` si no se pudo calcular el giro.
    pub ax: Option<f64>,
    /// Por lo que se multiplicó el caso de torsión del modelo.
    pub factor_de_torsion: Option<f64>,
    pub donde_se_mide: String,
    pub columnas: usize,
    pub tramos: usize,
    /// Factor de escala de las derivas de 2.10.8.2.1.7; 1 si S1 < 0.6 g.
    pub factor_de_escala: f64,
    /// Columnas que no arrancan en la base ni en un piso y quedan fuera de la cuenta.
    pub columnas_sin_piso_al_pie: usize,
    pub contraste_con_el_caso_espectral: Option<Contraste>,
    /// Deriva entre los centros de masa de cada piso (2.10.8.1.18), cuando no hay H-1.
    pub entre_centros_de_masa: Vec<DerivaEntreCentros>,
    /// Si la mayor deriva está en un nudo que el diafragma marca como de movimiento local.
    pub mayor_es_local: bool,
    /// La mayor deriva fuera de esos nudos, si la mayor es local.
    pub mayor_no_local: Option<FilaDeDeriva>,
    /// El tramo con la mayor deriva.
    pub mayor: Option<FilaDeDeriva>,
    /// La mayor de cada entrepiso, de abajo arriba.
    pub por_piso: Vec<FilaDeDeriva>,
    pub notas: Vec<String>,
    pub pasos: Vec<Paso>,
}

fn mediana(mut valores: Vec<f64>) -> Option<f64> {
    valores.sort_by(f64::total_cmp);
    let medio = valores.len() / 2;
    match valores.len() {
        0 => None,
        impar if impar % 2 == 1 => Some(valores[medio]),
        _ => Some((valores[medio - 1] + valores[medio]) / 2.0),
    }
}

/// Compara, en el nudo de arriba de cada tramo, el CQC propio con las amplitudes del modelo y
/// el desplazamiento que el libro da para el caso espectral.
fn contrastar(datos: &Datos, columnas: &Columnas, r: &mut Registro) -> Option<Contraste> {
    let (i, esp, m) = (datos.d.indice(), datos.espectral, &datos.geo.g.movimientos);
    let mut pares: Vec<(f64, f64)> = Vec::new();
    for t in &columnas.tramos {
        let (Some(del_libro), Some(formas)) = (
            m.de(&esp.caso, &t.arriba),
            m.modal(&esp.caso_modal, &t.arriba),
        ) else {
            continue;
        };
        pares.push((esp.combinar(|k| formas[k][i], false), del_libro[i].abs()));
    }
    let mayor_del_libro = pares.iter().map(|p| p.1).fold(0.0, f64::max);
    let cocientes: Vec<f64> = pares
        .iter()
        .filter(|p| p.1 > NUDO_QUE_CUENTA * mayor_del_libro)
        .map(|p| p.0 / p.1)
        .collect();
    let mediana = mediana(cocientes.clone())?;
    let menor = cocientes.iter().copied().fold(f64::INFINITY, f64::min);
    let mayor = cocientes.iter().copied().fold(0.0, f64::max);
    let con_torsion_propia = esp.excentricidad_del_caso > 0.0;
    let reproduce = if con_torsion_propia {
        mediana <= 1.0 + TOLERANCIA_DEL_CQC
    } else {
        (mediana - 1.0).abs() <= TOLERANCIA_DEL_CQC
    };
    let lectura = if con_torsion_propia {
        format!(
            "El CQC propio, sin torsión, da en mediana el {} % de lo que el libro da para «{}» \
             (entre {} % y {} %) en {} nudos. La diferencia es la torsión estática que ETABS suma \
             al caso por su excentricidad de {}.",
            n(100.0 * mediana),
            esp.caso,
            n(100.0 * menor),
            n(100.0 * mayor),
            cocientes.len(),
            n(esp.excentricidad_del_caso)
        )
    } else {
        format!(
            "El CQC propio da en mediana el {} % de lo que el libro da para «{}» (entre {} % y \
             {} %) en {} nudos.",
            n(100.0 * mediana),
            esp.caso,
            n(100.0 * menor),
            n(100.0 * mayor),
            cocientes.len()
        )
    };
    if !reproduce {
        let _: Option<()> = r.falta(
            &format!("derivas en {}", datos.d.letra()),
            format!("el CQC propio no reproduce los desplazamientos del caso espectral. {lectura}"),
            "las tablas «Joint Displacements», «Response Spectrum Modal Info» y «Base Reactions» \
             de la misma corrida",
        );
    }
    Some(Contraste {
        nudos: cocientes.len(),
        mediana,
        menor,
        mayor,
        lectura,
    })
}

/// La mayor deriva de cada entrepiso, con los otros finales posibles de su tramo.
fn por_piso(filas: &[FilaDeDeriva]) -> Vec<FilaDeDeriva> {
    let mut pisos: Vec<&str> = Vec::new();
    for f in filas {
        if !pisos.contains(&f.piso.as_str()) {
            pisos.push(&f.piso);
        }
    }
    let mut mayores: Vec<FilaDeDeriva> = pisos
        .into_iter()
        .filter_map(|piso| {
            let suyas = filas.iter().filter(|f| f.piso == piso);
            let mayor = suyas.max_by(|a, b| a.la_que_rige().total_cmp(&b.la_que_rige()))?;
            let del_mismo_tramo = |f: &&FilaDeDeriva| {
                f.piso == piso
                    && (f.x, f.y, f.z_abajo_m) == (mayor.x, mayor.y, mayor.z_abajo_m)
                    && f.z_arriba_m != mayor.z_arriba_m
            };
            let otros = filas.iter().filter(del_mismo_tramo);
            Some(FilaDeDeriva {
                otros_finales: otros
                    .map(|f| (f.termina_en.clone(), f.altura_m, f.la_que_rige()))
                    .collect(),
                ..mayor.clone()
            })
        })
        .collect();
    mayores.sort_by(|a, b| {
        let por_abajo = a.z_abajo_m.total_cmp(&b.z_abajo_m);
        por_abajo.then(a.z_arriba_m.total_cmp(&b.z_arriba_m))
    });
    mayores
}

pub(super) fn derivas(
    datos: &Datos,
    columnas: &Columnas,
    limite: Limite,
    con_h1: Option<bool>,
    r: &mut Registro,
) -> Derivas {
    let d = datos.d.letra();
    let dato = format!("derivas en {d}");
    // Con H-1 entran también los nudos del borde de cada losa que no tienen columna.
    let (de_borde, sin_punto_debajo) = match con_h1 {
        Some(true) => tramos_de_borde(datos.geo, columnas),
        _ => (Vec::new(), 0),
    };
    let tramos: Vec<&Tramo> = columnas.tramos.iter().chain(&de_borde).collect();
    let medidos: Vec<(&Tramo, Option<FilaDeDeriva>)> =
        tramos.iter().map(|t| (*t, datos.de_tramo(t))).collect();
    let nudos_de = |t: &Tramo| {
        let suyos = [
            Some(&t.arriba),
            t.abajo.as_ref(),
            t.interpolado.as_ref().map(|x| &x.0),
        ];
        let dichos: Vec<String> = suyos
            .into_iter()
            .flatten()
            .map(|x| format!("«{x}»"))
            .collect();
        dichos.join(" y ")
    };
    let sin_modal: Vec<&Tramo> = medidos
        .iter()
        .filter(|(_, f)| f.is_none())
        .map(|x| x.0)
        .collect();
    let sin_datos = sin_modal.len();
    if let Some(primero) = sin_modal.first() {
        let _: Option<()> = r.falta(
            &dato,
            format!(
                "{sin_datos} de los {} tramos no tienen el desplazamiento modal de sus nudos en \
                 el caso «{}»; el primero, el de los nudos {} (x = {}, y = {}). No se quitan de la \
                 cuenta: la mayor deriva puede estar en ellos",
                tramos.len(),
                datos.espectral.caso_modal,
                nudos_de(primero),
                n(primero.x),
                n(primero.y)
            ),
            "tabla «Joint Displacements» de ETABS, con todos los nudos en el caso modal",
        );
    }
    let sin_torsion: Vec<&Tramo> = medidos
        .iter()
        .filter(|(_, f)| f.as_ref().is_some_and(|f| f.con_torsion.is_none()))
        .map(|x| x.0)
        .collect();
    if let (Some(primero), Some(t)) = (sin_torsion.first(), datos.torsion) {
        let _: Option<()> = r.falta(
            &dato,
            format!(
                "{} de los {} tramos no tienen el desplazamiento de sus nudos en el caso \
                 estático «{}» o en el de torsión «{}»; el primero, el de los nudos {} (x = {}, \
                 y = {}). Su deriva quedaría sin la torsión accidental",
                sin_torsion.len(),
                tramos.len(),
                t.estaticos[datos.d.indice()],
                t.caso,
                nudos_de(primero),
                n(primero.x),
                n(primero.y)
            ),
            "tabla «Joint Displacements» de ETABS, con todos los nudos en los casos estáticos y \
             en el de torsión",
        );
    }
    let con_falta_de_torsion = datos.torsion.is_some() && !sin_torsion.is_empty();
    let fuera_de_locales = medidos
        .iter()
        .filter(|(t, _)| !datos.locales.contains(&t.arriba));
    let mayor_no_local = fuera_de_locales
        .filter_map(|(_, f)| f.clone())
        .max_by(|a, b| a.la_que_rige().total_cmp(&b.la_que_rige()));
    let filas: Vec<FilaDeDeriva> = medidos.into_iter().filter_map(|(_, f)| f).collect();
    let contraste = contrastar(datos, columnas, r);
    if contraste.is_none() {
        r.avisar(format!(
            "En {d} no se pudo comprobar el CQC propio con los desplazamientos del caso espectral \
             «{}»: el libro no los trae. La escala de los modos sí se midió con el cortante en la \
             base.",
            datos.espectral.caso
        ));
    }
    let centros = match con_h1 {
        Some(false) => entre_centros(datos),
        _ => Vec::new(),
    };
    let por_piso = por_piso(&filas);
    let mayor = por_piso
        .iter()
        .max_by(|a, b| a.la_que_rige().total_cmp(&b.la_que_rige()))
        .cloned();
    let completo = sin_datos == 0
        && !con_falta_de_torsion
        && mayor.as_ref().is_some_and(|f| f.con_ax.is_some());
    if mayor.is_some() && sin_datos == 0 && !con_falta_de_torsion && !completo {
        let _: Option<()> = r.falta(
            &dato,
            "la deriva se calculó sin la torsión accidental o sin saber si hay que amplificarla \
             con Ax: falta el caso de torsión o el giro de la planta",
            "lo que falta para la torsión accidental y el giro, que está en estas mismas faltas",
        );
    }
    let veredicto = match &mayor {
        Some(f) if completo && f.la_que_rige() <= limite.fraccion => CUMPLE,
        Some(f) if f.la_que_rige() > limite.fraccion => NO_CUMPLE,
        _ => INCOMPLETO,
    };
    // La mayor en un nudo de movimiento local no decide sola: si lo demás cumple, queda por
    // decidir; si lo demás tampoco cumple, no cumple.
    let de_otro = mayor_no_local.as_ref().map(FilaDeDeriva::la_que_rige);
    let mayor_es_local = mayor.as_ref().is_some_and(|m| {
        !datos.locales.is_empty() && de_otro.is_none_or(|otra| m.la_que_rige() > otra + 1e-12)
    });
    let lo_demas_cumple = de_otro.is_none_or(|otra| otra <= limite.fraccion);
    let veredicto = if mayor_es_local && veredicto == NO_CUMPLE && lo_demas_cumple {
        let _: Option<()> = r.falta(
            &dato,
            format!(
                "la mayor deriva, {:.5}, está en un nudo que la medida del diafragma marca como \
                 de movimiento local y pasa del límite; la mayor fuera de esos nudos es {}, que \
                 no pasa. Hay que decidir si ese nudo es de un elemento cuya deriva cuenta",
                mayor.as_ref().map_or(0.0, FilaDeDeriva::la_que_rige),
                de_otro.map_or("ninguna".to_owned(), |x| format!("{x:.5}"))
            ),
            "la decisión de quien proyecta sobre ese elemento; si es una columna que sostiene \
             la cubierta, su deriva cuenta",
        );
        HAY_QUE_DECIDIR
    } else {
        veredicto
    };
    let donde_se_mide = match con_h1 {
        Some(true) => format!(
            "En todas las columnas y en los {} nudos de los bordes extremos de cada losa que no \
             tienen columna: hay irregularidad H-1 y 2.10.8.1.19 pide la mayor diferencia en \
             cualquier punto de los bordes. Cada nudo de borde se mide contra el nudo de la losa \
             de abajo que está en su vertical o, si no lo hay, contra el movimiento interpolado \
             entre los dos nudos de esa losa que lo flanquean en la misma línea de borde.{}",
            de_borde.len(),
            match sin_punto_debajo {
                0 => String::new(),
                k => format!(
                    " {k} nudos de borde quedaron fuera: la losa de abajo no llega a su línea."
                ),
            }
        ),
        Some(false) => {
            let mayor = centros.iter().max_by(|a, b| a.deriva.total_cmp(&b.deriva));
            let de_centros = mayor.map_or("no se pudo calcular esa otra medida".to_owned(), |f| {
                format!(
                    "entre centros de masa la mayor es {:.5}, de {} (sin torsión accidental; el \
                     centro de cada losa es el promedio de sus dos bordes extremos)",
                    f.deriva, f.piso
                )
            });
            format!(
                "En todas las columnas, que es lo que se compara con el límite y queda del lado \
                 seguro. Sin irregularidad H-1, 2.10.8.1.18 permite medir entre los centros de \
                 masa de los pisos: {de_centros}."
            )
        }
        None => "En todas las columnas. No se pudo saber si hay irregularidad H-1.".to_owned(),
    };
    Derivas {
        direccion: d,
        veredicto,
        cd_sobre_ie: datos.cd_sobre_ie,
        pasos: mayor
            .as_ref()
            .map_or(Vec::new(), |f| pasos_de(datos, f, &limite)),
        limite,
        ax: datos.ax,
        factor_de_torsion: datos
            .torsion
            .map(|t| t.factor_del_conjunto[datos.d.indice()]),
        donde_se_mide,
        columnas: columnas.columnas,
        tramos: tramos.len(),
        factor_de_escala: datos.factor_de_escala,
        columnas_sin_piso_al_pie: columnas.sin_piso_al_pie,
        contraste_con_el_caso_espectral: contraste,
        entre_centros_de_masa: centros,
        mayor_es_local,
        mayor_no_local: mayor_no_local.filter(|_| mayor_es_local),
        mayor,
        por_piso,
        notas: datos.espectral.notas.clone(),
    }
}
