//! Ventana de CDCRD-Digital.

mod estilo;
mod formulario;
mod memoria;
mod proyecto;
#[cfg(test)]
mod pruebas;
mod tabla;
mod verificaciones;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use cdcrd_nucleo::proyecto::EXTENSION;
use cdcrd_nucleo::Resultado;
use eframe::egui::{
    self, Frame, Key, KeyboardShortcut, Margin, Modifiers, Panel, RichText, Ui, ViewportCommand,
};

use proyecto::Proyecto;

#[derive(Clone, Copy, PartialEq)]
enum Vista {
    Memoria,
    Verificaciones,
}

enum Mensaje {
    Bien(String),
    Aviso(String),
    Error(String),
}

/// Distingue los campos de texto de lo que se muestra ahora de los de antes. Sin él serían los
/// mismos para la ventana, y Ctrl+Z traería lo escrito en otro proyecto o verificación.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Turno(u64);

impl Default for Turno {
    fn default() -> Self {
        static ULTIMO: AtomicU64 = AtomicU64::new(0);
        Self(ULTIMO.fetch_add(1, Ordering::Relaxed))
    }
}

pub struct Aplicacion {
    vista: Vista,
    proyecto: Proyecto,
    memoria: memoria::Estado,
    verificaciones: verificaciones::Estado,
    mensaje: Option<Mensaje>,
    /// Último título puesto a la ventana.
    titulo: String,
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
            titulo: String::new(),
        };
        app.abrir(rutas);
        app
    }

    pub fn en_verificaciones(mut self) -> Self {
        self.vista = Vista::Verificaciones;
        self
    }

    fn abrir(&mut self, rutas: &[PathBuf]) {
        if rutas.is_empty() || !self.aplicar_nombre() {
            return;
        }
        let sustituye = rutas.iter().any(|r| proyecto::es_proyecto(r));
        let sigue = if sustituye {
            self.puede_descartar()
        } else {
            confirmar_sustitucion(&self.proyecto.se_perderia(rutas))
        };
        if !sigue {
            return;
        }
        let r = self.proyecto.abrir(rutas);
        if sustituye && r.is_ok() {
            self.memoria = memoria::Estado::default();
            self.verificaciones = verificaciones::Estado::default();
        }
        self.mensaje = match r {
            Ok(aviso) => aviso.map(Mensaje::Aviso),
            Err(e) => Some(Mensaje::Error(e.to_string())),
        };
    }

    /// Lleva al proyecto el nombre de nivel que se esté escribiendo. Devuelve si se pudo.
    fn aplicar_nombre(&mut self) -> bool {
        let Some((i, nombre)) = self.memoria.nombre.take() else {
            return true;
        };
        let r = self.proyecto.renombrar(i, &nombre);
        let aplicado = r.is_ok();
        self.informar(r, |()| None);
        aplicado
    }

    fn hay_cambios(&self) -> bool {
        let pendiente = self.memoria.nombre.as_ref().is_some_and(|(i, t)| {
            let actual = self.proyecto.fuentes.niveles.get(*i);
            actual.is_some_and(|n| n.nombre != t.trim())
        });
        pendiente || self.proyecto.sin_guardar()
    }

    fn nuevo(&mut self) {
        if self.puede_descartar() {
            self.proyecto = Proyecto::default();
            self.memoria = memoria::Estado::default();
            self.verificaciones = verificaciones::Estado::default();
            self.mensaje = None;
        }
    }

    /// Guarda en el archivo abierto o, si no hay, pregunta dónde. Devuelve si se guardó.
    fn guardar(&mut self, preguntar: bool) -> bool {
        if !self.aplicar_nombre() {
            return false;
        }
        let ruta = match &self.proyecto.ruta {
            Some(r) if !preguntar => Some(r.clone()),
            _ => self.elegir_proyecto(),
        };
        let Some(ruta) = ruta else {
            return false;
        };
        let r = self.proyecto.guardar(&ruta);
        let guardado = r.is_ok();
        self.informar(r, |()| {
            Some(format!("Proyecto guardado en {}.", ruta.display()))
        });
        guardado
    }

    fn elegir_proyecto(&self) -> Option<PathBuf> {
        let mut dialogo = rfd::FileDialog::new()
            .set_title("Guardar el proyecto")
            .add_filter("Proyecto de CDCRD", &[EXTENSION])
            .set_file_name(format!("{}.{EXTENSION}", self.proyecto.nombre()));
        if let Some(c) = &self.proyecto.carpeta {
            dialogo = dialogo.set_directory(c);
        }
        dialogo.save_file()
    }

    /// Si hay cambios, pregunta qué hacer con ellos. Devuelve si se puede seguir.
    fn puede_descartar(&mut self) -> bool {
        if !self.aplicar_nombre() {
            return false;
        }
        if !self.proyecto.sin_guardar() {
            return true;
        }
        let respuesta = rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Cambios sin guardar")
            .set_description(format!(
                "¿Guardar los cambios de «{}»?",
                self.proyecto.nombre()
            ))
            .set_buttons(rfd::MessageButtons::YesNoCancel)
            .show();
        match respuesta {
            rfd::MessageDialogResult::Yes => self.guardar(false),
            rfd::MessageDialogResult::No => true,
            _ => false,
        }
    }

    fn botones_de_proyecto(&mut self, ui: &mut Ui) {
        const ABRIR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::O);
        const GUARDAR: KeyboardShortcut = KeyboardShortcut::new(Modifiers::COMMAND, Key::S);
        let (con_o, con_s) =
            ui.input_mut(|i| (i.consume_shortcut(&ABRIR), i.consume_shortcut(&GUARDAR)));
        if ui.button("Nuevo").clicked() {
            self.nuevo();
        }
        if ui.button("Abrir…").on_hover_text("Ctrl+O").clicked() || con_o {
            let elegido = rfd::FileDialog::new()
                .set_title("Abrir un proyecto")
                .add_filter("Proyecto de CDCRD", &[EXTENSION])
                .pick_file();
            self.abrir(elegido.as_slice());
        }
        if ui.button("Guardar").on_hover_text("Ctrl+S").clicked() || con_s {
            self.guardar(false);
        }
        if ui.button("Guardar como…").clicked() {
            self.guardar(true);
        }
    }

    /// Título de la ventana, con «•» si hay cambios, y pregunta al cerrarla.
    fn al_dia_con_la_ventana(&mut self, ctx: &egui::Context) {
        let marca = if self.hay_cambios() { "• " } else { "" };
        let titulo = format!("{marca}{} — CDCRD", self.proyecto.nombre());
        if titulo != self.titulo {
            ctx.send_viewport_cmd(ViewportCommand::Title(titulo.clone()));
            self.titulo = titulo;
        }
        if ctx.input(|i| i.viewport().close_requested()) && !self.puede_descartar() {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
        }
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
                (Vista::Memoria, "Losas y memoria"),
                (Vista::Verificaciones, "Verificaciones"),
            ] {
                ui.selectable_value(&mut self.vista, vista, RichText::new(nombre).size(14.0));
            }
            ui.add_space(12.0);
            self.botones_de_proyecto(ui);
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
            Mensaje::Aviso(t) => (t, estilo::PENDIENTE),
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

/// Pregunta antes de sustituir lo ya escrito; sin nada que perder, sigue.
fn confirmar_sustitucion(que: &[&str]) -> bool {
    que.is_empty()
        || rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title("Sustituir datos")
            .set_description(format!("¿Sustituir {}?", que.join(" y ")))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
}

fn marco(fondo: egui::Color32, margen: i8) -> Frame {
    Frame::new().fill(fondo).inner_margin(Margin::same(margen))
}

impl eframe::App for Aplicacion {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        estilo::PANEL.to_normalized_gamma_f32()
    }

    fn ui(&mut self, ui: &mut Ui, _marco: &mut eframe::Frame) {
        self.mostrar(ui);
    }
}

impl Aplicacion {
    /// Dibuja la ventana entera y atiende lo que se haga en ella.
    fn mostrar(&mut self, ui: &mut Ui) {
        let soltados: Vec<PathBuf> = ui.input(|i| {
            i.raw
                .dropped_files
                .iter()
                .map(|f| f.path().to_path_buf())
                .collect()
        });
        self.abrir(&soltados);
        self.al_dia_con_la_ventana(&ui.ctx().clone());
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
            Vista::Verificaciones => self.vista_verificaciones(ui),
        }
    }
}
