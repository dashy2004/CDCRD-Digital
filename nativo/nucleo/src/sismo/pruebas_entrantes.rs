//! Las dos medidas de un entrante (H-2) y sus tres salidas, en plantas inventadas de 20 × 10 m
//! a las que se les quitan rectángulos.

use super::huella::{entrante, Entrante, Salida};
use super::pasos::Registro;
use super::planta_panos::planta_de;
use crate::etabs::{Losa, Punto, Sismica};

const HAY: Salida = Salida::Hay;
const NO_HAY: Salida = Salida::NoHay;
const POR_DECIDIR: Salida = Salida::PorDecidir;

/// Planta de 20 × 10 m sin los rectángulos (x0, y0, x1, y1) que se le quitan, con un paño por
/// cada celda de la retícula que forman sus lados, y girada los grados que se digan.
fn sin_huecos(huecos: &[[f64; 4]], grados: f64) -> Entrante {
    let mut xs = vec![0.0, 20.0];
    let mut ys = vec![0.0, 10.0];
    for h in huecos {
        xs.extend([h[0], h[2]]);
        ys.extend([h[1], h[3]]);
    }
    for lineas in [&mut xs, &mut ys] {
        lineas.sort_by(f64::total_cmp);
        lineas.dedup();
    }
    let (seno, coseno) = grados.to_radians().sin_cos();
    let girado = |x: f64, y: f64| [x * coseno - y * seno, x * seno + y * coseno];
    let mut g = Sismica::default();
    let mut losas = Vec::new();
    for i in 0..xs.len() - 1 {
        for j in 0..ys.len() - 1 {
            let (cx, cy) = ((xs[i] + xs[i + 1]) / 2.0, (ys[j] + ys[j + 1]) / 2.0);
            if huecos
                .iter()
                .any(|h| h[0] < cx && cx < h[2] && h[1] < cy && cy < h[3])
            {
                continue;
            }
            let mut puntos = Vec::new();
            for (a, b) in [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)] {
                let nudo = format!("{a}/{b}");
                let [x, y] = girado(xs[a], ys[b]);
                g.puntos.insert(
                    nudo.clone(),
                    Punto {
                        x,
                        y,
                        z: 4.0,
                        piso: "N1".to_owned(),
                    },
                );
                puntos.push(nudo);
            }
            losas.push(Losa {
                nombre: format!("L{i}-{j}"),
                piso: "N1".to_owned(),
                puntos,
            });
        }
    }
    g.losas = Some(losas);
    let planta = planta_de(&g, "N1", 4.0, &mut Registro::default()).expect("hay planta");
    entrante(&planta, &g, 0.2).expect("se mide")
}

#[test]
fn cada_entrante_da_hay_no_hay_o_por_decidir_y_nunca_un_no_callado() {
    let escalera_de_cuatro = [
        [0.0, 0.0, 8.0, 1.0],
        [0.0, 1.0, 6.0, 2.0],
        [0.0, 2.0, 4.0, 4.0],
        [0.0, 4.0, 2.0, 5.0],
    ];
    let escalera_fina: Vec<[f64; 4]> = (0..5)
        .map(|k| {
            [
                0.0,
                f64::from(k),
                10.0 - 2.0 * f64::from(k),
                f64::from(k) + 1.0,
            ]
        })
        .collect();
    let peine: Vec<[f64; 4]> = (0..5)
        .map(|k| [2.0 + 4.0 * f64::from(k), 0.0, 4.0 + 4.0 * f64::from(k), 3.0])
        .collect();
    let u = [6.0, 0.0, 14.0, 5.0];
    let casos: Vec<(&str, Vec<[f64; 4]>, Salida)> = vec![
        // Alas del 30 % y entrante del 30 %: firme.
        ("C con alas de 3 m", vec![[14.0, 3.0, 20.0, 7.0]], HAY),
        // Alas del 10 %: la esquina cóncava no pasa; el entrante, de 6 × 8, sí.
        (
            "C con alas de 1 m",
            vec![[14.0, 1.0, 20.0, 9.0]],
            POR_DECIDIR,
        ),
        (
            "C con alas del 20 % justo",
            vec![[12.0, 2.0, 20.0, 8.0]],
            POR_DECIDIR,
        ),
        (
            "H con fondo de 3 m",
            vec![[6.0, 0.0, 14.0, 3.0], [6.0, 7.0, 14.0, 10.0]],
            HAY,
        ),
        // Fondo del 20 % justo: ni la envolvente pasa.
        (
            "H con fondo de 2 m",
            vec![[6.0, 0.0, 14.0, 2.0], [6.0, 8.0, 14.0, 10.0]],
            NO_HAY,
        ),
        // Falta una esquina de 8 × 5 en escalones: ningún rectángulo vacío pasa del 20 % en las
        // dos, y la envolvente es el 40 % y el 50 %.
        (
            "escalera de cuatro dientes",
            escalera_de_cuatro.to_vec(),
            POR_DECIDIR,
        ),
        // En la de cinco dientes cabe un rectángulo vacío de 6 × 3: 30 % y 30 %.
        ("escalera fina", escalera_fina, HAY),
        (
            "dos dientes grandes",
            vec![[0.0, 0.0, 8.0, 2.0], [0.0, 2.0, 4.0, 5.0]],
            POR_DECIDIR,
        ),
        // Cinco entrantes de 2 × 3 m: ancho y alas del 10 %.
        ("peine", peine, NO_HAY),
        // Las aberturas cerradas son de H-3 y no cortan el ala.
        ("U con abertura encima", vec![u, [7.0, 6.0, 13.0, 9.0]], HAY),
        (
            "U con abertura en el ala",
            vec![u, [1.0, 1.0, 5.0, 4.0]],
            HAY,
        ),
        (
            "U con abertura en el cuerpo",
            vec![u, [1.0, 5.0, 6.0, 9.0]],
            HAY,
        ),
        (
            "U con aberturas en las dos alas",
            vec![u, [1.0, 1.0, 5.0, 9.0], [15.0, 1.0, 19.0, 9.0]],
            HAY,
        ),
        (
            "U con dos huecos de ascensor",
            vec![u, [3.0, 3.0, 5.0, 7.0], [15.0, 3.0, 17.0, 7.0]],
            HAY,
        ),
        (
            "U con un hueco de ascensor",
            vec![u, [3.0, 3.0, 5.0, 7.0]],
            HAY,
        ),
        ("L de 6 × 5", vec![[0.0, 0.0, 6.0, 5.0]], HAY),
        ("L de 4 × 5, 20 % justo", vec![[0.0, 0.0, 4.0, 5.0]], NO_HAY),
        (
            "L con huecos cerca de la esquina",
            vec![
                [0.0, 0.0, 6.0, 5.0],
                [1.0, 6.0, 5.0, 8.0],
                [7.0, 1.0, 9.0, 6.0],
            ],
            HAY,
        ),
        // Cuerpo escalonado: el mayor rectángulo vacío es de 10 × 2, y la envolvente, 10 × 6.
        (
            "L escalonada en dos",
            vec![[0.0, 0.0, 10.0, 2.0], [0.0, 2.0, 3.0, 6.0]],
            POR_DECIDIR,
        ),
        (
            "L con un diente de 1 m",
            vec![[0.0, 0.0, 6.0, 5.0], [6.0, 0.0, 7.0, 4.0]],
            HAY,
        ),
        (
            "L con chaflán escalonado",
            vec![[0.0, 0.0, 8.0, 4.0], [0.0, 4.0, 7.0, 5.0]],
            HAY,
        ),
        ("T", vec![[0.0, 0.0, 6.0, 5.0], [14.0, 0.0, 20.0, 5.0]], HAY),
        (
            "cruz",
            vec![
                [0.0, 0.0, 6.0, 3.0],
                [14.0, 0.0, 20.0, 3.0],
                [0.0, 7.0, 6.0, 10.0],
                [14.0, 7.0, 20.0, 10.0],
            ],
            HAY,
        ),
        (
            "Z",
            vec![[0.0, 0.0, 8.0, 4.0], [12.0, 6.0, 20.0, 10.0]],
            HAY,
        ),
        // Entrante de 13 × 4 en medio de un lado con alas de 4 y 3 m.
        (
            "entrante ancho en un lado",
            vec![[4.0, 0.0, 17.0, 4.0]],
            POR_DECIDIR,
        ),
        ("esquina de 13 × 4", vec![[0.0, 0.0, 13.0, 4.0]], HAY),
        // Una abertura cerrada que toca por un vértice a una esquina de 1 × 1 sigue cerrada.
        (
            "abertura que toca una esquina por un vértice",
            vec![[0.0, 0.0, 1.0, 1.0], [1.0, 1.0, 14.0, 5.0]],
            NO_HAY,
        ),
        // Una franja vacía de lado a lado separa dos losas: no es un entrante.
        ("dos losas separadas", vec![[8.0, 0.0, 12.0, 10.0]], NO_HAY),
        ("rectángulo", vec![], NO_HAY),
    ];
    for (nombre, huecos, esperada) in casos {
        let e = sin_huecos(&huecos, 0.0);
        assert_eq!(e.salida(0.20), esperada, "{nombre}: {e:?}");
    }
}

#[test]
fn un_retranqueo_fino_unido_a_un_entrante_grande_no_lo_diluye() {
    // Esquina de 6 × 5 y, pegado a ella, un retranqueo de 0.3 m de fondo a lo largo de otros
    // 8 m. La firme es la del rectángulo vacío de 6 × 5: 30 % y 50 %.
    let e = sin_huecos(&[[0.0, 5.0, 6.0, 10.0], [6.0, 9.7, 14.0, 10.0]], 0.0);
    assert_eq!(e.salida(0.20), HAY);
    assert_eq!((e.proyeccion_x_m, e.proyeccion_y_m), (6.0, 5.0));
    // La envolvente es la del conjunto: 14 m de ancho y 5 de fondo.
    assert_eq!((e.envolvente_x_m, e.envolvente_y_m), (14.0, 5.0));
}

#[test]
fn dos_entrantes_que_se_tocan_por_un_vertice_son_dos() {
    // Una esquina de 4 × 2 (20 % y 20 %) y, tocándola solo en (4, 2), un entrante de 3 × 8 en
    // medio del lado de arriba, con un ala de 13 m a su derecha. Juntos serían una esquina de
    // 7 × 10; separados, el segundo tiene 8 m de fondo y su ala más ancha mide 13 m.
    let e = sin_huecos(&[[0.0, 0.0, 4.0, 2.0], [4.0, 2.0, 7.0, 10.0]], 0.0);
    assert_eq!((e.envolvente_x_m, e.envolvente_y_m), (13.0, 8.0));
    assert!(
        e.envolvente_donde.contains("y máxima"),
        "{}",
        e.envolvente_donde
    );
    assert_eq!(e.salida(0.20), POR_DECIDIR);
}

#[test]
fn una_planta_girada_se_mide_en_sus_ejes() {
    // El rectángulo girado 10° no tiene entrantes, aunque su caja en X e Y deje cuatro
    // triángulos vacíos.
    let e = sin_huecos(&[], 10.0);
    assert!((e.giro_grados - 10.0).abs() < 1e-6, "{}", e.giro_grados);
    assert_eq!(e.salida(0.20), NO_HAY, "{e:?}");
    assert!(e.menor_parte().abs() < 1e-9 && e.menor_envolvente().abs() < 1e-9);
    // Y la L de 6 × 5 da lo mismo que sin girar: 30 % y 50 % de 20 y 10 m.
    let e = sin_huecos(&[[0.0, 0.0, 6.0, 5.0]], 10.0);
    assert_eq!(e.salida(0.20), HAY);
    assert!(
        (e.parte_x - 0.3).abs() < 1e-6 && (e.parte_y - 0.5).abs() < 1e-6,
        "{e:?}"
    );
    assert!((e.dimension_x_m - 20.0).abs() < 1e-6 && (e.dimension_y_m - 10.0).abs() < 1e-6);
}

#[test]
fn en_un_nivel_con_dos_losas_cada_una_se_mide_con_su_caja() {
    // Dos losas de 8 × 10 separadas 4 m. Un entrante de 3 × 5 en una: 3 m de 8, 0.375, y 5 m
    // de 10, 0.50. Contra los 20 m del nivel entero serían 0.15 y no pasaría.
    let separadas = [8.0, 0.0, 12.0, 10.0];
    for (donde, hueco) in [
        ("fuera", [0.0, 0.0, 3.0, 5.0]),
        ("junto al vacío", [5.0, 0.0, 8.0, 5.0]),
    ] {
        let e = sin_huecos(&[separadas, hueco], 0.0);
        assert_eq!(e.salida(0.20), HAY, "{donde}: {e:?}");
        assert_eq!(
            (e.parte_x, e.parte_y, e.dimension_x_m),
            (0.375, 0.5, 8.0),
            "{donde}"
        );
        assert!(
            e.losa.contains("x = 0.00") && e.losa.contains("8.00 × 10.00"),
            "{donde}: {}",
            e.losa
        );
    }
    // Dos L separadas por una junta de 2 cm, o de 1 m: en la de la izquierda, de 10 × 10, falta
    // una esquina de 4 × 5: 0.40 y 0.50.
    for junta in [[10.0, 0.0, 10.02, 10.0], [10.0, 0.0, 11.0, 10.0]] {
        let e = sin_huecos(&[junta, [0.0, 0.0, 4.0, 5.0], [16.0, 5.0, 20.0, 10.0]], 0.0);
        assert_eq!(e.salida(0.20), HAY, "{junta:?}: {e:?}");
        // Manda la losa más estrecha: 4 m de 10, o de los 9.98 o 9 que deja la junta.
        assert!(
            (0.4..0.45).contains(&e.parte_x) && e.parte_y == 0.5,
            "{junta:?}: {e:?}"
        );
    }
    // Con una sola losa no se nombra ninguna.
    assert!(sin_huecos(&[[0.0, 0.0, 6.0, 5.0]], 0.0).losa.is_empty());
}

#[test]
fn una_rendija_de_menos_de_5_cm_se_rellena_y_se_cuenta() {
    // Un corte de 3 cm de ancho y 6 m de largo desde un borde, que no separa la losa: no es un
    // entrante, aunque por su largo tenga el 60 % de fondo.
    let e = sin_huecos(&[[5.0, 0.0, 5.03, 6.0]], 0.0);
    assert_eq!(e.salida(0.20), NO_HAY, "{e:?}");
    assert_eq!((e.rendijas, e.menor_envolvente()), (1, 0.0));
    // De 10 cm ya no es una rendija: corta un ala de 5 m de ancho, el 25 %, y 6 m de largo.
    let e = sin_huecos(&[[5.0, 0.0, 5.10, 6.0]], 0.0);
    assert_eq!((e.rendijas, e.salida(0.20)), (0, HAY));
}

#[test]
fn una_junta_fina_entre_dos_losas_deja_por_decidir_lo_que_el_conjunto_si_tendria() {
    // L de 6 × 5 con una junta de 2 cm que sube del entrante al borde de arriba, en x = 3. Losa
    // a losa: un bloque de 3 × 5 y una losa de 16.99 m con un entrante de 2.99 m, el 17.6 %.
    // Con la junta rellena es la L entera: 6 m de 20, 0.30, y 5 m de 10, 0.50.
    let l = [0.0, 0.0, 6.0, 5.0];
    let e = sin_huecos(&[l, [2.99, 5.0, 3.01, 10.0]], 0.0);
    assert!(
        e.menor_parte() < 0.20 && e.menor_envolvente() < 0.20,
        "{e:?}"
    );
    let conjunto = e.conjunto.as_ref().expect("se mide el conjunto");
    assert_eq!((conjunto.parte_x, conjunto.parte_y), (0.3, 0.5));
    assert_eq!(e.salida(0.20), POR_DECIDIR);
    // Una junta horizontal del entrante al borde derecho parte la planta en dos rectángulos.
    let e = sin_huecos(&[l, [6.0, 4.98, 20.0, 5.0]], 0.0);
    assert_eq!(
        (e.menor_parte(), e.salida(0.20)),
        (0.0, POR_DECIDIR),
        "{e:?}"
    );
    // En un rectángulo sin entrantes la junta no cambia nada: no hay.
    let e = sin_huecos(&[[9.99, 0.0, 10.01, 10.0]], 0.0);
    assert!(e.conjunto.is_none() && e.salida(0.20) == NO_HAY, "{e:?}");
    // Y si alguna losa ya da «hay», no hace falta el conjunto.
    let e = sin_huecos(&[[10.0, 0.0, 10.02, 10.0], [0.0, 0.0, 4.0, 5.0]], 0.0);
    assert!(e.conjunto.is_none() && e.salida(0.20) == HAY, "{e:?}");
}

#[test]
fn una_separacion_de_menos_de_5_cm_nunca_da_un_no_hay_a_secas() {
    // La misma L partida por una junta vertical en x = 3, de medio milímetro a 49 mm de ancho:
    // la vea o no la retícula, que junta las líneas a menos de 1 cm. Con 51 mm ya son dos
    // cuerpos, y el mayor tiene un entrante del 17.6 %.
    for milimetros in [0.5, 1.1, 2.0, 5.0, 9.0, 11.0, 20.0, 49.0] {
        let medio = milimetros / 2000.0;
        let e = sin_huecos(
            &[[0.0, 0.0, 6.0, 5.0], [3.0 - medio, 5.0, 3.0 + medio, 10.0]],
            0.0,
        );
        assert_ne!(e.salida(0.20), NO_HAY, "{milimetros} mm: {e:?}");
    }
    let e = sin_huecos(&[[0.0, 0.0, 6.0, 5.0], [2.9745, 5.0, 3.0255, 10.0]], 0.0);
    assert_eq!(e.salida(0.20), NO_HAY, "51 mm: {e:?}");
    // Dos cuerpos que se tocan en un solo vértice y juntos forman una L: tampoco.
    let e = sin_huecos(&[[0.0, 0.0, 6.0, 5.0], [6.0, 5.0, 20.0, 10.0]], 0.0);
    assert_ne!(e.salida(0.20), NO_HAY, "un vértice: {e:?}");
}
