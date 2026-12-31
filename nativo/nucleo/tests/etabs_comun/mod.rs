//! Un modelo de ETABS inventado, con la forma en que el programa lo exporta a Excel.

use cdcrd_nucleo::etabs::{de_tablas, Etabs, Tablas};
use cdcrd_nucleo::hojas::{Celda, Hoja, Libro};
use cdcrd_nucleo::ErrorNucleo;
use serde_json::{json, Value};

mod muros;
pub use muros::*;

/// `(nombre de la tabla, filas)`: cabecera, unidades y datos, sin la fila del nombre.
pub type Hojas = Vec<(&'static str, Value)>;

pub fn modelo() -> Hojas {
    let mut hojas = definicion();
    hojas.extend(resultados());
    hojas.extend(diseno());
    hojas
}

fn definicion() -> Hojas {
    vec![
        (
            "Project Information",
            json!([
                ["Client Name", "Model Name"],
                [],
                [null, "Modelo de prueba"]
            ]),
        ),
        (
            "Program Control",
            json!([
                ["ProgramName", "Version", "ConcFrmCode"],
                [],
                ["ETABS", "23.3.0", "ACI 318-19"]
            ]),
        ),
        (
            "Story Definitions",
            json!([
                ["Tower", "Name", "Height"],
                [null, null, "mm"],
                ["T1", "N2", 3250],
                ["T1", "N1", 3700]
            ]),
        ),
        (
            "Material Properties - General",
            json!([
                ["Material", "Type"],
                [],
                ["C280", "Concrete"],
                ["A615", "Rebar"]
            ]),
        ),
        (
            "Material Properties - Concrete Data",
            json!([["Material", "Fc"], [null, "MPa"], ["C280", 27.45862]]),
        ),
        (
            "Frame Section Property Definitions - Summary",
            json!([
                [
                    "Name",
                    "Material",
                    "Shape",
                    "Area",
                    "I33",
                    "I22",
                    "J Modifier",
                    "I33 Modifier",
                    "I22 Modifier"
                ],
                [null, null, null, "cm²", "cm⁴", "cm⁴"],
                [
                    "C1",
                    "C280",
                    "Concrete Rectangular",
                    1600,
                    213300,
                    213300,
                    1,
                    0.8,
                    0.8
                ],
                [
                    "V3070",
                    "C280",
                    "Concrete Rectangular",
                    2100,
                    857500,
                    157500,
                    0.2,
                    0.5
                ]
            ]),
        ),
        (
            "Area Section Property Definitions - Summary",
            json!([
                [
                    "Name",
                    "Type",
                    "Element Type",
                    "Material",
                    "Total Thickness"
                ],
                [null, null, null, null, "mm"],
                ["L15", "Slab", "Shell-Thin", "C280", 150],
                ["M25", "Wall", "Shell-Thin", "C280", 250]
            ]),
        ),
        (
            "Load Pattern Definitions",
            json!([
                [
                    "Name",
                    "Is Auto Load",
                    "Type",
                    "Self Weight Multiplier",
                    "Auto Load"
                ],
                [],
                ["Dead", "No", "Dead", 1],
                ["Qx", "No", "Seismic", 0, "User Coefficient"]
            ]),
        ),
        (
            "Shell Uniform Load Sets",
            json!([
                ["Name", "Load Pattern", "Load Value"],
                [null, null, "kN/m²"],
                ["Comun", "Dead", 1.765197],
                [null, "Live", 3.92266]
            ]),
        ),
        (
            "Mass Source Definition",
            json!([
                ["Name", "Load Pattern", "Multiplier"],
                [],
                ["MsSrc1", "Dead", 1],
                [null, "Live", 0.15],
                ["Otra"]
            ]),
        ),
        (
            "Load Case Definitions - Summary",
            json!([["Name", "Type"], [], ["Ex", "Response Spectrum"]]),
        ),
        (
            "Load Combination Definitions",
            json!([
                ["Name", "Type", "Load Name", "SF", "Notes"],
                [],
                ["DConS1", "Linear Add", "Dead", 1.4, "Muerta"],
                ["DConS2", "Linear Add", "Dead", 1.2],
                [null, null, "Live", 1.6]
            ]),
        ),
        (
            "Frame Assignments - Section Properties",
            json!([
                ["Story", "UniqueName", "Section Property"],
                [],
                ["N2", 10, "C1"],
                ["N2", 20, "V3070"]
            ]),
        ),
        (
            "Area Assignments - Section Properties",
            json!([
                ["Story", "UniqueName", "Section Property"],
                [],
                ["N2", 30, "L15"],
                ["N2", 40, "M25"],
                ["N1", 41, "M25"],
                ["N1", 42, "M25"]
            ]),
        ),
    ]
}

fn resultados() -> Hojas {
    vec![
        (
            "Mass Summary by Story",
            json!([
                ["Story", "UX", "UY"],
                [null, "kg", "kg"],
                ["N2", 980665, 980665],
                ["Base", 0, 0]
            ]),
        ),
        (
            "Load Pattern Definitions - Auto Seismic - User Coefficient",
            json!([
                ["Name", "C", "Weight Used", "Base Shear"],
                [null, null, "kN", "kN"],
                ["Qx", 0.1],
                ["Qx(1/2)", 0.1, 9806.65, 980.665]
            ]),
        ),
        (
            "Base Reactions",
            json!([
                ["Output Case", "Step Type", "FX", "FY", "FZ"],
                [null, null, "kN", "kN", "kN"],
                ["Dead", null, 0, 0, 9806.65],
                ["Ex", "Max", 980.665, 98.0665, 0]
            ]),
        ),
        (
            "Story Drifts",
            json!([
                ["Story", "Output Case", "Direction", "Drift"],
                [],
                ["N2", "Ex", "X", 0.0021],
                ["N2", "Ex", "X", -0.0034]
            ]),
        ),
        (
            "Story Forces",
            json!([
                ["Story", "Output Case", "Location", "VX", "VY"],
                [null, null, null, "kN", "kN"],
                ["N2", "Ex", "Top", 9806.65, 9806.65],
                ["N2", "Ex", "Bottom", -1961.33, 98.0665]
            ]),
        ),
        (
            "Modal Participating Mass Ratios",
            json!([
                [
                    "Case", "Mode", "Period", "UX", "UY", "UZ", "SumUX", "SumUY", "SumUZ", "RX",
                    "RY", "RZ"
                ],
                [null, null, "sec"],
                ["Modal", 1, 0.644, 0.65, 0, 0, 0.65, 0, 0, 0, 0.41, 0.001]
            ]),
        ),
    ]
}

const SIN: &str = "No Message";

fn diseno() -> Hojas {
    let excede = "Beam/Column capacity ratio exceeds limitBeam/Column capacity ratio exceeds limit";
    vec![
        (
            "Concrete Column Design Summary - ACI 318-19",
            json!([
                [
                    "Story",
                    "UniqueName",
                    "DesignSect",
                    "PMMRatio",
                    "PMMCombo",
                    "AsMin",
                    "As",
                    "WarnMsg",
                    "ErrMsg"
                ],
                [null, null, null, null, null, "mm²", "mm²"],
                ["N2", 10, "C1", 0.52, "DConS1", 1600, 3400, SIN, SIN],
                [
                    "N2",
                    10,
                    "C1",
                    1.27,
                    "DConS2",
                    1600,
                    3400,
                    "Capacity ratio exceeds limit",
                    SIN
                ],
                ["N2", 11, "C1", 0.40, "DConS1", 1600, 2000, SIN, SIN]
            ]),
        ),
        (
            "Concrete Beam Design Summary - ACI 318-19",
            json!([
                [
                    "Story",
                    "UniqueName",
                    "DesignSect",
                    "AsTop",
                    "AsBot",
                    "VRebar",
                    "WarnMsg",
                    "ErrMsg"
                ],
                [null, null, null, "mm²", "mm²", "mm²/m"],
                ["N2", 20, "V3070", 800, 600, 500, SIN, SIN],
                ["N2", 20, "V3070", 1500, 500, 900, SIN, SIN]
            ]),
        ),
        (
            "Concrete Joint Design Summary - ACI 318-19",
            json!([
                [
                    "Story",
                    "UniqueName",
                    "DesignSect",
                    "BCMajRatio",
                    "BCMinRatio",
                    "JSMajRatio",
                    "JSMinRatio",
                    "WarnMsg",
                    "ErrMsg"
                ],
                [],
                ["N2", 10, "C1", 0.92, 0.80, 0.61, 0.38, SIN, SIN],
                ["N2", 11, "C1", null, 0.77, 1.05, 0.40, SIN, excede],
                ["N2", 12, "C1", null, null, null, null, SIN, SIN]
            ]),
        ),
    ]
}

/// La tabla pedida, para dañarla en una prueba.
pub fn tabla<'a>(hojas: &'a mut Hojas, nombre: &str) -> &'a mut Vec<Value> {
    let (_, filas) = hojas.iter_mut().find(|(n, _)| *n == nombre).unwrap();
    filas.as_array_mut().unwrap()
}

/// Las filas tal como quedan en la hoja, con «TABLE:» en la primera.
pub fn con_titulo(nombre: &str, filas: &Value) -> Value {
    let mut todas = vec![json!([format!("TABLE:  {nombre}")])];
    todas.extend(filas.as_array().unwrap().iter().cloned());
    Value::from(todas)
}

/// Nombre abreviado de hoja, que no dice qué tabla es.
pub fn nombre_de_hoja(i: usize) -> String {
    format!("Hoja {}", i + 1)
}

fn celda(v: &Value) -> Celda {
    match v {
        Value::Null => Celda::Vacia,
        Value::Bool(b) => Celda::Logico(*b),
        Value::String(s) => Celda::Texto(s.clone()),
        n => n
            .as_i64()
            .map_or_else(|| Celda::Real(n.as_f64().unwrap()), Celda::Entero),
    }
}

pub fn libro(hojas: &Hojas) -> Libro {
    let numeradas = hojas.iter().enumerate();
    numeradas
        .map(|(i, (nombre, filas))| {
            let filas = con_titulo(nombre, filas);
            let hoja: Hoja = filas
                .as_array()
                .unwrap()
                .iter()
                .map(|f| f.as_array().unwrap().iter().map(celda).collect())
                .collect();
            (nombre_de_hoja(i), hoja)
        })
        .collect()
}

pub fn leer(hojas: &Hojas) -> Result<(Etabs, Vec<String>), ErrorNucleo> {
    let tablas = Tablas::de_libro(&libro(hojas), "torre.xlsx")?;
    let avisos = tablas.avisos().to_vec();
    Ok((de_tablas(tablas)?, avisos))
}

pub fn falla(hojas: &Hojas) -> String {
    leer(hojas).unwrap_err().to_string()
}

pub fn con_muros() -> Hojas {
    modelo().into_iter().chain(muros()).collect()
}
