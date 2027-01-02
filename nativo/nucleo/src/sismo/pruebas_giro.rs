//! Giro de la planta del edificio inventado, con las cuentas a mano a la vista. Los
//! desplazamientos están en la cabecera de `edificio_sismica`.

use serde_json::json;

use super::edificio_pruebas::{calculado, calcular_con_sismica, cerca};
use super::{FilaDeGiro, Giro, Salida, COMPLETO, CUMPLE, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Losa, Sismica};

fn giro<'a>(s: &'a Salida, direccion: &str) -> &'a Giro {
    let suyo = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == direccion);
    suyo.expect("hay giro en esa dirección")
}

fn fila<'a>(g: &'a Giro, nivel: &str, signo: &str) -> &'a FilaDeGiro {
    let suya = g
        .filas
        .iter()
        .find(|f| f.nivel == nivel && f.signo == signo);
    suya.expect("hay fila de ese nivel y ese signo")
}

/// Multiplica los desplazamientos del caso de torsión: un edificio que gira más.
fn con_mas_giro(veces: f64) -> impl FnOnce(&mut Sismica) {
    move |g| {
        for u in g.movimientos.de_caso.get_mut("MT").unwrap().values_mut() {
            *u = u.map(|x| x * veces);
        }
    }
}

#[test]
fn la_planta_de_cada_nivel_sale_de_las_vigas_que_llegan_a_su_cota() {
    let s = calculado();
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
    let plantas = &s.giro_y_derivas.plantas;
    let dichas: Vec<(&str, f64, [f64; 2])> = plantas
        .iter()
        .map(|p| (p.piso.as_str(), p.cota_m, p.x))
        .collect();
    // N3 solo tiene losa entre los núcleos: de x = 20 a x = 40.
    let esperadas = [
        ("N1", 4.0, [0.0, 60.0]),
        ("N2", 8.0, [0.0, 60.0]),
        ("N3", 12.0, [20.0, 40.0]),
        ("Cubierta", 16.0, [0.0, 60.0]),
    ];
    assert_eq!(dichas, esperadas);
    assert!(plantas
        .iter()
        .all(|p| p.y == [0.0, 20.0] && p.origen.starts_with("deducida")));
}

#[test]
fn el_caso_de_torsion_se_lleva_al_5_por_ciento_de_la_dimension_que_toca() {
    let s = calculado();
    let t = s.giro_y_derivas.torsion_accidental.as_ref().unwrap();
    // En Y, el caso ya lleva el 5 % del largo de cada planta: 3 m en las de 60 m y 1 m en N3.
    assert!(t.niveles.iter().all(|x| cerca(x.factor[1], 1.0, 1e-9)));
    assert!(cerca(t.factor_del_conjunto[1], 1.0, 1e-9));
    let n2 = t.niveles.iter().find(|x| x.piso == "N2").unwrap();
    assert!(cerca(n2.momento_knm, 3_046.32, 1e-6) && cerca(n2.fuerza_kn[1], 1_015.44, 1e-6));
    assert!(cerca(n2.excentricidad_del_caso_m[1], 3.0, 1e-9));
    // En X hace falta el 5 % del ancho, 0.05 × 20 = 1 m, por la fuerza de cada nivel, sumado
    // de cada nivel hacia arriba (2.10.8.1.11): al pie de la cubierta, 1 440 kN·m; de N3,
    // 1 980; de N2, 3 060; de N1, 3 600. El caso deja ahí 4 061.76, 4 569.48, 7 615.80 y
    // 9 138.96 kN·m. El factor de cada nivel es el cociente de los acumulados:
    // 0.354526, 0.433310, 0.401796 y 0.393918.
    assert!(cerca(n2.factor[0], 0.401_796, 1e-6));
    assert!(cerca(n2.torsor_acumulado_pedido_knm[0], 3_060.0, 1e-6));
    assert!(cerca(n2.torsor_acumulado_del_caso_knm, 7_615.80, 1e-6));
    let n3 = t.niveles.iter().find(|x| x.piso == "N3").unwrap();
    assert!(cerca(n3.factor[0], 0.433_310, 1e-6));
    // Sin niveles sin losa, las dos lecturas de la torsión de encima coinciden.
    assert_eq!(
        n3.factor_con_la_fuerza_de_encima,
        n3.factor_sin_la_fuerza_de_encima
    );
    // El conjunto: (1 440 + 540 + 1 080 + 540) × 1 m / 9 138.96 kN·m = 0.393918.
    assert!(cerca(t.factor_del_conjunto[0], 0.393_918, 1e-6));
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("sismo en X") && a.contains("factor 0.3545")));
}

#[test]
fn el_cit_se_mide_con_las_derivas_de_los_dos_extremos_de_cada_losa() {
    let s = calculado();
    let y = giro(&s, "Y");
    // N2, torsión +: la punta de x = 60 deriva (10 − 4) + (1.0 − 0.4) = 6.6 mm y la de x = 0,
    // 6 − 0.6 = 5.4 mm. CIT = 6.6 / ((6.6 + 5.4) / 2) = 1.10.
    let n2 = fila(y, "N2", "+");
    assert!(cerca(n2.deriva_maxima_mm, 6.6, 1e-9) && cerca(n2.deriva_promedio_mm, 6.0, 1e-9));
    assert!(cerca(n2.cit, 1.10, 1e-9) && cerca(n2.cit_con_bordes_medios, 1.10, 1e-9));
    assert_eq!((n2.desde.as_str(), n2.esquinas.len()), ("N1", 4));
    // N3: sus extremos son los núcleos, x = 20 y x = 40. Deriva 6 − 4 = 2 mm más o menos
    // (1.4 − 1.0) / 3 = 0.1333 mm: CIT = 2.1333 / 2 = 1.066667.
    assert!(cerca(fila(y, "N3", "−").cit, 1.066_667, 1e-6));
    // La cubierta se mide desde N2 en las puntas, porque en N3 allí no hay losa:
    // (18 − 10) + (1.8 − 1.0) = 8.8 mm y 7.2 mm. CIT = 8.8 / 8 = 1.10.
    let cubierta = fila(y, "Cubierta", "+");
    assert_eq!(cubierta.desde, "N2");
    assert!(cerca(cubierta.deriva_maxima_mm, 8.8, 1e-9) && cerca(cubierta.cit, 1.10, 1e-9));
    // Ax con desplazamientos: 11 / (1.2 × 10) = 0.9167, al cuadrado menos que 1: vale 1.
    assert!(cerca(n2.desplazamiento_maximo_mm, 11.0, 1e-9) && n2.ax == 1.0);
    assert!(cerca(y.cit, 1.10, 1e-9) && !y.h1 && y.ax_que_se_aplica == 1.0);
    assert!(y.clasificacion.starts_with("sin irregularidad"));
}

#[test]
fn en_x_la_torsion_entra_con_el_factor_de_cada_nivel() {
    let s = calculado();
    let x = giro(&s, "X");
    // N2: deriva 3.5 − 1.5 = 2 mm en los dos bordes. El caso de torsión mueve el borde y = 0
    // (1.0 − 0.4) / 3 = 0.2 mm, por 0.401796 = 0.080359 mm. CIT = 2.080359 / 2 = 1.040180.
    let n2 = fila(x, "N2", "+");
    assert!(cerca(n2.factor_de_torsion, 0.401_796, 1e-6) && cerca(n2.cit, 1.040_180, 1e-6));
    // Sin llevarlo al ancho daría 2.2 / 2 = 1.10.
    assert!(cerca(n2.cit_con_la_torsion_del_modelo, 1.10, 1e-9));
    // N3: 5 − 3.5 = 1.5 mm; torsión (1.4 − 1.0) / 3 × 0.433310 = 0.057775 mm: 1.038516.
    assert!(cerca(fila(x, "N3", "+").cit, 1.038_516, 1e-6));
    assert!(cerca(x.cit, 1.040_180, 1e-6) && x.nivel == "N2");
}

#[test]
fn las_tablas_max_over_avg_no_sirven_para_el_cit_salvo_con_diafragma_rigido() {
    // ETABS da 1.5 para N2 en Y: promedia las puntas con los núcleos. Con los extremos es 1.10.
    assert!(cerca(giro(&calculado(), "Y").cit, 1.10, 1e-9));
    // Sin desplazamientos de los nudos, las tablas solas no bastan: INCOMPLETO.
    let sin_nudos = |g: &mut Sismica| g.movimientos.de_caso.clear();
    let s = calcular_con_sismica(|_| {}, |_| {}, sin_nudos).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s.giro_y_derivas.giro.is_empty());
    let dice = |texto: &str| s.faltas.iter().any(|f| f.falta.contains(texto));
    assert!(
        dice("«Max Over Avg»") && dice("no se usan"),
        "{:?}",
        s.faltas
    );
    // Con el diafragma declarado rígido sí valen: 1.5 es irregularidad extrema, que en la
    // categoría D no se permite. Ax = (1.4286 / 1.2)² = 1.417234.
    let rigido = calcular_con_sismica(
        |p| p["diafragma_rigido"] = json!({"motivo": "losa maciza de 20 cm sin huecos"}),
        |_| {},
        sin_nudos,
    )
    .unwrap();
    let y = giro(&rigido, "Y");
    assert!(cerca(y.cit, 1.5, 1e-12) && y.extrema && cerca(y.ax_mayor, 1.417_234, 1e-6));
    assert!(y.de_donde_sale.contains("Max Over Avg"));
    let giro_y = rigido
        .comprobaciones
        .iter()
        .find(|c| c.que.ends_with("torsional en Y"))
        .unwrap();
    assert_eq!(giro_y.veredicto, NO_CUMPLE);
    assert_eq!(giro_y.cita.numeral, "2.10.4.1.2.2");
}

#[test]
fn con_irregularidad_h1_se_aplica_ax_y_se_avisa_de_las_conexiones() {
    // El caso de torsión mueve el triple: en N2, 6 + 1.8 = 7.8 mm y 4.2 mm: CIT = 1.30.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_mas_giro(3.0)).unwrap();
    let y = giro(&s, "Y");
    assert!(cerca(y.cit, 1.30, 1e-9) && y.h1 && !y.extrema);
    assert!(y.clasificacion.contains("moderada"));
    // Ax: (13 / (1.2 × 10))² = 1.0833² = 1.173611, y en la categoría D se aplica.
    assert!(cerca(y.ax_mayor, 1.173_611, 1e-6) && cerca(y.ax_que_se_aplica, 1.173_611, 1e-6));
    assert!(y
        .notas
        .iter()
        .any(|n| n.contains("25 %") && n.contains("2.10.4.1.1")));
    let giro_y = s
        .comprobaciones
        .iter()
        .find(|c| c.que.ends_with("torsional en Y"))
        .unwrap();
    assert_eq!(giro_y.veredicto, CUMPLE);
    assert!(
        giro_y.detalle.contains("CIT = 1.3000"),
        "{}",
        giro_y.detalle
    );
    // En la categoría B no se amplifica (2.10.8.1.14 lo pide de la C a la F).
    let en_b = calcular_con_sismica(
        |p| {
            // Clase A: SDS = 2/3 × 0.8 × 0.5 = 0.267 g y SD1 = 2/3 × 0.8 × 0.24 = 0.128 g.
            p["sitio"]["ss"]["valor"] = json!(0.5);
            p["sitio"]["s1"]["valor"] = json!(0.24);
            p["sitio"]["clase"] = json!("A");
            p["redundancia"] = json!({"valor": 1.0, "motivo": "prueba"});
        },
        |_| {},
        con_mas_giro(3.0),
    )
    .unwrap();
    assert_eq!(
        en_b.diseno.categoria_de_diseno_sismico.as_deref(),
        Some("B")
    );
    assert_eq!(giro(&en_b, "Y").ax_que_se_aplica, 1.0);
}

#[test]
fn cerca_del_limite_se_dan_cuatro_cifras_y_se_avisa() {
    // Con 2.02 veces el giro, CIT = 1 + 0.1 × 2.02 = 1.2020: pasa de 1.20 por un 0.17 %.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_mas_giro(2.02)).unwrap();
    let y = giro(&s, "Y");
    assert!(y.h1 && cerca(y.cit, 1.202, 1e-9));
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.starts_with("En Y") && a.contains("cambia de lado"))
        .expect("avisa");
    assert!(
        aviso.contains("1.2020") && aviso.contains("0.17 %"),
        "{aviso}"
    );
    // Lejos del límite no hay aviso del CIT.
    assert!(!calculado()
        .avisos
        .iter()
        .any(|a| a.contains("el CIT mayor") && a.contains("cambia de lado")));
}

#[test]
fn la_irregularidad_extrema_en_las_dos_direcciones_pide_rho_1_3() {
    // Con ρ declarado en 1.0 y el giro extremo en X y en Y, 2.10.4.1.2.3 no se cumple. Se
    // agranda el giro hasta que en X, con su factor, también pasa de 1.40.
    let s = calcular_con_sismica(
        |p| p["redundancia"] = json!({"valor": 1.0, "motivo": "prueba"}),
        |_| {},
        con_mas_giro(10.5),
    )
    .unwrap();
    let (x, y) = (giro(&s, "X"), giro(&s, "Y"));
    // Y: 1 + 0.1 × 10.5 = 2.05. X en N2: 1 + 0.040180 × 10.5 = 1.4219.
    assert!(cerca(y.cit, 2.05, 1e-9) && cerca(x.cit, 1.421_9, 1e-4));
    let rho = s
        .comprobaciones
        .iter()
        .find(|c| c.que.starts_with("Factor de redundancia"));
    assert_eq!(rho.expect("se comprueba ρ").veredicto, NO_CUMPLE);
    assert!(s.no_cumple());
}

#[test]
fn con_los_panos_de_floor_object_connectivity_da_lo_mismo() {
    let con_panos = |g: &mut Sismica| {
        let pano = |piso: &str, z: f64, columnas: [&str; 4]| Losa {
            nombre: format!("losa de {piso}"),
            piso: piso.to_owned(),
            puntos: columnas.iter().map(|c| format!("{c}{z}")).collect(),
        };
        let completa = ["A", "C", "D", "B"];
        g.losas = Some(vec![
            pano("N1", 4.0, completa),
            pano("N2", 8.0, completa),
            pano("N3", 12.0, ["E", "G", "H", "F"]),
            pano("Cubierta", 16.0, completa),
        ]);
        // Con su sección: sin ella no se sabría cuáles son losa, y H-3 quedaría en falta.
        for piso in ["N1", "N2", "N3", "Cubierta"] {
            g.areas.push(crate::etabs::AreaAsignada {
                nombre: format!("losa de {piso}"),
                piso: piso.to_owned(),
                seccion: "Losa 20".to_owned(),
                tipo: "Slab".to_owned(),
            });
        }
        g.vigas.clear();
    };
    // Los mismos paños sin «Area Assignments»: H-3 queda en falta aunque esté declarada.
    let sin_seccion = |g: &mut Sismica| {
        con_panos(g);
        g.areas.clear();
    };
    let s = calcular_con_sismica(|_| {}, |_| {}, sin_seccion).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato.starts_with("H-3"))
        .expect("falta");
    assert!(falta.falta.contains("no nombra ningún paño"), "{falta:?}");
    assert!(!falta.lo_daria.contains("irregularidades.H-3"), "{falta:?}");
    assert!(s
        .avisos
        .iter()
        .any(|a| a.contains("no se conoce la sección de ningún paño")));
    let s = calcular_con_sismica(|_| {}, |_| {}, con_panos).unwrap();
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
    assert!(s.giro_y_derivas.plantas[0]
        .origen
        .contains("Floor Object Connectivity"));
    let (y, de_base) = (giro(&s, "Y"), calculado());
    assert!(cerca(y.cit, giro(&de_base, "Y").cit, 1e-12));
    // Las columnas de punta siguen sin piso en la cota 12: quedan fuera del paño de N3.
    assert_eq!(fila(y, "Cubierta", "+").desde, "N2");
}
