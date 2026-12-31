//! Pruebas de uso: pulsan, teclean y pegan en la ventana sin mostrarla.
//! Lo que abre un diálogo del sistema (abrir, guardar, confirmar) no se puede probar así.

#[allow(dead_code)]
#[path = "../../../nucleo/tests/hojas_comun/libros.rs"]
pub mod libros;

use std::path::{Path, PathBuf};

use cdcrd_nucleo::datos::FuenteNivel;
use cdcrd_nucleo::proyecto::Contenido;
use eframe::egui::accesskit::Role;
use eframe::egui::{Context, Event, Key, Modifiers};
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

fn listado() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../calculo/memoria-diseno/ejemplo/sistema_demo_27_losas.TXT")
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
fn un_numero_con_coma_no_deja_calcular_ni_se_pierde() {
    let mut v = con_verificacion("Zapata aislada");
    escribir(&mut v, "Ancho B, en X (m)", "1,8");
    assert!(
        v.query_all_by_label_contains("No se entiende «1,8»")
            .count()
            >= 1
    );
    // Tampoco al duplicar: la copia trae el mismo texto por corregir.
    pulsar(&mut v, "Duplicar");
    let campo = v.get_by_role_and_label(Role::TextInput, "Ancho B, en X (m)");
    assert_eq!(campo.value().as_deref(), Some("1,8"));
    assert!(
        v.query_all_by_label_contains("No se entiende «1,8»")
            .count()
            >= 1
    );
}

#[test]
fn deshacer_no_trae_el_valor_de_otra_verificacion() {
    let mut v = con_verificacion("Zapata aislada");
    escribir(&mut v, "Ancho B, en X (m)", "1.8");
    pulsar(&mut v, "Duplicar");
    v.state_mut().proyecto.verificaciones[1].entrada["zapata"]["B"] = json!(null);
    escribir(&mut v, "Ancho B, en X (m)", "3.3");
    v.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    v.run();
    let lista = &v.state().proyecto.verificaciones;
    assert_eq!(lista[0].entrada["zapata"]["B"], json!(1.8));
    assert_ne!(lista[1].entrada["zapata"]["B"], json!(1.8));
}

#[test]
fn el_nombre_a_medio_escribir_cuenta_como_cambio_y_se_guarda() {
    let mut v = ventana(&[listado()]);
    let ruta = std::env::temp_dir().join(format!("cdcrd-nombre-{}.cdcrd", std::process::id()));
    v.state_mut().proyecto.guardar(&ruta).unwrap();
    v.run();
    assert!(!v.state().titulo.starts_with("• "));
    v.state_mut().memoria.nombre = Some((0, "Techo".into()));
    v.run();
    assert!(v.state().titulo.starts_with("• "));
    assert!(v.state_mut().guardar(false));
    std::fs::remove_file(&ruta).unwrap();
    assert_eq!(v.state().proyecto.fuentes.niveles[0].nombre, "Techo");
    assert!(!v.state().hay_cambios());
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
    let mut v = ventana(&[listado()]);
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

#[test]
fn deshacer_despues_de_pegar_no_mezcla_valores() {
    let mut v = con_verificacion("Participación modal de masas");
    escribir(&mut v, "Suma UX (0 a 1), renglón 1", "0.95");
    v.run_steps(80);
    v.event(Event::Paste("0.4\t0.3\n0.6\t0.5\n".into()));
    v.run();
    v.key_press_modifiers(Modifiers::COMMAND, Key::Z);
    v.run();
    let modos = &v.state().proyecto.verificaciones[0].entrada["modos"];
    assert_eq!(modos[0]["sum_ux"], json!(0.4));
    assert_eq!(modos[1]["sum_uy"], json!(0.5));
}

#[test]
fn quitar_un_nivel_no_pierde_el_nombre_que_se_escribia_en_otro() {
    for (escribe, quita, quedan) in [
        (0, 1, ["Techo", "c"]),
        (1, 0, ["Techo", "c"]),
        (1, 1, ["a", "c"]),
    ] {
        let mut v = ventana(&[]);
        let app = v.state_mut();
        app.proyecto.fuentes.niveles = ["a", "b", "c"].map(nivel).to_vec();
        app.proyecto.lectura = Contenido {
            fuentes: app.proyecto.fuentes.clone(),
            ..Contenido::default()
        }
        .leer()
        .unwrap();
        v.run();
        v.get_all_by_role(Role::TextInput)
            .nth(escribe)
            .unwrap()
            .focus();
        v.run();
        v.state_mut().memoria.nombre = Some((escribe, "Techo".into()));
        v.run();
        v.get_all_by_label("Quitar").nth(quita).unwrap().click();
        v.run();
        let niveles = &v.state().proyecto.fuentes.niveles;
        let nombres: Vec<_> = niveles.iter().map(|n| n.nombre.as_str()).collect();
        assert_eq!(nombres, quedan, "{escribe} y {quita}");
    }
}

#[test]
fn se_eligen_en_la_ventana_las_hojas_del_libro() {
    let mut v = ventana(&[listado()]);
    let libro = std::env::temp_dir().join(format!("cdcrd-ventana-{}.xlsx", std::process::id()));
    let leido = v.state().proyecto.lectura.niveles[0].clone();
    libros::libro_del_nivel(&libro, "N1", &leido);
    v.state_mut().abrir(std::slice::from_ref(&libro));
    std::fs::remove_file(&libro).unwrap();
    v.run();
    assert!(v.query_by_label("Cambiar libro…").is_some());
    v.get_by_role(Role::ComboBox).click();
    v.run();
    pulsar(&mut v, "Espesor N1 · Carga N1");
    let hojas = |v: &Ventana| {
        v.state().proyecto.datos.as_ref().unwrap().niveles[0]
            .hojas
            .clone()
    };
    assert_eq!(hojas(&v).unwrap().carga, "Carga N1");
    pulsar(&mut v, "Quitar libro");
    assert!(hojas(&v).is_none());
    assert!(v.query_by_label("Agregar libro…").is_some());
}

fn nivel(nombre: &str) -> FuenteNivel {
    FuenteNivel {
        nombre: nombre.into(),
        txt: Some(listado()),
        ..FuenteNivel::default()
    }
}
