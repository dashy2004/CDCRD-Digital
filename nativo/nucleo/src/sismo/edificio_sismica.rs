//! La geometría y los desplazamientos del edificio inventado de `edificio_pruebas`, para el giro
//! y las derivas. No es ningún proyecto real: los números son redondos para seguirlos a mano.
//!
//! Planta de 60 m × 20 m. Cuatro columnas de punta, A (0, 0), B (0, 20), C (60, 0) y D (60, 20),
//! y cuatro de núcleo, E (20, 0), F (20, 20), G (40, 0) y H (40, 20). Cotas: N1 a 4 m, N2 a 8 m,
//! N3 a 12 m y la cubierta a 16 m. N3 solo tiene losa entre los núcleos: las columnas de punta
//! pasan por la cota 12 sin piso y su tramo va de N2 a la cubierta. La columna D es de hormigón
//! hasta la cota 14 y sigue con un poste de acero hasta la 16.
//!
//! El diafragma se deforma: con el sismo en Y las puntas se mueven más del doble que los
//! núcleos. Desplazamientos en Y, en mm:
//!
//! | Cota | Estático EY, puntas | EY, núcleos | Modo 1, puntas | Modo 1, núcleos | Modo 3, puntas | Modo 3, núcleos |
//! |-----:|----:|---:|-----:|----:|-----:|-----:|
//! |  4   |   4 |  2 |    3 | 1.5 |  0.5 |  0.2 |
//! |  8   |  10 |  4 |    6 |   3 |  0.6 |  0.3 |
//! | 12   |  14 |  6 |   10 | 4.5 |    0 |    0 |
//! | 14   |  16 |  — | 13.5 |   — | −0.6 |    — |
//! | 16   |  18 |  8 |   15 |   6 | −1.0 | −0.4 |
//!
//! En X todas las columnas se mueven igual: EX 1.5, 3.5, 5, 6 y 7 mm; modo 2, 1.2, 2.8, 4, 4.8
//! y 5.6 mm; modo 3, 0.3, 0.2, −0.1, −0.2 y −0.3 mm.
//!
//! El caso de torsión MT gira cada nivel alrededor del centro (30, 10): en las puntas de x = 60
//! mueve en Y 0.4, 1.0, 1.4, 1.6 y 1.8 mm, y en proporción a la distancia en lo demás. Se hizo
//! con el 5 % del largo de cada planta (60 m, y 20 m en N3) por la fuerza del estático en Y.
//!
//! Los modos van «como en el libro»: divididos entre 1000 respecto de las amplitudes.

use std::collections::HashMap;

use super::edificio_pruebas::{reaccion, G};
use crate::etabs::{
    Barra, CasoEspectral, Etabs, FuerzaDePiso, MaxSobrePromedio, ModoEspectral, Movimientos, Punto,
    Sismica,
};

/// Correlación CQC entre los modos 1 y 3 (0.8 s y 0.1 s) y entre el 2 y el 3 (0.3 s y 0.1 s),
/// con ζ = 0.05, calculadas a mano con 8ζ²(1 + r)·r^1.5 / ((1 − r²)² + 4ζ²·r·(1 + r)²):
/// r = 0.125 da 0.000994369 / 0.970576 y r = 1/3 da 0.005132002 / 0.796049.
pub(super) const RHO_13: f64 = 0.001_024_514;
pub(super) const RHO_23: f64 = 0.006_446_839;
/// Lo que divide a las formas y a las reacciones modales del libro.
const DEL_LIBRO: f64 = 1000.0;
/// Amplitudes modales, en m: SX usa los modos 2 y 3; SY, el 1 y el 3.
const AMPLITUD_X: [f64; 3] = [0.0, 0.004, 0.0005];
const AMPLITUD_Y: [f64; 3] = [0.02, 0.0, 0.001];

const COTAS: [f64; 5] = [4.0, 8.0, 12.0, 14.0, 16.0];
const COLUMNAS: [(&str, f64, f64); 8] = [
    ("A", 0.0, 0.0),
    ("B", 0.0, 20.0),
    ("C", 60.0, 0.0),
    ("D", 60.0, 20.0),
    ("E", 20.0, 0.0),
    ("F", 20.0, 20.0),
    ("G", 40.0, 0.0),
    ("H", 40.0, 20.0),
];

fn es_punta(columna: &str) -> bool {
    matches!(columna, "A" | "B" | "C" | "D")
}

/// Las cotas en que la columna tiene nudo: la 14 solo está en la D.
fn cotas_de(columna: &str) -> Vec<f64> {
    let todas = COTAS.iter().copied();
    todas.filter(|z| *z != 14.0 || columna == "D").collect()
}

pub(super) fn nudo(columna: &str, cota: f64) -> String {
    format!("{columna}{cota}")
}

fn piso_de(cota: f64) -> &'static str {
    match cota {
        z if z <= 0.0 => "Base",
        z if z <= 4.0 => "N1",
        z if z <= 8.0 => "N2",
        z if z <= 12.0 => "N3",
        _ => "Cubierta",
    }
}

/// El valor de una tabla por cota, en mm.
fn por_cota(valores: [f64; 5], cota: f64) -> f64 {
    let posicion = COTAS.iter().position(|z| *z == cota);
    posicion.map_or(0.0, |k| valores[k])
}

fn estatico_y(columna: &str, z: f64) -> f64 {
    if es_punta(columna) {
        por_cota([4.0, 10.0, 14.0, 16.0, 18.0], z)
    } else {
        por_cota([2.0, 4.0, 6.0, 0.0, 8.0], z)
    }
}

fn estatico_x(z: f64) -> f64 {
    por_cota([1.5, 3.5, 5.0, 6.0, 7.0], z)
}

/// Lo que el caso de torsión mueve una punta de x = 60 en Y, en mm.
fn giro_en_la_punta(z: f64) -> f64 {
    por_cota([0.4, 1.0, 1.4, 1.6, 1.8], z)
}

/// Contribución de cada modo al desplazamiento en X y en Y, en mm.
pub(super) fn modal_mm(columna: &str, z: f64) -> [[f64; 2]; 3] {
    let (uno, tres) = if es_punta(columna) {
        ([3.0, 6.0, 10.0, 13.5, 15.0], [0.5, 0.6, 0.0, -0.6, -1.0])
    } else {
        ([1.5, 3.0, 4.5, 0.0, 6.0], [0.2, 0.3, 0.0, 0.0, -0.4])
    };
    let dos = [1.2, 2.8, 4.0, 4.8, 5.6];
    let tres_en_x = [0.3, 0.2, -0.1, -0.2, -0.3];
    [
        [0.0, por_cota(uno, z)],
        [por_cota(dos, z), 0.0],
        [por_cota(tres_en_x, z), por_cota(tres, z)],
    ]
}

/// CQC de dos modos, a mano.
pub(super) fn cqc_de_dos(a: f64, b: f64, rho: f64) -> f64 {
    (a * a + b * b + 2.0 * rho * a * b).sqrt()
}

fn puntos() -> HashMap<String, Punto> {
    let mut puntos = HashMap::new();
    for (columna, x, y) in COLUMNAS {
        for z in std::iter::once(0.0).chain(cotas_de(columna)) {
            let piso = piso_de(z).to_owned();
            puntos.insert(nudo(columna, z), Punto { x, y, z, piso });
        }
    }
    puntos
}

fn barra(nombre: String, z: f64, i: String, j: String, seccion: &str) -> Barra {
    Barra {
        nombre,
        piso: piso_de(z).to_owned(),
        i,
        j,
        seccion: seccion.to_owned(),
    }
}

fn columnas() -> Vec<Barra> {
    let mut barras = Vec::new();
    for (columna, _, _) in COLUMNAS {
        let cotas: Vec<f64> = std::iter::once(0.0).chain(cotas_de(columna)).collect();
        for par in cotas.windows(2) {
            let seccion = if par[0] == 14.0 { "HSS 200" } else { "C60" };
            let nombre = format!("col {columna} {}", par[1]);
            barras.push(barra(
                nombre,
                par[1],
                nudo(columna, par[0]),
                nudo(columna, par[1]),
                seccion,
            ));
        }
    }
    barras
}

/// Vigas de cada nivel: el perímetro y los pórticos de los núcleos. En N3, solo entre núcleos.
fn vigas() -> Vec<Barra> {
    let completas = ["AE", "EG", "GC", "BF", "FH", "HD", "AB", "EF", "GH", "CD"];
    let de_los_nucleos = ["EG", "FH", "EF", "GH"];
    let mut barras = Vec::new();
    for z in [4.0, 8.0, 12.0, 16.0] {
        let suyas: &[&str] = if z == 12.0 {
            &de_los_nucleos
        } else {
            &completas
        };
        for par in suyas {
            let (i, j) = par.split_at(1);
            barras.push(barra(
                format!("viga {par} {z}"),
                z,
                nudo(i, z),
                nudo(j, z),
                "V40x60",
            ));
        }
    }
    barras
}

fn movimientos() -> Movimientos {
    let a_m = |mm: f64| mm / 1000.0;
    let mut m = Movimientos::default();
    let mut de_caso = |caso: &str, nudo: String, u: [f64; 2]| {
        let nudos = m.de_caso.entry(caso.to_owned()).or_default();
        nudos.insert(nudo, u.map(a_m));
    };
    let mut modales = HashMap::new();
    for (columna, x, y) in COLUMNAS {
        for z in cotas_de(columna) {
            let giro = giro_en_la_punta(z) / 30.0;
            let [uno, dos, tres] = modal_mm(columna, z);
            de_caso("EX", nudo(columna, z), [estatico_x(z), 0.0]);
            de_caso("EY", nudo(columna, z), [0.0, estatico_y(columna, z)]);
            de_caso(
                "MT",
                nudo(columna, z),
                [-giro * (y - 10.0), giro * (x - 30.0)],
            );
            de_caso(
                "SX",
                nudo(columna, z),
                [cqc_de_dos(dos[0], tres[0], RHO_23), 0.0],
            );
            de_caso(
                "SY",
                nudo(columna, z),
                [0.0, cqc_de_dos(uno[1], tres[1], RHO_13)],
            );
            // Forma de cada modo: su contribución entre la amplitud, y entre 1000 como en el libro.
            let forma = |k: usize, mm: [f64; 2]| {
                let en = |eje: usize, amplitud: f64| match amplitud {
                    a if a > 0.0 => a_m(mm[eje]) / a / DEL_LIBRO,
                    _ => 0.0,
                };
                [en(0, AMPLITUD_X[k]), en(1, AMPLITUD_Y[k])]
            };
            let formas = vec![forma(0, uno), forma(1, dos), forma(2, tres)];
            modales.insert(nudo(columna, z), formas);
        }
        // El pie no se mueve.
        for caso in ["EX", "EY", "MT", "SX", "SY"] {
            de_caso(caso, nudo(columna, 0.0), [0.0; 2]);
        }
        modales.insert(nudo(columna, 0.0), vec![[0.0; 2]; 3]);
    }
    m.modales.insert("Modal".to_owned(), modales);
    m
}

/// Cortante y torsor al pie de cada piso, en kN y kN·m, de los casos estáticos y el de torsión.
///
/// EX reparte 3 600 kN en 1 440, 540, 1 080 y 540; EY reparte 3 384.8 kN en las mismas partes:
/// 1 353.92, 507.72, 1 015.44 y 507.72. MT lleva 3 m × la fuerza de EY en las plantas de 60 m y
/// 1 m × la fuerza en N3: 4 061.76, 507.72, 3 046.32 y 1 523.16 kN·m.
fn fuerzas_de_piso() -> Vec<FuerzaDePiso> {
    let tonf = |kn: f64| kn / G;
    let filas = [
        ("Cubierta", 1_440.0, 1_353.92, 4_061.76),
        ("N3", 1_980.0, 1_861.64, 4_569.48),
        ("N2", 3_060.0, 2_877.08, 7_615.80),
        ("N1", 3_600.0, 3_384.80, 9_138.96),
    ];
    let mut fuerzas = Vec::new();
    for (piso, vx, vy, t) in filas {
        for (caso, v) in [
            ("EX", [vx, 0.0, 0.0]),
            ("EY", [0.0, vy, 0.0]),
            ("MT", [0.0, 0.0, t]),
        ] {
            fuerzas.push(FuerzaDePiso {
                piso: piso.to_owned(),
                caso: caso.to_owned(),
                vx: tonf(v[0]),
                vy: tonf(v[1]),
                t: tonf(v[2]),
            });
        }
    }
    fuerzas
}

/// Los modos de cada caso espectral. La aceleración es la del espectro de diseño del proyecto
/// por g·Ie/R: Sa = 0.36/0.8 = 0.45 g a 0.8 s y la meseta, 0.72 g, a 0.3 s y a 0.1 s.
fn modos() -> Vec<ModoEspectral> {
    let periodos = [0.80, 0.30, 0.10];
    let aceleracion = [0.45, 0.72, 0.72].map(|sa| sa * G * 1.25 / 4.5);
    let mut modos = Vec::new();
    for (caso, eje, amplitudes) in [("SX", 0, AMPLITUD_X), ("SY", 1, AMPLITUD_Y)] {
        for k in 0..3 {
            let en_su_eje = |valor: f64| {
                let mut par = [0.0; 2];
                par[eje] = valor;
                par
            };
            modos.push(ModoEspectral {
                caso: caso.to_owned(),
                modo: k as i64 + 1,
                periodo: periodos[k],
                amortiguamiento: 0.05,
                aceleracion: en_su_eje(aceleracion[k]),
                amplitud: en_su_eje(amplitudes[k]),
            });
        }
    }
    modos
}

fn espectral(nombre: &str, carga: &str) -> CasoEspectral {
    CasoEspectral {
        nombre: nombre.to_owned(),
        cargas: vec![carga.to_owned()],
        caso_modal: "Modal".to_owned(),
        combinacion: "CQC".to_owned(),
        excentricidad: 0.0,
        angulo: 0.0,
    }
}

/// Lo que ETABS daría en sus tablas «Max Over Avg» para el estático en Y en N2: promedia las
/// puntas (deriva 6 mm) con los núcleos (2 mm) y da 6 / 4 = 1.5, una irregularidad que no hay.
fn max_sobre_promedio() -> Vec<MaxSobrePromedio> {
    let fila = |de_derivas: bool, cociente: f64| MaxSobrePromedio {
        piso: "N2".to_owned(),
        caso: "EY".to_owned(),
        direccion: "Y".to_owned(),
        cociente,
        maximo: None,
        de_derivas,
    };
    // En desplazamientos: 10 / ((10 + 4) / 2) = 1.4286.
    vec![fila(true, 1.5), fila(false, 10.0 / 7.0)]
}

/// Lo leído del libro del edificio inventado para el giro y las derivas.
pub(super) fn sismica() -> Sismica {
    Sismica {
        puntos: puntos(),
        columnas: columnas(),
        vigas: vigas(),
        losas: None,
        pisos_con_losa: Some(["N1", "N2", "N3", "Cubierta"].map(str::to_owned).to_vec()),
        espectrales: vec![espectral("SX", "U1"), espectral("SY", "U2")],
        modos: modos(),
        fuerzas_de_piso: fuerzas_de_piso(),
        max_sobre_promedio: max_sobre_promedio(),
        movimientos: movimientos(),
        ..Sismica::default()
    }
}

/// Las reacciones de cada modo en la base, como en el libro: entre 1000. Con las amplitudes,
/// el modo 1 da en Y 175 × 0.02 × 1000 = 3 500 kN y el 3, 840 × 0.001 × 1000 = 840 kN: CQC
/// 3 600.2 kN. En X, 725 × 0.004 × 1000 = 2 900 kN y 1 148 × 0.0005 × 1000 = 574 kN: 2 959.9 kN.
pub(super) fn con_reacciones_modales(e: &mut Etabs) {
    let de_los_modos = [(0.0, 175.0), (725.0, 0.0), (1_148.0, 840.0)];
    let filas = de_los_modos.map(|(fx, fy)| reaccion("Mode", fx, fy, 0.0).remove(0));
    e.base.insert("Modal".to_owned(), filas.to_vec());
}
