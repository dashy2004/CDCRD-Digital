//! Ventana de CDCRD-Digital.

mod estilo;
mod memoria;
mod proyecto;
mod tabla;
mod verificaciones;

use std::path::PathBuf;

use cdcrd_nucleo::Resultado;
use eframe::egui::{self, CentralPanel, Frame, Margin, Panel, RichText, Ui};

use proyecto::Proyecto;

#[derive(Clone, Copy, PartialEq)]
enum Vista {
    Memoria,
    Verificaciones,
}

enum Mensaje {
    Bien(String),
    Error(String),
}

pub struct Aplicacion {
    vista: Vista,
    proyecto: Proyecto,
    memoria: memoria::Estado,
    verificaciones: verificaciones::Estado,
    mensaje: Option<Mensaje>,
}

impl Aplicacion {
    /// `rutas` son los archivos con los que se abre la ventana.
    pub fn nueva(ctx: &egui::Context, rutas: &[PathBuf]) -> Self {
        estilo::aplicar(ctx);
        let mut app = Self {
            vista: Vista::Memoria,
            proyecto: Proyecto::default(),
            memoria: memoria::Estado::default(),
            verificaciones: verificaciones::Estado::default(),
            mensaje: None,
        };
        app.abrir(rutas);
        app
    }

    pub fn en_verificaciones(mut self) -> Self {
        self.vista = Vista::Verificaciones;
        self
    }

    fn abrir(&mut self, rutas: &[PathBuf]) {
        if rutas.is_empty() {
            return;
        }
        let r = self.proyecto.abrir(rutas);
        self.informar(r, |_| None);
    }

    /// Muestra el error, o el texto que corresponda al resultado.
    fn informar<T>(&mut self, r: Resultado<T>, texto: impl FnOnce(T) -> Option<String>) {
        self.mensaje = match r {
            Ok(v) => texto(v).map(Mensaje::Bien),
            Err(e) => Some(Mensaje::Error(e.to_string())),
        };
    }

    fn barra(&mut self, ui: &mut Ui) {
        ui.horizontal(|ui| {
            ui.label(
                RichText::new("CDCRD")
                    .size(20.0)
                    .strong()
                    .color(estilo::ACENTO),
            );
            ui.add_space(12.0);
            for (vista, nombre) in [
                (Vista::Memoria, "Memoria de losas"),
                (Vista::Verificaciones, "Verificaciones"),
            ] {
                ui.selectable_value(&mut self.vista, vista, RichText::new(nombre).size(14.0));
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let version = concat!(
                    "v",
                    env!("CARGO_PKG_VERSION"),
                    " · en este equipo, sin internet"
                );
                ui.label(RichText::new(version).size(12.0).color(estilo::GRIS));
            });
        });
    }

    fn aviso(&mut self, ui: &mut Ui) {
        let Some(mensaje) = &self.mensaje else {
            return;
        };
        let (texto, color) = match mensaje {
            Mensaje::Bien(t) => (t, estilo::BIEN),
            Mensaje::Error(t) => (t, estilo::MAL),
        };
        let mut cerrar = false;
        ui.horizontal_wrapped(|ui| {
            cerrar = ui.button("Cerrar").clicked();
            ui.label(RichText::new(texto).color(color));
        });
        if cerrar {
            self.mensaje = None;
        }
    }
}

fn marco(fondo: egui::Color32, margen: i8) -> Frame {
    Frame::new().fill(fondo).inner_margin(Margin::same(margen))
}

impl eframe::App for Aplicacion {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        estilo::PANEL.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _marco: &mut eframe::Frame) {
        let soltados: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        self.abrir(&soltados);
        Panel::top("barra")
            .frame(marco(estilo::PANEL, 12))
            .show_separator_line(false)
            .show(ui, |ui| self.barra(ui));
        if self.mensaje.is_some() {
            Panel::top("aviso")
                .frame(marco(estilo::PANEL, 10))
                .show(ui, |ui| self.aviso(ui));
        }
        match self.vista {
            Vista::Memoria => self.vista_memoria(ui),
            Vista::Verificaciones => {
                CentralPanel::default()
                    .frame(marco(estilo::FONDO, 16))
                    .show(ui, |ui| self.verificaciones.mostrar(ui));
            }
        }
    }
}
