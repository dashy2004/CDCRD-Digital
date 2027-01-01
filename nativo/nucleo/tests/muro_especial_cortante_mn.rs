//! Muro especial: cortante asociado a Mn caso por caso (21.2.4.1), su contraste con el axial
//! creciente y el aviso de lambda alta. Los números son los de las pruebas del motor en Python.

mod muro_comun;

use muro_comun::{
    a_mano, avisos, cerca, con, con_cortante, correr, doble_t, ele, estado, fila, nivel, numero,
    FLEXOCOMPRESION, QUITAR, RESISTENCIA,
};
use serde_json::{json, Value};

const CLAVES: [&str; 4] = ["Mu_Eh", "Pu_Eh", "Vu", "Vu_Eh"];
/// Mn del sentido 1 con Pu = 5000 kN en el muro en L, kN m.
const MN_30: f64 = 43_739.074;

/// `a_mano` con los momentos dados en x = 1.50 m (centroide en 2.00 m: e = +0.50 m) y dos
/// combinaciones. C1: Pu = 2361.15 kN, el axial del punto resuelto a mano: Mn = 7242.460625
/// kN m. En el centroide: M_g = 500 y M_E = 4000 kN m; P_E = 400 kN; V_g = 50 y V_E = 350 kN.
/// C2: el sismo al revés.
fn a_mano_mn() -> Value {
    con(
        &a_mano(),
        json!({
            "/cortante/VuEh": 350.0, "/cortante/Vu_no_sismico": 50.0,
            "/seccion_critica": {
                "cota": 0.0, "Mu": 4280.575, "Vu": 400.0, "Pu": 2361.15, "Pu_min": 1561.15,
                "x_referencia_momentos": 1.5,
                "combinaciones": [
                    {"id": "C1", "Pu": 2361.15, "Mu": 3319.425, "Mu_Eh": 3800.0, "Pu_Eh": 400.0,
                     "Vu": 400.0, "Vu_Eh": 350.0},
                    {"id": "C2", "Pu": 1561.15, "Mu": -4280.575, "Mu_Eh": -3800.0,
                     "Pu_Eh": -400.0, "Vu": -300.0, "Vu_Eh": -350.0}]},
        }),
    )
}

/// `base` con claves cambiadas en la combinación `indice`.
fn cambiar(base: &Value, indice: usize, claves: Value) -> Value {
    let mut e = base.clone();
    let combinacion = &mut e["seccion_critica"]["combinaciones"][indice];
    for (clave, valor) in claves.as_object().expect("claves es un objeto") {
        combinacion[clave] = valor.clone();
    }
    e
}

fn sin_separacion(base: &Value) -> Value {
    let mut e = base.clone();
    let combinaciones = e["seccion_critica"]["combinaciones"].as_array_mut();
    for combinacion in combinaciones.expect("hay combinaciones") {
        for clave in CLAVES {
            combinacion.as_object_mut().expect("objeto").remove(clave);
        }
    }
    e
}

/// `ele` más una combinación de otra dirección: M_g = -6000 kN m y un M_E tal que
/// lambda = (Mn + 6000)/M_E.
fn con_fila_del_30(lambda: f64) -> Value {
    let m_e = (MN_30 + 6000.0) / lambda;
    let mut e = ele();
    let combinaciones = e["seccion_critica"]["combinaciones"].as_array_mut();
    combinaciones.expect("hay combinaciones").push(json!({
        "id": "30 %", "Pu": 5000.0, "Mu": m_e - 6000.0, "Mu_Eh": m_e, "Pu_Eh": 450.0,
        "Vu": 1500.0, "Vu_Eh": 1500.0}));
    e
}

fn avisos_de_lambda(r: &Value) -> Vec<&str> {
    let de_mn = avisos(r, "mayor que 3").into_iter();
    de_mn
        .filter(|a| a.starts_with("El cortante asociado a Mn"))
        .collect()
}

fn phis(r: &Value) -> (f64, f64) {
    let c = &r["cortante"];
    (numero(&c["phi_exigente"]), numero(&c["phi_favorable"]))
}

#[test]
fn el_cortante_de_mn_sale_a_mano_con_gravedad_y_axial_sismico() {
    // C1: lambda = (7242.460625 - 500)/4000 = 1.685615. V = 50 + 1.685615 x 350 = 639.965 kN.
    let r = correr(&a_mano_mn());
    let casos = &r["cortante"]["cortante_de_Mn_casos"];
    let (uno, dos) = (&casos[0], &casos[1]);
    assert_eq!(uno["M_g_centroide_kNm"], 500.0);
    assert_eq!(uno["M_E_centroide_kNm"], 4000.0);
    assert_eq!(
        (&uno["V_g_kN"], &uno["V_E_kN"]),
        (&json!(50.0), &json!(350.0))
    );
    cerca(&uno["Mn_kNm"], 7242.461, 5e-3);
    cerca(&uno["lambda"], (7_242.460_625 - 500.0) / 4000.0, 5e-6);
    cerca(
        &uno["V_kN"],
        50.0 + 350.0 * (7_242.460_625 - 500.0) / 4000.0,
        5e-3,
    );
    // C2, sentido 2: M_g = +500 va contra el sismo y lambda = (Mn2 + 500)/4000. El cortante de
    // gravedad se suma siempre.
    assert_eq!(dos["sentido"], json!(2));
    assert_eq!(dos["M_g_centroide_kNm"], 500.0);
    assert_eq!(dos["M_E_centroide_kNm"], -4000.0);
    cerca(
        &dos["lambda"],
        (numero(&dos["Mn_kNm"]) + 500.0) / 4000.0,
        5e-6,
    );
    cerca(&dos["V_kN"], 50.0 + numero(&dos["lambda"]) * 350.0, 5e-3);
    let mayor = numero(&uno["V_kN"]).max(numero(&dos["V_kN"]));
    cerca(&r["cortante"]["cortante_de_Mn_kN"], mayor, 5e-4);
    let metodo = r["cortante"]["cortante_de_Mn_metodo"].as_str();
    assert!(metodo.is_some_and(|m| m.contains("21.2.4.1") && m.contains("no es de norma")));
}

#[test]
fn sin_gravedad_ni_axial_sismico_el_cortante_de_mn_es_mn_v_sobre_m() {
    // Doble T: M_g = 0, P_E = 0, V_g = 0. V = Mn V/M = 24 331.367 x 1200/4000 = 7299.41 kN.
    let r = correr(&doble_t());
    let casos = r["cortante"]["cortante_de_Mn_casos"]
        .as_array()
        .expect("casos");
    cerca(
        &casos[0]["V_kN"],
        numero(&casos[0]["Mn_kNm"]) * 1200.0 / 4000.0,
        5e-3,
    );
    cerca(&r["cortante"]["cortante_de_Mn_kN"], 7299.41, 5e-2);
    // Vn = 6051 kN es menor: phi = 0.60 sin declarar nada.
    assert_eq!(phis(&r), (0.6, 0.6));
    // Con axial sismico nulo el contraste es el mismo numero.
    for caso in casos {
        assert_eq!(caso["lambda_contraste"], caso["lambda"]);
        assert_eq!(caso["V_contraste_kN"], caso["V_kN"]);
    }
    // lambda = 6.08 y 5.40: ningun caso con lambda baja, y el aviso lo dice.
    let texto = avisos_de_lambda(&r);
    assert_eq!(texto.len(), 1);
    assert!(texto[0].contains("lo gobierna Pu + E con lambda = 6.08"));
    assert!(texto[0].contains("V = 7299.4 kN"));
    assert!(texto[0].ends_with("No hay ningun caso con lambda <= 3."));
}

#[test]
fn el_contraste_a_otro_lado_de_vn_lleva_a_phi_060_con_aviso() {
    // Muro en L: principal 2500.7 kN y contraste 2611.0 kN, los dos bajo Vn = 4811 kN.
    let r = correr(&ele());
    cerca(&r["cortante"]["cortante_de_Mn_kN"], 2500.683, 5e-3);
    cerca(
        &r["cortante"]["cortante_de_Mn_contraste_kN"],
        2611.015,
        5e-2,
    );
    assert_eq!(phis(&r), (0.75, 0.75));
    assert!(avisos(&r, "contraste").is_empty() && avisos_de_lambda(&r).is_empty());
    // Con 1.9 veces mas cortante: principal 4751.3 kN < Vn = 4811.5 kN < contraste 4960.9 kN.
    let r = correr(&con_cortante(&ele(), 1.9));
    cerca(&r["cortante"]["cortante_de_Mn_kN"], 1.9 * 2500.683, 5e-2);
    cerca(
        &r["cortante"]["cortante_de_Mn_contraste_kN"],
        1.9 * 2611.015,
        5e-2,
    );
    assert_eq!(r["cortante"]["phi_exigente"], 0.6);
    let aviso = avisos(&r, "lados distintos");
    assert_eq!(aviso.len(), 1);
    assert!(aviso[0].contains("4751.3") && aviso[0].contains("4960.9"));
}

#[test]
fn sin_la_separacion_no_se_calcula_el_cortante_de_mn() {
    let sin_combinaciones = con(&ele(), json!({"/seccion_critica/combinaciones": null}));
    for entrada in [sin_separacion(&ele()), sin_combinaciones, a_mano(), nivel()] {
        let r = correr(&entrada);
        assert!(r["cortante"]["cortante_de_Mn_kN"].is_null());
        assert_eq!(r["cortante"]["cortante_de_Mn_casos"], json!([]));
        assert!(r["cortante"]["cortante_de_Mn_metodo"].is_null());
    }
    assert_eq!(phis(&correr(&sin_separacion(&ele()))), (0.6, 0.75));
    // El muro en L con 1.15 veces mas cortante solo cumple si el cortante de Mn se calcula.
    let ele_115 = con_cortante(&ele(), 1.15);
    let r = correr(&ele_115);
    assert_eq!(r["veredicto"], "CUMPLE");
    cerca(&r["cortante"]["cortante_de_Mn_kN"], 1.15 * 2500.683, 5e-2);
    assert_eq!(estado(&sin_separacion(&ele_115), RESISTENCIA), "INCOMPLETO");
}

#[test]
fn las_cuatro_claves_de_la_separacion_van_juntas_y_en_todas() {
    for clave in CLAVES {
        let ruta = format!("/seccion_critica/combinaciones/0/{clave}");
        let r = correr(&con(&ele(), json!({ruta: QUITAR})));
        assert_eq!(r["chequeos"][0]["chequeo"], "Entrada", "{clave}");
        let motivo = r["chequeos"][0]["motivo"].as_str().expect("hay motivo");
        assert!(motivo.contains("juntos"), "{clave}");
    }
    let mut e = ele();
    for clave in CLAVES {
        let combinacion = e["seccion_critica"]["combinaciones"][1].as_object_mut();
        combinacion.expect("objeto").remove(clave);
    }
    let r = correr(&e);
    let c = fila(&r, RESISTENCIA);
    assert_eq!(c["estado"], "INCOMPLETO");
    assert!(c["motivo"]
        .as_str()
        .is_some_and(|m| m.contains("en todas o en ninguna")));
}

/// Motivo de la fila de resistencia cuando la separación se contradice.
#[track_caller]
fn contradiccion(entrada: &Value) -> String {
    let r = correr(entrada);
    let c = fila(&r, RESISTENCIA);
    assert!(r["cortante"]["cortante_de_Mn_kN"].is_null());
    assert_eq!(c["estado"], "INCOMPLETO");
    c["motivo"].as_str().expect("hay motivo").to_owned()
}

#[test]
fn una_separacion_que_se_contradice_no_aprueba() {
    let otro_cortante = cambiar(
        &cambiar(&ele(), 0, json!({"Vu_Eh": 1200.0, "Vu": 1200.0})),
        1,
        json!({"Vu_Eh": -1200.0, "Vu": -1200.0}),
    );
    assert!(contradiccion(&otro_cortante).contains("cortante.VuEh"));
    let otro_total = cambiar(
        &cambiar(&ele(), 0, json!({"Vu": 1400.0})),
        1,
        json!({"Vu": -1400.0}),
    );
    assert!(contradiccion(&otro_total).contains("seccion_critica.Vu"));
    let signo = cambiar(&ele(), 1, json!({"Vu_Eh": 1500.0, "Vu": 1500.0}));
    assert!(contradiccion(&signo).contains("signo"));
    // Diez veces el mayor momento de las combinaciones es otra unidad.
    let escala = cambiar(&ele(), 0, json!({"Mu_Eh": 2_950_000.0}));
    assert!(contradiccion(&escala).contains("unidades"));
    // Pu va de 3000 a 7000 kN: |Pu_Eh| no pasa de 4000.
    assert!(contradiccion(&cambiar(&ele(), 0, json!({"Pu_Eh": 4100.0}))).contains("Pu_Eh"));
    let ele_115 = con_cortante(&ele(), 1.15);
    assert!(contradiccion(&cambiar(&ele_115, 0, json!({"Vu_Eh": 0.0}))).contains("Vu_Eh"));
}

#[test]
fn lo_declarado_sobre_vn_se_contrasta_con_lo_calculado() {
    let declarar = |base: &Value, valor: bool| {
        let cambios = json!({"/cortante/Vn_menor_que_cortante_de_Mn": valor,
                             "/cortante/fuente_Mn": "programa"});
        correr(&con(base, cambios))
    };
    let r = declarar(&doble_t(), false);
    assert_eq!(r["cortante"]["phi_exigente"], 0.6);
    assert_eq!(avisos(&r, "no concuerdan").len(), 1);
    let r = declarar(&ele(), true);
    assert_eq!(r["cortante"]["phi_exigente"], 0.6);
    assert_eq!(avisos(&r, "no concuerdan").len(), 1);
    let r = declarar(&ele(), false);
    assert_eq!(r["veredicto"], "CUMPLE");
    assert!(avisos(&r, "no concuerdan").is_empty());
}

#[test]
fn un_caso_que_no_se_puede_calcular_lleva_a_phi_060_sin_dejarlo_incompleto() {
    // 290 kN m frente a Mn = 47 680: menos del 1 %. El otro caso se calcula.
    let casi_nulo = cambiar(&ele(), 0, json!({"Mu_Eh": 290.0}));
    let r = correr(&casi_nulo);
    assert_eq!(phis(&r), (0.6, 0.75));
    assert_eq!(avisos(&r, "no se puede establecer").len(), 1);
    let caso = &r["cortante"]["cortante_de_Mn_casos"][0];
    assert!(caso["motivo"]
        .as_str()
        .is_some_and(|m| m.contains("casi nulo")));
    assert!(caso["V_kN"].is_null());
    assert_eq!(caso["gobierna"], false);
    cerca(&r["cortante"]["cortante_de_Mn_kN"], 1859.585, 5e-2);
    // 0.60 Vn = 2887 kN alcanza para Ve = 2735 kN. Con mas cortante, 0.75 si y 0.60 no.
    assert_eq!(fila(&r, RESISTENCIA)["estado"], "CUMPLE");
    let fuerte = con_cortante(&casi_nulo, 16.0 / 15.0);
    assert_eq!(estado(&fuerte, RESISTENCIA), "INCOMPLETO");
    // Mn del sentido 2 con Pu = 3000 kN es 38 191.7 kN m: con Mu = -38 500 la combinacion lo
    // supera.
    let supera = cambiar(
        &con(&ele(), json!({"/seccion_critica/Mu": 38500.0})),
        1,
        json!({"Mu": -38500.0, "Mu_Eh": -37500.0}),
    );
    let r = correr(&supera);
    let caso = &r["cortante"]["cortante_de_Mn_casos"][1];
    assert!(caso["motivo"]
        .as_str()
        .is_some_and(|m| m.contains("ya supera Mn")));
    assert_eq!(fila(&r, RESISTENCIA)["estado"], "CUMPLE");
    assert_eq!(fila(&r, FLEXOCOMPRESION)["estado"], "NO CUMPLE");
}

#[test]
fn se_avisa_cuando_gobierna_un_caso_con_lambda_mayor_que_tres() {
    // Justo por debajo no avisa.
    let r = correr(&con_fila_del_30(2.99));
    let caso = &r["cortante"]["cortante_de_Mn_casos"][2];
    cerca(&caso["lambda"], 2.99, 5e-5);
    assert_eq!(caso["gobierna"], true);
    assert!(avisos_de_lambda(&r).is_empty());
    // Justo por encima: su lambda, su V = 1500 x 3.01 = 4515 kN y el mayor con lambda <= 3.
    let r = correr(&con_fila_del_30(3.01));
    assert_eq!(
        avisos_de_lambda(&r),
        [
            "El cortante asociado a Mn lo gobierna 30 % con lambda = 3.01, mayor que 3 (criterio \
          nuestro, no de norma), y V = 4515.0 kN. Su momento sismico en el plano del muro es \
          pequeno (16524.6 kN m en el centroide) y hay que multiplicarlo mucho para llegar a Mn: \
          el valor es conservador y se mantiene. Entre los casos con lambda <= 3 el mayor es \
          2500.7 kN (1.2D + L + E, ala comprimida)."
        ]
    );
}

#[test]
fn el_contraste_avisa_de_su_lambda_solo_cuando_decide_phi() {
    // Fila del 30 % con lambda = 2.99 en el principal y 3.10 en el contraste, y 1.05 veces mas
    // cortante: principal 4709.3 kN < Vn = 4811.5 kN < contraste 4886.3 kN.
    let r = correr(&con_cortante(&con_fila_del_30(2.99), 1.05));
    assert_eq!(r["cortante"]["phi_exigente"], 0.6);
    assert_eq!(avisos(&r, "lados distintos").len(), 1);
    let texto = avisos_de_lambda(&r);
    assert_eq!(texto.len(), 1);
    assert!(texto[0].starts_with(
        "El cortante asociado a Mn del contraste con el axial creciente, que es el que decide \
         phi, lo gobierna 30 % con lambda = 3.10, mayor que 3"
    ));
    assert!(texto[0].contains("V = 4886.3 kN"));
    assert!(texto[0].contains("el mayor es 2741.6 kN (1.2D + L + E, ala comprimida)"));
    // Si pasan los dos, un solo aviso: el de la norma.
    let r = correr(&con_cortante(&con_fila_del_30(3.01), 1.05));
    let texto = avisos_de_lambda(&r);
    assert_eq!(texto.len(), 1);
    assert!(texto[0].contains("lo gobierna 30 % con lambda = 3.01"));
}
