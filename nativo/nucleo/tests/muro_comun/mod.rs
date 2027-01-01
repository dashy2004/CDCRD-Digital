//! Muros genéricos que comparten las pruebas del muro especial, los mismos de
//! `calculo/verificaciones/tests/base_muro.py`. No son de ningún proyecto.
#![allow(dead_code)]

use cdcrd_nucleo::verificaciones::verificar;
use serde_json::{json, Value};

pub const NOMBRE: &str = "muro-especial";
/// Valor que, puesto en `con`, borra la clave en vez de asignarla.
pub const QUITAR: &str = "(quitar)";
pub const RESISTENCIA: &str = "Resistencia al cortante del segmento";
pub const FLEXOCOMPRESION: &str = "Flexocompresion";

pub fn correr(entrada: &Value) -> Value {
    verificar(NOMBRE, entrada).expect("la verificacion existe")
}

/// Copia de `base` con cada ruta (puntero JSON) de `cambios` puesta en su valor. Crea los
/// objetos que falten en la ruta.
pub fn con(base: &Value, cambios: Value) -> Value {
    let mut copia = base.clone();
    for (ruta, valor) in cambios.as_object().expect("cambios es un objeto") {
        let partes: Vec<&str> = ruta.trim_start_matches('/').split('/').collect();
        let (clave, padres) = partes.split_last().expect("ruta con /");
        let mut lugar = &mut copia;
        for padre in padres {
            lugar = match lugar {
                Value::Array(lista) => &mut lista[padre.parse::<usize>().expect("indice")],
                otro => {
                    if otro.get(*padre).is_none_or(Value::is_null) {
                        otro[*padre] = json!({});
                    }
                    &mut otro[*padre]
                }
            };
        }
        match lugar {
            Value::Object(objeto) if valor == QUITAR => drop(objeto.remove(*clave)),
            Value::Object(objeto) => drop(objeto.insert((*clave).to_owned(), valor.clone())),
            Value::Array(lista) => lista[clave.parse::<usize>().expect("indice")] = valor.clone(),
            _ => panic!("la ruta {ruta} no lleva a un contenedor"),
        }
    }
    copia
}

/// El chequeo cuyo nombre empieza por `nombre`.
pub fn fila<'a>(resultado: &'a Value, nombre: &str) -> &'a Value {
    filas(resultado, nombre)
        .into_iter()
        .next()
        .unwrap_or_else(|| panic!("no hay chequeo «{nombre}» en {resultado:#}"))
}

pub fn filas<'a>(resultado: &'a Value, nombre: &str) -> Vec<&'a Value> {
    let empieza = |c: &&Value| c["chequeo"].as_str().is_some_and(|n| n.starts_with(nombre));
    let chequeos = resultado["chequeos"].as_array().expect("hay chequeos");
    chequeos.iter().filter(empieza).collect()
}

/// Estado del chequeo `nombre` al verificar `entrada`.
pub fn estado(entrada: &Value, nombre: &str) -> String {
    let resultado = correr(entrada);
    fila(&resultado, nombre)["estado"]
        .as_str()
        .expect("hay estado")
        .to_owned()
}

pub fn veredicto(entrada: &Value) -> String {
    correr(entrada)["veredicto"]
        .as_str()
        .expect("hay veredicto")
        .to_owned()
}

pub fn numero(valor: &Value) -> f64 {
    valor
        .as_f64()
        .unwrap_or_else(|| panic!("no es un numero: {valor}"))
}

/// Comprueba que `valor` es un número a menos de `tolerancia` de `esperado`.
#[track_caller]
pub fn cerca(valor: &Value, esperado: f64, tolerancia: f64) {
    let obtenido = numero(valor);
    assert!(
        (obtenido - esperado).abs() <= tolerancia,
        "{obtenido} no es {esperado} ± {tolerancia}"
    );
}

/// Avisos del resultado que contienen `texto`.
pub fn avisos<'a>(resultado: &'a Value, texto: &str) -> Vec<&'a str> {
    let lista = resultado["avisos"].as_array().expect("hay avisos");
    let con_texto = lista.iter().filter_map(Value::as_str);
    con_texto.filter(|a| a.contains(texto)).collect()
}

/// Muro rectangular de 6.00 x 0.30 m y 30 m de altura (10 niveles de 3 m), f'c 28 y fy 420
/// MPa. Refuerzo distribuido: dos capas de barra de 12.7 mm (129 mm2) a 250 mm en cada
/// dirección, rho = 2 x 129 / (300 x 250) = 0.00344.
pub fn base() -> Value {
    json!({
        "id": "MURO GENERICO",
        "alcance": {"vaciado_en_sitio": true, "seccion_rectangular": true,
                    "vigas_de_acople": false, "continuo_base_a_tope": true,
                    "seccion_critica_unica": true},
        "muro": {"lw": 6.0, "bw": 0.30, "hw": 30.0, "hwcs": 30.0, "hn": 30.0, "hu": 2.7,
                 "cota_arranque": -1.5},
        "materiales": {"fc": 28.0, "fy": 420.0, "fyt": 420.0},
        "refuerzo": {"rho_l": 0.00344, "rho_t": 0.00344, "s_l": 0.25, "s_t": 0.25, "capas": 2,
                     "db": 0.0127, "rho_extremo": 0.012},
        "cortante": {"analisis": "lineal", "VuEh": 1500.0, "Vu_no_sismico": 0.0,
                     "Vn_menor_que_cortante_de_Mn": false,
                     "fuente_Mn": "diagrama de interaccion del ejemplo"},
        "seccion_critica": {"cota": -1.5, "Mu": 30000.0, "Vu": 1500.0, "Pu": 6000.0,
                            "Pu_min": 2500.0},
        "borde": {"metodo": "desplazamiento", "delta_u": 0.30, "c": 1.20,
                  "fuente_c": "dato del ejemplo",
                  "elemento": {"l_be": 0.65, "b": 0.30, "bc1": 0.61, "bc2": 0.22, "s": 0.10,
                               "hx": 0.20, "db_long": 0.01905, "Ash1_mm2": 645.0,
                               "Ash2_mm2": 258.0, "extension_vertical": 6.0}},
        "flexocompresion": {"dc": 0.82,
                            "fuente": "tabla de diseno de muros del programa de analisis"},
    })
}

/// Muro bajo y largo sin elemento especial de borde: 8.00 x 0.25 m y 6 m de altura.
pub fn bajo() -> Value {
    con(
        &base(),
        json!({
            "/muro/lw": 8.0, "/muro/bw": 0.25, "/muro/hw": 6.0, "/muro/hwcs": 6.0, "/muro/hn": 6.0,
            "/refuerzo/rho_l": 0.0030, "/refuerzo/rho_t": 0.0030, "/refuerzo/rho_extremo": null,
            "/cortante/VuEh": 1200.0, "/seccion_critica/Mu": 4000.0, "/seccion_critica/Vu": 1200.0,
            "/seccion_critica/Pu": 1500.0, "/seccion_critica/Pu_min": 800.0,
            "/borde": {"metodo": "esfuerzo", "c": 0.80, "fuente_c": "dato del ejemplo",
                       "sin_elemento": {"ganchos_o_estribos_U": true, "rho_borde": 0.004}},
        }),
    )
}

/// El muro `base` revisado 12 m por encima del arranque (cota 10.5 m), ya fuera de la altura
/// confinada: max(lw, Mu/(4 Vu)) = max(6, 30000/6000) = 6 m.
pub fn nivel() -> Value {
    con(
        &base(),
        json!({
            "/cortante/VuEh": 1100.0,
            "/nivel": {"cota": 10.5, "Mu": 15000.0, "Vu": 1100.0, "Pu": 4000.0, "Pu_min": 1800.0,
                       "elemento_especial_en_seccion_critica": true,
                       "fuente": "revision de la seccion critica"},
            "/borde": {"metodo": "desplazamiento", "delta_u": 0.30, "c": 1.20,
                       "fuente_c": "dato del ejemplo",
                       "sin_elemento": {"ganchos_o_estribos_U": true, "rho_borde": 0.010,
                                        "s_borde": 0.15, "db_long": 0.01905, "hx": 0.30,
                                        "longitud_estribada": 0.65}},
        }),
    )
}

/// Muro rectangular de 4.00 x 0.25 m y 12 m de altura con 2000 mm2 a 0.20 m de cada extremo,
/// resuelto a mano: con Pn = 2361.15 kN, c = 0.500 m y Mn = 7242.46 kN m. Se declara rho_l = 0
/// para que la cuenta salga a mano; por eso su fila de cuantía no cumple.
pub fn a_mano() -> Value {
    json!({
        "id": "RECTANGULAR A MANO",
        "alcance": {"vaciado_en_sitio": true, "seccion_rectangular": true,
                    "vigas_de_acople": false, "continuo_base_a_tope": true,
                    "seccion_critica_unica": true},
        "muro": {"lw": 4.0, "bw": 0.25, "hw": 12.0, "hwcs": 12.0, "hn": 12.0, "hu": 2.7,
                 "cota_arranque": 0.0},
        "materiales": {"fc": 28.0, "fy": 420.0, "fyt": 420.0},
        "refuerzo": {"rho_l": 0.0, "rho_t": 0.0030, "s_l": 0.25, "s_t": 0.25, "capas": 2,
                     "db": 0.0127},
        "seccion": {"concentrado": [{"x": 0.2, "As_mm2": 2000.0}, {"x": 3.8, "As_mm2": 2000.0}]},
        "cortante": {"analisis": "lineal", "VuEh": 400.0, "Vu_no_sismico": 0.0},
        "seccion_critica": {"cota": 0.0, "Mu": 5000.0, "Vu": 400.0, "Pu": 2125.035,
                            "Pu_min": 2125.035},
        "borde": {"metodo": "desplazamiento", "delta_u": 0.05},
    })
}

/// Muro en L: alma de 6.00 x 0.30 m con un ala de 2.50 m de vuelo en el extremo 1. Es el
/// segundo ejemplo: todo calculado.
pub fn ele() -> Value {
    serde_json::from_str(include_str!("../../../ejemplos/muro-especial-ala.json"))
        .expect("el ejemplo es JSON")
}

/// Muro bajo en doble T por esfuerzo: el `bajo` con un ala de 0.25 m y 1.00 m de vuelo a cada
/// lado en los dos extremos, y las combinaciones con su parte sísmica: todo el momento y el
/// cortante son de sismo y el sismo no cambia el axial.
pub fn doble_t() -> Value {
    let ala = json!({"espesor": 0.25, "vuelo_a": 1.0, "vuelo_b": 1.0, "alma_vecina_a": 4.0,
                     "sin_alma_vecina_b": true, "rho_l": 0.0030});
    con(
        &bajo(),
        json!({
            "/refuerzo/rho_l": QUITAR, "/refuerzo/rho_t": QUITAR, "/refuerzo/rho_extremo": QUITAR,
            "/flexocompresion": QUITAR, "/cortante/Vn_menor_que_cortante_de_Mn": QUITAR,
            "/cortante/fuente_Mn": QUITAR, "/alcance/seccion_rectangular": false,
            "/seccion": {"ala_1": ala, "ala_2": ala, "concentrado": []},
            "/borde": {"metodo": "esfuerzo",
                       "sin_elemento": {"ganchos_o_estribos_U": true, "rho_borde": 0.0045}},
            "/seccion_critica/combinaciones": [
                {"id": "Pu + E", "Pu": 1500.0, "Mu": 4000.0, "Mu_Eh": 4000.0, "Pu_Eh": 0.0,
                 "Vu": 1200.0, "Vu_Eh": 1200.0},
                {"id": "Pu_min - E", "Pu": 800.0, "Mu": -4000.0, "Mu_Eh": -4000.0, "Pu_Eh": 0.0,
                 "Vu": -1200.0, "Vu_Eh": -1200.0}],
        }),
    )
}

/// El mismo muro con todos sus cortantes multiplicados por `factor`.
pub fn con_cortante(base: &Value, factor: f64) -> Value {
    let mut e = base.clone();
    let por = |v: &mut Value| *v = json!(numero(v) * factor);
    por(&mut e["cortante"]["VuEh"]);
    por(&mut e["seccion_critica"]["Vu"]);
    let combinaciones = e["seccion_critica"]["combinaciones"].as_array_mut();
    for combinacion in combinaciones.expect("hay combinaciones") {
        por(&mut combinacion["Vu"]);
        por(&mut combinacion["Vu_Eh"]);
    }
    e
}
