//! Flexocompresión por franjas: las dos secciones resueltas a mano y los límites, las mismas
//! de `calculo/verificaciones/tests/test_muro_especial_seccion.py`. Van junto al código porque
//! prueban funciones que la interfaz pública no expone.

use super::resolucion::{de_diseno, lambda_axial_creciente, nominal, Recta};
use super::seccion::{
    alfa_sh, ancho_medio, ancho_minimo, axial_maximo, esfuerzos_extremos, espejo_de_barras,
    espejo_de_piezas, phi_aci, phi_codigo, piezas, propiedades, tope_phi_por_axial, vuelo_efectivo,
    Barra, Lectura, Pieza, Sentido,
};

// beta1 = 0.85; 0.85 f'c = 23.8 MPa; Es ecu = 600 MPa.
const MATERIALES: (f64, f64) = (28.0, 420.0);
const LW: f64 = 4000.0;

#[track_caller]
fn cerca(obtenido: f64, esperado: f64, tolerancia: f64) {
    assert!(
        (obtenido - esperado).abs() <= tolerancia,
        "{obtenido} no es {esperado} ± {tolerancia}"
    );
}

fn sentido(lista: &[Pieza], barras: &[Barra], dt: f64, numero: usize) -> Sentido {
    if numero == 2 {
        let (lista, barras) = (espejo_de_piezas(LW, lista), espejo_de_barras(LW, barras));
        return Sentido::de(&lista, &barras, MATERIALES, LW, dt);
    }
    Sentido::de(lista, barras, MATERIALES, LW, dt)
}

/// Muro de 4000 x 250 mm con 2000 mm2 a 200 mm de cada extremo y sin acero repartido.
fn rectangular() -> (Vec<Pieza>, [Barra; 2]) {
    (
        piezas(LW, 250.0, 0.0, None, None),
        [(200.0, 2000.0), (3800.0, 2000.0)],
    )
}

/// Muro en L: alma de 4000 x 250 mm y, en el extremo 1, un ala de 250 mm de espesor con 1000
/// mm de vuelo efectivo. Barras: 2000 mm2 en x = 125 y 2000 mm2 en x = 3800.
fn ele() -> (Vec<Pieza>, [Barra; 2]) {
    (
        piezas(LW, 250.0, 0.0, Some((250.0, 1000.0, 0.0)), None),
        [(125.0, 2000.0), (3800.0, 2000.0)],
    )
}

#[test]
fn el_rectangular_con_c_500_da_las_fuerzas_de_la_cuenta_a_mano() {
    // a = 425 mm. Hormigon: 23.8 x 250 x 425 = 2 528 750 N, a 212.5 mm. Barra comprimida:
    // (360 - 23.8) x 2000 = 672 400 N. Barra traccionada: -840 000 N. P = 2 361 150 N.
    // M = 2 528 750 x 1787.5 + 672 400 x 1800 + 840 000 x 1800 = 7 242 460 625 N mm.
    let (lista, barras) = rectangular();
    let uno = sentido(&lista, &barras, 3800.0, 1);
    let (axial, momento) = uno.evaluar(500.0);
    cerca(axial, 2_361_150.0, 5e-4);
    cerca(momento, 7_242_460_625.0, 0.5);
    let punto = nominal(2_361_150.0, &uno).expect("el axial cabe");
    cerca(punto.c, 500.0, 5e-7);
    cerca(punto.mn / 1e6, 7_242.460_625, 5e-5);
    cerca(uno.deformacion_traccion(punto.c), 0.0198, 5e-10);
    // Seccion simetrica: los dos sentidos coinciden.
    let dos = nominal(2_361_150.0, &sentido(&lista, &barras, 3800.0, 2)).expect("cabe");
    cerca(dos.c, punto.c, 5e-10);
    cerca(dos.mn, punto.mn, 5e-3);
}

#[test]
fn el_punto_de_diseno_del_rectangular_lleva_phi_090() {
    // et = 0.0198 >= ety + 0.003: phi = 0.90. 0.1 f'c Ag = 2800 kN > Pn: el tope no actua.
    let (lista, barras) = rectangular();
    let uno = sentido(&lista, &barras, 3800.0, 1);
    let punto = de_diseno(0.9 * 2_361_150.0, &uno, Lectura::Aci).expect("cabe");
    cerca(punto.phi, 0.90, 5e-13);
    cerca(punto.c, 500.0, 5e-6);
    cerca(punto.phi_mn / 1e6, 0.9 * 7_242.460_625, 5e-4);
    // Con Pu = 5000 kN, Pn = Pu/phi pasa de 0.1 f'c Ag y 21.2.2.3 baja phi.
    let aci = de_diseno(5.0e6, &uno, Lectura::Aci).expect("cabe");
    let codigo = de_diseno(5.0e6, &uno, Lectura::Codigo).expect("cabe");
    cerca(codigo.phi, 0.90, 5e-13);
    assert!(aci.phi < 0.90 && aci.phi > 0.65 && aci.phi_mn < codigo.phi_mn);
}

#[test]
fn las_propiedades_del_muro_en_l_salen_a_mano() {
    // Area: 250 x 4000 + 1000 x 250 = 1 250 000 mm2. Centroide: 1625 mm desde el extremo 1.
    let (area, xg, inercia) = propiedades(&ele().0);
    cerca(area, 1_250_000.0, 5e-7);
    cerca(xg, 1625.0, 5e-10);
    // 250 x 4000^3/12 + 1e6 x 375^2 + 1000 x 250^3/12 + 250 000 x 1500^2.
    let esperada = 1.333_333_333e12 + 1.406_25e11 + 1.302_083_333e9 + 5.625e11;
    cerca(inercia, esperada, 1e4);
}

#[test]
fn en_el_muro_en_l_el_eje_neutro_depende_del_sentido() {
    let (lista, barras) = ele();
    // Sentido 1 (ala comprimida), c = 200 mm: a = 170 mm, dentro del ala; ancho 1250 mm.
    // P = 5 057 500 + 402 400 - 840 000 = 4 619 900 N. M = 10 219 150 000 N mm.
    let uno = sentido(&lista, &barras, 3800.0, 1);
    let (axial, momento) = uno.evaluar(200.0);
    cerca(axial, 4_619_900.0, 5e-4);
    cerca(momento, 10_219_150_000.0, 0.5);
    cerca(nominal(4_619_900.0, &uno).expect("cabe").c, 200.0, 5e-7);
    // Sentido 2 (ala traccionada), c = 1000 mm: a = 850 mm, todo en el alma de 250 mm.
    // P = 5 057 500 + 792 400 - 840 000 = 5 009 900 N. M = 12 845 595 000 N mm.
    let dos = sentido(&lista, &barras, 3875.0, 2);
    let (axial, momento) = dos.evaluar(1000.0);
    cerca(axial, 5_009_900.0, 5e-4);
    cerca(momento, 12_845_595_000.0, 0.5);
    cerca(nominal(5_009_900.0, &dos).expect("cabe").c, 1000.0, 5e-7);
    // Con axiales parecidos, c es corto si se comprime el ala y largo si no.
    assert!(nominal(4.8e6, &uno).expect("cabe").c < 250.0);
    assert!(nominal(4.8e6, &dos).expect("cabe").c > 900.0);
}

#[test]
fn un_ala_sin_espesor_o_sin_vuelo_no_cambia_la_seccion() {
    let sin_ala = piezas(LW, 250.0, 0.003, None, None);
    let vacias = piezas(
        LW,
        250.0,
        0.003,
        Some((250.0, 0.0, 0.003)),
        Some((0.0, 800.0, 0.003)),
    );
    assert_eq!(sin_ala, vacias);
}

#[test]
fn la_compresion_pura_y_la_traccion_pura_acotan_el_diagrama() {
    // Po = 0.85 f'c (Ag - Ast) + fy Ast. Ast = 0.004 x 1e6 + 0.003 x 250 000 + 4000 = 8750 mm2.
    let lista = piezas(LW, 250.0, 0.004, Some((250.0, 1000.0, 0.003)), None);
    let barras = [(125.0, 2000.0), (3800.0, 2000.0)];
    let (po, maximo) = axial_maximo(&lista, &barras, 28.0, 420.0);
    cerca(po, 23.8 * (1_250_000.0 - 8750.0) + 420.0 * 8750.0, 5e-4);
    cerca(maximo, 0.80 * po, 5e-4);
    let traccion = 420.0 * 8750.0;
    for numero in [1, 2] {
        let s = sentido(&lista, &barras, 3800.0, numero);
        cerca(s.evaluar(LW * 1e6).0, po, 1e-6 * po);
        cerca(s.evaluar(1e-3).0, -traccion, 1e-3 * traccion);
        assert!(nominal(-1.01 * traccion, &s).is_none());
        assert!(nominal(1.01 * po, &s).is_none());
    }
    // El diagrama nominal crece con c.
    let s = sentido(&lista, &barras, 3800.0, 2);
    let axiales = [50.0, 200.0, 800.0, 2000.0, 3900.0, 8000.0].map(|c| s.evaluar(c).0);
    assert!(axiales.windows(2).all(|par| par[0] <= par[1]));
}

#[test]
fn phi_sigue_la_tabla_de_aci_la_del_codigo_y_el_tope_por_axial() {
    let ety = 420.0 / 200_000.0;
    assert_eq!(phi_aci(0.0021, ety), 0.65);
    cerca(phi_aci(0.0036, ety), 0.65 + 0.25 * 0.5, 5e-13);
    assert_eq!(phi_aci(0.0051, ety), 0.90);
    assert_eq!(phi_aci(-0.001, ety), 0.65);
    // CDCRD T5, Tabla 21: 0.75 + 0.15 (et - ety)/0.003 tambien en la columna de estribos.
    assert_eq!(phi_codigo(0.0021, 0.0021), 0.65);
    cerca(phi_codigo(0.0036, 0.0021), 0.825, 5e-13);
    assert_eq!(phi_codigo(0.0060, 0.0021), 0.90);
    // Ag = 1e6 mm2, f'c = 28: 0.1 f'c Ag = 2800 kN. Con Pn,bal = 12 800 kN, a media recta 0.775.
    assert_eq!(tope_phi_por_axial(2.0e6, 12.8e6, 28.0, 1e6), 0.90);
    cerca(tope_phi_por_axial(7.8e6, 12.8e6, 28.0, 1e6), 0.775, 5e-13);
    cerca(tope_phi_por_axial(12.8e6, 12.8e6, 28.0, 1e6), 0.65, 5e-13);
    assert_eq!(tope_phi_por_axial(13.0e6, 12.8e6, 28.0, 1e6), 0.90);
    assert_eq!(tope_phi_por_axial(3.0e6, 2.0e6, 28.0, 1e6), 0.90);
}

#[test]
fn el_ala_efectiva_y_alfa_sh_salen_de_18_10_5_2_y_18_10_4_4() {
    assert_eq!(vuelo_efectivo(3000.0, Some(2500.0), 30000.0), 2500.0);
    assert_eq!(vuelo_efectivo(3000.0, Some(2500.0), 6000.0), 1500.0);
    assert_eq!(vuelo_efectivo(1000.0, Some(2500.0), 30000.0), 1000.0);
    assert_eq!(vuelo_efectivo(3000.0, None, 30000.0), 3000.0);
    // bw = 300, bcf = 1200, tcf = 300, Acv = 1.8e6: 0.7 x (1 + 450 000/1 800 000)^2 = 1.09375.
    cerca(alfa_sh(300.0, 1200.0, 300.0, 1.8e6), 1.09375, 5e-13);
    assert_eq!(alfa_sh(300.0, 0.0, 0.0, 1.8e6), 1.0);
    assert_eq!(alfa_sh(300.0, 3000.0, 400.0, 1.8e6), 1.2);
}

#[test]
fn los_anchos_y_los_esfuerzos_de_la_zona_comprimida_salen_a_mano() {
    let lista = ele().0;
    cerca(ancho_medio(&lista, 200.0), 1250.0, 1e-9);
    cerca(
        ancho_medio(&lista, 500.0),
        (1250.0 * 250.0 + 250.0 * 250.0) / 500.0,
        1e-9,
    );
    cerca(ancho_minimo(&lista, 200.0), 1250.0, 1e-9);
    cerca(ancho_minimo(&lista, 500.0), 250.0, 1e-9);
    // Rectangular: P/A +- 6M/(b l^2).
    let rectangular = piezas(6000.0, 300.0, 0.0, None, None);
    let (uno, dos) = esfuerzos_extremos(6000e3, 30000e6, &rectangular, 6000.0);
    let flexion = 6.0 * 30000e6 / (300.0 * 6000.0 * 6000.0);
    cerca(uno, 6000e3 / 1.8e6 + flexion, 5e-10);
    cerca(dos, 6000e3 / 1.8e6 - flexion, 5e-10);
    // En L el extremo sin ala queda mas lejos del centroide y se comprime mas.
    let inercia = propiedades(&lista).2;
    let ala = esfuerzos_extremos(2e6, 5e9, &lista, LW).0;
    let punta = esfuerzos_extremos(2e6, -5e9, &lista, LW).1;
    cerca(ala, 2e6 / 1.25e6 + 5e9 * 1625.0 / inercia, 5e-10);
    cerca(punta, 2e6 / 1.25e6 + 5e9 * 2375.0 / inercia, 5e-10);
    assert!(punta > ala);
}

#[test]
fn el_contraste_con_el_axial_creciente_da_el_primer_cruce() {
    // Rectangular: desde P = 2361.15 kN (c = 500 mm) el axial crece con el sismo.
    let (lista, barras) = rectangular();
    let s = sentido(&lista, &barras, 3800.0, 1);
    let recta = Recta {
        p_g: 1961.15e3,
        p_e: 400e3,
        m_g: 500e6,
        m_e: 4000e6,
    };
    let lambda = lambda_axial_creciente(&s, 500.0, recta).expect("hay cruce");
    // El punto toca la curva nominal, y con mas axial la seccion resiste mas que con el fijo.
    let tocado = nominal(recta.p_g + lambda * recta.p_e, &s).expect("cabe");
    cerca(tocado.mn, recta.m_g + lambda * recta.m_e, 1e-6 * recta.m_e);
    let fijo = (7_242.460_625e6 - recta.m_g) / recta.m_e;
    assert!(lambda > 1.0 && lambda > fijo);
    // Con el sismo descargando el muro, la curva se recorre hacia c menores.
    let descarga = Recta {
        p_g: 2761.15e3,
        p_e: -400e3,
        ..recta
    };
    let baja = lambda_axial_creciente(&s, 500.0, descarga).expect("hay cruce");
    assert!(baja < fijo);
    // La combinacion ya esta fuera de la curva: M = 8000 > Mn = 7242 kN m.
    let fuera = Recta {
        m_g: 4000e6,
        ..recta
    };
    assert!(lambda_axial_creciente(&s, 500.0, fuera).is_none());
}
