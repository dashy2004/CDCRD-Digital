//! El giro de una dirección, resumido: el mayor CIT, su clase según las Tablas 12 y 13, el Ax
//! que se aplica y el aviso cuando el resultado queda pegado a un límite.

use super::giro::{FilaDeGiro, Giro, AX, CIT, CIT_EXTREMO, CIT_IRREGULAR, CIT_SIN_PROMEDIO};
use super::pasos::{acotado, cita, n, paso, Cita, Registro};
use super::Direccion;

const TABLA_12: Cita = cita("2.10.4.1", "Tablas 12 y 13", 62);
/// Cercanía a un límite, en tanto por uno, con que se avisa de que el resultado cambia de lado
/// con una diferencia muy pequeña.
const CERCA_DEL_LIMITE: f64 = 0.02;
/// Cercanía a un límite con que un CIT estimado no se clasifica en firme.
const MARGEN_DE_LA_ESTIMACION: f64 = 0.05;
const CIT_TOPE: f64 = 1.60;

/// Resume las filas de una dirección: el mayor CIT, su clase y el Ax que se aplica.
pub(super) fn resumir(
    d: Direccion,
    de_donde_sale: &'static str,
    filas: Vec<FilaDeGiro>,
    aplica_ax: bool,
    lectura_que_rige: String,
    estimacion: Option<String>,
    r: &mut Registro,
) -> Option<Giro> {
    let peor = |f: &FilaDeGiro| f.cit.max(f.cit_con_bordes_medios);
    let Some(mayor) = filas
        .iter()
        .max_by(|a, b| peor(a).total_cmp(&peor(b)))
        .cloned()
    else {
        // Ningún nivel entra: todos sus diafragmas son flexibles.
        return Some(Giro {
            direccion: d.letra(),
            de_donde_sale,
            filas,
            cit: 1.0,
            nivel: String::new(),
            clasificacion: "no aplica: todos los diafragmas son flexibles (2.10.8.1.13)",
            h1: false,
            extrema: false,
            ax_mayor: 1.0,
            ax_que_se_aplica: 1.0,
            cit_con_la_torsion_del_modelo: 1.0,
            ax_con_la_torsion_del_modelo: 1.0,
            cit_con_la_fuerza_de_encima: 1.0,
            cit_sin_la_fuerza_de_encima: 1.0,
            lectura_que_rige,
            de_cubierta: Vec::new(),
            de_losa_flexible: Vec::new(),
            notas: Vec::new(),
            pasos: Vec::new(),
        });
    };
    let cit = peor(&mayor);
    let (h1, extrema) = (cit > CIT_IRREGULAR, cit > CIT_EXTREMO);
    let clasificacion = match (h1, extrema) {
        (false, _) => "sin irregularidad torsional (CIT ≤ 1.20)",
        (true, false) => "irregularidad torsional moderada (1.20 < CIT ≤ 1.40)",
        (true, true) => "irregularidad torsional extrema (CIT > 1.40)",
    };
    let ax_mayor = filas.iter().map(|f| f.ax).fold(1.0, f64::max);
    let del_modelo = |de: fn(&FilaDeGiro) -> f64| filas.iter().map(de).fold(1.0, f64::max);
    let cit_del_modelo = del_modelo(|f| f.cit_con_la_torsion_del_modelo);
    let ax_del_modelo = del_modelo(|f| f.ax_con_la_torsion_del_modelo);
    let mut notas = Vec::new();
    // Con la torsión de algún nivel fuera de su sitio, o un caso escalado nivel por nivel, el
    // CIT es una estimación: pegado a un límite no se clasifica en firme.
    if let Some(razon) = &estimacion {
        notas.push(format!(
            "El CIT en {} es una estimación: {razon}; puede quedar corto. Lo exacto es una \
             corrida con la torsión accidental de cada nivel aplicada en ese nivel, cada grupo en \
             su caso («torsion_por_niveles»).",
            d.letra()
        ));
        for limite in [CIT_IRREGULAR, CIT_EXTREMO, CIT_TOPE] {
            if (cit / limite - 1.0).abs() <= MARGEN_DE_LA_ESTIMACION {
                let _: Option<()> = r.falta(
                    &format!("giro de la planta en {}", d.letra()),
                    format!(
                        "el CIT, {cit:.4}, es una estimación ({razon}) y queda a menos del 5 % \
                         del límite de {limite:.2}: no se clasifica en firme"
                    ),
                    "una corrida con la torsión accidental del 5 % de cada nivel aplicada en ese \
                     nivel, con sus «Joint Displacements» y «Story Forces», y \
                     «torsion_por_niveles» en el proyecto",
                );
            }
        }
    }
    if cit >= CIT_SIN_PROMEDIO {
        let nota = format!(
            "En {}, nivel «{}», torsión {}: uno de los dos bordes extremos retrocede tanto que el \
             promedio de las derivas de los extremos no queda del lado de la mayor. No hay \
             cociente que valga: la irregularidad torsional es extrema, el CIT se escribe como \
             {CIT_SIN_PROMEDIO} y pasa del tope de 1.60 de 2.10.4.1.2.1.",
            d.letra(),
            mayor.nivel,
            mayor.signo
        );
        r.avisar(nota.clone());
        notas.push(nota);
    }
    for limite in [CIT_IRREGULAR, CIT_EXTREMO] {
        let lecturas = [mayor.cit, mayor.cit_con_bordes_medios];
        let cruza = lecturas.iter().any(|x| (*x > limite) != (cit > limite));
        if (cit / limite - 1.0).abs() <= CERCA_DEL_LIMITE || cruza {
            let nota = format!(
                "En {}, el CIT mayor es {cit:.4} (nivel «{}», torsión {}) y el límite es {limite:.2}: \
                 está a un {:.2} % y el resultado cambia de lado con una diferencia muy pequeña. \
                 Con las cuatro esquinas da {:.4}; con el promedio de cada borde, {:.4}; con la \
                 torsión del modelo sin llevar al 5 %, {:.4}. No se lea como un cumple o un no \
                 cumple a secas.",
                d.letra(),
                mayor.nivel,
                mayor.signo,
                100.0 * (cit / limite - 1.0),
                mayor.cit,
                mayor.cit_con_bordes_medios,
                mayor.cit_con_la_torsion_del_modelo
            );
            r.avisar(nota.clone());
            notas.push(nota);
        }
    }
    let pasos = vec![
        paso(
            &format!(
                "CIT mayor en {}: nivel «{}», torsión {}",
                d.letra(),
                mayor.nivel,
                mayor.signo
            ),
            "CIT = Δmáx / Δprom",
            format!(
                "{} / {}; en mm, entre «{}» y «{}»",
                n(mayor.deriva_maxima_mm),
                n(mayor.deriva_promedio_mm),
                mayor.desde,
                mayor.nivel
            ),
            mayor.cit,
            "",
            CIT,
        ),
        paso(
            &format!("Ax del mismo nivel en {}", d.letra()),
            "1 ≤ Ax = (δmáx / 1.2·δprom)² ≤ 3",
            acotado(
                format!(
                    "({} / (1.2 × {}))²",
                    n(mayor.desplazamiento_maximo_mm),
                    n(mayor.desplazamiento_promedio_mm)
                ),
                (mayor.desplazamiento_maximo_mm / (1.2 * mayor.desplazamiento_promedio_mm)).powi(2),
                mayor.ax,
            ),
            mayor.ax,
            "",
            AX,
        ),
    ];
    if h1 {
        notas.push(format!(
            "Hay irregularidad H-1 en {} (Tablas 12 y 13, p. {} del PDF): las fuerzas de diseño de \
             las conexiones del diafragma con los elementos verticales y con los colectores se amplifican un \
             25 % (2.10.4.1.1), y la deriva se mide en los bordes (2.10.8.1.19).",
            d.letra(),
            TABLA_12.pagina_pdf
        ));
    }
    Some(Giro {
        direccion: d.letra(),
        de_donde_sale,
        cit,
        nivel: mayor.nivel.clone(),
        clasificacion,
        h1,
        extrema,
        ax_mayor,
        ax_que_se_aplica: if h1 && aplica_ax { ax_mayor } else { 1.0 },
        cit_con_la_fuerza_de_encima: del_modelo(|f| f.cit_con_la_fuerza_de_encima),
        cit_sin_la_fuerza_de_encima: del_modelo(|f| f.cit_sin_la_fuerza_de_encima),
        lectura_que_rige,
        de_cubierta: Vec::new(),
        de_losa_flexible: Vec::new(),
        cit_con_la_torsion_del_modelo: cit_del_modelo,
        ax_con_la_torsion_del_modelo: if cit_del_modelo > CIT_IRREGULAR && aplica_ax {
            ax_del_modelo
        } else {
            1.0
        },
        filas,
        notas,
        pasos,
    })
}
