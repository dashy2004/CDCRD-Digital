//! La altura de la masa del nivel más alto cuando sus nudos no están todos a la cota del piso.
//! En el edificio inventado, el nudo de la cota 14 de la columna D es del piso «Cubierta», como
//! los de la cota 16.

use serde_json::json;

use super::edificio_pruebas::{calculado, calcular_con_sismica, cerca};
use super::edificio_sismica::nudo;
use crate::etabs::Sismica;

#[test]
fn sin_la_masa_de_cada_nudo_se_avisa_con_las_dos_cotas_y_las_fuerzas_de_cada_una() {
    let s = calculado();
    let cota = s
        .peso
        .cota_del_nivel_mas_alto
        .as_ref()
        .expect("los nudos no están a una cota");
    assert_eq!(
        (cota.minima_m, cota.maxima_m, cota.del_piso_m),
        (14.0, 16.0, 16.0)
    );
    assert!(cota.media_pesada_con_la_masa_m.is_none());
    // No se elige una media: la cubierta sigue a 16 m, la cota del piso.
    assert_eq!(s.peso.niveles[0].altura_m, 16.0);
    // En X, Vb = 3 700 kN y k = 1. Con la cubierta a 14 m: Σ w·h = 56 000 + 24 000 + 48 000 +
    // 24 000 = 152 000 y su fuerza es 3 700 × 56 000 / 152 000 = 1 363.1579 kN. A 16 m, 1 480 kN.
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.contains("entre 14 m y 16 m") && a.contains("En X"));
    let aviso = aviso.expect("avisa de las dos cotas");
    assert!(
        aviso.contains("Cubierta 1363.1579 kN") && aviso.contains("Cubierta 1480 kN"),
        "{aviso}"
    );
    assert!(aviso.contains("«Assembled Joint Masses»"), "{aviso}");
}

#[test]
fn con_la_masa_de_cada_nudo_la_cubierta_va_a_su_cota_media_pesada() {
    // Ocho nudos a 16 m con masa 1 y el de 14 m con masa 2: (8 × 16 + 2 × 14) / 10 = 15.6 m.
    let con_masas = |g: &mut Sismica| {
        let mut masas: Vec<(String, f64)> = ["A", "B", "C", "D", "E", "F", "G", "H"]
            .iter()
            .map(|columna| (nudo(columna, 16.0), 1.0))
            .collect();
        masas.push((nudo("D", 14.0), 2.0));
        // Un nudo de otro piso no entra en la cuenta.
        masas.push((nudo("A", 8.0), 50.0));
        g.masas_de_nudo = Some(masas);
    };
    let s = calcular_con_sismica(|_| {}, |_| {}, con_masas).unwrap();
    let cubierta = &s.peso.niveles[0];
    assert!(cerca(cubierta.altura_m, 15.6, 1e-12));
    assert!(cubierta
        .origen_de_la_altura
        .contains("Assembled Joint Masses"));
    assert!(
        s.avisos.iter().any(|a| a.contains("156 / 10 = 15.6 m")),
        "{:?}",
        s.avisos
    );
    // Fuerza de la cubierta en X: 3 700 × 62 400 / (62 400 + 96 000) = 1 457.5758 kN.
    let fuerza = s.direcciones[0].reparto.as_ref().unwrap().niveles[0].fuerza_kn;
    assert!(cerca(fuerza, 1_457.575_8, 1e-4), "{fuerza}");
}

#[test]
fn una_altura_adoptada_manda_sobre_la_de_los_nudos() {
    let s = calcular_con_sismica(
        |p| {
            p["niveles"] = json!([
                {"nombre": "Cubierta", "pisos": ["Cubierta"], "altura_m": 15.0,
                 "motivo": "centro de la cubierta inclinada"},
                {"nombre": "N3", "pisos": ["N3"]},
                {"nombre": "N2", "pisos": ["N2"]},
                {"nombre": "N1", "pisos": ["N1"]}
            ]);
        },
        |_| {},
        |_| {},
    )
    .unwrap();
    assert_eq!(s.peso.niveles[0].altura_m, 15.0);
    assert!(s.peso.cota_del_nivel_mas_alto.is_none());
    assert!(!s.avisos.iter().any(|a| a.contains("entre 14 m y 16 m")));
}
