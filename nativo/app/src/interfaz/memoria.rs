//! Vista de losas y memoria: niveles a la izquierda, resultados a la derecha.

use std::path::PathBuf;

use cdcrd_nucleo::losas::Nivel;
use eframe::egui::{
    self, Button, CentralPanel, Color32, Panel, RichText, ScrollArea, Sense, TextEdit, Ui, Vec2,
};

use super::tabla::{self, Columna};
use super::{estilo, marco, Aplicacion, Turno};

#[derive(Default)]
pub struct Estado {
    elegido: usize,
    /// Nombre que se está escribiendo; se aplica al salir del campo.
    pub(super) nombre: Option<(usize, String)>,
    generada: Option<PathBuf>,
    turno: Turno,
}

enum Orden {
    Abrir(Vec<PathBuf>),
    Quitar(usize),
    Renombrar,
    Generar(PathBuf),
}

const COLUMNAS: [Columna; 12] = [
    Columna {
        titulo: "Losa",
        ancho: 48.0,
    },
    Columna {
        titulo: "Tipo",
        ancho: 48.0,
    },
    Columna {
        titulo: "Lx (m)",
        ancho: 62.0,
    },
    Columna {
        titulo: "Ly (m)",
        ancho: 62.0,
    },
    Columna {
        titulo: "h (cm)",
        ancho: 58.0,
    },
    Columna {
        titulo: "qu (t/m²)",
        ancho: 74.0,
    },
    Columna {
        titulo: "Mfx",
        ancho: 62.0,
    },
    Columna {
        titulo: "Mfy",
        ancho: 62.0,
    },
    Columna {
        titulo: "−Msx",
        ancho: 62.0,
    },
    Columna {
        titulo: "−Msy",
        ancho: 62.0,
    },
    Columna {
        titulo: "Acero X",
        ancho: 122.0,
    },
    Columna {
        titulo: "Acero Y",
        ancho: 122.0,
    },
];

impl Aplicacion {
    pub(super) fn vista_memoria(&mut self, ui: &mut Ui) {
        let mut orden = None;
        Panel::left("lateral")
            .frame(marco(estilo::PANEL, 14))
            .exact_size(310.0)
            .resizable(false)
            .show(ui, |ui| {
                let alto = if self.memoria.generada.is_some() {
                    92.0
                } else {
                    52.0
                };
                Panel::bottom("generar")
                    .frame(marco(estilo::PANEL, 0))
                    .exact_size(alto)
                    .resizable(false)
                    .show(ui, |ui| self.generar(ui, &mut orden));
                ScrollArea::vertical().show(ui, |ui| {
                    ui.push_id(self.memoria.turno, |ui| {
                        self.lista_de_niveles(ui, &mut orden);
                        ui.add_space(14.0);
                        self.campos(ui);
                    });
                });
            });
        CentralPanel::default()
            .frame(marco(estilo::FONDO, 16))
            .show(ui, |ui| self.resultados(ui, &mut orden));
        if let Some(o) = orden {
            self.cumplir(o);
        }
    }

    fn lista_de_niveles(&mut self, ui: &mut Ui, orden: &mut Option<Orden>) {
        titulo(ui, "Niveles de losas");
        for (i, n) in self.proyecto.niveles.iter().enumerate() {
            ui.horizontal(|ui| {
                let elegido = self.memoria.elegido == i;
                let mut texto = match &self.memoria.nombre {
                    Some((j, t)) if *j == i => t.clone(),
                    _ => n.nombre.clone(),
                };
                let borde = if elegido {
                    estilo::ACENTO
                } else {
                    Color32::TRANSPARENT
                };
                // Dibujada, para no depender de que la fuente traiga el símbolo.
                let (marca, _) = ui.allocate_exact_size(Vec2::splat(7.0), Sense::hover());
                ui.painter().rect_filled(marca, 1.0, borde);
                let campo = ui
                    .add(TextEdit::singleline(&mut texto).desired_width(190.0))
                    .on_hover_text("Nombre del nivel, como saldrá en la memoria");
                if campo.gained_focus() {
                    self.memoria.elegido = i;
                }
                if campo.changed() {
                    self.memoria.nombre = Some((i, texto));
                } else if campo.lost_focus() && self.memoria.nombre.is_some() && orden.is_none() {
                    // Las demás órdenes aplican el nombre por su cuenta.
                    *orden = Some(Orden::Renombrar);
                }
                if ui.button("Quitar").clicked() {
                    *orden = Some(Orden::Quitar(i));
                }
            });
        }
        if ui.button("Agregar listados…").clicked() {
            *orden = elegir_archivos().map(Orden::Abrir).or(orden.take());
        }
    }

    fn campos(&mut self, ui: &mut Ui) {
        let c = &mut self.proyecto.cfg;
        titulo(ui, "Documento");
        campo(ui, "Proyecto", &mut c.portada.titulo);
        campo(ui, "Edificio o parte", &mut c.portada.subtitulo);
        campo(ui, "Alcance", &mut c.portada.alcance);
        campo(ui, "Lugar y fecha", &mut c.portada.lugar_fecha);
        ui.add_space(10.0);
        titulo(ui, "Responsable");
        campo(ui, "Nombre", &mut c.responsable.nombre);
        campo(ui, "Credencial", &mut c.responsable.credencial);
        campo(ui, "Contacto", &mut c.responsable.contacto);
        ui.add_space(10.0);
        titulo(ui, "Control");
        campo(ui, "Código", &mut c.control.codigo);
        campo(ui, "Revisión", &mut c.control.revision);
        campo(ui, "Fecha", &mut c.control.fecha);
        campo(
            ui,
            "Marca de agua (vacía al emitir)",
            &mut c.control.marca_de_agua,
        );
    }

    fn generar(&mut self, ui: &mut Ui, orden: &mut Option<Orden>) {
        ui.add_space(8.0);
        let hay_datos = self.proyecto.hay_contenido();
        let texto = RichText::new("Generar memoria en Word…")
            .strong()
            .color(Color32::WHITE);
        let boton = Button::new(texto)
            .fill(estilo::ACENTO)
            .min_size(egui::vec2(ui.available_width(), 36.0));
        let r = ui
            .add_enabled(hay_datos, boton)
            .on_disabled_hover_text("Agregue un listado de Losas.exe o una verificación");
        if r.clicked() {
            *orden = self.elegir_salida().map(Orden::Generar);
        }
        if let Some(ruta) = &self.memoria.generada {
            if ui.button("Abrir la última memoria").clicked() {
                // El programa asociado al .docx; si no hay ninguno, Windows lo pregunta.
                if let Err(e) = std::process::Command::new("explorer").arg(ruta).spawn() {
                    self.mensaje = Some(super::Mensaje::Error(format!(
                        "no se pudo abrir el documento: {e}"
                    )));
                }
            }
        }
    }

    fn elegir_salida(&self) -> Option<PathBuf> {
        let mut dialogo = rfd::FileDialog::new()
            .set_title("Guardar la memoria")
            .add_filter("Documento de Word", &["docx"])
            .set_file_name(format!("{} - memoria.docx", self.proyecto.nombre()));
        if let Some(c) = &self.proyecto.carpeta {
            dialogo = dialogo.set_directory(c);
        }
        dialogo.save_file()
    }

    fn resultados(&self, ui: &mut Ui, orden: &mut Option<Orden>) {
        let Some(datos) = &self.proyecto.datos else {
            invitacion(ui, orden);
            return;
        };
        let elegido = self
            .memoria
            .elegido
            .min(datos.niveles.len().saturating_sub(1));
        let Some(nivel) = datos.niveles.get(elegido) else {
            return;
        };
        encabezado_del_nivel(ui, nivel);
        avisos(
            ui,
            &datos.avisos,
            datos.niveles.iter().all(|n| !n.esp.is_empty()),
        );
        ui.add_space(8.0);
        let ids: Vec<u32> = nivel.mom.keys().copied().collect();
        tabla::mostrar(ui, "losas", &COLUMNAS, ids.len(), |f, c| {
            celda(nivel, ids[f], c)
        });
    }

    fn cumplir(&mut self, orden: Orden) {
        match orden {
            Orden::Abrir(rutas) => self.abrir(&rutas),
            Orden::Quitar(i) => {
                // El nombre a medias del nivel que se quita ya no importa; el de otro, sí.
                self.memoria.nombre = self.memoria.nombre.take().filter(|(j, _)| *j != i);
                if !self.aplicar_nombre() {
                    return;
                }
                let r = self.proyecto.quitar(i);
                self.memoria.elegido = 0;
                self.memoria.turno = Turno::default();
                self.informar(r, |()| None);
            }
            Orden::Renombrar => {
                self.aplicar_nombre();
            }
            Orden::Generar(ruta) => {
                if !self.aplicar_nombre() {
                    return;
                }
                let r = self.proyecto.generar(&ruta);
                if r.is_ok() {
                    self.memoria.generada = Some(ruta.clone());
                }
                let fuera = self.proyecto.verificaciones.iter();
                let fuera = fuera.filter(|v| !v.en_memoria).count();
                self.informar(r, |o| Some(resumen(&ruta, o.len(), fuera)));
            }
        }
    }
}

/// `fuera`: verificaciones que no se marcaron para la memoria.
fn resumen(ruta: &std::path::Path, observaciones: usize, fuera: usize) -> String {
    let puntos = match observaciones {
        0 => "sin observaciones".to_owned(),
        1 => "con 1 observación para revisar".to_owned(),
        n => format!("con {n} observaciones para revisar"),
    };
    let sin_marcar = match fuera {
        0 => String::new(),
        n => format!(" Quedaron fuera {n} verificación(es) sin marcar."),
    };
    format!(
        "Memoria guardada en {}, {puntos}.{sin_marcar}",
        ruta.display()
    )
}

fn elegir_archivos() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .set_title("Listados de Losas.exe o memoria guardada")
        .add_filter("Listados y memorias", &["txt", "dl", "json"])
        .pick_files()
}

fn titulo(ui: &mut Ui, texto: &str) {
    ui.label(
        RichText::new(texto)
            .size(14.0)
            .strong()
            .color(estilo::ACENTO),
    );
}

fn campo(ui: &mut Ui, rotulo: &str, valor: &mut String) {
    let etiqueta = ui.label(RichText::new(rotulo).size(12.0).color(estilo::GRIS));
    ui.add(TextEdit::singleline(valor).desired_width(f32::INFINITY))
        .labelled_by(etiqueta.id);
}

fn invitacion(ui: &mut Ui, orden: &mut Option<Orden>) {
    ui.add_space(ui.available_height() * 0.32);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Suelte aquí los listados de Losas.exe").size(20.0));
        ui.label(
            RichText::new(
                "El .TXT de cada nivel. Su archivo .DL se toma solo si está en la misma carpeta.",
            )
            .color(estilo::GRIS),
        );
        ui.add_space(8.0);
        if ui.button("Buscar archivos…").clicked() {
            *orden = elegir_archivos().map(Orden::Abrir);
        }
    });
}

fn encabezado_del_nivel(ui: &mut Ui, n: &Nivel) {
    ui.label(RichText::new(&n.nombre).size(20.0).strong());
    let falta = "—";
    let texto = format!(
        "{} losas · {} bordes en X · {} en Y · f'c {} kg/cm² · fy {} ton/cm² · {}",
        n.mom.len(),
        n.apx.len(),
        n.apy.len(),
        n.meta.fc.as_deref().unwrap_or(falta),
        n.meta.fy.as_deref().unwrap_or(falta),
        n.fuente
    );
    ui.label(RichText::new(texto).color(estilo::GRIS));
}

fn avisos(ui: &mut Ui, avisos: &[String], contrastado: bool) {
    if avisos.is_empty() {
        let (texto, color) = if contrastado {
            ("El listado y su archivo de datos coinciden.", estilo::BIEN)
        } else {
            (
                "Hay niveles sin archivo .DL: su listado no se contrastó.",
                estilo::PENDIENTE,
            )
        };
        ui.label(RichText::new(texto).color(color));
        return;
    }
    let cuantos = format!("{} punto(s) para revisar", avisos.len());
    egui::CollapsingHeader::new(RichText::new(cuantos).color(estilo::PENDIENTE))
        .default_open(true)
        .show(ui, |ui| {
            ScrollArea::vertical()
                .id_salt("avisos")
                .max_height(110.0)
                .show(ui, |ui| {
                    for a in avisos {
                        ui.label(a);
                    }
                });
        });
}

fn celda(n: &Nivel, id: u32, columna: usize) -> String {
    let m = &n.mom[&id];
    let barra =
        |a: Option<&cdcrd_nucleo::losas::Armadura>| a.map_or("—", |a| a.barra.as_str()).to_owned();
    match columna {
        0 => id.to_string(),
        1 => m.tipo.clone(),
        2 => m.lx.clone(),
        3 => m.ly.clone(),
        4 => m.h_cm.clone(),
        5 => m.q.clone(),
        6 => m.mfx.clone(),
        7 => m.mfy.clone(),
        8 => m.msx.clone(),
        9 => m.msy.clone(),
        10 => barra(n.ax.get(&id)),
        _ => barra(n.ay.get(&id)),
    }
}
