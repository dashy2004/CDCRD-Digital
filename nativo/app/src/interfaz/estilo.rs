//! Apariencia de la ventana: los colores de la memoria y la letra de Windows.

use std::sync::Arc;

use eframe::egui::{self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, Stroke};

pub const ACENTO: Color32 = Color32::from_rgb(0x0F, 0x5C, 0x66);
pub const TINTA: Color32 = Color32::from_rgb(0x1F, 0x29, 0x33);
pub const GRIS: Color32 = Color32::from_rgb(0x5F, 0x6B, 0x76);
pub const FONDO: Color32 = Color32::from_rgb(0xF6, 0xF8, 0xF8);
pub const PANEL: Color32 = Color32::WHITE;
pub const LINEA: Color32 = Color32::from_rgb(0xD9, 0xE1, 0xE3);
pub const ENCABEZADO: Color32 = Color32::from_rgb(0xEA, 0xF2, 0xF3);
pub const BIEN: Color32 = Color32::from_rgb(0x1B, 0x7A, 0x43);
pub const MAL: Color32 = Color32::from_rgb(0xB4, 0x23, 0x18);
pub const PENDIENTE: Color32 = Color32::from_rgb(0x8A, 0x5A, 0x00);

/// Fuente del sistema; si falta, queda la que trae la librería.
const FUENTE: &str = r"C:\Windows\Fonts\segoeui.ttf";

pub fn aplicar(ctx: &egui::Context) {
    if let Ok(datos) = std::fs::read(FUENTE) {
        ctx.set_fonts(con_fuente(datos));
    }
    ctx.set_theme(egui::Theme::Light);
    ctx.all_styles_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 6.0);
        s.spacing.button_padding = egui::vec2(12.0, 6.0);
        s.visuals.panel_fill = FONDO;
        s.visuals.override_text_color = Some(TINTA);
        s.visuals.text_edit_bg_color = Some(PANEL);
        // El borde del control en reposo: sin él, un campo vacío no se distingue del fondo.
        s.visuals.widgets.inactive.bg_stroke = Stroke::new(1.0, LINEA);
        s.visuals.widgets.inactive.weak_bg_fill = ENCABEZADO;
        s.visuals.selection.bg_fill = ACENTO.gamma_multiply(0.18);
        s.visuals.selection.stroke = Stroke::new(1.0, ACENTO);
        for w in [
            &mut s.visuals.widgets.inactive,
            &mut s.visuals.widgets.hovered,
            &mut s.visuals.widgets.active,
        ] {
            w.corner_radius = CornerRadius::same(6);
        }
    });
}

fn con_fuente(datos: Vec<u8>) -> FontDefinitions {
    let mut fuentes = FontDefinitions::default();
    fuentes
        .font_data
        .insert("sistema".into(), Arc::new(FontData::from_owned(datos)));
    if let Some(orden) = fuentes.families.get_mut(&FontFamily::Proportional) {
        orden.insert(0, "sistema".into());
    }
    fuentes
}

pub fn color_de_estado(estado: &str) -> Color32 {
    match estado {
        "CUMPLE" => BIEN,
        "NO CUMPLE" => MAL,
        otro if otro.contains("no cumplen") => MAL,
        _ => PENDIENTE,
    }
}
