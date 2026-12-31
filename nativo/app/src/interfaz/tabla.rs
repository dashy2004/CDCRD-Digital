//! Tabla que solo dibuja las filas visibles, para que mil losas respondan igual que diez.

use eframe::egui::{self, Align, Frame, Label, Layout, RichText, ScrollArea, Ui};

use super::estilo;

pub struct Columna {
    pub titulo: &'static str,
    pub ancho: f32,
}

const ALTO_FILA: f32 = 22.0;

pub fn mostrar(
    ui: &mut Ui,
    id: &str,
    columnas: &[Columna],
    total: usize,
    celda: impl Fn(usize, usize) -> String,
) {
    let ancho: f32 = columnas.iter().map(|c| c.ancho).sum();
    ui.spacing_mut().item_spacing = egui::Vec2::ZERO;
    ScrollArea::horizontal()
        .id_salt((id, "ancho"))
        .show(ui, |ui| {
            ui.set_min_width(ancho);
            Frame::new().fill(estilo::ENCABEZADO).show(ui, |ui| {
                fila(ui, columnas, |i| {
                    RichText::new(columnas[i].titulo)
                        .strong()
                        .color(estilo::ACENTO)
                });
            });
            ScrollArea::vertical()
                .id_salt((id, "filas"))
                .auto_shrink([false, false])
                .show_rows(ui, ALTO_FILA, total, |ui, visibles| {
                    for f in visibles {
                        let fondo = if f % 2 == 0 {
                            estilo::PANEL
                        } else {
                            estilo::FONDO
                        };
                        Frame::new().fill(fondo).show(ui, |ui| {
                            fila(ui, columnas, |c| RichText::new(celda(f, c)));
                        });
                    }
                });
        });
}

fn fila(ui: &mut Ui, columnas: &[Columna], texto: impl Fn(usize) -> RichText) {
    ui.horizontal(|ui| {
        for (i, c) in columnas.iter().enumerate() {
            ui.allocate_ui_with_layout(
                egui::vec2(c.ancho, ALTO_FILA),
                Layout::centered_and_justified(egui::Direction::LeftToRight)
                    .with_cross_align(Align::Center),
                |ui| ui.add(Label::new(texto(i).size(12.5)).truncate()),
            );
        }
    });
}
