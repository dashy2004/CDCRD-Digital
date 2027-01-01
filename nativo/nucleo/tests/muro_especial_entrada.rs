//! Muro especial: alcance y validación de la entrada. Ningún dato ausente o imposible termina
//! en CUMPLE.

mod muro_comun;

use muro_comun::{bajo, base, con, correr, ele, fila, veredicto, QUITAR};
use serde_json::{json, Value};

/// Si el resultado es un único renglón «Entrada» INCOMPLETO con el motivo de malformada.
fn malformada(entrada: &Value) -> bool {
    let r = correr(entrada);
    let chequeos = r["chequeos"].as_array().expect("hay chequeos");
    let motivo = chequeos[0]["motivo"].as_str().unwrap_or_default();
    r["veredicto"] == "INCOMPLETO"
        && chequeos.len() == 1
        && chequeos[0]["chequeo"] == "Entrada"
        && motivo.starts_with("Entrada malformada: ")
}

fn motivo_de_entrada(entrada: &Value) -> String {
    let r = correr(entrada);
    assert_eq!(r["chequeos"][0]["chequeo"], "Entrada", "{entrada}");
    r["chequeos"][0]["motivo"]
        .as_str()
        .expect("hay motivo")
        .to_owned()
}

/// `base` con un solo dato cambiado.
fn con_dato(ruta: &str, valor: Value) -> Value {
    con(&base(), json!({ruta: valor}))
}

#[track_caller]
fn fuera(entrada: &Value, texto: &str) {
    let r = correr(entrada);
    assert_eq!(r["veredicto"], "INCOMPLETO");
    let chequeos = r["chequeos"].as_array().expect("hay chequeos");
    assert_eq!(chequeos.len(), 1);
    assert_eq!(chequeos[0]["chequeo"], "Alcance");
    let motivo = chequeos[0]["motivo"].as_str().expect("hay motivo");
    assert!(motivo.contains(texto), "{motivo}");
    assert_eq!(r["resumen"]["cumple_todo"], false);
}

#[test]
fn el_machon_queda_fuera_a_los_dos_lados_de_sus_limites() {
    // Tabla R18.10.1: hw/lw >= 2 y lw/bw <= 6. Muro de 0.30 m: lw = 1.80 m da lw/bw = 6.
    fuera(&con_dato("/muro/lw", json!(1.80)), "18.10.8");
    let r = correr(&con_dato("/muro/lw", json!(1.81)));
    assert_ne!(r["chequeos"][0]["chequeo"], "Alcance");
    // lw/bw = 5 y altura libre del segmento 2.99 m: hw/lw < 2, es muro. Con 3.00 m, machon.
    let segmento = con(
        &base(),
        json!({"/muro/lw": 1.5, "/muro/hw": 2.99, "/muro/hw_muro": 30.0, "/muro/lw_muro": 6.0}),
    );
    assert_ne!(correr(&segmento)["chequeos"][0]["chequeo"], "Alcance");
    fuera(&con(&segmento, json!({"/muro/hw": 3.0})), "machon");
}

#[test]
fn acoples_alas_sin_declarar_y_prefabricados_quedan_fuera() {
    fuera(
        &con_dato("/alcance/vigas_de_acople", json!(true)),
        "18.10.7",
    );
    fuera(
        &con_dato("/alcance/seccion_rectangular", json!(false)),
        "alas",
    );
    fuera(
        &con_dato("/alcance/vaciado_en_sitio", json!(false)),
        "18.11",
    );
    for clave in ["vaciado_en_sitio", "seccion_rectangular", "vigas_de_acople"] {
        let sin_declarar = con_dato(&format!("/alcance/{clave}"), Value::Null);
        fuera(&sin_declarar, &format!("declare alcance.{clave}"));
    }
    fuera(&con_dato("/alcance", json!(QUITAR)), "declare alcance");
}

#[test]
fn no_finitos_textos_logicos_y_listas_no_son_numeros() {
    let rutas = [
        "/muro/lw",
        "/materiales/fc",
        "/refuerzo/rho_t",
        "/cortante/VuEh",
        "/borde/c",
        "/borde/elemento/s",
        "/seccion_critica/Pu",
        "/flexocompresion/dc",
    ];
    // JSON no escribe NaN ni infinito: llegan como texto, o como un numero que desborda.
    let malos = [
        json!("6.0"),
        json!("nan"),
        json!("inf"),
        json!(true),
        json!([6.0]),
        json!({"valor": 6.0}),
        json!(1e308),
    ];
    for ruta in rutas {
        for malo in &malos {
            assert!(malformada(&con_dato(ruta, malo.clone())), "{ruta}: {malo}");
        }
    }
    let motivo = motivo_de_entrada(&con_dato("/muro/lw", json!("6.0")));
    assert_eq!(motivo, "Entrada malformada: lw no es un numero finito");
}

#[test]
fn negativos_y_ceros_donde_no_caben_son_entrada_malformada() {
    let positivos = [
        "/muro/lw",
        "/muro/bw",
        "/muro/hw",
        "/muro/hn",
        "/materiales/fc",
        "/materiales/fy",
        "/refuerzo/s_l",
        "/borde/c",
        "/borde/elemento/l_be",
        "/seccion_critica/Vu",
    ];
    for ruta in positivos {
        for malo in [json!(0), json!(-1.0)] {
            assert!(malformada(&con_dato(ruta, malo.clone())), "{ruta}: {malo}");
        }
    }
    let no_negativos = [
        "/refuerzo/rho_l",
        "/cortante/VuEh",
        "/borde/delta_u",
        "/seccion_critica/Mu",
        "/borde/elemento/Ash1_mm2",
        "/flexocompresion/dc",
    ];
    for ruta in no_negativos {
        assert!(malformada(&con_dato(ruta, json!(-0.001))), "{ruta}");
    }
    let motivo = motivo_de_entrada(&con_dato("/muro/lw", json!(0)));
    assert_eq!(motivo, "Entrada malformada: lw debe ser mayor que cero");
    let motivo = motivo_de_entrada(&con_dato("/cortante/VuEh", json!(-0.001)));
    assert_eq!(motivo, "Entrada malformada: VuEh no puede ser negativo");
}

#[test]
fn un_dato_en_otra_unidad_se_rechaza_diciendolo() {
    let casos = [
        ("/muro/lw", 6000.0),         // mm
        ("/muro/bw", 30.0),           // cm
        ("/materiales/fc", 280.0),    // kg/cm2
        ("/materiales/fy", 4200.0),   // kg/cm2
        ("/refuerzo/rho_t", 0.25),    // porcentaje
        ("/refuerzo/s_t", 250.0),     // mm
        ("/refuerzo/db", 12.7),       // mm
        ("/borde/elemento/s", 100.0), // mm
        ("/borde/c", 1200.0),         // mm
        ("/cortante/VuEh", 1.5e9),    // N
        ("/materiales/lambda", 1.2),
    ];
    for (ruta, valor) in casos {
        let entrada = con_dato(ruta, json!(valor));
        assert!(malformada(&entrada), "{ruta}");
        assert!(motivo_de_entrada(&entrada).contains("unidades"), "{ruta}");
    }
    assert_eq!(
        motivo_de_entrada(&con_dato("/muro/lw", json!(6000.0))),
        "Entrada malformada: lw = 6000 esta fuera de 0.3 a 100: revise las unidades (kN, m, MPa, \
         mm2; cuantias como razon, no en porcentaje)"
    );
}

#[test]
fn una_clave_desconocida_se_rechaza_con_su_nombre() {
    let rutas = [
        "/muro/Lw",
        "/refuerzo/rho",
        "/cortante/Vueh",
        "/borde/elemento/lbe",
        "/extra",
    ];
    for ruta in rutas {
        let entrada = con_dato(ruta, json!(1.0));
        assert!(malformada(&entrada), "{ruta}");
        assert!(
            motivo_de_entrada(&entrada).contains("clave desconocida"),
            "{ruta}"
        );
    }
    let dos = con(&base(), json!({"/muro/zeta": 1, "/muro/Lw": 2}));
    assert_eq!(
        motivo_de_entrada(&dos),
        "Entrada malformada: clave desconocida en muro: Lw, zeta"
    );
    assert_eq!(
        motivo_de_entrada(&con_dato("/extra", json!(1))),
        "Entrada malformada: clave desconocida en la entrada: extra"
    );
}

#[test]
fn sin_los_datos_basicos_la_entrada_es_malformada() {
    let basicos = [
        "/muro/lw",
        "/muro/bw",
        "/muro/hw",
        "/materiales/fc",
        "/materiales/fy",
        "/materiales/fyt",
    ];
    for ruta in basicos {
        assert!(malformada(&con_dato(ruta, Value::Null)), "{ruta}");
        assert!(malformada(&con_dato(ruta, json!(QUITAR))), "{ruta}");
    }
    for clave in ["/muro", "/materiales"] {
        assert!(malformada(&con_dato(clave, json!(QUITAR))), "{clave}");
    }
    for malo in [json!(null), json!([]), json!("muro"), json!(3), json!(true)] {
        assert!(malformada(&malo), "{malo}");
        assert_eq!(correr(&malo)["id"], "muro");
    }
    assert!(malformada(&con_dato("/muro", json!([1, 2]))));
    assert_eq!(
        motivo_de_entrada(&con_dato("/muro", json!(QUITAR))),
        "Entrada malformada: falta muro o no es un objeto JSON"
    );
}

#[test]
fn los_datos_que_se_contradicen_son_entrada_malformada() {
    let casos = [
        json!({"/muro/hw_muro": 30.0}),                       // falta lw_muro
        json!({"/muro/hw_muro": 20.0, "/muro/lw_muro": 6.0}), // menor que el segmento
        json!({"/muro/bw": 0.5, "/muro/lw": 0.4}),
        json!({"/seccion_critica/Pu_min": 7000.0}), // mayor que Pu
        json!({"/cortante/omega_v": 1.6, "/cortante/omega_0": 2.5}),
        json!({"/refuerzo/capas": 2.5}),
        json!({"/refuerzo/capas": true}),
        json!({"/refuerzo/capas": 5}),
        json!({"/cortante/analisis": "estatico"}),
        json!({"/borde/metodo": "otro"}),
        json!({"/alcance/vaciado_en_sitio": "si"}),
        json!({"/cortante/fuente_Mn": 5}),
        json!({"/cortante/conjunto": {"Ve_total": 100.0, "otros": []}}),
        json!({"/cortante/conjunto": {"Ve_total": 100.0, "otros": [3]}}),
        json!({"/cortante/conjunto": {"Ve_total": 100.0, "otros": [{"lw": 6.0}]}}),
        json!({"/muro/hn": 3.0}), // menor que hwcs
    ];
    for cambios in casos {
        assert!(malformada(&con(&base(), cambios.clone())), "{cambios}");
    }
}

#[test]
fn el_id_de_una_combinacion_no_puede_ser_una_lista_ni_un_objeto() {
    for malo in [json!(["a"]), json!({"a": 1})] {
        let entrada = con(&ele(), json!({"/seccion_critica/combinaciones/0/id": malo}));
        assert_eq!(
            motivo_de_entrada(&entrada),
            "Entrada malformada: combinaciones.id debe ser un texto o un numero"
        );
        assert!(malformada(&entrada));
    }
    for bueno in [json!("C1"), json!(7), json!(2.5), json!(true), json!(null)] {
        let entrada = con(
            &ele(),
            json!({"/seccion_critica/combinaciones/0/id": bueno}),
        );
        assert_ne!(correr(&entrada)["chequeos"][0]["chequeo"], "Entrada");
    }
}

#[test]
fn las_capas_conservan_el_tipo_con_que_se_escribieron() {
    // Python conserva el entero: 2 sale 2 y 2.0 sale 2.0.
    let r = correr(&con_dato("/refuerzo/capas", json!(2.0)));
    let capas = fila(&r, "Capas de refuerzo");
    assert!(capas["demanda"].is_u64() && capas["capacidad"].is_f64());
    assert_eq!(capas["capacidad"], 2.0);
    assert_eq!(r["veredicto"], "CUMPLE");
}

#[test]
fn ningun_bloque_ni_dato_ausente_da_cumple() {
    for clave in [
        "refuerzo",
        "cortante",
        "seccion_critica",
        "borde",
        "flexocompresion",
    ] {
        for entrada in [base(), bajo()] {
            let sin = con(&entrada, json!({format!("/{clave}"): QUITAR}));
            assert_eq!(veredicto(&sin), "INCOMPLETO", "{clave}");
        }
    }
    // Se quita cada dato del ejemplo, uno por uno. Solo la etiqueta y las cuantias, que se
    // calculan con la barra, la separacion, las capas y el espesor, pueden seguir en CUMPLE.
    let muro = base();
    for (seccion, datos) in muro.as_object().expect("objeto") {
        let Some(datos) = datos.as_object() else {
            continue;
        };
        for clave in datos
            .keys()
            .filter(|c| !["rho_l", "rho_t"].contains(&c.as_str()))
        {
            let sin = con_dato(&format!("/{seccion}/{clave}"), Value::Null);
            assert_ne!(veredicto(&sin), "CUMPLE", "{seccion}.{clave}");
        }
    }
    for clave in muro["borde"]["elemento"]
        .as_object()
        .expect("objeto")
        .keys()
    {
        let sin = con_dato(&format!("/borde/elemento/{clave}"), Value::Null);
        assert_ne!(veredicto(&sin), "CUMPLE", "{clave}");
    }
}

#[test]
fn el_dato_externo_de_flexocompresion_pide_fuente_y_no_pasar_de_uno() {
    let r = correr(&con_dato("/flexocompresion/dc", json!(1.0)));
    assert_eq!(fila(&r, "Flexocompresion")["estado"], "CUMPLE");
    assert_eq!(
        veredicto(&con_dato("/flexocompresion/dc", json!(1.001))),
        "NO CUMPLE"
    );
    for fuente in [json!(null), json!(""), json!("   ")] {
        let r = correr(&con_dato("/flexocompresion/fuente", fuente));
        assert_eq!(fila(&r, "Flexocompresion")["estado"], "INCOMPLETO");
    }
}

#[test]
fn la_salida_cumple_su_contrato() {
    let r = correr(&base());
    let claves: Vec<&str> = r
        .as_object()
        .expect("objeto")
        .keys()
        .map(String::as_str)
        .collect();
    assert_eq!(
        claves,
        [
            "id",
            "geometria",
            "cortante",
            "refuerzo",
            "seccion",
            "borde",
            "chequeos",
            "avisos",
            "no_comprueba",
            "veredicto",
            "resumen"
        ]
    );
    let chequeos = r["chequeos"].as_array().expect("hay chequeos");
    for c in chequeos {
        for clave in [
            "chequeo",
            "demanda",
            "capacidad",
            "unidad",
            "ratio",
            "estado",
            "clausula",
        ] {
            assert!(c.get(clave).is_some(), "{c}: falta {clave}");
        }
        let estado = c["estado"].as_str().expect("hay estado");
        assert!(["CUMPLE", "NO CUMPLE", "INCOMPLETO"].contains(&estado));
        assert!(c["clausula"].as_str().is_some_and(|t| t.contains("p. ")));
    }
    let mayor = chequeos
        .iter()
        .filter_map(|c| c["ratio"].as_f64())
        .fold(f64::MIN, f64::max);
    assert_eq!(r["resumen"]["ratio_maximo"], mayor);
    assert_eq!(r["no_comprueba"].as_array().map(Vec::len), Some(9));
    // El estado no sale del valor redondeado: rho_l = 0.00249999 se imprime 0.0025 y no cumple.
    let r = correr(&con_dato("/refuerzo/rho_l", json!(0.002_499_99)));
    let c = fila(&r, "Cuantia longitudinal distribuida");
    assert_eq!(
        (&c["capacidad"], &c["estado"]),
        (&json!(0.0025), &json!("NO CUMPLE"))
    );
}
