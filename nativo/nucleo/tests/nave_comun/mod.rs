//! Una nave inventada cuyos nombres engañan: «EX» y «EY» son el sismo estático, y el espectral
//! se llama «SX» y «SY». Lleva seis casos de viento y dieciocho de carga viva por paños.
#![allow(dead_code)]

use std::path::PathBuf;

use cdcrd_nucleo::datos::{armar, Datos};
use serde_json::{json, Value};

use crate::bloque_comun::{escribir_modelo, Carpeta};
use crate::etabs_comun::{modelo, tabla, Hojas};

pub const CASOS: &str = "Load Case Definitions - Summary";
pub const REACCIONES: &str = "Base Reactions";
const PATRONES: &str = "Load Pattern Definitions";
const SISMO_AUTO: &str = "Load Pattern Definitions - Auto Seismic - User Coefficient";
const MODAL: &str = "Modal Participating Mass Ratios";

/// Reacción en la base de cada caso de viento (ton): FX y FY.
const VIENTOS: [(f64, f64); 6] = [
    (12.0, 0.0),
    (-12.0, 0.0),
    (0.0, 15.0),
    (0.0, -15.0),
    (8.0, 8.0),
    (-8.0, -8.0),
];
/// Carga viva de cada paño (ton).
const VIVA_POR_PANO: f64 = 10.0;

pub fn vivas() -> Vec<String> {
    (1..=18).map(|i| format!("V{i:02}")).collect()
}

pub fn vientos() -> Vec<String> {
    (1..=VIENTOS.len()).map(|i| format!("W{i}")).collect()
}

fn filas(v: Value) -> Vec<Value> {
    v.as_array().unwrap().clone()
}

fn patrones() -> Vec<Value> {
    let mut t = filas(json!([
        [
            "Name",
            "Is Auto Load",
            "Type",
            "Self Weight Multiplier",
            "Auto Load"
        ],
        [],
        ["Dead", "No", "Dead", 1],
        ["CM", "No", "Super Dead", 0]
    ]));
    t.extend(vivas().iter().map(|n| json!([n, "No", "Live", 0])));
    t.extend(vientos().iter().map(|n| json!([n, "No", "Wind", 0])));
    t.extend(["EX", "EY"].map(|n| json!([n, "No", "Seismic", 0, "User Coefficient"])));
    t
}

fn casos() -> Vec<Value> {
    let estaticos = ["Dead", "CM"].map(str::to_owned).into_iter();
    let estaticos = estaticos.chain(vivas()).chain(vientos());
    let estaticos = estaticos.chain(["EX", "EY"].map(str::to_owned));
    let mut t = filas(json!([["Name", "Type"], [], ["MODAL", "Modal - Eigen"]]));
    t.extend(estaticos.map(|n| json!([n, "Linear Static"])));
    t.extend(["SX", "SY"].map(|n| json!([n, "Response Spectrum"])));
    t
}

fn reacciones() -> Vec<Value> {
    let mut t = filas(json!([
        ["Output Case", "Step Type", "FX", "FY", "FZ"],
        [null, null, "tonf", "tonf", "tonf"],
        ["Dead", null, 0, 0, 900],
        ["CM", null, 0, 0, 100]
    ]));
    t.extend(
        vivas()
            .iter()
            .map(|n| json!([n, null, 0, 0, VIVA_POR_PANO])),
    );
    let con_viento = vientos().into_iter().zip(VIENTOS);
    t.extend(con_viento.map(|(n, (fx, fy))| json!([n, null, fx, fy, 0])));
    t.extend(filas(json!([
        ["EX", null, -100, 0, 0],
        ["EY", null, 0, -100, 0],
        ["SX", "Max", 80, 6, 0],
        ["SY", "Max", 5, 70, 0]
    ])));
    t
}

pub fn nave() -> Hojas {
    let mut t = modelo();
    *tabla(&mut t, PATRONES) = patrones();
    *tabla(&mut t, CASOS) = casos();
    *tabla(&mut t, REACCIONES) = reacciones();
    *tabla(&mut t, SISMO_AUTO) = filas(json!([
        ["Name", "C", "Weight Used", "Base Shear"],
        [null, null, "tonf", "tonf"],
        ["EX", 0.1, 1000, 100],
        ["EY", 0.1, 1000, 100]
    ]));
    *tabla(&mut t, "Story Drifts") = filas(json!([
        ["Story", "Output Case", "Direction", "Drift"],
        [],
        ["N2", "SX", "X", 0.002],
        ["N2", "SY", "Y", 0.003]
    ]));
    *tabla(&mut t, "Story Forces") = filas(json!([
        ["Story", "Output Case", "Location", "VX", "VY"],
        [null, null, null, "tonf", "tonf"],
        ["N2", "SX", "Bottom", 50, 4],
        ["N2", "SY", "Bottom", 3, 40]
    ]));
    *tabla(&mut t, MODAL) = filas(json!([
        ["Case", "Mode", "Period", "UX", "UY", "UZ", "SumUX", "SumUY", "SumUZ", "RX", "RY", "RZ"],
        [null, null, "sec"],
        ["MODAL", 1, 0.71, 0.95, 0.94, 0, 0.95, 0.94, 0, 0, 0, 0]
    ]));
    t
}

/// Cada caso en su papel: el espectral con su factor de escala y el estático sin él.
pub fn asignados() -> Value {
    json!({
        "muerta": ["Dead", "CM"],
        "viva": vivas(),
        "viento": vientos(),
        "ex": {"caso": "SX", "factor": 1.25},
        "ey": {"caso": "SY", "factor": 1.1},
        "qx": "EX",
        "qy": "EY",
        "modal": "MODAL"
    })
}

/// Añade un caso con su tipo y su reacción en la base.
pub fn con_caso(t: &mut Hojas, nombre: &str, tipo: &str, reaccion: [f64; 3]) {
    let [fx, fy, fz] = reaccion;
    tabla(t, CASOS).push(json!([nombre, tipo]));
    tabla(t, REACCIONES).push(json!([nombre, null, fx, fy, fz]));
}

pub fn manifiesto(c: &Carpeta, tablas: &Hojas, casos: &Value) -> PathBuf {
    escribir_modelo(&c.0, tablas);
    let mut bloque = json!({"nombre": "Nave", "etabs_xlsx": "etabs.xlsx"});
    if !casos.is_null() {
        bloque["casos"] = casos.clone();
    }
    c.escribir("fuentes.json", &json!({ "bloques": [bloque] }).to_string())
}

pub fn datos(nombre: &str, tablas: &Hojas, casos: &Value) -> Datos {
    let c = Carpeta::nueva(nombre);
    armar(&manifiesto(&c, tablas, casos)).unwrap()
}

pub fn falla(nombre: &str, tablas: &Hojas, casos: &Value) -> String {
    let c = Carpeta::nueva(nombre);
    armar(&manifiesto(&c, tablas, casos))
        .unwrap_err()
        .to_string()
}

/// Cuántas veces sale un texto.
pub fn veces(donde: &str, texto: &str) -> usize {
    donde.matches(texto).count()
}
