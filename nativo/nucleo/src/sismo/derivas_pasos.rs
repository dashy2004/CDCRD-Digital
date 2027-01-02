//! Los pasos de la mayor deriva de una dirección, para escribirlos como ejemplo en la memoria.

use super::derivas::{Datos, FilaDeDeriva};
use super::derivas_resumen::ADMISIBLE;
use super::limite::Limite;
use super::pasos::{cita, n, paso, Cita, Paso};

const DESPLAZAMIENTO: Cita = cita("2.10.8.1.17", "ecuación 32", 78);
const MODO_A_MODO: Cita = cita("2.10.8.2.1.5", "", 80);
const TORSION_ESTATICA: Cita = cita("2.10.8.2.1.9", "", 81);
const TORSION_AMPLIFICADA: Cita = cita("2.10.8.2.1.10", "", 81);

pub(super) fn pasos_de(datos: &Datos, f: &FilaDeDeriva, limite: &Limite) -> Vec<Paso> {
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
            "Δ = Cd·f·δe / (Ie·h), con f el factor de escala de las derivas (2.10.8.2.1.7)",
            format!(
                "{} × {} × {} mm / ({} m × 1000)",
                n(datos.cd_sobre_ie),
                n(f.factor_de_escala),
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
