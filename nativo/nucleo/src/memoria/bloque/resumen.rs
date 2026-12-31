//! Lo que el primer capítulo dice de los bloques: de dónde salen y sus indicadores.

use super::super::numeros::{o_falta, FALTA};
use super::super::{o_guion, Generador};
use super::{centradas, maximo, niveles_con_masa, programa};
use crate::bloques::Bloque;
use crate::etabs::Etabs;

struct Resumen {
    niveles: usize,
    peso: Option<f64>,
    periodo: Option<f64>,
    cortantes: [Option<f64>; 2],
    derivas: [Option<f64>; 2],
    /// Relación P-M-M máxima en columnas.
    relacion: Option<f64>,
    /// Verificaciones de nudo por encima de 1.00; `None` si no hay nudos diseñados.
    nudos: Option<usize>,
}

impl Resumen {
    fn de(e: &Etabs) -> Self {
        let deriva = |final_de_clave: &str| {
            let del_caso = e.drift.iter().filter(|(k, _)| k.ends_with(final_de_clave));
            del_caso.map(|(_, d)| *d).reduce(f64::max)
        };
        let nudos: usize = e.joint.values().map(|j| j.bc_gt1 + j.js_gt1).sum();
        Self {
            niveles: niveles_con_masa(e),
            peso: e.auto_seis.get("Qx").and_then(|q| q.w),
            periodo: e.modal.first().map(|m| m.periodo),
            cortantes: [
                e.base.get("Ex").and_then(|r| maximo(r, |x| x.fx)),
                e.base.get("Ey").and_then(|r| maximo(r, |x| x.fy)),
            ],
            derivas: [deriva("|Ex|X"), deriva("|Ey|Y")],
            relacion: e.col.values().filter_map(|c| c.relacion()).reduce(f64::max),
            nudos: (!e.joint.is_empty()).then_some(nudos),
        }
    }

    fn por_revisar(&self) -> bool {
        self.nudos.is_some_and(|n| n > 0) || self.relacion.is_some_and(|r| r > 1.0)
    }

    fn fila(&self, nombre: &str) -> Vec<String> {
        let nudos = self.nudos.map(|n| n.to_string());
        vec![
            nombre.replace("Bloque ", ""),
            self.niveles.to_string(),
            o_falta(self.peso, 0),
            o_falta(self.periodo, 3),
            o_falta(self.cortantes[0], 1),
            o_falta(self.cortantes[1], 1),
            o_falta(self.derivas[0], 5),
            o_falta(self.derivas[1], 5),
            o_falta(self.relacion, 3),
            nudos.unwrap_or_else(|| FALTA.to_owned()),
        ]
    }
}

/// Filas de la tabla de trazabilidad: las hojas de cálculo que haya y el modelo.
pub(in crate::memoria) fn origen(b: &Bloque) -> Vec<Vec<String>> {
    let hojas: Vec<&str> = [
        (
            "espectro",
            b.espectro.is_empty() && b.tabla_espectro.is_empty(),
        ),
        ("torsión", b.torsion.is_empty()),
        ("Art. 38", b.art38.is_empty()),
        ("cuasiestático", b.cuasi.is_empty()),
    ]
    .iter()
    .filter(|(_, falta)| !falta)
    .map(|(hoja, _)| *hoja)
    .collect();
    let de_hojas = (!hojas.is_empty()).then(|| {
        vec![
            format!("{} — {}", b.nombre, hojas.join(", ")),
            "Hoja de cálculo (Excel)".to_owned(),
            FALTA.to_owned(),
        ]
    });
    let del_modelo = vec![
        format!("{} — análisis y diseño", b.nombre),
        programa(&b.etabs).to_owned(),
        o_guion(&b.etabs.modelo).to_owned(),
    ];
    de_hojas.into_iter().chain([del_modelo]).collect()
}

impl Generador<'_> {
    pub(in crate::memoria) fn resumen_de_bloques(&mut self) {
        let resumenes: Vec<(&str, Resumen)> = self
            .datos
            .bloques
            .iter()
            .map(|b| (b.nombre.as_str(), Resumen::de(&b.etabs)))
            .collect();
        let filas: Vec<Vec<String>> = resumenes.iter().map(|(n, r)| r.fila(n)).collect();
        let sombreadas: Vec<usize> = (0..resumenes.len())
            .filter(|i| resumenes[*i].1.por_revisar())
            .collect();
        let columnas = centradas([
            ("Bloque", 1.3),
            ("Niveles con masa", 1.6),
            ("W (ton)", 1.7),
            ("T modo 1 (s)", 1.7),
            ("V base Ex (ton)", 1.9),
            ("V base Ey (ton)", 1.9),
            ("Deriva máx. X", 1.9),
            ("Deriva máx. Y", 1.9),
            ("P-M-M máx.", 1.7),
            ("Nudos > 1.00", 1.6),
        ]);
        self.tabla_sombreada(
            "Indicadores principales del análisis y diseño en ETABS",
            &columnas,
            &filas,
            8.5,
            &sombreadas,
        );
        self.nota(
            "W: peso sísmico usado por ETABS. Derivas elásticas de entrepiso para los casos espectrales. P-M-M: relación \
             demanda/capacidad máxima en columnas. Nudos > 1.00: verificaciones de nudo (capacidad viga/columna o \
             cortante) por encima de 1.00; las filas sombreadas se detallan en el capítulo de observaciones.",
        );
    }
}
