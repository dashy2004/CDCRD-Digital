//! El contorno de la planta, el torsor que cambia de signo dentro de un caso y la fila de la
//! irregularidad torsional cuando todas las losas están por decidir. Sobre el edificio inventado.

use serde_json::{json, Value};

use super::contorno::contornos;
use super::edificio_pruebas::{calculado, calcular_con_sismica, cerca};
use super::edificio_sismica::nudo;
use super::pruebas_irregulares::con_planta_en_l;
use super::{CUMPLE, HAY_QUE_DECIDIR, INCOMPLETO};
use crate::etabs::{Barra, Punto, Sismica};

#[test]
fn el_contorno_de_una_planta_en_l_es_un_lazo_de_seis_vertices() {
    // N2 en L: 40 × 20 más un brazo de 20 × 10. Área 800 + 200 = 1 000 m².
    let s = calcular_con_sismica(|_| {}, |_| {}, con_planta_en_l).unwrap();
    let n2 = s
        .giro_y_derivas
        .plantas
        .iter()
        .find(|p| p.piso == "N2")
        .unwrap();
    assert_eq!(n2.contorno.len(), 1);
    let lazo = &n2.contorno[0];
    assert!(cerca(lazo.area_m2, 1000.0, 1e-9) && !lazo.es_hueco);
    // Los nudos intermedios de un lado recto no son vértices: quedan las seis esquinas.
    let mut esquinas = lazo.puntos.clone();
    esquinas.sort_by(|a, b| a[0].total_cmp(&b[0]).then(a[1].total_cmp(&b[1])));
    let esperadas = [
        [0.0, 0.0],
        [0.0, 20.0],
        [40.0, 10.0],
        [40.0, 20.0],
        [60.0, 0.0],
        [60.0, 10.0],
    ];
    assert_eq!(esquinas, esperadas);
    // Sin paños la planta se deduce de las vigas y no hay contorno que dar.
    assert!(calculado()
        .giro_y_derivas
        .plantas
        .iter()
        .all(|p| p.contorno.is_empty()));
}

#[test]
fn una_abertura_es_un_lazo_aparte_aunque_los_panos_no_compartan_todos_sus_nudos() {
    // Un anillo de 30 × 30 con un hueco de 10 × 10 en el centro, hecho con cuatro paños: los de
    // abajo y arriba van de lado a lado y los de los lados se apoyan en ellos sin nudo común en
    // sus bordes largos.
    let rectangulo =
        |x: [f64; 2], y: [f64; 2]| vec![[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
    let panos = [
        rectangulo([0.0, 30.0], [0.0, 10.0]),
        rectangulo([0.0, 30.0], [20.0, 30.0]),
        rectangulo([0.0, 10.0], [10.0, 20.0]),
        rectangulo([20.0, 30.0], [10.0, 20.0]),
    ];
    let lazos = contornos(&panos).expect("cierra");
    assert_eq!(lazos.len(), 2);
    assert!(cerca(lazos[0].area_m2, 900.0, 1e-9) && !lazos[0].es_hueco);
    assert!(cerca(lazos[1].area_m2, 100.0, 1e-9) && lazos[1].es_hueco);
    assert_eq!((lazos[0].puntos.len(), lazos[1].puntos.len()), (4, 4));
    // Dos losas separadas son dos lazos de fuera.
    let separadas = [
        rectangulo([0.0, 10.0], [0.0, 10.0]),
        rectangulo([20.0, 30.0], [0.0, 5.0]),
    ];
    let lazos = contornos(&separadas).expect("cierra");
    assert_eq!(
        lazos.iter().map(|l| l.es_hueco).collect::<Vec<_>>(),
        [false, false]
    );
    assert!(cerca(lazos[0].area_m2, 100.0, 1e-9) && cerca(lazos[1].area_m2, 50.0, 1e-9));
}

#[test]
fn un_caso_de_torsion_cuyo_torsor_cambia_de_signo_entre_pisos_es_una_falta() {
    let al_reves_en_n3 = |g: &mut Sismica| {
        let suya = g
            .fuerzas_de_piso
            .iter_mut()
            .find(|f| f.caso == "MT" && f.piso == "N3");
        let suya = suya.unwrap();
        suya.t = -suya.t;
    };
    let s = calcular_con_sismica(|_| {}, |_| {}, al_reves_en_n3).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "torsión accidental")
        .expect("falta");
    assert!(
        falta.falta.contains("«MT»") && falta.falta.contains("cambia de signo"),
        "{falta:?}"
    );
    assert!(falta.falta.contains("«N3»"), "{falta:?}");
    assert!(calculado().faltas.is_empty());
}

/// Todas las losas se comban con el estático en Y: los núcleos se mueven cuatro veces lo que
/// las puntas, δMD / ΔPD = 3. N3, que solo tiene losa entre núcleos, lleva además una línea en
/// x = 30 con tres nudos que se mueven cuatro veces lo que sus núcleos.
fn todas_se_comban(g: &mut Sismica) {
    let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
    for z in [4.0, 8.0, 16.0] {
        let de_las_puntas = de_y[&nudo("A", z)][1];
        for columna in ["E", "F", "G", "H"] {
            de_y.insert(nudo(columna, z), [0.0, 4.0 * de_las_puntas]);
        }
    }
    let de_los_nucleos = de_y[&nudo("E", 12.0)][1];
    for (nombre, y) in [("M1", 0.0), ("M2", 10.0), ("M3", 20.0)] {
        let punto = Punto {
            x: 30.0,
            y,
            z: 12.0,
            piso: "N3".to_owned(),
        };
        g.puntos.insert(nombre.to_owned(), punto);
        for (k, otro) in ["E", "G"].into_iter().enumerate() {
            g.vigas.push(Barra {
                nombre: format!("viga {nombre} {k}"),
                piso: "N3".to_owned(),
                i: nudo(otro, 12.0),
                j: nombre.to_owned(),
                seccion: "V40x60".to_owned(),
            });
        }
    }
    for nudos in g.movimientos.de_caso.values_mut() {
        for nombre in ["M1", "M2", "M3"] {
            nudos.insert(nombre.to_owned(), [0.0; 2]);
        }
    }
    let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
    for nombre in ["M1", "M2", "M3"] {
        de_y.insert(nombre.to_owned(), [0.0, 4.0 * de_los_nucleos]);
    }
    let modales = g.movimientos.modales.get_mut("Modal").unwrap();
    for nombre in ["M1", "M2", "M3"] {
        modales.insert(nombre.to_owned(), vec![[0.0; 2]; 3]);
    }
}

#[test]
fn con_todas_las_losas_flexibles_por_decidir_la_irregularidad_torsional_no_sale_cumple() {
    let todas = |p: &mut Value| {
        p["diafragmas"] = json!([{
            "pisos": ["N1", "N2", "N3", "Cubierta"], "clase_y": "flexible", "motivo": "así se modeló"
        }]);
    };
    let s = calcular_con_sismica(todas, |_| {}, todas_se_comban).unwrap();
    let y = s
        .giro_y_derivas
        .giro
        .iter()
        .find(|g| g.direccion == "Y")
        .unwrap();
    assert!(
        y.filas.is_empty() && !y.de_losa_flexible.is_empty(),
        "{:?}",
        s.avisos
    );
    let suya = s
        .comprobaciones
        .iter()
        .find(|c| c.que == "Irregularidad torsional en Y")
        .unwrap();
    assert_eq!(suya.veredicto, HAY_QUE_DECIDIR, "{}", suya.detalle);
    assert!(suya.detalle.contains("por decidir"), "{}", suya.detalle);
    // En X nadie declara nada: sigue con su veredicto.
    let en_x = s
        .comprobaciones
        .iter()
        .find(|c| c.que == "Irregularidad torsional en X")
        .unwrap();
    assert_eq!(en_x.veredicto, CUMPLE);
}

#[test]
fn el_sentido_de_un_caso_de_torsion_se_mira_en_el_momento_de_cada_piso() {
    // Torsor acumulado de «MT» al pie de cada piso, de arriba abajo: 3 000, 2 000, 5 000 y
    // 6 000 kN·m. Todos del mismo signo, pero el momento de N3 es 2 000 − 3 000 = −1 000: va
    // al revés que los de los demás.
    let con_n3_al_reves = |g: &mut Sismica| {
        for (piso, torsor) in [
            ("Cubierta", 3000.0),
            ("N3", 2000.0),
            ("N2", 5000.0),
            ("N1", 6000.0),
        ] {
            let suya = g
                .fuerzas_de_piso
                .iter_mut()
                .find(|f| f.caso == "MT" && f.piso == piso);
            suya.unwrap().t = torsor / super::edificio_pruebas::G;
        }
    };
    let s = calcular_con_sismica(|_| {}, |_| {}, con_n3_al_reves).unwrap();
    let falta = s
        .faltas
        .iter()
        .find(|f| f.dato == "torsión accidental")
        .expect("falta");
    assert!(
        falta.falta.contains("cambia de signo") && falta.falta.contains("«N3»"),
        "{falta:?}"
    );
    assert!(!falta.falta.contains("«N2»"), "{falta:?}");
}
