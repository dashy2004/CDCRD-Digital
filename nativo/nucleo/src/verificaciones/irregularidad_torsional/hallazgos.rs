//! Consecuencias reglamentarias del CIT y veredicto final.

use super::Maximo;
use serde_json::{json, Value};

/// 2.10.4.1.2.2: categorías en que la irregularidad extrema está prohibida.
const CDS_RESTRINGIDAS: [&str; 3] = ["D", "E", "F"];
/// 2.10.4.1.1 y 2.10.8.1.14: categorías en que H-1 trae requisitos adicionales.
const CDS_CON_REQUISITOS_H1: [&str; 4] = ["C", "D", "E", "F"];
const CDS_VALIDAS: [&str; 6] = ["A", "B", "C", "D", "E", "F"];

fn hallazgo(nivel: &str, texto: &str, clausula: &str) -> Value {
    json!({"nivel": nivel, "texto": texto, "clausula": clausula})
}

/// Direcciones que cumplen la condición, en orden alfabético.
fn direcciones(maximos: &[Maximo], condicion: impl Fn(&Maximo) -> bool) -> Vec<&str> {
    let mut lista: Vec<&str> = maximos
        .iter()
        .filter(|m| condicion(m))
        .map(|m| m.direccion.as_str())
        .collect();
    lista.sort_unstable();
    lista
}

pub(super) fn listar(maximos: &[Maximo], cds: &str, unifamiliar: bool) -> Vec<Value> {
    let extremas = direcciones(maximos, |m| m.extrema);
    let sobre_tope = direcciones(maximos, |m| m.excede_tope);
    let mut hallazgos = por_h1(maximos, cds);
    hallazgos.extend(por_extrema(&extremas, cds, unifamiliar));
    if !sobre_tope.is_empty() {
        let en_tope = sobre_tope.join(", ");
        hallazgos.push(hallazgo(
            "PROHIBIDO",
            &format!("CIT excede 1.60 en {en_tope}. El coeficiente no puede exceder 1.60 en ningun caso."),
            "CDCRD T2 2.10.4.1.2.1",
        ));
    }
    if extremas.len() >= 2 {
        hallazgos.push(hallazgo(
            "REQUISITO",
            "Irregularidad torsional extrema en ambas direcciones: el factor de redundancia \
             rho se toma igual a 1.3.",
            "CDCRD T2 2.10.4.1.2.3",
        ));
    }
    hallazgos
}

/// Requisitos que trae H-1 en CDS C a F (Tabla 12, 2.10.4.1.1 y 2.10.8.1.14).
fn por_h1(maximos: &[Maximo], cds: &str) -> Vec<Value> {
    let h1 = direcciones(maximos, |m| m.h1);
    if h1.is_empty() || !CDS_CON_REQUISITOS_H1.contains(&cds) {
        return Vec::new();
    }
    let en_h1 = h1.join(", ");
    let amplificacion = format!(
        "Irregularidad horizontal H-1 en {en_h1}. En CDS C a F las fuerzas de diseno en \
         las conexiones del diafragma con elementos verticales y colectores se \
         amplifican 25%."
    );
    let torsion_accidental =
        "Con H-1 y CDS C a F, el momento de torsion accidental de cada nivel se multiplica por Ax.";
    vec![
        hallazgo(
            "REQUISITO",
            &amplificacion,
            "CDCRD T2 Tabla 12 H-1 y 2.10.4.1.1",
        ),
        hallazgo("REQUISITO", torsion_accidental, "CDCRD T2 2.10.8.1.14"),
    ]
}

/// 2.10.4.1.2.2: la extrema está prohibida en CDS D, E y F, salvo vivienda
/// unifamiliar de hasta dos niveles; fuera de eso queda como advertencia.
fn por_extrema(extremas: &[&str], cds: &str, unifamiliar: bool) -> Option<Value> {
    if extremas.is_empty() {
        return None;
    }
    let en_extremas = extremas.join(", ");
    let (nivel, texto) = if CDS_RESTRINGIDAS.contains(&cds) && !unifamiliar {
        let texto = format!(
            "Irregularidad torsional extrema en {en_extremas} con CDS {cds}. No se permiten \
             estructuras con irregularidad torsional extrema en las categorias D, E o F, \
             salvo viviendas unifamiliares de hasta dos niveles. La estructura debe \
             cambiarse, no ajustarse."
        );
        ("PROHIBIDO", texto)
    } else {
        let texto = format!(
            "Irregularidad torsional extrema en {en_extremas}. Verificar la aplicabilidad \
             de la prohibicion segun la CDS y el uso."
        );
        ("ADVERTENCIA", texto)
    };
    Some(hallazgo(nivel, &texto, "CDCRD T2 2.10.4.1.2.2"))
}

/// Lo que decide el veredicto, ya resumido.
pub(super) struct Situacion<'a> {
    pub cds: &'a str,
    pub ecc_accidental: bool,
    pub diafragma_flexible: bool,
    pub maximos: &'a [Maximo],
    pub hallazgos: &'a [Value],
    pub hay_cit_indefinido: bool,
    pub hay_descartados: bool,
    /// `h1_por_resistencia` es exactamente `false`: se descartó el otro
    /// disparador de H-1 (concentración de resistencia lateral, Tabla 12).
    pub h1_por_resistencia_descartada: bool,
}

/// Veredicto y nota. Un dato que falte nunca llega a CUMPLE.
pub(super) fn veredicto(s: &Situacion) -> (&'static str, &'static str) {
    if s.diafragma_flexible {
        return (
            "NO APLICA",
            "Diafragma declarado flexible y comprobado: la irregularidad torsional no es \
             aplicable (2.10.8.1.13). No se emite veredicto.",
        );
    }
    if !s.ecc_accidental {
        return (
            "INCOMPLETO",
            "El analisis NO incluye la excentricidad accidental del 5% exigida por 2.10.8.1.10 \
             para evaluar el CIT. El cociente calculado no es valido y puede variar al incluirla. \
             Repetir con EccenRatio = 0.05 en ambos signos antes de dar el resultado por bueno.",
        );
    }
    if s.hallazgos.iter().any(|h| h["nivel"] == "PROHIBIDO") {
        return (
            "NO CUMPLE",
            "Hay al menos una condicion prohibida por el reglamento.",
        );
    }
    let hay_direccion = |d: &str| s.maximos.iter().any(|m| m.direccion == d);
    let falta_dato = s.hay_cit_indefinido
        || s.maximos
            .iter()
            .any(|m| m.clasificacion.starts_with("INDETERMINADA"))
        || !(hay_direccion("X") && hay_direccion("Y"))
        || s.hay_descartados
        || !CDS_VALIDAS.contains(&s.cds)
        || (!s.maximos.iter().any(|m| m.h1) && !s.h1_por_resistencia_descartada);
    if falta_dato {
        return (
            "INCOMPLETO",
            "Hay CIT indefinido, sin clase textual, direccion no identificada, falta descartar \
             H-1 por concentracion de resistencia lateral o no hay datos utiles; revisar pisos y \
             casos.",
        );
    }
    if !s.hallazgos.is_empty() {
        return (
            "CUMPLE CON REQUISITOS ADICIONALES",
            "La estructura es admisible pero arrastra los requisitos listados.",
        );
    }
    if s.maximos.iter().any(|m| m.h1) {
        return (
            "CUMPLE",
            "H-1 esta presente (CIT > 1.20); en CDS A o B no trae requisitos adicionales.",
        );
    }
    (
        "CUMPLE",
        "CIT <= 1.20 en todos los pisos y ambas direcciones.",
    )
}
