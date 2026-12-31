//! Vista de losas y memoria: niveles a la izquierda, resultados a la derecha.

use std::path::PathBuf;

use cdcrd_nucleo::cargas::LibroDeCargas;
use cdcrd_nucleo::datos::FuenteNivel;
use cdcrd_nucleo::losas::Nivel;
use eframe::egui::{
    self, Button, CentralPanel, Color32, ComboBox, Panel, RichText, ScrollArea, Sense, TextEdit,
    Ui, Vec2,
};

use super::proyecto::{Hojas, LIBROS};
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
    QuitarLibro,
    UsarHojas(usize, Hojas),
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
                        self.libro_de_cargas(ui, &mut orden);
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
        for (i, n) in self.proyecto.fuentes.niveles.iter().enumerate() {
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

    fn libro_de_cargas(&self, ui: &mut Ui, orden: &mut Option<Orden>) {
        titulo(ui, "Libro de cargas");
        let Some(ruta) = &self.proyecto.fuentes.cargas else {
            ui.label(
                RichText::new("Excel con la sobrecarga y las hojas «Espesor …» y «Carga …».")
                    .size(12.0)
                    .color(estilo::GRIS),
            );
            if ui.button("Agregar libro…").clicked() {
                *orden = elegir_libro().map(Orden::Abrir).or(orden.take());
            }
            return;
        };
        let nombre = ruta.file_name().unwrap_or_default().to_string_lossy();
        ui.label(nombre).on_hover_text(ruta.display().to_string());
        ui.horizontal(|ui| {
            if ui.button("Cambiar libro…").clicked() {
                *orden = elegir_libro().map(Orden::Abrir).or(orden.take());
            }
            if ui.button("Quitar libro").clicked() {
                *orden = Some(Orden::QuitarLibro);
            }
        });
        let niveles = &self.proyecto.fuentes.niveles;
        let i = self.memoria.elegido.min(niveles.len().saturating_sub(1));
        if let (Some(libro), Some(nivel)) = (self.proyecto.libro(), niveles.get(i)) {
            hojas_del_nivel(ui, libro, nivel, |h| *orden = Some(Orden::UsarHojas(i, h)));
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
            .on_disabled_hover_text("Agregue un listado, un libro de cargas o una verificación");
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
            // Solo hay libro de cargas.
            avisos(ui, &datos.avisos, None);
            invitacion(ui, orden);
            return;
        };
        encabezado_del_nivel(ui, nivel);
        avisos(
            ui,
            &datos.avisos,
            Some(
                self.proyecto
                    .lectura
                    .niveles
                    .iter()
                    .all(|n| !n.esp.is_empty()),
            ),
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
            Orden::QuitarLibro => {
                if self.aplicar_nombre() {
                    let r = self.proyecto.quitar_libro();
                    self.informar(r, |()| None);
                }
            }
            Orden::UsarHojas(i, hojas) => {
                if self.aplicar_nombre() {
                    let r = self.proyecto.usar_hojas(i, &hojas);
                    self.informar(r, |()| None);
                }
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
        .set_title("Listados de Losas.exe, libro de cargas o memoria guardada")
        .add_filter(
            "Listados, libros y memorias",
            &["txt", "dl", "json", "xlsx", "xlsm", "xls"],
        )
        .pick_files()
}

fn elegir_libro() -> Option<Vec<PathBuf>> {
    rfd::FileDialog::new()
        .set_title("Libro de cargas y espesores")
        .add_filter("Libro de Excel", &LIBROS)
        .pick_file()
        .map(|r| vec![r])
}

/// De qué hojas del libro salen las cargas y los espesores del nivel, y cómo cambiarlas.
fn hojas_del_nivel(
    ui: &mut Ui,
    libro: &LibroDeCargas,
    nivel: &FuenteNivel,
    elegir: impl FnOnce(Hojas),
) {
    let usadas = libro.hojas_del(&nivel.nombre, Some(nivel));
    let texto = match &usadas {
        _ if nivel.sin_hojas => "Sin hojas en el libro".to_owned(),
        Ok((e, c)) => format!("{} · {}", e.nombre, c.nombre),
        Err(_) => "Elija las hojas del nivel".to_owned(),
    };
    let rotulo = format!("Hojas de «{}»", nivel.nombre);
    let etiqueta = ui.label(RichText::new(rotulo).size(12.0).color(estilo::GRIS));
    let mut elegidas = None;
    ComboBox::from_id_salt("hojas-del-nivel")
        .width(ui.available_width())
        .truncate()
        .selected_text(texto)
        .show_ui(ui, |ui| {
            if libro.hojas_del(&nivel.nombre, None).is_ok()
                && ui
                    .selectable_label(false, "Las que se llaman como el nivel")
                    .clicked()
            {
                elegidas = Some(Hojas::PorNombre);
            }
            for n in libro.niveles() {
                if ui
                    .selectable_label(false, format!("Espesor {n} · Carga {n}"))
                    .clicked()
                {
                    elegidas = Some(Hojas::De(n));
                }
            }
            if ui
                .selectable_label(nivel.sin_hojas, "Sin hojas en el libro")
                .clicked()
            {
                elegidas = Some(Hojas::Ninguna);
            }
        })
        .response
        .labelled_by(etiqueta.id);
    if let Some(h) = elegidas {
        elegir(h);
    }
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
                "El .TXT de cada nivel. Su archivo .DL se toma solo si está en la misma carpeta. \
                 También el libro de Excel con las cargas.",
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

/// `contrastado`: si todos los niveles traen su `.DL`; `None` si no hay niveles.
fn avisos(ui: &mut Ui, avisos: &[String], contrastado: Option<bool>) {
    if avisos.is_empty() {
        let Some(contrastado) = contrastado else {
            return;
        };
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
