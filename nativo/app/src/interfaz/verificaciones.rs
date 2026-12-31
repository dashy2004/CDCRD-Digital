//! Vista de verificaciones: entrada en JSON a la izquierda, veredicto y chequeos a la derecha.

use cdcrd_nucleo::datos::leer_json;
use cdcrd_nucleo::verificaciones::{titulo, veredicto, verificar, NOMBRES};
use eframe::egui::{self, Frame, Margin, RichText, ScrollArea, Stroke, TextEdit, Ui};
use serde_json::Value;

use super::estilo;

/// Entradas de ejemplo, en el mismo orden que `NOMBRES`.
const EJEMPLOS: [&str; 6] = [
    include_str!("../../../ejemplos/deriva.json"),
    include_str!("../../../ejemplos/masa-modal.json"),
    include_str!("../../../ejemplos/cortante-dinamico.json"),
    include_str!("../../../ejemplos/zapata.json"),
    include_str!("../../../ejemplos/irregularidad-torsional.json"),
    include_str!("../../../ejemplos/irregularidades-verticales.json"),
];

pub struct Estado {
    elegida: usize,
    entrada: String,
    resultado: Result<Value, String>,
}

impl Default for Estado {
    fn default() -> Self {
        Self::de_ejemplo(0)
    }
}

impl Estado {
    fn de_ejemplo(i: usize) -> Self {
        let mut e = Self {
            elegida: i,
            entrada: EJEMPLOS[i].to_owned(),
            resultado: Err(String::new()),
        };
        e.calcular();
        e
    }

    /// Se recalcula con cada tecla: el cálculo tarda mucho menos que un cuadro de pantalla.
    fn calcular(&mut self) {
        self.resultado = match serde_json::from_str(&self.entrada) {
            Ok(v) => verificar(NOMBRES[self.elegida], &v)
                .ok_or_else(|| "verificación no disponible".to_owned()),
            Err(e) => Err(format!("La entrada no es un JSON válido: {e}")),
        };
    }

    pub fn mostrar(&mut self, ui: &mut Ui) {
        self.selector(ui);
        ui.add_space(8.0);
        ui.columns(2, |c| {
            self.editor(&mut c[0]);
            self.chequeos(&mut c[1]);
        });
    }

    fn selector(&mut self, ui: &mut Ui) {
        ui.horizontal_wrapped(|ui| {
            for (i, nombre) in NOMBRES.iter().enumerate() {
                let texto = titulo(nombre).unwrap_or(nombre);
                if ui.selectable_label(self.elegida == i, texto).clicked() && self.elegida != i {
                    *self = Self::de_ejemplo(i);
                }
            }
        });
    }

    fn editor(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("Entrada")
                    .size(14.0)
                    .strong()
                    .color(estilo::ACENTO),
            );
            if ui.button("Abrir JSON…").clicked() {
                self.abrir();
            }
            if ui.button("Ejemplo").clicked() {
                *self = Self::de_ejemplo(self.elegida);
            }
        });
        ScrollArea::both()
            .id_salt("entrada")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                let campo = TextEdit::multiline(&mut self.entrada)
                    .code_editor()
                    .desired_width(f32::INFINITY);
                if ui.add(campo).changed() {
                    self.calcular();
                }
            });
    }

    fn abrir(&mut self) {
        let Some(ruta) = rfd::FileDialog::new()
            .add_filter("JSON", &["json"])
            .pick_file()
        else {
            return;
        };
        match leer_json(&ruta) {
            Ok(v) => {
                self.entrada = format!("{v:#}");
                self.calcular();
            }
            Err(e) => self.resultado = Err(e.to_string()),
        }
    }

    fn chequeos(&self, ui: &mut Ui) {
        let r = match &self.resultado {
            Ok(r) => r,
            Err(e) => {
                ui.label(RichText::new(e).color(estilo::MAL));
                return;
            }
        };
        let veredicto = veredicto(r).unwrap_or("INCOMPLETO");
        let color = estilo::color_de_estado(veredicto);
        ui.label(RichText::new(veredicto).size(24.0).strong().color(color));
        ScrollArea::vertical()
            .id_salt("chequeos")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for c in r["chequeos"].as_array().into_iter().flatten() {
                    tarjeta(ui, c);
                }
            });
    }
}

fn tarjeta(ui: &mut Ui, c: &Value) {
    let estado = c["estado"].as_str().unwrap_or("INCOMPLETO");
    Frame::new()
        .fill(estilo::PANEL)
        .stroke(Stroke::new(1.0, estilo::LINEA))
        .corner_radius(6.0)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal(|ui| {
                ui.label(RichText::new(nombre_del_chequeo(c)).strong());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    ui.label(
                        RichText::new(estado)
                            .strong()
                            .color(estilo::color_de_estado(estado)),
                    );
                });
            });
            let numeros = numeros_del_chequeo(c);
            if !numeros.is_empty() {
                ui.label(numeros);
            }
            for clave in ["motivo", "nota"] {
                if let Some(t) = c[clave].as_str() {
                    ui.label(RichText::new(t).color(estilo::GRIS));
                }
            }
            if let Some(t) = c["clausula"].as_str() {
                ui.label(RichText::new(t).size(12.0).color(estilo::GRIS));
            }
        });
}

/// Cada verificación identifica sus filas con campos distintos; se unen los que traiga.
fn nombre_del_chequeo(c: &Value) -> String {
    let partes: Vec<String> = ["chequeo", "irregularidad", "piso", "direccion", "caso"]
        .iter()
        .filter_map(|k| c[*k].as_str())
        .map(str::to_owned)
        .collect();
    if partes.is_empty() {
        "Entrada".to_owned()
    } else {
        partes.join(" · ")
    }
}

fn numeros_del_chequeo(c: &Value) -> String {
    let unidad = c["unidad"].as_str().unwrap_or_default();
    let con_unidad = |k: &str| c[k].as_f64().map(|v| format!("{} {unidad}", cifra(v)));
    let partes: Vec<String> = [
        con_unidad("demanda").map(|v| format!("Demanda {v}")),
        con_unidad("capacidad").map(|v| format!("Capacidad {v}")),
        c["ratio"].as_f64().map(|v| format!("Relación {v:.3}")),
        c["factor_requerido"]
            .as_f64()
            .map(|v| format!("Factor requerido {v:.3}")),
    ]
    .into_iter()
    .flatten()
    .collect();
    partes.join("   ·   ")
}

fn cifra(v: f64) -> String {
    if v.abs() >= 100.0 {
        format!("{v:.1}")
    } else {
        format!("{v:.4}")
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cada_ejemplo_pertenece_a_su_verificacion() {
        for (i, nombre) in NOMBRES.iter().enumerate() {
            let r = Estado::de_ejemplo(i).resultado.unwrap();
            let evaluados = r["chequeos"]
                .as_array()
                .unwrap()
                .iter()
                .filter(|c| c["estado"] != "INCOMPLETO")
                .count();
            assert!(evaluados > 0, "{nombre}: {r:#}");
        }
    }

    #[test]
    fn una_entrada_rota_lo_dice_sin_caerse() {
        let mut e = Estado {
            entrada: "{".into(),
            ..Estado::default()
        };
        e.calcular();
        assert!(e.resultado.unwrap_err().contains("JSON"));
    }
}
