//! Resultados del análisis: reacciones, modos, cortantes y derivas.

use super::super::numeros::{fijo, lista, o_falta};
use super::super::piezas::Columna;
use super::super::Generador;
use super::{centradas, maximo, Edificio};
use crate::docx::Alineacion::{Centro, Izquierda};

/// Casos cuyas reacciones se muestran, en este orden.
const CASOS: [&str; 7] = ["Dead", "Live", "LiveT", "Ex", "Ey", "Qx", "QY"];
const ESPECTRALES: [&str; 2] = ["Ex", "Ey"];
/// Así escribe ETABS el tipo de un caso espectral, en la API y en las tablas.
const TIPO_ESPECTRAL: &str = "Spec";
/// Participación de masa acumulada mínima.
const MASA_MINIMA: f64 = 0.90;
const MODOS_EN_TABLA: usize = 12;

impl Generador<'_> {
    pub(super) fn resultados_del_analisis(&mut self, ed: &Edificio) {
        self.subseccion("Reacciones en la base");
        self.reacciones(ed);
        self.subseccion("Modos de vibración");
        self.modos(ed);
        self.subseccion("Cortantes y derivas por nivel");
        self.cortantes_y_derivas(ed);
    }

    fn reacciones(&mut self, ed: &Edificio) {
        let base = &ed.e.base;
        let tipo = |caso: &str| {
            // Si un caso se repite, vale el último.
            let mut iguales = ed.e.cases.iter().rev().filter(|(n, _)| n == caso);
            iguales.next().map(|(_, t)| t.clone()).unwrap_or_default()
        };
        let filas: Vec<Vec<String>> = CASOS
            .iter()
            .filter_map(|caso| {
                let pasos = base.get(*caso).filter(|p| !p.is_empty())?;
                Some(vec![
                    (*caso).to_owned(),
                    tipo(caso),
                    o_falta(maximo(pasos, |r| r.fx), 2),
                    o_falta(maximo(pasos, |r| r.fy), 2),
                    o_falta(maximo(pasos, |r| r.fz), 2),
                ])
            })
            .collect();
        let columnas: [Columna; 5] = [
            ("Caso", 2.6, Izquierda),
            ("Tipo", 5.0, Izquierda),
            ("|FX| (ton)", 3.2, Centro),
            ("|FY| (ton)", 3.2, Centro),
            ("FZ (ton)", 3.2, Centro),
        ];
        self.tabla_o(
            "Reacciones totales en la base por caso de carga",
            &columnas,
            &filas,
            9.0,
            "Ninguno de los casos con reacciones en la base tiene un nombre que la memoria reconozca.",
        );
        let otros: Vec<&String> = base
            .keys()
            .filter(|k| !CASOS.contains(&k.as_str()))
            .collect();
        if !otros.is_empty() {
            self.nota(&format!(
                "El reporte trae además las reacciones de {} caso(s) que la tabla no muestra: {}.",
                otros.len(),
                lista(&otros)
            ));
        }
        self.avisar_sin_espectrales(ed);
    }

    /// Las tablas buscan los casos espectrales por su nombre de costumbre.
    fn avisar_sin_espectrales(&mut self, ed: &Edificio) {
        let faltan: Vec<String> = ESPECTRALES
            .iter()
            .filter(|c| !ed.e.base.contains_key(**c))
            .map(|c| format!("«{c}»"))
            .collect();
        if faltan.is_empty() {
            return;
        }
        let propios: Vec<&String> =
            ed.e.cases
                .iter()
                .filter(|(_, tipo)| tipo.contains(TIPO_ESPECTRAL))
                .map(|(nombre, _)| nombre)
                .collect();
        let hay = if propios.is_empty() {
            "El modelo no declara casos espectrales".to_owned()
        } else {
            format!("Los casos espectrales del modelo son: {}", lista(&propios))
        };
        self.observar(ed, format!(
            "el reporte no trae el caso espectral {}, que es el nombre que busca la memoria: su cortante en la base, sus \
             cortantes de piso y sus derivas salen como «—» o sin fila. {hay}.",
            faltan.join(" ni ")
        ));
    }

    fn modos(&mut self, ed: &Edificio) {
        let modos = &ed.e.modal;
        let filas: Vec<Vec<String>> = modos
            .iter()
            .take(MODOS_EN_TABLA)
            .map(|m| {
                let participacion = [m.ux, m.uy, m.rz, m.suma_ux, m.suma_uy];
                [m.modo.to_string(), fijo(m.periodo, 3)]
                    .into_iter()
                    .chain(participacion.map(|x| fijo(x, 4)))
                    .collect()
            })
            .collect();
        let columnas = centradas([
            ("Modo", 1.8),
            ("Período (s)", 2.8),
            ("UX", 2.5),
            ("UY", 2.5),
            ("RZ", 2.5),
            ("Σ UX", 2.5),
            ("Σ UY", 2.6),
        ]);
        self.tabla_o(
            "Períodos y participación de masa",
            &columnas,
            &filas,
            9.0,
            "Los datos del modelo no traen los modos de vibración.",
        );
        if let Some(ultimo) = modos.last() {
            self.nota(&format!(
                "Se muestran {} de {} modos. Con todos los modos: ΣUX = {}, ΣUY = {}.",
                filas.len(),
                modos.len(),
                fijo(ultimo.suma_ux, 4),
                fijo(ultimo.suma_uy, 4)
            ));
            self.masa_participante(ed, ultimo.suma_ux, ultimo.suma_uy);
        }
    }

    fn masa_participante(&mut self, ed: &Edificio, ux: f64, uy: f64) {
        let bajas: Vec<String> = [("UX", ux), ("UY", uy)]
            .iter()
            .filter(|(_, masa)| *masa < MASA_MINIMA)
            .map(|(eje, masa)| format!("Σ{eje} = {} %", fijo(masa * 100.0, 1)))
            .collect();
        if bajas.is_empty() {
            return;
        }
        let modos = ed.e.modal.len();
        self.alerta(&format!(
            "La participación de masa acumulada queda por debajo del {} %: {}. Con los {modos} modos del modelo no se \
             alcanza el mínimo en esa dirección.",
            fijo(MASA_MINIMA * 100.0, 0),
            bajas.join(" y ")
        ));
        self.observar(ed, format!(
            "la masa participante acumulada con los {modos} modos del reporte es ΣUX = {} y ΣUY = {} (referencia usual: \
             90 %).",
            fijo(ux, 4),
            fijo(uy, 4)
        ));
    }

    fn cortantes_y_derivas(&mut self, ed: &Edificio) {
        let e = ed.e;
        let filas: Vec<Vec<String>> = e
            .stories
            .iter()
            .filter_map(|(nivel, _)| {
                let cortante = |caso: &str, eje: usize| {
                    let v = e.shear.get(&format!("{nivel}|{caso}"))?;
                    Some(v[eje])
                };
                let deriva = |caso: &str, eje: &str| {
                    let clave = format!("{nivel}|{caso}|{eje}");
                    e.drift.get(&clave).copied()
                };
                let (vx, vy) = (cortante("Ex", 0), cortante("Ey", 1));
                let (dx, dy) = (deriva("Ex", "X"), deriva("Ey", "Y"));
                [vx, vy, dx, dy].iter().any(Option::is_some).then(|| {
                    vec![
                        nivel.clone(),
                        o_falta(vx, 2),
                        o_falta(vy, 2),
                        o_falta(dx, 6),
                        o_falta(dy, 6),
                    ]
                })
            })
            .collect();
        let columnas = centradas([
            ("Nivel", 3.0),
            ("Vx por Ex (ton)", 3.5),
            ("Vy por Ey (ton)", 3.5),
            ("Deriva X por Ex", 3.6),
            ("Deriva Y por Ey", 3.6),
        ]);
        self.tabla_o(
            "Cortante de piso y deriva de entrepiso (casos espectrales)",
            &columnas,
            &filas,
            9.0,
            "El reporte no trae cortantes ni derivas de los casos espectrales «Ex» y «Ey».",
        );
        if !filas.is_empty() {
            self.nota(
                "Cortante en la base del nivel y deriva máxima (Δ/h) para los casos espectrales ya escalados, tal como \
                 los reporta ETABS (valores elásticos reducidos). «—»: el reporte no lista deriva en esa dirección.",
            );
        }
    }
}
