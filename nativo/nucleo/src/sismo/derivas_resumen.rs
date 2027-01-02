//! Las derivas de una dirección: la mayor, la tabla por piso, el veredicto y el contraste del
//! CQC propio con el caso espectral del libro.

use serde::Serialize;

use super::columnas::Columnas;
use super::comprobaciones::{CUMPLE, NO_CUMPLE};
use super::derivas::{Datos, FilaDeDeriva};
use super::limite::Limite;
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::INCOMPLETO;

const DESPLAZAMIENTO: Cita = cita("2.10.8.1.17", "ecuación 32", 78);
const MODO_A_MODO: Cita = cita("2.10.8.2.1.5", "", 80);
const TORSION_ESTATICA: Cita = cita("2.10.8.2.1.9", "", 81);
const TORSION_AMPLIFICADA: Cita = cita("2.10.8.2.1.10", "", 81);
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
    /// Columnas que no arrancan en la base ni en un piso y quedan fuera de la cuenta.
    pub columnas_sin_piso_al_pie: usize,
    pub contraste_con_el_caso_espectral: Option<Contraste>,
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

fn pasos_de(datos: &Datos, f: &FilaDeDeriva, limite: &Limite) -> Vec<Paso> {
    let d = datos.d.letra();
    let esp = datos.espectral;
    let donde = format!(
        "x = {}, y = {}, de {} m a {} m",
        n(f.x),
        n(f.y),
        n(f.z_abajo_m),
        n(f.z_arriba_m)
    );
    let mut pasos = vec![
        paso(
            &format!("Desplazamiento relativo elástico en {d}, modo a modo"),
            "δe = √(Σi Σj ρij·(φi,arriba − φi,abajo)·Yi·(φj,arriba − φj,abajo)·Yj)",
            format!(
                "{} de {} modos del caso «{}»; {donde}",
                esp.combinacion, esp.modos, esp.caso_modal
            ),
            f.elastica_mm,
            "mm",
            MODO_A_MODO,
        ),
        paso(
            &format!("Deriva de diseño en {d}, sin torsión accidental"),
            "Δ = Cd·δe / (Ie·h)",
            format!(
                "{} × {} mm / ({} m × 1000)",
                n(datos.cd_sobre_ie),
                n(f.elastica_mm),
                n(f.altura_m)
            ),
            f.sin_torsion,
            "",
            DESPLAZAMIENTO,
        ),
    ];
    if let (Some(t), Some(q), Some(e)) = (
        f.torsion_trasladada_mm,
        f.de_arriba.de_torsion,
        f.de_arriba.estatico,
    ) {
        pasos.push(paso(
            "Torsión accidental llevada del caso estático al espectral",
            "δt = δtorsión × (δespectral / δestático) en el nudo de arriba",
            format!(
                "{} mm × {} mm / {} mm",
                n(q),
                n(f.de_arriba.espectral),
                n(e)
            ),
            t,
            "mm",
            TORSION_ESTATICA,
        ));
    }
    if let (Some(t), Some((del_libro, sin_ella))) =
        (f.torsion_del_caso_espectral_mm, f.de_arriba.del_caso)
    {
        pasos.push(paso(
            "Torsión accidental que el caso espectral de ETABS ya lleva",
            "δt = δe × (δcaso / δCQC − 1) × 0.05 / excentricidad del caso",
            format!(
                "{} mm × ({} / {} − 1) × 0.05 / {}",
                n(f.elastica_mm),
                n(del_libro),
                n(sin_ella),
                n(esp.excentricidad_del_caso)
            ),
            t,
            "mm",
            TORSION_ESTATICA,
        ));
    }
    if let (Some(con), Some(con_ax), Some(ax)) = (f.con_torsion, f.con_ax, datos.ax) {
        let torsion = f
            .torsion_trasladada_mm
            .unwrap_or(0.0)
            .max(f.torsion_del_caso_espectral_mm.unwrap_or(0.0));
        pasos.push(paso(
            &format!("Deriva de diseño en {d} con torsión accidental"),
            "Δt = Δ + Cd·δt / (Ie·h), con la mayor de las dos δt",
            format!(
                "{} + {} × {} mm / ({} m × 1000)",
                n(f.sin_torsion),
                n(datos.cd_sobre_ie),
                n(torsion),
                n(f.altura_m)
            ),
            con,
            "",
            TORSION_ESTATICA,
        ));
        pasos.push(paso(
            &format!("Deriva de diseño en {d} con la torsión amplificada"),
            "ΔAx = Δ + Ax·(Δt − Δ)",
            format!(
                "{} + {} × ({} − {})",
                n(f.sin_torsion),
                n(ax),
                n(con),
                n(f.sin_torsion)
            ),
            con_ax,
            "",
            TORSION_AMPLIFICADA,
        ));
        pasos.push(paso(
            &format!("Parte del límite en {d}"),
            "ΔAx / Δa",
            format!(
                "{} / {}; {}",
                n(con_ax),
                n(limite.fraccion),
                limite.de_donde_sale
            ),
            100.0 * con_ax / limite.fraccion,
            "%",
            ADMISIBLE,
        ));
    }
    pasos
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
    let filas: Vec<FilaDeDeriva> = columnas
        .tramos
        .iter()
        .filter_map(|t| datos.de_tramo(t))
        .collect();
    let sin_datos = columnas.tramos.len() - filas.len();
    if sin_datos > 0 {
        let _: Option<()> = r.falta(
            &dato,
            format!(
                "{sin_datos} de los {} tramos de columna no tienen el desplazamiento modal de sus \
                 nudos",
                columnas.tramos.len()
            ),
            "tabla «Joint Displacements» de ETABS, con todos los nudos en el caso modal",
        );
    }
    let contraste = contrastar(datos, columnas, r);
    if contraste.is_none() {
        r.avisar(format!(
            "En {d} no se pudo comprobar el CQC propio con los desplazamientos del caso espectral \
             «{}»: el libro no los trae. La escala de los modos sí se midió con el cortante en la \
             base.",
            datos.espectral.caso
        ));
    }
    let por_piso = por_piso(&filas);
    let mayor = por_piso
        .iter()
        .max_by(|a, b| a.la_que_rige().total_cmp(&b.la_que_rige()))
        .cloned();
    let completo = sin_datos == 0 && mayor.as_ref().is_some_and(|f| f.con_ax.is_some());
    if mayor.is_some() && sin_datos == 0 && !completo {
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
    let donde_se_mide = match con_h1 {
        Some(true) => "En todas las columnas, que incluyen las de los bordes: hay irregularidad \
                       H-1 y 2.10.8.1.19 pide la mayor diferencia en cualquier borde."
            .to_owned(),
        Some(false) => "En todas las columnas. Sin irregularidad H-1, 2.10.8.1.18 permite medir \
                        entre los centros de masa de los pisos, que da igual o menos; no se usó: \
                        la columna que más se mueve está del lado seguro."
            .to_owned(),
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
        tramos: columnas.tramos.len(),
        columnas_sin_piso_al_pie: columnas.sin_piso_al_pie,
        contraste_con_el_caso_espectral: contraste,
        mayor,
        por_piso,
        notas: datos.espectral.notas.clone(),
    }
}
