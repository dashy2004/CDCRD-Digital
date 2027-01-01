//! Muro estructural especial por su interfaz pública: el muro genérico resuelto a mano (ACI
//! 318-25 SI 18.10), el muro bajo sin elemento de borde, el autotest del motor en Python y la
//! salida completa de los dos ejemplos.

mod muro_comun;

use muro_comun::{
    avisos, bajo, base, cerca, con, correr, ele, estado, fila, filas, nivel, numero, veredicto,
    QUITAR, RESISTENCIA,
};
use serde_json::{json, Value};

/// Diferencias entre la salida esperada y la obtenida: mismas claves en el mismo orden,
/// mismos tipos, mismos textos y números con tolerancia relativa 1e-9.
fn diferencias(esperado: &Value, obtenido: &Value, ruta: &str, salida: &mut Vec<String>) {
    match (esperado, obtenido) {
        (Value::Object(a), Value::Object(b)) => {
            let (claves_a, claves_b): (Vec<_>, Vec<_>) = (a.keys().collect(), b.keys().collect());
            if claves_a != claves_b {
                salida.push(format!("{ruta}: claves {claves_a:?} != {claves_b:?}"));
                return;
            }
            for (clave, valor) in a {
                diferencias(valor, &b[clave], &format!("{ruta}/{clave}"), salida);
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (i, (x, y)) in a.iter().zip(b).enumerate() {
                diferencias(x, y, &format!("{ruta}/{i}"), salida);
            }
        }
        (Value::Number(a), Value::Number(b)) if a.is_f64() && b.is_f64() => {
            let (x, y) = (numero(esperado), numero(obtenido));
            if (x - y).abs() > 1e-9 * x.abs().max(y.abs()).max(1.0) {
                salida.push(format!("{ruta}: {x} != {y}"));
            }
        }
        _ if esperado == obtenido => {}
        _ => salida.push(format!("{ruta}: {esperado} != {obtenido}")),
    }
}

#[track_caller]
fn da_la_salida_de_python(entrada: &str, esperada: &str) {
    let entrada: Value = serde_json::from_str(entrada).expect("la entrada es JSON");
    let esperada: Value = serde_json::from_str(esperada).expect("la salida es JSON");
    let mut salida = Vec::new();
    diferencias(&esperada, &correr(&entrada), "", &mut salida);
    assert!(salida.is_empty(), "{}", salida.join("\n"));
}

#[test]
fn los_dos_ejemplos_dan_la_salida_completa_del_motor_en_python() {
    da_la_salida_de_python(
        include_str!("../../ejemplos/muro-especial.json"),
        include_str!("muro_comun/salida_ejemplo.json"),
    );
    da_la_salida_de_python(
        include_str!("../../ejemplos/muro-especial-ala.json"),
        include_str!("muro_comun/salida_ejemplo_ala.json"),
    );
}

#[test]
fn el_muro_generico_cumple_con_el_cortante_amplificado_a_mano() {
    let r = correr(&base());
    assert_eq!(r["veredicto"], "CUMPLE");
    assert_eq!(r["resumen"]["cumple_todo"], true);
    // hwcs/lw = 30/6 = 5 >= 2: omega_v = 1.5. hn = 30 m = 98.4252 pies; raiz cubica 4.617095.
    // omega dinamico = 0.8 + 0.09 x 4.617095 = 1.215539. Ve = 1.5 x 1.215539 x 1500 = 2734.96 kN.
    let c = &r["cortante"];
    assert_eq!(c["omega_v"], 1.5);
    cerca(&c["hn_pies"], 98.4252, 5e-5);
    cerca(&c["omega_dinamico"], 1.215_539, 5e-7);
    cerca(&c["Ve_kN"], 2734.96, 5e-3);
    // Con hn en metros saldria 0.8 + 0.09 x 30^(1/3) = 1.079651: 11 % menos.
    assert!(numero(&c["omega_dinamico"]) > 1.2);
}

#[test]
fn la_resistencia_al_cortante_del_muro_generico_sale_a_mano() {
    // Acv = 6000 x 300 = 1.8e6 mm2; raiz(28) = 5.291503; hw/lw = 5: alfa_c = 0.17.
    // Vn = (0.17 x 5.291503 + 0.00344 x 420) x 1.8e6 N = 4219.84 kN. Tope 6286.31 kN, no gobierna.
    // phi = 0.75: phi Vn = 3164.88 kN >= 2734.96. Razon 0.864157.
    let r = correr(&base());
    let c = fila(&r, RESISTENCIA);
    cerca(&c["demanda"], 2734.96, 5e-3);
    cerca(&c["capacidad"], 3164.88, 5e-3);
    cerca(&c["ratio"], 0.864_157, 5e-6);
    assert_eq!(c["estado"], "CUMPLE");
    cerca(&r["cortante"]["Vn_kN"], 4219.84, 5e-3);
    let clausula = c["clausula"].as_str().expect("hay clausula");
    assert!(clausula.contains("18.10.4.1") && clausula.contains("21.2.4.1"));
}

#[test]
fn el_borde_del_muro_generico_pide_elemento_especial_y_lo_revisa() {
    let r = correr(&base());
    // 1.5 x 0.30/30 = 0.015; lw/(600 c) = 6/(600 x 1.2) = 0.008333: hace falta (Ec. 18.10.6.2a).
    let b = &r["borde"];
    assert_eq!(b["requiere_elemento_especial"], true);
    cerca(&b["demanda"], 0.015, 1e-9);
    cerca(&b["limite"], 0.008_333, 5e-7);
    // (ii) raiz(1.2 x 6/40) = 0.424264 m > b = 0.30: no alcanza.
    // (iii) (4 - 20 x 4/50 - 2734.96/6286.31)/100 = 0.019649 >= 0.015: cumple.
    let c = fila(&r, "Borde: ancho o capacidad de deriva");
    assert_eq!(c["estado"], "CUMPLE");
    assert_eq!(c["via"], "(iii)");
    cerca(&c["detalle"]["b_minimo_ii_m"], 0.424_264, 5e-7);
    cerca(&c["capacidad"], 0.019_649, 5e-7);
    cerca(&c["demanda"], 0.015, 1e-9);
    // Longitud: mayor de c - 0.1 lw = 0.60 y c/2 = 0.60. Ancho: hu/16 = 0.16875 m.
    cerca(
        &fila(&r, "Borde: longitud del elemento")["demanda"],
        0.60,
        1e-9,
    );
    cerca(
        &fila(&r, "Borde: ancho por altura libre")["demanda"],
        0.16875,
        1e-9,
    );
    // c/lw = 0.20 < 3/8: el minimo de 300 mm no aplica.
    assert!(filas(&r, "Borde: ancho minimo de 300 mm").is_empty());
    // Altura confinada: mayor de lw = 6 y Mu/(4 Vu) = 5 -> 6 m.
    cerca(&fila(&r, "Borde: altura confinada")["demanda"], 6.0, 1e-9);
}

#[test]
fn el_refuerzo_transversal_del_elemento_sale_a_mano() {
    let r = correr(&base());
    // Separacion: menor de 300/3 = 100, 6 x 19.05 = 114.3, so = 150 y 150 -> 100 mm.
    let s = fila(&r, "Borde: separacion del refuerzo transversal");
    cerca(&s["capacidad"], 0.100, 1e-9);
    assert_eq!(s["estado"], "CUMPLE");
    // hx: menor de 350 y 2 x 300/3 = 200 mm.
    let hx = fila(&r, "Borde: separacion entre barras soportadas");
    cerca(&hx["capacidad"], 0.200, 1e-9);
    // Ag = 195000; Ach = 134200; 0.3 x 0.453055 x 28/420 = 0.009061.
    // Ramas que cruzan bc1: 0.009061 x 100 x 610 = 552.73 mm2; bc2: 199.34 mm2.
    let ramas = filas(&r, "Borde: confinamiento");
    assert_eq!(ramas.len(), 2);
    cerca(&ramas[0]["demanda"], 552.727, 5e-4);
    cerca(&ramas[1]["demanda"], 199.344, 5e-4);
    assert!(ramas.iter().all(|f| f["estado"] == "CUMPLE"));
}

#[test]
fn el_refuerzo_distribuido_del_muro_generico_sale_a_mano() {
    let r = correr(&base());
    // 0.17 raiz(f'c) Acv = 1619.2 kN < Ve y hw/lw = 5 >= 2: dos capas, escritas como entero.
    let capas = fila(&r, "Capas de refuerzo");
    assert_eq!(capas["demanda"], json!(2));
    assert!(capas["demanda"].is_u64() && capas["capacidad"].is_u64());
    // Extremos: 0.5 x 5.291503/420 = 0.006299.
    let extremos = fila(&r, "Refuerzo longitudinal en los extremos");
    cerca(&extremos["demanda"], 0.006_299, 5e-7);
    assert_eq!(
        fila(&r, "Cuantia transversal distribuida")["demanda"],
        0.0025
    );
    // Separacion: menor de 450 mm y 3 x 300 = 900 mm.
    let separacion = fila(&r, "Separacion del refuerzo transversal");
    cerca(&separacion["capacidad"], 0.45, 1e-9);
    // hw/lw = 5 > 2: rho_l >= rho_t no aplica.
    assert!(filas(&r, "Cuantia longitudinal no menor").is_empty());
}

#[test]
fn sin_acero_declarado_la_flexocompresion_es_un_dato_externo() {
    let r = correr(&base());
    let c = fila(&r, "Flexocompresion");
    assert_eq!(
        (&c["estado"], &c["ratio"]),
        (&json!("CUMPLE"), &json!(0.82))
    );
    assert!(c["fuente"].as_str().is_some_and(|f| f.contains("programa")));
    assert!(c["nota"]
        .as_str()
        .is_some_and(|n| n.contains("no calculado")));
    assert_eq!(r["seccion"]["calculada"], false);
    // Sin la relacion demanda/capacidad no hay CUMPLE.
    let sin_flexion = con(&base(), json!({"/flexocompresion": QUITAR}));
    assert_eq!(veredicto(&sin_flexion), "INCOMPLETO");
}

#[test]
fn el_muro_bajo_no_se_amplifica_ni_pide_elemento_especial() {
    let r = correr(&bajo());
    assert_eq!(r["veredicto"], "CUMPLE");
    // hwcs/lw = 0.75 <= 1: omega_v = 1 y omega dinamico = 1. Ve = 1200 kN.
    let c = &r["cortante"];
    assert_eq!(
        (&c["omega_v"], &c["omega_dinamico"]),
        (&json!(1.0), &json!(1.0))
    );
    cerca(&c["Ve_kN"], 1200.0, 1e-6);
    // alfa_c = 0.25; Vn = (0.25 x 5.291503 + 0.0030 x 420) x 2.0e6 N = 5165.75 kN; x 0.75 = 3874.31.
    let resistencia = fila(&r, RESISTENCIA);
    cerca(&resistencia["capacidad"], 3874.31, 5e-3);
    assert_eq!(resistencia["estado"], "CUMPLE");
    // sigma = 1500e3/(8000 x 250) + 6 x 4000e6/(250 x 8000^2) = 2.25 MPa < 0.2 x 28 = 5.6.
    let b = &r["borde"];
    assert_eq!(b["requiere_elemento_especial"], false);
    cerca(&b["demanda"], 2.25, 1e-9);
    cerca(&b["limite"], 5.6, 1e-9);
    // Ve = 1200 >= 0.083 x 5.291503 x 2.0e6 = 878.39 kN: hacen falta ganchos.
    let ganchos = fila(&r, "Borde sin elemento especial: ganchos");
    assert_eq!(ganchos["estado"], "CUMPLE");
    // rho_borde = 0.004 <= 2.8/420 = 0.006667: no hacen falta estribos.
    let estribos = fila(&r, "Borde sin elemento especial: estribos");
    assert_eq!(estribos["estado"], "CUMPLE");
    cerca(&estribos["detalle"]["rho_limite"], 0.006_667, 5e-7);
    assert_eq!(
        fila(&r, "Cuantia longitudinal no menor")["estado"],
        "CUMPLE"
    );
}

#[test]
fn lo_que_no_concuerda_o_cae_fuera_del_alcance_no_cumple() {
    // Un machon (hw/lw >= 2 y lw/bw <= 6) queda fuera.
    let machon = con(&base(), json!({"/muro/lw": 1.5}));
    assert_eq!(veredicto(&machon), "INCOMPLETO");
    // hn menor que hwcs bajaria la amplificacion dinamica.
    assert_eq!(
        veredicto(&con(&base(), json!({"/muro/hn": 3.0}))),
        "INCOMPLETO"
    );
    // Mas cortante sismico: la resistencia no alcanza.
    let fuerte = con(&base(), json!({"/cortante/VuEh": 2000.0}));
    assert_eq!(veredicto(&fuerte), "NO CUMPLE");
    // Fuerzas tomadas en la planta baja y no en el arranque del muro.
    let arriba = con(&base(), json!({"/seccion_critica/cota": 0.0}));
    assert_eq!(veredicto(&arriba), "INCOMPLETO");
    assert_eq!(estado(&arriba, "Cota de la seccion critica"), "INCOMPLETO");
}

#[test]
fn en_el_muro_en_l_el_eje_neutro_depende_del_extremo_que_se_comprime() {
    // Con Pu = 7000 kN, 0.241 m con el ala comprimida y 1.504 m con el ala traccionada; solo
    // ese extremo pide elemento especial.
    let r = correr(&ele());
    assert_eq!(r["veredicto"], "CUMPLE");
    let extremos = r["borde"]["extremos"].as_array().expect("dos extremos");
    cerca(&extremos[0]["c_m"], 0.24146, 1e-5);
    cerca(&extremos[1]["c_m"], 1.504_294, 1e-5);
    assert_eq!(extremos[0]["requiere_elemento_especial"], false);
    assert_eq!(extremos[1]["requiere_elemento_especial"], true);
    assert_eq!(r["avisos"].as_array().map(Vec::len), Some(4));
    assert!(avisos(&r, "contraste").is_empty());
}

#[test]
fn un_nivel_por_encima_se_revisa_con_sus_fuerzas() {
    // Cota 10.5 m, 12 m sobre el arranque: fuera de la altura confinada de 6 m.
    let r = correr(&nivel());
    assert_eq!(r["borde"]["unidad"], "m");
    assert_eq!(r["borde"]["requiere_elemento_especial"], false);
    assert_eq!(r["borde"]["demanda"], 12.0);
    assert_eq!(r["borde"]["limite"], 6.0);
    let de_nivel = r["avisos"].as_array().expect("avisos").iter();
    let texto = "Se revisa la seccion de la cota 10.5 m, 12 m sobre el arranque";
    assert!(de_nivel
        .filter_map(Value::as_str)
        .any(|a| a.starts_with(texto)));
    // Un nivel que no queda por encima del arranque es entrada malformada.
    let abajo = con(&nivel(), json!({"/nivel/cota": -1.5}));
    assert_eq!(
        correr(&abajo)["chequeos"][0]["motivo"],
        "Entrada malformada: nivel.cota = -1.5 m no esta por encima del arranque del muro (-1.5 \
         m): la seccion critica se revisa sin nivel"
    );
}
