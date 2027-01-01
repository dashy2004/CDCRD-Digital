//! Muro especial: flexocompresión calculada por franjas en los dos sentidos. Los números son
//! los de las pruebas del motor en Python.

mod muro_comun;

use muro_comun::{a_mano, avisos, cerca, con, correr, ele, estado, fila, numero, FLEXOCOMPRESION};
use serde_json::{json, Value};

#[test]
fn la_flexocompresion_del_rectangular_sale_a_mano() {
    // phi = 0.90 (et = 0.0198) y Pn = 2361.15 < 0.1 f'c Ag = 2800 kN: phi Pn = 2125.035 kN.
    // phi Mn = 0.9 x 7242.46 = 6518.21 kN m. Razon 5000/6518.21 = 0.767082.
    let r = correr(&a_mano());
    let c = fila(&r, FLEXOCOMPRESION);
    cerca(&c["capacidad"], 6518.2146, 5e-3);
    cerca(&c["ratio"], 5000.0 / 6518.2146, 5e-6);
    assert_eq!(c["estado"], "CUMPLE");
    assert_eq!(c["detalle"]["phi"], 0.9);
    cerca(&c["detalle"]["c_m"], 0.5, 5e-6);
    cerca(&c["detalle"]["et"], 0.0198, 5e-7);
    // Los dos sentidos dan lo mismo y el borde usa ese c con el axial sin phi: menor que 0.5 m.
    let sentidos = &r["seccion"]["sentidos"];
    assert_eq!(sentidos[0]["casos"], sentidos[1]["casos"]);
    assert!(numero(&r["borde"]["c_m"]) < 0.5);
    assert!(r["borde"].get("extremos").is_none());
    // Po = 23.8 x (1e6 - 4000) + 420 x 4000 = 25 384.8 kN; 0.65 x 0.8 x Po = 13 200.1 kN.
    let maxima = fila(&r, "Compresion axial maxima");
    cerca(&maxima["capacidad"], 0.65 * 0.80 * 25384.8, 5e-3);
}

#[test]
fn la_flexocompresion_cambia_de_estado_a_los_dos_lados_de_la_resistencia() {
    let con_mu = |mu: f64| con(&a_mano(), json!({"/seccion_critica/Mu": mu}));
    assert_eq!(estado(&con_mu(6518.0), FLEXOCOMPRESION), "CUMPLE");
    assert_eq!(estado(&con_mu(6519.0), FLEXOCOMPRESION), "NO CUMPLE");
    // Con menos compresion la resistencia baja: gobierna Pu_min.
    let r = correr(&con(&a_mano(), json!({"/seccion_critica/Pu_min": 1000.0})));
    let c = fila(&r, FLEXOCOMPRESION);
    assert_eq!(c["detalle"]["axial"], "Pu_min");
    assert!(numero(&c["capacidad"]) < 6518.0);
    let r = correr(&con(&a_mano(), json!({"/seccion_critica/Pu_min": null})));
    let sin = fila(&r, FLEXOCOMPRESION);
    assert_eq!(sin["estado"], "INCOMPLETO");
    assert!(sin["motivo"].as_str().is_some_and(|m| m.contains("Pu_min")));
    let sin_mu = con(&a_mano(), json!({"/seccion_critica/Mu": null}));
    assert_eq!(estado(&sin_mu, FLEXOCOMPRESION), "INCOMPLETO");
}

#[test]
fn las_combinaciones_llevan_el_sentido_y_phi_no_se_elige() {
    // En el muro en L el sentido 2 (ala traccionada) resiste 35 257 kN m con Pu = 3000 kN.
    let base = con(&ele(), json!({"/seccion_critica/Mu": 20000.0}));
    let b = con(
        &base,
        json!({"/seccion_critica/combinaciones": [
            {"id": "B", "Pu": 3000.0, "Mu": -35800.0}, {"id": "otra", "Pu": 7000.0, "Mu": 20000.0}]}),
    );
    let r = correr(&b);
    let c = fila(&r, FLEXOCOMPRESION);
    assert_eq!(c["estado"], "NO CUMPLE");
    assert_eq!(c["detalle"]["sentido"], json!(2));
    assert_eq!(c["detalle"]["axial"], "B");
    cerca(&c["capacidad"], 35257.201, 5e-3);
    // Con Pu = 7000 kN en el sentido 2: phi Mn = 45 364 kN m con ACI 318-25 (21.2.2.3) y 45 776
    // kN m con la Tabla 21 del Codigo. Entre los dos, INCOMPLETO.
    let entre = con(
        &ele(),
        json!({"/seccion_critica/combinaciones": [
            {"id": "C", "Pu": 7000.0, "Mu": -45500.0}, {"id": "otra", "Pu": 3000.0, "Mu": 30000.0}]}),
    );
    let r = correr(&entre);
    let c = fila(&r, FLEXOCOMPRESION);
    assert_eq!(c["estado"], "INCOMPLETO");
    cerca(&c["capacidad"], 45364.257, 5e-3);
    cerca(&c["lectura_favorable"]["capacidad"], 45776.031, 5e-3);
    assert_eq!(c["lectura_favorable"]["estado"], "CUMPLE");
    assert!(c["motivo"].as_str().is_some_and(|m| m.contains("21.2.2.3")));
}

#[test]
fn el_dato_externo_de_flexocompresion_solo_se_contrasta() {
    let con_dc = |dc: Value| correr(&con(&a_mano(), json!({"/flexocompresion": dc})));
    let r = con_dc(json!({"dc": 0.77, "fuente": "programa"}));
    assert_eq!(fila(&r, FLEXOCOMPRESION)["estado"], "CUMPLE");
    assert!(avisos(&r, "difiere").is_empty());
    let r = con_dc(json!({"dc": 0.40, "fuente": "programa"}));
    assert_eq!(fila(&r, FLEXOCOMPRESION)["estado"], "CUMPLE");
    assert_eq!(avisos(&r, "difiere").len(), 1);
    // Si el programa dice que no cumple y el calculo que si, no concuerdan.
    let r = con_dc(json!({"dc": 1.20, "fuente": "programa"}));
    assert_eq!(fila(&r, FLEXOCOMPRESION)["estado"], "INCOMPLETO");
    assert_eq!(
        avisos(&con_dc(json!({"dc": 0.77})), "no trae fuente").len(),
        1
    );
}
