//! Un alero en voladizo, un nudo que se mueve solo, una columna inclinada y una cubierta cuya
//! clase nadie decide. Todo sobre el edificio inventado, con las cuentas a mano a la vista.
//!
//! El techo de estas pruebas no tiene losa y está a la cota 19. Se apoya en dos muros en Y,
//! en x = 20 y x = 40, y vuela 30 m a cada lado: va de x = −10 a x = 70.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con_sismica, cerca};
use super::edificio_sismica::{cqc_de_dos, RHO_13};
use super::pruebas_tercera::con_techo_sobre_las_puntas;
use super::{Salida, INCOMPLETO};
use crate::etabs::{Barra, Etabs, Machon, Punto, Sismica};

pub(super) fn con_piso_de_techo(e: &mut Etabs) {
    e.stories.insert(0, ("Techo".to_owned(), 3.0));
}

pub(super) fn barra(nombre: &str, i: &str, j: &str) -> Barra {
    Barra {
        nombre: nombre.to_owned(),
        piso: "Techo".to_owned(),
        i: i.to_owned(),
        j: j.to_owned(),
        seccion: "W12".to_owned(),
    }
}

/// El techo con alero: líneas de nudos en x = −10, 20, 30, 40 y 70, con lo que cada una se
/// mueve en Y con el estático, en mm. Los muros están en x = 20 y x = 40.
pub(super) fn con_alero(movidos: [f64; 5]) -> impl Fn(&mut Sismica) {
    move |g| {
        let lineas = [-10.0, 20.0, 30.0, 40.0, 70.0];
        for (k, x) in lineas.into_iter().enumerate() {
            // La línea del centro, que no tiene apoyo, lleva tres nudos: con dos no contaría.
            let suyos: &[f64] = if k == 2 {
                &[0.0, 10.0, 20.0]
            } else {
                &[0.0, 20.0]
            };
            for y in suyos.iter().copied() {
                let nombre = format!("V{k}-{y}");
                let punto = Punto {
                    x,
                    y,
                    z: 19.0,
                    piso: "Techo".to_owned(),
                };
                g.puntos.insert(nombre.clone(), punto);
                let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
                de_y.insert(nombre, [0.0, movidos[k] / 1000.0]);
            }
            if k == 2 {
                g.vigas.push(barra("correa del centro", "V2-0", "V2-10"));
            }
            g.vigas.push(barra(
                &format!("correa {k}"),
                &format!("V{k}-0"),
                &format!("V{k}-20"),
            ));
        }
        // Una riostra en el plano: la cubierta trabaja como cercha y decide la ecuación 13.
        g.riostras.push(barra("riostra", "V1-0", "V2-20"));
        let muro = |x: f64| Machon {
            piso: "Techo".to_owned(),
            nombre: format!("M{x}"),
            angulo: 90.0,
            ancho: [20.0; 2],
            espesor: [0.3; 2],
            centro: [[x, 10.0, 16.0], [x, 10.0, 19.0]],
        };
        g.machones = Some(vec![muro(20.0), muro(40.0)]);
    }
}

pub(super) fn lamina(p: &mut Value) {
    p["diafragmas"] = json!([{
        "pisos": ["Techo"], "lamina_metalica": true, "motivo": "lámina sobre correas"
    }]);
}

fn del_techo<'a>(s: &'a Salida, direccion: &str) -> &'a super::Diafragma {
    let suyo = s.giro_y_derivas.diafragmas.iter();
    let suyo = suyo
        .filter(|d| d.nivel == "Techo")
        .find(|d| d.direccion == direccion);
    suyo.expect("diafragma del techo")
}

#[test]
fn un_alero_que_vuela_fuera_de_los_apoyos_no_hace_flexible_al_diafragma() {
    // Los muros (x = 20 y x = 40) se mueven 10 mm; el centro, 12; las puntas del alero, 40. El
    // cuerpo apoyado del diafragma va de muro a muro: la cuerda vale 10 mm, el centro se aparta
    // 2 mm y ΔPD = 10 mm: cociente 0.2 en las dos lecturas. El alero va aparte: sus puntas se
    // apartan 30 mm de esa cuerda, 3 veces ΔPD, y eso no es la flexión del diafragma.
    let s = calcular_con_sismica(
        lamina,
        con_piso_de_techo,
        con_alero([40.0, 10.0, 12.0, 10.0, 40.0]),
    );
    let s = s.unwrap();
    let en_y = del_techo(&s, "Y");
    let e13 = en_y.ecuacion_13.as_ref().expect("se midió");
    assert!(e13
        .entre_extremos
        .entre
        .contains("x = 20.00 m y x = 40.00 m"));
    assert!(cerca(e13.entre_extremos.cociente, 0.2, 1e-9));
    assert!(cerca(e13.entre_muros.as_ref().unwrap().cociente, 0.2, 1e-9));
    let alero = e13
        .fuera_del_cuerpo
        .as_ref()
        .expect("se da el alero aparte");
    assert!(cerca(alero.cociente, 3.0, 1e-9) && cerca(alero.deflexion_mm, 30.0, 1e-9));
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("«Techo»") && a.contains("alero")));
    // No se demuestra flexible: con riostras en su plano, la lámina no basta.
    assert_eq!(en_y.clase, "semirrígido");
    assert!(!en_y.sin_decidir);
}

#[test]
fn unos_nudos_del_alero_en_la_linea_del_centro_no_son_la_deflexion_del_diafragma() {
    // Todo el techo se mueve 10 mm y el centro 12. En la línea del centro, x = 30, hay además
    // dos cabezas de tubo del alero, en y = −5 y y = −8, que se mueven 60 mm. Quedan fuera del
    // cuerpo apoyado (y de 0 a 20), así que la línea vale 12 mm y el cociente 0.2. Con ellas
    // dentro, la mediana de la línea sería (12 + 60) / 2 = 36 mm y saldría 2.6: «flexible».
    let con_tubos = |g: &mut Sismica| {
        con_alero([10.0, 10.0, 12.0, 10.0, 10.0])(g);
        for (nombre, y) in [("TUBO1", -5.0), ("TUBO2", -8.0)] {
            let punto = Punto {
                x: 30.0,
                y,
                z: 19.0,
                piso: "Techo".to_owned(),
            };
            g.puntos.insert(nombre.to_owned(), punto);
            g.vigas
                .push(barra(&format!("correa {nombre}"), "V2-0", nombre));
            let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
            de_y.insert(nombre.to_owned(), [0.0, 0.060]);
        }
    };
    let s = calcular_con_sismica(lamina, con_piso_de_techo, con_tubos).unwrap();
    let en_y = del_techo(&s, "Y");
    let e13 = en_y.ecuacion_13.as_ref().unwrap();
    assert!(
        cerca(e13.entre_extremos.cociente, 0.2, 1e-9),
        "{}",
        e13.entre_extremos.cociente
    );
    assert!(cerca(e13.entre_muros.as_ref().unwrap().cociente, 0.2, 1e-9));
    let local = e13.nudo_local_mayor.as_ref().expect("se da el nudo local");
    assert_eq!(local.x, 30.0);
    assert!(local.y < 0.0 && cerca(local.movido_mm, 60.0, 1e-9));
    assert_eq!(en_y.clase, "semirrígido");
}

/// Un tubo inclinado del suelo a la cubierta, guardado como riostra: de (30, −5, 0.2) a
/// (32, −3, 16.2). Sube 16 m y se corre 2.83 m en planta. Arriba se mueve 24 mm en el modo 1 y
/// −1 mm en el modo 3; su pie no se mueve.
fn con_tubo_inclinado(g: &mut Sismica) {
    let pie = Punto {
        x: 30.0,
        y: -5.0,
        z: 0.2,
        piso: "N1".to_owned(),
    };
    let cabeza = Punto {
        x: 32.0,
        y: -3.0,
        z: 16.2,
        piso: "Cubierta".to_owned(),
    };
    g.puntos.insert("PIE".to_owned(), pie);
    g.puntos.insert("CABEZA".to_owned(), cabeza);
    g.riostras.push(Barra {
        piso: "Cubierta".to_owned(),
        ..barra("tubo", "PIE", "CABEZA")
    });
    // Una diagonal de arriostramiento corriente, de 4 m de alto en 20 m: no es una columna.
    g.riostras.push(Barra {
        piso: "N1".to_owned(),
        ..barra("diagonal", "A0", "E4")
    });
    let combinado = cqc_de_dos(24.0, -1.0, RHO_13) / 1000.0;
    for (caso, nudos) in g.movimientos.de_caso.iter_mut() {
        let de_la_cabeza = match caso.as_str() {
            "EY" => [0.0, 0.028],
            "SY" => [0.0, combinado],
            _ => [0.0, 0.0],
        };
        nudos.insert("PIE".to_owned(), [0.0; 2]);
        nudos.insert("CABEZA".to_owned(), de_la_cabeza);
    }
    // Formas como en el libro: el desplazamiento entre la amplitud (0.02 m y 0.001 m) y entre 1000.
    let modales = g.movimientos.modales.get_mut("Modal").unwrap();
    modales.insert("PIE".to_owned(), vec![[0.0; 2]; 3]);
    modales.insert(
        "CABEZA".to_owned(),
        vec![[0.0, 0.0012], [0.0, 0.0], [0.0, -0.001]],
    );
}

#[test]
fn una_columna_inclinada_guardada_como_riostra_tiene_su_deriva() {
    let antes = calculado();
    let s = calcular_con_sismica(|_| {}, |_| {}, con_tubo_inclinado).unwrap();
    let de = |s: &Salida| {
        s.giro_y_derivas
            .derivas
            .iter()
            .find(|d| d.direccion == "Y")
            .unwrap()
            .clone()
    };
    let (y_antes, y) = (de(&antes), de(&s));
    assert_eq!(
        y.tramos,
        y_antes.tramos + 1,
        "entra el tubo y no la diagonal"
    );
    let mayor = y.mayor.as_ref().unwrap();
    assert_eq!((mayor.x, mayor.y), (32.0, -3.0));
    // Su altura es la vertical, 16 m, no su largo.
    assert!(cerca(mayor.altura_m, 16.0, 1e-9), "{}", mayor.altura_m);
    // 24 mm en 16 m es 1.5 mm/m; la mayor de las columnas rectas es 1.25 mm/m.
    let elastica = cqc_de_dos(24.0, -1.0, RHO_13);
    assert!(
        cerca(mayor.elastica_mm, elastica, 1e-9),
        "{}",
        mayor.elastica_mm
    );
    assert!(cerca(
        mayor.sin_torsion,
        y.cd_sobre_ie * elastica / 1000.0 / 16.0,
        1e-12
    ));
    assert_eq!(mayor.donde, "columna inclinada");
}

#[test]
fn una_correa_interior_de_dos_nudos_no_hace_flexible_a_la_cubierta() {
    // Todo el techo se mueve 10 mm y el centro 12. Entre los muros hay además una correa de dos
    // nudos, en x = 25, que se mueve 60 mm: seis veces lo del nivel. No tiene apoyo vertical ni
    // tres nudos: no cuenta como línea del diafragma. El cociente sigue en 0.2, no en 5.
    let con_correa = |g: &mut Sismica| {
        con_alero([10.0, 10.0, 12.0, 10.0, 10.0])(g);
        for (nombre, y) in [("CORREA1", 5.0), ("CORREA2", 15.0)] {
            let punto = Punto {
                x: 25.0,
                y,
                z: 19.0,
                piso: "Techo".to_owned(),
            };
            g.puntos.insert(nombre.to_owned(), punto);
            let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
            de_y.insert(nombre.to_owned(), [0.0, 0.060]);
        }
        g.vigas.push(barra("correa suelta", "CORREA1", "CORREA2"));
    };
    for declarar in [true, false] {
        let proyecto = |p: &mut Value| {
            if declarar {
                lamina(p)
            }
        };
        let s = calcular_con_sismica(proyecto, con_piso_de_techo, con_correa).unwrap();
        let en_y = del_techo(&s, "Y");
        let e13 = en_y.ecuacion_13.as_ref().unwrap();
        assert!(
            cerca(e13.entre_extremos.cociente, 0.2, 1e-9),
            "{}",
            e13.entre_extremos.cociente
        );
        assert_eq!(en_y.clase, "semirrígido");
        let aviso = s
            .avisos
            .iter()
            .find(|a| a.contains("movimiento local") && a.contains("x = 25"));
        assert!(aviso.is_some(), "{:?}", s.avisos);
    }
}

#[test]
fn el_cit_de_una_cubierta_sin_declarar_tiene_veredicto_como_no_flexible() {
    // El techo sobre las puntas: cuatro nudos, dos líneas; la ecuación 13 no se puede medir y
    // nadie lo declara. Sin declaración se trata como no flexible: su CIT cuenta, aparte.
    let s = calcular_con_sismica(|_| {}, con_piso_de_techo, con_techo_sobre_las_puntas).unwrap();
    assert!(!del_techo(&s, "Y").sin_decidir);
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert!(!y.filas.iter().any(|f| f.nivel == "Techo"));
    let fila = y
        .de_cubierta
        .iter()
        .find(|f| f.nivel == "Techo" && f.signo == "+")
        .unwrap();
    let propia = s
        .comprobaciones
        .iter()
        .find(|c| c.que.contains("cubierta «Techo» en Y"));
    let propia = propia.expect("comprobación de la cubierta");
    assert_eq!(propia.veredicto, super::CUMPLE);
    assert!(
        propia.detalle.contains(&format!("{:.4}", fila.cit)),
        "{}",
        propia.detalle
    );
    assert!(
        !s.faltas.iter().any(|f| f.dato.contains("«Techo»")),
        "{:?}",
        s.faltas
    );
    // El giro de las losas y su Ax no cambian por la cubierta.
    let base = calculado();
    let y_base = base
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert_eq!((y.cit, y.ax_mayor), (y_base.cit, y_base.ax_mayor));
    // Declarada semirrígida en Y, con su motivo, se aplica: su CIT tiene veredicto.
    let declarar = |clase: &'static str| {
        move |p: &mut Value| {
            p["diafragmas"] = json!([{
                "pisos": ["Techo"], "clase_y": clase, "clase_x": "rigido",
                "motivo": "decisión de quien proyecta"
            }]);
        }
    };
    let s = calcular_con_sismica(
        declarar("semirrigido"),
        con_piso_de_techo,
        con_techo_sobre_las_puntas,
    );
    let s = s.unwrap();
    let propia = s
        .comprobaciones
        .iter()
        .find(|c| c.que.contains("cubierta «Techo» en Y"))
        .unwrap();
    assert_eq!(propia.veredicto, super::CUMPLE);
    assert!(propia.detalle.starts_with("NO HAY"), "{}", propia.detalle);
    // En X se declara rígida: también tiene su CIT, con veredicto.
    assert!(s
        .comprobaciones
        .iter()
        .any(|c| c.que.contains("cubierta «Techo» en X") && c.veredicto == super::CUMPLE));
    assert!(
        !s.faltas.iter().any(|f| f.dato.contains("«Techo»")),
        "{:?}",
        s.faltas
    );
    // Declarada flexible sin que la ecuación 13 se pueda medir: no se acepta a ciegas. Falta,
    // y su CIT sigue contando.
    let s = calcular_con_sismica(
        declarar("flexible"),
        con_piso_de_techo,
        con_techo_sobre_las_puntas,
    );
    let s = s.unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato.contains("declarado de «Techo» en Y"));
    assert!(falta.expect("falta").falta.contains("no se pudo medir"));
    let propia = s
        .comprobaciones
        .iter()
        .find(|c| c.que.contains("cubierta «Techo» en Y"));
    assert_eq!(propia.expect("sigue su CIT").veredicto, super::CUMPLE);
}

#[test]
fn lo_declarado_del_diafragma_se_rechaza_si_esta_mal() {
    let con = |diafragmas: Value| {
        calcular_con_sismica(|p| p["diafragmas"] = diafragmas, con_piso_de_techo, |_| {})
            .unwrap_err()
            .to_string()
    };
    let e = con(json!([{"pisos": ["Techo"], "lamina_metalica": true, "motivo": " "}]));
    assert!(e.contains("«motivo»"), "{e}");
    let e = con(json!([{"pisos": ["Techo"], "clase": "blando", "motivo": "x"}]));
    assert!(e.contains("«blando»"), "{e}");
    let e = con(json!([{"pisos": ["Techo"], "clase_y": "blando", "motivo": "x"}]));
    assert!(e.contains("«blando»"), "{e}");
    let e = con(json!([{"pisos": ["Techo"], "dimension_x_m": 80.0, "motivo": "x"}]));
    assert!(e.contains("una sola dimensión"), "{e}");
    let e = con(json!([{"pisos": ["Techo"], "motivo": "x"}]));
    assert!(e.contains("no declara nada"), "{e}");
}
