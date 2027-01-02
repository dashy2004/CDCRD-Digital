//! Lo que halló la segunda revisión del giro y las derivas, cada fallo con su prueba. Todo
//! sobre el edificio inventado de `edificio_sismica`, con las cuentas a mano a la vista.

use serde_json::json;

use super::edificio_pruebas::{calcular_con, calcular_con_sismica, cerca};
use super::edificio_sismica::{cqc_de_dos, nudo, RHO_13};
use super::{Salida, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Barra, Punto, Sismica};

/// Multiplica los desplazamientos del caso de torsión: un edificio que gira más.
fn con_mas_giro(veces: f64) -> impl Fn(&mut Sismica) {
    move |g| {
        for u in g.movimientos.de_caso.get_mut("MT").unwrap().values_mut() {
            *u = u.map(|x| x * veces);
        }
    }
}

fn fila_de_giro<'a>(
    s: &'a Salida,
    direccion: &str,
    nivel: &str,
    signo: &str,
) -> &'a super::FilaDeGiro {
    let giro = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == direccion);
    let filas = &giro.expect("hay giro").filas;
    let suya = filas.iter().find(|f| f.nivel == nivel && f.signo == signo);
    suya.expect("hay fila")
}

#[test]
fn n1_con_s1_de_0_6_o_mas_las_derivas_llevan_el_factor_de_2_10_8_2_1_7() {
    // Con S1 = 1.5 g el mínimo de la ecuación 24 pasa del cortante espectral y las derivas se
    // escalan: f = 0.5·S1·Ie/R·W / Vt > 1. La deriva de diseño es Cd·f·δe / (Ie·h).
    let s = calcular_con(|p| p["sitio"]["s1"]["valor"] = json!(1.5), |_| {}).unwrap();
    let f = s.direcciones[1].escala_de_derivas.as_ref().unwrap().factor;
    assert!(f > 1.05, "{f}");
    let derivas = s.giro_y_derivas.derivas.iter().find(|d| d.direccion == "Y");
    let derivas = derivas.expect("hay derivas en Y");
    let mayor = derivas.mayor.as_ref().unwrap();
    let esperada = derivas.cd_sobre_ie * f * mayor.elastica_mm / 1000.0 / mayor.altura_m;
    assert!(
        cerca(mayor.sin_torsion, esperada, 1e-9),
        "{} y {esperada}",
        mayor.sin_torsion
    );
}

#[test]
fn n2_un_borde_que_retrocede_no_esconde_el_giro() {
    // Torsión 16 veces mayor. En N2, entre N1 y N2, el estático en Y da 6 mm en las puntas y la
    // torsión, (1.0 − 0.4) × 16 = 9.6 mm en x = 60 y −9.6 mm en x = 0: derivas de 15.6 y −3.6 mm.
    // El promedio de los dos extremos es 6 mm y CIT = 15.6 / 6 = 2.6. Con valores absolutos
    // saldría 15.6 / 9.6 = 1.625.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_mas_giro(16.0)).unwrap();
    let fila = fila_de_giro(&s, "Y", "N2", "+");
    assert!(cerca(fila.cit, 2.6, 1e-9), "{}", fila.cit);
    // Desplazamientos: 10 + 16 = 26 mm y 10 − 16 = −6 mm; promedio 10 mm.
    // Ax = (26 / (1.2 × 10))² = 4.69, que se queda en 3.
    assert!(cerca(fila.ax, 3.0, 1e-12), "{}", fila.ax);
    let del_giro = s
        .comprobaciones
        .iter()
        .find(|c| c.que.contains("torsional en Y"));
    assert_eq!(del_giro.expect("se comprueba").veredicto, NO_CUMPLE);
}

#[test]
fn n5_una_esquina_sin_dato_en_el_caso_de_torsion_es_una_falta_y_no_un_cumple() {
    let sin_esquina = |g: &mut Sismica| {
        g.movimientos
            .de_caso
            .get_mut("MT")
            .unwrap()
            .remove(&nudo("C", 8.0));
    };
    let s = calcular_con_sismica(|_| {}, |_| {}, sin_esquina).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato.contains("giro de la planta en Y"));
    let falta = falta.expect("la falta nombra el giro en Y");
    assert!(
        falta.falta.contains("«C8»") && falta.falta.contains("«MT»"),
        "{falta:?}"
    );
    assert!(falta.lo_daria.contains("Joint Displacements"), "{falta:?}");
    assert!(!s
        .comprobaciones
        .iter()
        .any(|c| c.que.contains("torsional en Y")));
}

/// Añade un nudo de borde sin columna en (60, 10), en N1 y N2, unido por una viga a la
/// esquina C. En N2 se mueve más que las esquinas: 14 mm en el estático (las puntas, 10) y
/// 9 mm en el modo 1 (las puntas, 6).
fn con_nudo_de_borde(g: &mut Sismica) {
    for (z, piso, veces) in [(4.0, "N1", 1.0), (8.0, "N2", 1.5)] {
        let (nuevo, esquina) = (format!("X{z}"), nudo("C", z));
        let punto = Punto {
            x: 60.0,
            y: 10.0,
            z,
            piso: piso.to_owned(),
        };
        g.puntos.insert(nuevo.clone(), punto);
        g.vigas.push(Barra {
            nombre: format!("viga CX {z}"),
            piso: piso.to_owned(),
            i: esquina.clone(),
            j: nuevo.clone(),
            seccion: "V40x60".to_owned(),
        });
        for (caso, nudos) in g.movimientos.de_caso.iter_mut() {
            let de_la_esquina = nudos[&esquina];
            // El caso de torsión gira alrededor de (30, 10): en y = 10 no mueve en X.
            let suyo = match caso.as_str() {
                "MT" => [0.0, de_la_esquina[1]],
                "EY" | "SY" => de_la_esquina.map(|u| u * if veces > 1.0 { 1.4 } else { 1.0 }),
                _ => de_la_esquina,
            };
            nudos.insert(nuevo.clone(), suyo);
        }
        let modales = g.movimientos.modales.get_mut("Modal").unwrap();
        let mut formas = modales[&esquina].clone();
        formas[0] = formas[0].map(|u| u * veces);
        modales.insert(nuevo, formas);
    }
}

#[test]
fn n4_con_h_1_la_deriva_se_mide_tambien_en_los_nudos_del_borde_sin_columna() {
    let s = calcular_con_sismica(
        |_| {},
        |_| {},
        |g| {
            con_nudo_de_borde(g);
            con_mas_giro(2.0)(g);
        },
    )
    .unwrap();
    let giro = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert!(giro.h1, "CIT = {}", giro.cit);
    let derivas = s
        .giro_y_derivas
        .derivas
        .iter()
        .find(|d| d.direccion == "Y")
        .unwrap();
    let del_borde = derivas
        .por_piso
        .iter()
        .chain(&derivas.mayor)
        .find(|f| f.x == 60.0 && f.y == 10.0 && f.piso == "N1 a N2");
    let del_borde = del_borde.expect("la mayor de N1 a N2 está en el nudo del borde");
    // De N1 a N2 en (60, 10): modo 1, 9 − 3 = 6 mm; modo 3, 0.6 − 0.5 = 0.1 mm.
    let elastica = cqc_de_dos(6.0, 0.1, RHO_13);
    assert!(
        cerca(del_borde.elastica_mm, elastica, 1e-9),
        "{}",
        del_borde.elastica_mm
    );
    assert!(cerca(del_borde.altura_m, 4.0, 1e-12));
}

/// Lo que el libro da como mayor desplazamiento del estático en Y en N2: 10 mm, en las puntas.
fn con_unidad_declarada(maximo_m: Option<f64>) -> impl Fn(&mut Sismica) {
    move |g| {
        g.unidad_declarada = Some("mm".to_owned());
        for fila in g.max_sobre_promedio.iter_mut().filter(|m| !m.de_derivas) {
            fila.maximo = maximo_m;
        }
    }
}

#[test]
fn n3_la_unidad_declarada_de_los_desplazamientos_se_contrasta_con_el_libro() {
    // Las puntas se mueven 10 mm en N2 con el estático en Y. Si el libro dice lo mismo, la
    // unidad declarada vale.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_unidad_declarada(Some(0.010))).unwrap();
    assert!(
        !s.faltas.iter().any(|f| f.dato.contains("unidad")),
        "{:?}",
        s.faltas
    );
    // Si el libro dice 10 m, los archivos están en otra unidad: es un error, no un resultado.
    let e = calcular_con_sismica(|_| {}, |_| {}, con_unidad_declarada(Some(10.0))).unwrap_err();
    let e = e.to_string();
    assert!(
        e.contains("«mm»") && e.contains("«EY»") && e.contains("0.0010"),
        "{e}"
    );
    // Sin nada con qué cruzarla no se da por buena: falta.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_unidad_declarada(None)).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "unidad de los desplazamientos");
    assert!(falta
        .expect("falta")
        .lo_daria
        .contains("Story Max Over Avg Displacements"));
}

#[test]
fn el_escalado_del_cortante_dinamico_no_es_un_incumplimiento_sino_un_factor() {
    use super::HAY_QUE_APLICAR;
    // En X, Vt = 2 960 kN y Vb = 3 700 kN: factor 1.25, que las combinaciones del edificio
    // inventado llevan (1.625 = 1.3 × 1.25). En Y, Vt = 3 600 kN pasa de Vb.
    let s = super::edificio_pruebas::calculado();
    let de = |s: &Salida, eje: &str| {
        let suya = s
            .comprobaciones
            .iter()
            .find(|c| c.que == format!("Escalado del cortante dinámico en {eje}"));
        suya.expect("se comprueba").clone()
    };
    let x = de(&s, "X");
    assert_eq!(x.veredicto, super::CUMPLE);
    assert!(x.detalle.starts_with("SE APLICA ×1.250"), "{}", x.detalle);
    assert!(de(&s, "Y").detalle.starts_with("NO HACE FALTA escalar"));
    // Si una combinación lleva el caso sin el factor, no cumple, y se dice cuál.
    let s = calcular_con(
        |_| {},
        |e| e.combos.get_mut("U7 X").unwrap().terms[2].1 = 1.3,
    )
    .unwrap();
    let x = de(&s, "X");
    assert_eq!(x.veredicto, NO_CUMPLE);
    assert!(
        x.detalle.starts_with("FALTA APLICAR ×1.250") && x.detalle.contains("«U7 X» (1.300)"),
        "{}",
        x.detalle
    );
    // Sin combinaciones en el libro no se puede ver: hay que aplicarlo.
    let s = calcular_con(|_| {}, |e| e.combos.clear()).unwrap();
    let x = de(&s, "X");
    assert_eq!(x.veredicto, HAY_QUE_APLICAR);
    assert!(x.detalle.starts_with("×1.250"), "{}", x.detalle);
    assert!(!s.no_cumple());
}
