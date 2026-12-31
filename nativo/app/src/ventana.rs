//! Ventana de CDCRD-Digital. Admite como argumentos los archivos que debe abrir.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod interfaz;

use std::path::PathBuf;

use eframe::egui::{self, ViewportBuilder};
use interfaz::Aplicacion;

const VERIFICACIONES: &str = "--verificaciones";

fn main() -> eframe::Result {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    let en_verificaciones = argumentos.iter().any(|a| a == VERIFICACIONES);
    let rutas: Vec<PathBuf> = argumentos
        .iter()
        .filter(|a| *a != VERIFICACIONES)
        .map(PathBuf::from)
        .collect();
    let opciones = eframe::NativeOptions {
        viewport: ViewportBuilder::default()
            .with_title("CDCRD — losas, verificaciones y memoria")
            .with_inner_size(egui::vec2(1240.0, 780.0))
            .with_min_inner_size(egui::vec2(900.0, 560.0))
            .with_drag_and_drop(true),
        ..Default::default()
    };
    eframe::run_native(
        "cdcrd",
        opciones,
        Box::new(move |cc| {
            let app = Aplicacion::nueva(&cc.egui_ctx, &rutas);
            Ok(Box::new(if en_verificaciones {
                app.en_verificaciones()
            } else {
                app
            }))
        }),
    )
}
