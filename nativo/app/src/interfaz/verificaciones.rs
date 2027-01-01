//! Vista de verificaciones: lista a la izquierda, formulario al centro y resultado a la derecha.

use cdcrd_nucleo::datos::leer_json;
use cdcrd_nucleo::verificaciones::campos::{entrada_vacia, parece_de};
use cdcrd_nucleo::verificaciones::presentacion::{conclusion, limites, notas, renglones, Renglon};
use cdcrd_nucleo::verificaciones::{ejemplo, titulo, Verificacion, NOMBRES};
use eframe::egui::{
    Align, CentralPanel, Frame, Layout, Margin, Panel, RichText, ScrollArea, Stroke, TextEdit, Ui,
};
use serde_json::Value;

use super::formulario::{self, Borradores};
use super::{estilo, marco, Aplicacion, Mensaje};

#[derive(Default)]
pub struct Estado {
    elegida: usize,
    borradores: Borradores,
}

impl Estado {
    fn elegir(&mut self, i: usize) {
        self.elegida = i;
        self.borradores = Borradores::default();
    }
}

enum Orden {
    Elegir(usize),
    Agregar(&'static str),
    Duplicar,
    Quitar,
    AbrirJson,
    Ejemplo,
}

pub fn nueva(tipo: &str) -> Verificacion {
    Verificacion {
        tipo: tipo.to_owned(),
        nombre: String::new(),
        en_memoria: true,
        entrada: entrada_vacia(tipo),
    }
}

/// Un ejemplo no entra en la memoria mientras no se marque: sus datos no son del proyecto.
fn de_ejemplo(tipo: &str) -> Verificacion {
    Verificacion {
        nombre: "Ejemplo".to_owned(),
        en_memoria: false,
        entrada: ejemplo(tipo).unwrap_or_else(|| entrada_vacia(tipo)),
        ..nueva(tipo)
    }
}

impl Aplicacion {
    pub(super) fn vista_verificaciones(&mut self, ui: &mut Ui) {
        let ultima = self.proyecto.verificaciones.len().saturating_sub(1);
        if self.verificaciones.elegida > ultima {
            self.verificaciones.elegir(ultima);
        }
        let mut orden = None;
        Panel::left("lista-verificaciones")
            .frame(marco(estilo::PANEL, 14))
            .exact_size(236.0)
            .resizable(false)
            .show(ui, |ui| self.lista(ui, &mut orden));
        if self.proyecto.verificaciones.is_empty() {
            CentralPanel::default()
                .frame(marco(estilo::FONDO, 16))
                .show(ui, invitacion);
        } else {
            Panel::right("resultado")
                .frame(marco(estilo::FONDO, 14))
                .exact_size(400.0)
                .resizable(false)
                .show(ui, |ui| self.resultado(ui));
            CentralPanel::default()
                .frame(marco(estilo::FONDO, 14))
                .show(ui, |ui| self.ficha(ui, &mut orden));
        }
        if let Some(o) = orden {
            self.cumplir_en_verificaciones(o);
        }
    }

    fn lista(&self, ui: &mut Ui, orden: &mut Option<Orden>) {
        ui.menu_button("Agregar verificación", |ui| {
            for tipo in NOMBRES {
                if ui.button(titulo(tipo).unwrap_or(tipo)).clicked() {
                    *orden = Some(Orden::Agregar(tipo));
                    ui.close();
                }
            }
        });
        ui.add_space(8.0);
        ScrollArea::vertical()
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for (i, v) in self.proyecto.verificaciones.iter().enumerate() {
                    let elegida = i == self.verificaciones.elegida;
                    let estado = estado(v);
                    let r = ui.selectable_label(elegida, RichText::new(v.rotulo()));
                    if r.clicked() && !elegida {
                        *orden = Some(Orden::Elegir(i));
                    }
                    ui.indent(i, |ui| {
                        ui.label(
                            RichText::new(estado.as_str())
                                .size(12.0)
                                .color(estilo::color_de_estado(&estado)),
                        );
                    });
                    ui.add_space(4.0);
                }
            });
    }

    fn ficha(&mut self, ui: &mut Ui, orden: &mut Option<Orden>) {
        let Some(v) = self
            .proyecto
            .verificaciones
            .get_mut(self.verificaciones.elegida)
        else {
            return;
        };
        let borradores = &mut self.verificaciones.borradores;
        ui.push_id(borradores.turno(), |ui| {
            ui.horizontal(|ui| {
                let rotulo = ui.label("Nombre");
                ui.add(
                    TextEdit::singleline(&mut v.nombre)
                        .hint_text("Bloque A, Z-1…")
                        .desired_width(170.0),
                )
                .labelled_by(rotulo.id);
                ui.checkbox(&mut v.en_memoria, "En la memoria");
            });
        });
        ui.horizontal(|ui| {
            for (texto, o) in [
                ("Abrir JSON…", Orden::AbrirJson),
                ("Duplicar", Orden::Duplicar),
                ("Quitar", Orden::Quitar),
            ] {
                if ui.button(texto).clicked() {
                    *orden = Some(o);
                }
            }
            let vacia = v.entrada == entrada_vacia(&v.tipo);
            if vacia && ui.button("Llenar con un ejemplo").clicked() {
                *orden = Some(Orden::Ejemplo);
            }
        });
        ui.add_space(8.0);
        let mut aviso = None;
        ScrollArea::both()
            .id_salt(("formulario", self.verificaciones.elegida))
            .auto_shrink([false, false])
            .show(ui, |ui| {
                aviso = formulario::mostrar(ui, &v.tipo, &mut v.entrada, borradores);
            });
        if let Some(a) = aviso {
            self.mensaje = Some(Mensaje::Aviso(a));
        }
    }

    fn resultado(&self, ui: &mut Ui) {
        let Some(v) = self
            .proyecto
            .verificaciones
            .get(self.verificaciones.elegida)
        else {
            return;
        };
        // Se recalcula en cada cuadro: tarda mucho menos que dibujarlo.
        let r = match v.resultado_de_formulario() {
            Ok(r) => r,
            Err(e) => {
                ui.label(RichText::new(e.to_string()).color(estilo::MAL));
                return;
            }
        };
        let conclusion = conclusion(&r);
        ui.label(
            RichText::new(&conclusion)
                .size(22.0)
                .strong()
                .color(estilo::color_de_estado(&conclusion)),
        );
        ScrollArea::vertical()
            .id_salt("chequeos")
            .auto_shrink([false, false])
            .show(ui, |ui| {
                for nota in notas(&r) {
                    ui.label(nota);
                }
                for f in renglones(&r) {
                    tarjeta(ui, &f);
                }
                if !limites(&v.tipo).is_empty() {
                    ui.add_space(6.0);
                    ui.label(RichText::new("Revise aparte").strong());
                    for l in limites(&v.tipo) {
                        ui.label(RichText::new(*l).color(estilo::GRIS));
                    }
                }
            });
    }

    fn cumplir_en_verificaciones(&mut self, orden: Orden) {
        let i = self.verificaciones.elegida;
        let lista = &mut self.proyecto.verificaciones;
        match orden {
            Orden::Elegir(j) => self.verificaciones.elegir(j),
            Orden::Agregar(tipo) => {
                lista.push(nueva(tipo));
                self.verificaciones.elegir(lista.len() - 1);
            }
            Orden::Duplicar => {
                if let Some(v) = lista.get(i) {
                    let copia = Verificacion {
                        nombre: format!("{} (copia)", v.nombre).trim().to_owned(),
                        ..v.clone()
                    };
                    lista.insert(i + 1, copia);
                    self.verificaciones.elegir(i + 1);
                }
            }
            Orden::Quitar => {
                if lista.get(i).is_some_and(confirmar_quitar) {
                    lista.remove(i);
                    self.verificaciones.elegir(i.saturating_sub(1));
                }
            }
            Orden::Ejemplo => {
                if let Some(v) = lista.get_mut(i) {
                    *v = de_ejemplo(&v.tipo);
                    self.verificaciones.elegir(i);
                }
            }
            Orden::AbrirJson => self.abrir_entrada(i),
        }
    }

    fn abrir_entrada(&mut self, i: usize) {
        let Some(ruta) = rfd::FileDialog::new()
            .add_filter("Entrada de la verificación", &["json"])
            .pick_file()
        else {
            return;
        };
        let Some(v) = self.proyecto.verificaciones.get_mut(i) else {
            return;
        };
        match leer_json(&ruta) {
            Err(e) => self.mensaje = Some(Mensaje::Error(e.to_string())),
            Ok(entrada) if !parece_de(&v.tipo, &entrada) => {
                self.mensaje = Some(Mensaje::Error(format!(
                    "{} no trae los datos de «{}»",
                    ruta.display(),
                    titulo(&v.tipo).unwrap_or(&v.tipo)
                )));
            }
            Ok(entrada) => {
                if confirmar_perdida(v, "Abrir JSON", "Sustituir los datos de") {
                    *v = con_entrada(v, entrada);
                    self.verificaciones.elegir(i);
                }
            }
        }
    }
}

/// La verificación con otra entrada. Conserva el nombre que puso el usuario; si venía del `id`
/// anterior o del ejemplo, toma el nuevo `id`: esos datos ya no son los de aquel nombre.
fn con_entrada(v: &Verificacion, entrada: Value) -> Verificacion {
    let id = |e: &Value| e["id"].as_str().unwrap_or_default().trim().to_owned();
    let era_ejemplo = ejemplo(&v.tipo).is_some_and(|e| e == v.entrada);
    let prestado = era_ejemplo || v.nombre.trim().is_empty() || v.nombre.trim() == id(&v.entrada);
    Verificacion {
        nombre: if prestado {
            id(&entrada)
        } else {
            v.nombre.clone()
        },
        en_memoria: v.en_memoria || era_ejemplo,
        entrada,
        ..v.clone()
    }
}

fn estado(v: &Verificacion) -> String {
    v.resultado_de_formulario()
        .map_or_else(|_| "INCOMPLETO".to_owned(), |r| conclusion(&r))
}

fn confirmar_quitar(v: &Verificacion) -> bool {
    confirmar_perdida(v, "Quitar verificación", "Quitar")
}

/// Pregunta antes de perder los datos de `v`, si tiene alguno.
fn confirmar_perdida(v: &Verificacion, titulo: &str, accion: &str) -> bool {
    v.entrada == entrada_vacia(&v.tipo)
        || rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Warning)
            .set_title(titulo)
            .set_description(format!(
                "¿{accion} «{}»? Los datos escritos se pierden.",
                v.rotulo()
            ))
            .set_buttons(rfd::MessageButtons::YesNo)
            .show()
            == rfd::MessageDialogResult::Yes
}

fn invitacion(ui: &mut Ui) {
    ui.add_space(ui.available_height() * 0.32);
    ui.vertical_centered(|ui| {
        ui.label(RichText::new("Agregue una verificación").size(20.0));
        ui.label(
            RichText::new(
                "Escriba los datos o péguelos de Excel. El resultado cambia mientras escribe.",
            )
            .color(estilo::GRIS),
        );
    });
}

fn tarjeta(ui: &mut Ui, f: &Renglon) {
    Frame::new()
        .fill(estilo::PANEL)
        .stroke(Stroke::new(1.0, estilo::LINEA))
        .corner_radius(6.0)
        .inner_margin(Margin::same(10))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.with_layout(Layout::top_down(Align::Min), |ui| {
                ui.label(RichText::new(&f.nombre).strong());
                ui.label(
                    RichText::new(format!("{}  ·  relación {}", f.estado, f.relacion))
                        .strong()
                        .color(estilo::color_de_estado(&f.estado)),
                );
                ui.label(format!(
                    "Demanda {}  ·  Capacidad {}",
                    f.demanda, f.capacidad
                ));
                for nota in &f.notas {
                    ui.label(RichText::new(nota).color(estilo::GRIS));
                }
                ui.label(RichText::new(&f.clausula).size(12.0).color(estilo::GRIS));
            });
        });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    #[test]
    fn una_verificacion_nueva_nunca_cumple() {
        for tipo in NOMBRES {
            assert_eq!(estado(&nueva(tipo)), "INCOMPLETO", "{tipo}");
        }
    }

    #[test]
    fn un_ejemplo_no_entra_en_la_memoria() {
        for tipo in NOMBRES {
            let v = de_ejemplo(tipo);
            assert!(!v.en_memoria && v.entrada != entrada_vacia(tipo), "{tipo}");
        }
    }

    #[test]
    fn abrir_una_entrada_conserva_el_nombre_puesto() {
        let v = con_entrada(&nueva("zapata"), json!({"id": "Z-7"}));
        assert_eq!(v.nombre, "Z-7");
        assert_eq!(con_entrada(&v, json!({"id": "Z-8"})).nombre, "Z-8");
        let puesto = Verificacion {
            nombre: "Eje A".into(),
            ..v
        };
        assert_eq!(con_entrada(&puesto, json!({"id": "Z-8"})).nombre, "Eje A");
        let real = con_entrada(&de_ejemplo("zapata"), json!({"zapata": {}}));
        assert!(real.nombre.is_empty() && real.en_memoria);
        assert_eq!(con_entrada(&nueva("zapata"), json!([1])).nombre, "");
    }
}
