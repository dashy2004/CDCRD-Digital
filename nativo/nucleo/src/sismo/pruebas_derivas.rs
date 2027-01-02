//! Derivas de diseño del edificio inventado, con las cuentas a mano a la vista. Cd/Ie =
//! 4.5/1.25 = 3.6 y el límite de la Tabla 19 es 0.010·h (muros especiales, riesgo III).
//!
//! ρ13 = 0.001024514 entre los modos de 0.8 s y 0.1 s, y ρ23 = 0.006446839 entre los de 0.3 s y
//! 0.1 s: están deducidas en `edificio_sismica`.

use serde_json::json;

use super::edificio_pruebas::{calculado, calcular_con_sismica, cerca, reaccion};
use super::edificio_sismica::{cqc_de_dos, nudo, RHO_13};
use super::{Derivas, FilaDeDeriva, Salida, COMPLETO, CUMPLE, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Etabs, Sismica};

fn derivas<'a>(s: &'a Salida, direccion: &str) -> &'a Derivas {
    let suyas = s
        .giro_y_derivas
        .derivas
        .iter()
        .find(|d| d.direccion == direccion);
    suyas.expect("hay derivas en esa dirección")
}

fn mayor<'a>(s: &'a Salida, direccion: &str) -> &'a FilaDeDeriva {
    derivas(s, direccion)
        .mayor
        .as_ref()
        .expect("hay un tramo mayor")
}

fn con_mas_giro(veces: f64) -> impl FnOnce(&mut Sismica) {
    move |g| {
        for u in g.movimientos.de_caso.get_mut("MT").unwrap().values_mut() {
            *u = u.map(|x| x * veces);
        }
    }
}

#[test]
fn los_modos_del_libro_se_escalan_midiendo_el_cortante_en_la_base() {
    let s = calculado();
    let y = &s.giro_y_derivas.espectral[1];
    assert_eq!(
        (y.caso.as_str(), y.combinacion.as_str(), y.modos),
        ("SY", "CQC", 3)
    );
    // Sin escala, CQC(175 × 0.02, 840 × 0.001) = CQC(3.5, 0.84) = 3.600226, y el caso da
    // 3 600 kN: el cociente, 999.94, es la potencia de diez 1000.
    let a_mano = 1000.0 * cqc_de_dos(3.5, 0.84, RHO_13);
    assert!(cerca(a_mano, 3_600.226, 1e-3));
    assert_eq!(y.escala_de_los_modos, 1000.0);
    assert!(cerca(y.cortante_combinado_kn, a_mano, 1e-3));
    assert!(cerca(
        y.diferencia_del_cortante,
        3_600.0 / a_mano - 1.0,
        1e-9
    ));
    // Un libro con los modos sin dividir da lo mismo con escala 1.
    let sin_dividir = calcular_con_sismica(
        |_| {},
        |e| {
            for x in e.base.get_mut("Modal").unwrap() {
                (x.fx, x.fy) = (1000.0 * x.fx, 1000.0 * x.fy);
            }
        },
        |g| {
            for formas in g.movimientos.modales.get_mut("Modal").unwrap().values_mut() {
                for u in formas.iter_mut() {
                    *u = u.map(|x| 1000.0 * x);
                }
            }
        },
    )
    .unwrap();
    assert_eq!(
        sin_dividir.giro_y_derivas.espectral[1].escala_de_los_modos,
        1.0
    );
    let (a, b) = (mayor(&s, "Y"), mayor(&sin_dividir, "Y"));
    assert!(cerca(a.sin_torsion, b.sin_torsion, 1e-12));
    // Si el cociente no es una potencia de diez, no es un cambio de unidad: INCOMPLETO.
    let raro = calcular_con_sismica(
        |_| {},
        |e| {
            for x in e.base.get_mut("Modal").unwrap() {
                x.fy *= 3.0;
            }
        },
        |_| {},
    )
    .unwrap();
    assert_eq!(raro.estado, INCOMPLETO);
    assert!(raro
        .faltas
        .iter()
        .any(|f| f.falta.contains("no es una potencia de diez")));
    // Solo se queda sin hacer la deriva en Y: el giro y la deriva en X siguen.
    assert_eq!(raro.giro_y_derivas.giro.len(), 2);
    assert_eq!(raro.giro_y_derivas.derivas.len(), 1);
}

#[test]
fn el_cqc_propio_reproduce_el_caso_espectral_del_libro() {
    let s = calculado();
    let c = derivas(&s, "Y")
        .contraste_con_el_caso_espectral
        .as_ref()
        .unwrap();
    assert!(cerca(c.mediana, 1.0, 1e-6) && cerca(c.menor, 1.0, 1e-6) && cerca(c.mayor, 1.0, 1e-6));
    // Si el libro da otra cosa, no se sigue: aquí, el doble en todos los nudos.
    let doble = calcular_con_sismica(
        |_| {},
        |_| {},
        |g| {
            for u in g.movimientos.de_caso.get_mut("SY").unwrap().values_mut() {
                *u = u.map(|x| 2.0 * x);
            }
        },
    )
    .unwrap();
    assert_eq!(doble.estado, INCOMPLETO);
    assert!(doble
        .faltas
        .iter()
        .any(|f| f.falta.contains("no reproduce")));
}

#[test]
fn los_tramos_van_de_losa_a_losa_y_terminan_donde_termina_la_columna() {
    let s = calculado();
    let y = derivas(&s, "Y");
    // Puntas A, B y C: base–N1, N1–N2 y N2–cubierta, 3 tramos cada una; la D, con los dos
    // finales de su último tramo, 4. Núcleos: 4 cada uno. 9 + 4 + 16 = 29.
    assert_eq!(
        (y.columnas, y.tramos, y.columnas_sin_piso_al_pie),
        (8, 29, 0)
    );
    let pisos: Vec<&str> = y.por_piso.iter().map(|f| f.piso.as_str()).collect();
    let esperados = [
        "base a N1",
        "N1 a N2",
        "N2 a N3",
        "N2 a Cubierta",
        "N3 a Cubierta",
    ];
    assert_eq!(pisos, esperados);
    // El tramo N2–N3 solo existe en los núcleos: en las puntas no hay losa en la cota 12.
    let n2_n3 = &y.por_piso[2];
    assert!(n2_n3.x == 20.0 || n2_n3.x == 40.0);
    // La mayor deriva está en la columna D, de N2 (cota 8) al final del hormigón (cota 14).
    let m = y.mayor.as_ref().unwrap();
    assert_eq!(
        (m.x, m.y, m.z_abajo_m, m.z_arriba_m, m.altura_m),
        (60.0, 20.0, 8.0, 14.0, 6.0)
    );
    assert_eq!(m.termina_en, "fin de la sección «C60»");
    // El otro final posible, la cabeza del poste en la cota 16, se da al lado: h = 8 m.
    assert_eq!(m.otros_finales.len(), 1);
    let (donde, altura, deriva) = &m.otros_finales[0];
    assert_eq!((donde.as_str(), *altura), ("Cubierta", 8.0));
    // Modo a modo hasta la cota 16: 15 − 6 = 9 mm y −1.0 − 0.6 = −1.6 mm: CQC = 9.139502 mm,
    // 3.6 × 9.139502 / 8000 = 0.00411278. Torsión: (1.8 − 1.0) × CQC(15, −1) / 18 =
    // 0.8 × 15.032272 / 18 = 0.668101 mm, 3.6 × 0.668101 / 8000 = 0.00030065. Suma 0.00441343.
    assert!(cerca(*deriva, 0.004_413_43, 1e-8), "{deriva}");
    // Manda el tramo corto: 0.00486055 frente a 0.00441343, un 10 % más.
    assert!(m.la_que_rige() > 1.10 * deriva);
}

#[test]
fn la_deriva_se_combina_modo_a_modo_y_no_restando_maximos() {
    let s = calculado();
    let m = mayor(&s, "Y");
    // Columna D, de la cota 8 a la 14. Modo 1: 13.5 − 6 = 7.5 mm. Modo 3: −0.6 − 0.6 = −1.2 mm.
    // δe = √(7.5² + 1.2² − 2 × 0.001024514 × 7.5 × 1.2) = √57.671559 = 7.594179 mm.
    let elastica = cqc_de_dos(7.5, -1.2, RHO_13);
    assert!(cerca(elastica, 7.594_179, 1e-6) && cerca(m.elastica_mm, elastica, 1e-9));
    // Δ = 3.6 × 7.594179 / 6000 = 0.00455651.
    assert!(cerca(m.sin_torsion, 0.004_556_51, 1e-8));
    // Restando máximos: CQC(13.5, −0.6) − CQC(6, 0.6) = 13.512712 − 6.030537 = 7.482175 mm,
    // 0.00448931: menos, porque el modo 3 cambia de signo entre los dos nudos.
    assert!(cerca(m.restando_maximos, 0.004_489_31, 1e-8));
    assert!(m.restando_maximos < m.sin_torsion);
}

#[test]
fn la_torsion_accidental_se_lleva_del_caso_estatico_al_espectral() {
    let s = calculado();
    let m = mayor(&s, "Y");
    // El caso de torsión mueve el tramo 1.6 − 1.0 = 0.6 mm. En el nudo de arriba el espectral
    // da 13.512712 mm y el estático 16 mm: δt = 0.6 × 13.512712 / 16 = 0.506727 mm.
    assert!(cerca(m.torsion_trasladada_mm.unwrap(), 0.506_727, 1e-6));
    assert!(m.torsion_del_caso_espectral_mm.is_none());
    // Δt = 0.00455651 + 3.6 × 0.506727 / 6000 = 0.00486055. Sin H-1, Ax = 1 y no cambia.
    assert!(cerca(m.con_torsion.unwrap(), 0.004_860_55, 1e-8));
    assert!(cerca(m.con_ax.unwrap(), 0.004_860_55, 1e-8));
    assert!(cerca(m.porcentaje_del_limite.unwrap(), 48.6055, 1e-4));
    // Con los casos estáticos, como contraste: 3.6 × 6 / 6000 = 0.0036 y 3.6 × 6.6 / 6000.
    let estatica = m.estatica.unwrap();
    assert!(cerca(estatica[0], 0.0036, 1e-12) && cerca(estatica[1], 0.00396, 1e-12));
    let y = derivas(&s, "Y");
    assert_eq!((y.veredicto, y.ax, y.cd_sobre_ie), (CUMPLE, Some(1.0), 3.6));
    assert!(cerca(y.limite.fraccion, 0.010, 1e-12) && y.donde_se_mide.contains("2.10.8.1.18"));
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
    let dicha = s
        .comprobaciones
        .iter()
        .find(|c| c.que == "Deriva de diseño en Y")
        .unwrap();
    assert_eq!(dicha.veredicto, CUMPLE);
    assert!(
        dicha.detalle.contains("0.00486") && dicha.detalle.contains("48.6 %"),
        "{}",
        dicha.detalle
    );
    // Los pasos del ejemplo llevan la fórmula, los números y el numeral.
    let pasos = &y.pasos;
    assert_eq!(pasos[1].cita.numeral, "2.10.8.1.17");
    assert!(
        pasos[2].sustitucion.contains("0.6 mm × 13.5127 mm / 16 mm"),
        "{}",
        pasos[2].sustitucion
    );
}

#[test]
fn la_excentricidad_del_caso_espectral_no_se_cuenta_dos_veces() {
    // El caso SY de ETABS lleva su propia excentricidad del 5 % y en el nudo de arriba da un
    // 12 % más que el CQC sin torsión: δt = 7.594179 × 0.12 × 0.05/0.05 = 0.911301 mm. Es mayor
    // que la trasladada (0.506727 mm) y manda; no se suman.
    let s = calcular_con_sismica(
        |_| {},
        |_| {},
        |g| {
            g.espectrales[1].excentricidad = 0.05;
            let sy = g.movimientos.de_caso.get_mut("SY").unwrap();
            let u = sy.get_mut(&nudo("D", 14.0)).unwrap();
            u[1] *= 1.12;
        },
    )
    .unwrap();
    let m = mayor(&s, "Y");
    assert!(cerca(
        m.torsion_del_caso_espectral_mm.unwrap(),
        0.911_301,
        1e-6
    ));
    assert!(cerca(m.torsion_trasladada_mm.unwrap(), 0.506_727, 1e-6));
    // Δt = 0.00455651 + 3.6 × 0.911301 / 6000 = 0.00510329.
    assert!(cerca(m.con_torsion.unwrap(), 0.005_103_29, 1e-8));
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
    assert!(derivas(&s, "Y")
        .notas
        .iter()
        .any(|n| n.contains("una sola vez")));
}

#[test]
fn con_h1_la_torsion_se_amplifica_con_ax_y_puede_no_cumplir() {
    // Con el triple de giro hay H-1 y Ax = 1.173611. δt = 1.8 × 13.512712 / 16 = 1.520180 mm,
    // 3.6 × 1.520180 / 6000 = 0.00091211. Δ = 0.00455651 + 1.173611 × 0.00091211 = 0.00562697.
    let s = calcular_con_sismica(|_| {}, |_| {}, con_mas_giro(3.0)).unwrap();
    let m = mayor(&s, "Y");
    assert!(cerca(m.con_torsion.unwrap(), 0.005_468_62, 1e-8));
    assert!(cerca(m.con_ax.unwrap(), 0.005_626_97, 1e-8));
    assert!(derivas(&s, "Y").donde_se_mide.contains("2.10.8.1.19"));
    assert_eq!(derivas(&s, "Y").veredicto, CUMPLE);
    // Con el límite de los muros de ductilidad limitada, 0.005·h, no cumple.
    let estricto = calcular_con_sismica(
        |p| p["tabla_19"] = json!("muros_de_ductilidad_limitada"),
        |_| {},
        con_mas_giro(3.0),
    )
    .unwrap();
    let y = derivas(&estricto, "Y");
    assert_eq!(y.veredicto, NO_CUMPLE);
    assert!(cerca(y.limite.fraccion, 0.005, 1e-12));
    assert!(estricto.no_cumple());
}

#[test]
fn la_deriva_se_calcula_con_el_espectro_de_diseno_aunque_el_modelo_corriera_con_otro() {
    // El modelo corrió con vez y media el espectro: amplitudes, aceleraciones y cortante × 1.5.
    let s = calcular_con_sismica(
        |_| {},
        |e: &mut Etabs| {
            e.base
                .insert("SY".to_owned(), reaccion("Max", 90.0, 5_400.0, 0.0));
        },
        |g| {
            for m in g.modos.iter_mut().filter(|m| m.caso == "SY") {
                m.aceleracion = m.aceleracion.map(|a| 1.5 * a);
                m.amplitud = m.amplitud.map(|a| 1.5 * a);
            }
            for u in g.movimientos.de_caso.get_mut("SY").unwrap().values_mut() {
                *u = u.map(|x| 1.5 * x);
            }
        },
    )
    .unwrap();
    assert!(cerca(mayor(&s, "Y").sin_torsion, 0.004_556_51, 1e-8));
    assert!(
        s.avisos.iter().any(|a| a.contains("entre 1.5 y 1.5 veces")),
        "{:?}",
        s.avisos
    );
}
