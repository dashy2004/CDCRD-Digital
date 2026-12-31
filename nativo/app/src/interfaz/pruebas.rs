//! Pruebas de uso: pulsan, teclean y pegan en la ventana sin mostrarla.
//! Lo que abre un diálogo del sistema (abrir, guardar, confirmar) no se puede probar así.

use std::path::{Path, PathBuf};

use eframe::egui::accesskit::Role;
use eframe::egui::{Context, Event};
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use serde_json::json;

use super::{Aplicacion, Vista};

type Ventana = Harness<'static, Aplicacion>;

fn ventana(rutas: &[PathBuf]) -> Ventana {
    let app = Aplicacion::nueva(&Context::default(), rutas);
    Harness::builder()
        .with_size([1240.0, 1600.0])
        .build_ui_state(|ui, app: &mut Aplicacion| app.mostrar(ui), app)
}

fn pulsar(v: &mut Ventana, rotulo: &str) {
    v.get_by_label(rotulo).click();
    v.run();
}

fn escribir(v: &mut Ventana, campo: &str, texto: &str) {
    v.get_by_role_and_label(Role::TextInput, campo).focus();
    v.run();
    v.get_by_role_and_label(Role::TextInput, campo)
        .type_text(texto);
    v.run();
}

fn con_verificacion(titulo: &str) -> Ventana {
    let mut v = ventana(&[]);
    pulsar(&mut v, "Verificaciones");
    pulsar(&mut v, "Agregar verificación");
    pulsar(&mut v, titulo);
    v
}

#[test]
fn agrega_una_verificacion_vacia_y_la_muestra_incompleta() {
    let v = con_verificacion("Zapata aislada");
    let lista = &v.state().proyecto.verificaciones;
    assert_eq!(lista.len(), 1);
    assert_eq!(lista[0].tipo, "zapata");
    assert!(v.query_all_by_label("INCOMPLETO").count() >= 1);
}

#[test]
fn lo_que_se_teclea_llega_al_calculo() {
    let mut v = con_verificacion("Zapata aislada");
    escribir(&mut v, "Ancho B, en X (m)", "1.8");
    assert_eq!(
        v.state().proyecto.verificaciones[0].entrada["zapata"]["B"],
        json!(1.8)
    );
}

#[test]
fn un_numero_con_coma_deja_el_dato_sin_declarar() {
    let mut v = con_verificacion("Zapata aislada");
    escribir(&mut v, "Ancho B, en X (m)", "1,8");
    assert!(v.state().proyecto.verificaciones[0].entrada["zapata"]["B"].is_null());
    let campo = v.get_by_role_and_label(Role::TextInput, "Ancho B, en X (m)");
    assert_eq!(campo.value().as_deref(), Some("1,8"));
}

#[test]
fn pega_una_tabla_de_excel() {
    let mut v = con_verificacion("Derivas de piso");
    pulsar(&mut v, "Agregar renglón");
    v.get_by_label("Piso, renglón 1").focus();
    v.run();
    v.event(Event::Paste("N3\tX\tEx\nN2\tX\tEx\nN1\tX\tEx\n".into()));
    v.run();
    let pisos = &v.state().proyecto.verificaciones[0].entrada["pisos"];
    assert_eq!(pisos.as_array().unwrap().len(), 3);
    assert_eq!(pisos[2]["piso"], json!("N1"));
    v.get_all_by_label("×").next().unwrap().click();
    v.run();
    assert_eq!(
        v.state().proyecto.verificaciones[0].entrada["pisos"][0]["piso"],
        json!("N2")
    );
}

#[test]
fn el_ejemplo_se_carga_fuera_de_la_memoria_y_se_duplica() {
    let mut v = con_verificacion("Zapata aislada");
    pulsar(&mut v, "Llenar con un ejemplo");
    assert!(!v.state().proyecto.verificaciones[0].en_memoria);
    pulsar(&mut v, "En la memoria");
    assert!(v.state().proyecto.verificaciones[0].en_memoria);
    pulsar(&mut v, "Duplicar");
    let lista = &v.state().proyecto.verificaciones;
    assert_eq!(lista.len(), 2);
    assert_eq!(lista[1].nombre, "Ejemplo (copia)");
    assert_eq!(lista[0].entrada, lista[1].entrada);
}

#[test]
fn cambiar_de_verificacion_no_arrastra_lo_que_se_escribia() {
    let mut v = con_verificacion("Zapata aislada");
    escribir(&mut v, "Ancho B, en X (m)", "x");
    pulsar(&mut v, "Agregar verificación");
    pulsar(&mut v, "Derivas de piso");
    v.state_mut().proyecto.verificaciones[1] = super::verificaciones::nueva("zapata");
    v.run();
    let campo = v.get_by_role_and_label(Role::TextInput, "Ancho B, en X (m)");
    assert_eq!(campo.value().unwrap_or_default(), "");
}

#[test]
fn abre_un_listado_y_ensena_sus_losas() {
    let listado = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../calculo/memoria-diseno/ejemplo/sistema_demo_27_losas.TXT");
    let mut v = ventana(&[listado]);
    v.run();
    assert!(v.state().vista == Vista::Memoria && v.state().proyecto.sin_guardar());
    assert!(v.state().titulo.starts_with("• "));
    assert!(v.query_all_by_label_contains("27 losas").count() == 1);
}

#[test]
fn nuevo_sin_cambios_no_pregunta() {
    let mut v = ventana(&[]);
    pulsar(&mut v, "Nuevo");
    assert!(!v.state().proyecto.sin_guardar());
}
