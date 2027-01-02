//! Irregularidades verticales (Tabla 14) sobre el edificio inventado, con las cuentas a mano.
//!
//! Rigidez de cada piso en Y, K = V / Δ, con la media de los nudos de cada losa: N1 se mueve
//! (4 × 4 + 4 × 2) / 8 = 3 mm; N2, 7 mm; N3, que solo tiene losa entre núcleos, 6 mm; la
//! cubierta, 13 mm. Cortantes 3 384.80, 2 877.08, 1 861.64 y 1 353.92 kN:
//! K = 1 128.27, 719.27 (Δ = 4), 1 861.64 (Δ = 1) y 193.42 (Δ = 7) kN/mm.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, cerca};
use super::{
    Irregularidad, Salida, COMPLETO, CUMPLE, HAY, INCOMPLETO, NO_CUMPLE, NO_LA_DEFINE,
    SIN_COMPROBAR,
};

fn de<'a>(s: &'a Salida, id: &str) -> &'a Irregularidad {
    let suya = s.irregularidades.verticales.iter().find(|i| i.id == id);
    suya.expect("está la irregularidad")
}

fn comprobada<'a>(s: &'a Salida, id: &str) -> &'a super::Comprobacion {
    s.comprobaciones
        .iter()
        .find(|c| c.que.starts_with(id))
        .expect("tiene comprobación")
}

#[test]
fn un_piso_mucho_menos_rigido_que_el_de_encima_es_piso_suave_extremo() {
    // N2 frente a N3 en Y: 719.27 / 1 861.64 = 0.386364, menos que 0.70 (V-1) y que 0.60 (V-2).
    let s = calculado();
    let v2 = de(&s, "V-2");
    assert_eq!(
        (v2.estado, v2.nivel.as_deref(), v2.direccion),
        (HAY, Some("N2"), Some("Y"))
    );
    assert!(
        cerca(v2.medido.unwrap(), 0.386_364, 1e-6),
        "{:?}",
        v2.medido
    );
    assert_eq!(v2.limite, Some(0.60));
    assert!(
        v2.detalle.starts_with("HAY piso suave extremo: en «N2», Y"),
        "{}",
        v2.detalle
    );
    let v1 = de(&s, "V-1");
    assert_eq!((v1.estado, v1.limite), (HAY, Some(0.70)));
    let de_n2 = s
        .irregularidades
        .rigideces
        .iter()
        .find(|k| k.piso == "N2" && k.direccion == "Y");
    let de_n2 = de_n2.unwrap();
    assert!(cerca(de_n2.rigidez_kn_mm, 719.27, 1e-6) && cerca(de_n2.deriva_mm, 4.0, 1e-9));
    assert_eq!(de_n2.desde, "N1");
    // En la categoría D el extremo se permite; el simple no tiene limitaciones.
    assert_eq!(comprobada(&s, "V-2").veredicto, CUMPLE);
    assert!(comprobada(&s, "V-2")
        .detalle
        .contains("Se permite en la categoría D"));
    assert!(comprobada(&s, "V-1")
        .detalle
        .contains("No tiene limitaciones"));
    assert_eq!(s.irregularidades.recuento.hay, ["V-1", "V-2"]);
    assert_eq!(s.estado, COMPLETO);
    // Con S1 = 0.8 g la categoría es E, y ahí el piso suave extremo no se permite.
    let s = calcular_con(|p| p["sitio"]["s1"]["valor"] = json!(0.8), |_| {}).unwrap();
    assert_eq!(s.diseno.categoria_de_diseno_sismico.as_deref(), Some("E"));
    assert_eq!(comprobada(&s, "V-2").veredicto, NO_CUMPLE);
}

fn resistencias(p: &mut Value) {
    p["resistencia_de_piso"] = json!({
        "motivo": "suma de la resistencia a cortante de los muros de cada piso",
        "pisos": [
            {"piso": "Cubierta", "x_kn": 800.0, "y_kn": 800.0},
            {"piso": "N3", "x_kn": 1000.0, "y_kn": 1000.0},
            {"piso": "N2", "x_kn": 1000.0, "y_kn": 1000.0},
            {"piso": "N1", "x_kn": 900.0, "y_kn": 600.0}
        ]
    });
}

#[test]
fn un_piso_menos_resistente_que_el_de_encima_es_piso_debil_y_no_se_permite() {
    // N1 resiste 900 kN en X y 600 kN en Y; N2, 1 000 kN: 0.90 y 0.60. Menos que 1 es piso
    // débil (V-5); menos que 0.65, extremo (V-6), que solo se da en Y.
    let s = calcular_con(resistencias, |_| {}).unwrap();
    let v5 = de(&s, "V-5");
    assert_eq!(
        (v5.estado, v5.nivel.as_deref(), v5.direccion),
        (HAY, Some("N1"), Some("Y"))
    );
    assert!(cerca(v5.medido.unwrap(), 0.60, 1e-12) && v5.limite == Some(1.0));
    let v6 = de(&s, "V-6");
    assert_eq!((v6.estado, v6.limite), (HAY, Some(0.65)));
    let en_x = v6
        .medidas
        .iter()
        .find(|m| m.nivel == "N1" && m.direccion == "X")
        .unwrap();
    assert!(!en_x.pasa && cerca(en_x.medido, 0.90, 1e-12));
    // En la categoría D no se permite ninguna de las dos.
    assert_eq!(comprobada(&s, "V-5").veredicto, NO_CUMPLE);
    assert_eq!(comprobada(&s, "V-6").veredicto, NO_CUMPLE);
    assert!(comprobada(&s, "V-6")
        .detalle
        .contains("No se permite en la categoría D"));
}

#[test]
fn la_resistencia_de_piso_solo_la_puede_dar_una_persona() {
    let sin_declarar = |p: &mut Value| {
        let declaradas = p["irregularidades"].as_object_mut().unwrap();
        declaradas.remove("V-5");
        declaradas.remove("V-6");
    };
    let s = calcular_con(sin_declarar, |_| {}).unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    let v5 = de(&s, "V-5");
    assert_eq!(v5.estado, SIN_COMPROBAR);
    assert!(v5
        .falta
        .as_ref()
        .unwrap()
        .contains("No se usa el cortante demandado"));
    assert!(s
        .faltas
        .iter()
        .any(|f| f.dato.starts_with("V-5") && f.lo_daria.contains("resistencia_de_piso")));
    // Una lista a la que le falta un piso tampoco vale.
    let incompleta = |p: &mut Value| {
        sin_declarar(p);
        resistencias(p);
        p["resistencia_de_piso"]["pisos"]
            .as_array_mut()
            .unwrap()
            .pop();
    };
    let s = calcular_con(incompleta, |_| {}).unwrap();
    assert!(de(&s, "V-5")
        .falta
        .as_ref()
        .unwrap()
        .contains("todos los pisos"));
}

#[test]
fn la_irregularidad_de_masa_no_la_trae_la_tabla_14_y_se_dice() {
    // Pesos de los pisos con losa: 6 000, 6 000, 2 000 y 4 000 kN. La mayor relación entre
    // adyacentes es 6 000 / 2 000 = 3, entre N2 y N3.
    let s = calculado();
    let masa = de(&s, "masa");
    assert_eq!((masa.estado, masa.aplica), (NO_LA_DEFINE, false));
    assert!(
        masa.detalle.contains("3.0000") && masa.detalle.contains("Tabla 14"),
        "{}",
        masa.detalle
    );
    assert!(!s.comprobaciones.iter().any(|c| c.que.starts_with("masa")));
    let recuento = &s.irregularidades.recuento;
    let contadas = recuento.hay.len() + recuento.no_hay.len() + recuento.sin_comprobar.len();
    assert_eq!(
        contadas + recuento.no_aplican.len(),
        11,
        "de H-1 a H-5 y de V-1 a V-6"
    );
}

#[test]
fn en_la_categoria_b_la_tabla_no_aplica_ninguna_y_no_falta_nada() {
    let en_b = |p: &mut Value| {
        // Clase A: SDS = 2/3 × 0.8 × 0.5 = 0.267 g y SD1 = 2/3 × 0.8 × 0.24 = 0.128 g.
        p["sitio"]["ss"]["valor"] = json!(0.5);
        p["sitio"]["s1"]["valor"] = json!(0.24);
        p["sitio"]["clase"] = json!("A");
        p["irregularidades"] = json!({});
    };
    let s = calcular_con(en_b, |_| {}).unwrap();
    assert_eq!(s.diseno.categoria_de_diseno_sismico.as_deref(), Some("B"));
    assert_eq!(s.irregularidades.recuento.no_aplican.len(), 11);
    assert!(!s
        .faltas
        .iter()
        .any(|f| f.dato.starts_with("H-") || f.dato.starts_with("V-")));
    assert!(s.irregularidades.exigencias.is_empty());
    // Se mide igual, y se dice que no aplica.
    assert!(!de(&s, "V-2").aplica && de(&s, "V-2").estado == HAY);
}
