//! Esquinas reentrantes (H-2) en plantas con forma, y aberturas dibujadas como un objeto sobre
//! la losa (H-3). Plantas inventadas, de números redondos, hechas de rectángulos.

use super::huella::{aberturas, entrante};
use super::pasos::Registro;
use super::planta::Planta;
use super::planta_panos::planta_de;
use crate::etabs::{AreaAsignada, Losa, Punto, Sismica};

type Rectangulo = ([f64; 2], [f64; 2]);

/// Un paño rectangular de x[0] a x[1] y de y[0] a y[1], con sus cuatro nudos a la cota 4.
fn pano(g: &mut Sismica, nombre: &str, (x, y): Rectangulo) {
    let esquinas = [[x[0], y[0]], [x[1], y[0]], [x[1], y[1]], [x[0], y[1]]];
    let mut puntos = Vec::new();
    for [px, py] in esquinas {
        let nudo = format!("{px}/{py}");
        let punto = Punto {
            x: px,
            y: py,
            z: 4.0,
            piso: "N1".to_owned(),
        };
        g.puntos.insert(nudo.clone(), punto);
        puntos.push(nudo);
    }
    let losas = g.losas.get_or_insert_with(Vec::new);
    losas.push(Losa {
        nombre: nombre.to_owned(),
        piso: "N1".to_owned(),
        puntos,
    });
}

fn planta(rectangulos: &[Rectangulo]) -> (Planta, Sismica) {
    let mut g = Sismica::default();
    for (k, rectangulo) in rectangulos.iter().enumerate() {
        pano(&mut g, &format!("L{k}"), *rectangulo);
    }
    let planta = planta_de(&g, "N1", 4.0, &mut Registro::default()).expect("hay planta");
    (planta, g)
}

/// Las dos partes del entrante que más entra: Xp / Dx e Yp / Dy.
fn partes(rectangulos: &[Rectangulo]) -> [f64; 2] {
    let (planta, g) = planta(rectangulos);
    let e = entrante(&planta, &g, 0.2).expect("se mide");
    [e.parte_x, e.parte_y]
}

#[test]
fn los_seis_entrantes_de_siempre_se_miden_en_su_esquina_concava() {
    // L: 20 × 10 sin la esquina de 8 × 4. Xp = 8 de 20, 0.40; Yp = 4 de 10, 0.40.
    let en_l = [([0.0, 20.0], [0.0, 6.0]), ([0.0, 12.0], [6.0, 10.0])];
    assert_eq!(partes(&en_l), [0.4, 0.4]);
    // T: barra de 20 × 4 arriba y alma de 4 × 6 en el centro. A cada lado del alma queda un
    // rectángulo vacío de 8 × 6: 8 m de 20, 0.40, y 6 m de 10, 0.60.
    let en_t = [([0.0, 20.0], [6.0, 10.0]), ([8.0, 12.0], [0.0, 6.0])];
    assert_eq!(partes(&en_t), [0.4, 0.6]);
    // Cruz de 12 × 12 con brazos de 4 m: cada brazo sale 4 m de 12, 0.3333, en las dos.
    let en_cruz = [
        ([0.0, 12.0], [4.0, 8.0]),
        ([4.0, 8.0], [0.0, 4.0]),
        ([4.0, 8.0], [8.0, 12.0]),
    ];
    let [x, y] = partes(&en_cruz);
    assert!((x - 1.0 / 3.0).abs() < 1e-12 && (y - 1.0 / 3.0).abs() < 1e-12);
    // U: 20 × 10 con un entrante de 8 × 5 en medio de un lado largo. Alas de 6 m de 20, 0.30;
    // fondo de 5 m de 10, 0.50.
    let en_u = [
        ([0.0, 20.0], [0.0, 5.0]),
        ([0.0, 6.0], [5.0, 10.0]),
        ([14.0, 20.0], [5.0, 10.0]),
    ];
    assert_eq!(partes(&en_u), [0.3, 0.5]);
    let (planta_u, g) = planta(&en_u);
    let e = entrante(&planta_u, &g, 0.2).unwrap();
    assert_eq!(
        (e.proyeccion_x_m, e.proyeccion_y_m, e.en_y_m),
        (6.0, 5.0, 5.0)
    );
    // C: la misma, girada: el entrante se abre por un lado corto... de 10 × 20.
    let en_c = [
        ([0.0, 5.0], [0.0, 20.0]),
        ([5.0, 10.0], [0.0, 6.0]),
        ([5.0, 10.0], [14.0, 20.0]),
    ];
    assert_eq!(partes(&en_c), [0.5, 0.3]);
    // Escalonada: 20 × 4, encima 12 × 4 y encima 6 × 4. En la esquina queda un rectángulo
    // vacío de 8 × 8: 8 m de 20, 0.40, y 8 m de 12, 0.6667.
    let escalonada = [
        ([0.0, 20.0], [0.0, 4.0]),
        ([0.0, 12.0], [4.0, 8.0]),
        ([0.0, 6.0], [8.0, 12.0]),
    ];
    let [x, y] = partes(&escalonada);
    assert!((x - 0.4).abs() < 1e-12 && (y - 2.0 / 3.0).abs() < 1e-12);
}

#[test]
fn una_u_con_alas_del_15_por_ciento_no_pasa_y_un_rectangulo_no_tiene_entrante() {
    // Alas de 3 m de 20: 0.15, que no pasa de 0.20 aunque el fondo sea la mitad.
    let de_alas_cortas = [
        ([0.0, 20.0], [0.0, 5.0]),
        ([0.0, 3.0], [5.0, 10.0]),
        ([17.0, 20.0], [5.0, 10.0]),
    ];
    assert_eq!(partes(&de_alas_cortas), [0.15, 0.5]);
    assert_eq!(partes(&[([0.0, 20.0], [0.0, 10.0])]), [0.0, 0.0]);
}

fn area(nombre: &str, tipo: &str) -> AreaAsignada {
    AreaAsignada {
        nombre: nombre.to_owned(),
        piso: "N1".to_owned(),
        seccion: if tipo == "Slab" {
            "Losa 20".to_owned()
        } else {
            tipo.to_owned()
        },
        tipo: tipo.to_owned(),
    }
}

#[test]
fn un_pano_sin_seccion_de_losa_dibujado_sobre_ella_es_una_abertura() {
    // Losa de 20 × 10 en un solo paño y, encima, un objeto de 4 × 5 con sección «Opening»:
    // abertura de 20 m² en 200 m² de área bruta.
    let mut g = Sismica::default();
    pano(&mut g, "L1", ([0.0, 20.0], [0.0, 10.0]));
    pano(&mut g, "H1", ([8.0, 12.0], [2.0, 7.0]));
    pano(&mut g, "R1", ([20.0, 25.0], [0.0, 10.0]));
    g.areas = vec![
        area("L1", "Slab"),
        area("H1", "Opening"),
        area("R1", "Ramp"),
    ];
    let mut r = Registro::default();
    let planta = planta_de(&g, "N1", 4.0, &mut r).expect("hay planta");
    let a = aberturas(&planta, &g).expect("se miden");
    assert_eq!((a.cuantas, a.suma_m2, a.area_bruta_m2), (1, 20.0, 200.0));
    // «R1», que no es losa ni abertura, no cuenta como piso: la planta acaba en x = 20.
    assert_eq!(planta.x, [0.0, 20.0]);
    let aviso = r
        .avisos
        .iter()
        .find(|a| a.contains("«R1»"))
        .expect("se avisa");
    assert!(
        aviso.contains("1 paño") && aviso.contains("«Ramp»"),
        "{aviso}"
    );
    // El borde de la abertura va en el contorno, para dibujarla.
    assert_eq!(planta.contorno.iter().filter(|c| c.es_hueco).count(), 1);
    // Si la tabla de asignaciones no nombra ninguno de los paños, todos cuentan, como antes.
    g.areas = vec![area("otro objeto", "Wall")];
    let planta = planta_de(&g, "N1", 4.0, &mut Registro::default()).unwrap();
    assert_eq!(planta.x, [0.0, 25.0]);
}

#[test]
fn una_abertura_nula_se_escribe_como_cero() {
    assert_eq!(super::pasos::n(-0.0), "0");
    assert_eq!(super::pasos::n(-0.00001), "0");
}
