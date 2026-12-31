//! Resultados del análisis: reacciones, modos, cortantes y derivas.

use super::super::numeros::{fijo, o_falta};
use super::super::Generador;
use super::reacciones::frase_de_escala;
use super::{centradas, deriva, enumerar, Edificio};
use crate::bloques::{casos_para, modos_de, Papel};

/// Participación de masa acumulada mínima.
const MASA_MINIMA: f64 = 0.90;
const MODOS_EN_TABLA: usize = 12;

impl Generador<'_> {
    pub(super) fn resultados_del_analisis(&mut self, ed: &Edificio) {
        self.subseccion("Reacciones en la base");
        self.reacciones(ed);
        self.contrastar_estatico_y_espectral(ed);
        self.subseccion("Modos de vibración");
        self.modos(ed);
        self.subseccion("Cortantes y derivas por nivel");
        self.cortantes_y_derivas(ed);
    }

    /// Una tabla por caso modal: los modos de dos casos no se suman.
    fn modos(&mut self, ed: &Edificio) {
        let casos = ed.papeles.de(Papel::Modal);
        if ed.e.casos_modales.is_empty() || casos.is_empty() {
            self.modos_del_caso(ed, None);
        }
        for caso in casos.iter().filter(|_| !ed.e.casos_modales.is_empty()) {
            self.modos_del_caso(ed, Some(caso));
        }
        let todos = casos_para(ed.e, Papel::Modal);
        if todos.len() > 1 && ed.bloque.casos.modal.is_empty() {
            self.observar(
                ed,
                format!(
                    "el modelo tiene {} casos modales ({}) y la memoria usa {}. Para usar otro, declárelo en el \
                     bloque, así: \"casos\": {{\"modal\": \"…\"}}.",
                    todos.len(),
                    todos.join(", "),
                    enumerar(casos)
                ),
            );
        }
    }

    fn modos_del_caso(&mut self, ed: &Edificio, caso: Option<&String>) {
        let modos = modos_de(ed.e, caso);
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
        let titulo = match caso {
            Some(c) if ed.papeles.de(Papel::Modal).len() > 1 => {
                format!("Períodos y participación de masa — {c}")
            }
            _ => "Períodos y participación de masa".to_owned(),
        };
        self.tabla_o(
            &titulo,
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
            self.masa_participante(ed, modos.len(), ultimo.suma_ux, ultimo.suma_uy);
        }
    }

    fn masa_participante(&mut self, ed: &Edificio, modos: usize, ux: f64, uy: f64) {
        let bajas: Vec<String> = [("UX", ux), ("UY", uy)]
            .iter()
            .filter(|(_, masa)| *masa < MASA_MINIMA)
            .map(|(eje, masa)| format!("Σ{eje} = {} %", fijo(masa * 100.0, 1)))
            .collect();
        if bajas.is_empty() {
            return;
        }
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
        let (x, y) = (Papel::EspectralX, Papel::EspectralY);
        let filas: Vec<Vec<String>> = e
            .stories
            .iter()
            .filter_map(|(nivel, _)| {
                let cortante = |papel: Papel, eje: usize| {
                    let casos = ed.papeles.de(papel).iter();
                    let valores = casos.filter_map(|c| {
                        let leido = e.shear.get(&format!("{nivel}|{c}"))?;
                        Some(leido[eje] * ed.papeles.factor(c))
                    });
                    valores.reduce(f64::max)
                };
                let deriva = |papel, eje| deriva(e, ed.papeles, papel, eje, Some(nivel.as_str()));
                let (vx, vy) = (cortante(x, 0), cortante(y, 1));
                let (dx, dy) = (deriva(x, "X"), deriva(y, "Y"));
                [vx, vy, dx, dy].iter().any(Option::is_some).then(|| {
                    vec![
                        nivel.clone(),
                        ed.s.fuerza().o_falta(vx, 2),
                        ed.s.fuerza().o_falta(vy, 2),
                        o_falta(dx, 6),
                        o_falta(dy, 6),
                    ]
                })
            })
            .collect();
        let (ex, ey) = (ed.papeles.rotulo(x), ed.papeles.rotulo(y));
        let titulos = [
            format!("Vx por {ex} ({})", ed.s.fuerza().unidad),
            format!("Vy por {ey} ({})", ed.s.fuerza().unidad),
            format!("Deriva X por {ex}"),
            format!("Deriva Y por {ey}"),
        ];
        let columnas = centradas([
            ("Nivel", 3.0),
            (&titulos[0], 3.5),
            (&titulos[1], 3.5),
            (&titulos[2], 3.6),
            (&titulos[3], 3.6),
        ]);
        self.tabla_o(
            "Cortante de piso y deriva de entrepiso (casos espectrales)",
            &columnas,
            &filas,
            9.0,
            &format!(
                "El reporte no trae cortantes ni derivas de los casos espectrales «{ex}» y «{ey}»."
            ),
        );
        if !filas.is_empty() {
            self.nota(
                "Cortante en la base del nivel y deriva máxima (Δ/h) para los casos espectrales (valores elásticos \
                 reducidos). «—»: el reporte no lista deriva en esa dirección.",
            );
            if let Some(escala) = frase_de_escala(ed) {
                self.nota(&escala);
            }
            for papel in [x, y] {
                if let varios @ [_, _, ..] = ed.papeles.de(papel) {
                    let (rotulo, casos) = (ed.papeles.rotulo(papel), enumerar(varios));
                    self.nota(&format!("Por {rotulo}: el mayor de {casos}."));
                }
            }
        }
    }
}
