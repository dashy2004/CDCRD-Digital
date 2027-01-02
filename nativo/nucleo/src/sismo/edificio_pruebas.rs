//! Edificio inventado para las pruebas del cálculo sísmico. No es ningún proyecto real.
//!
//! Planta alargada de 60 m × 20 m con dos núcleos de muros cerca del centro y dos puntas
//! largas en voladizo de rigidez: la planta gira con facilidad. Cuatro pisos de 4 m. El nivel N3
//! solo tiene losa entre los núcleos; las columnas de las puntas lo atraviesan sin losa y van de
//! N2 a la cubierta. Por eso N3 pesa la tercera parte que los otros.
//!
//! | Nivel    | Altura (m) | Peso (kN) |
//! |----------|-----------:|----------:|
//! | Cubierta |         16 |     4 000 |
//! | N3       |         12 |     2 000 |
//! | N2       |          8 |     6 000 |
//! | N1       |          4 |     6 000 |
//! | Base     |          0 |       500 |
//!
//! Peso sísmico: Dead 14 000 kN + SDL 4 500 kN = 18 500 kN, lo mismo que suman las masas.
//!
//! El contrato de ETABS va en toneladas-fuerza y metros; aquí se escribe en kN y se convierte.

use serde_json::{json, Value};

use super::edificio_sismica::{con_reacciones_modales, sismica};
use super::{calcular, Proyecto, Salida};
use crate::etabs::{Combinacion, Etabs, Mapa, Modo, Reaccion, Sismica};
use crate::Resultado;

pub(super) const G: f64 = 9.806_65;

fn tonf(kn: f64) -> f64 {
    kn / G
}

/// Masa, en tonf·s²/m, de un peso en kN.
pub(super) fn masa(kn: f64) -> f64 {
    kn / G / G
}

pub(super) fn reaccion(step: &str, fx_kn: f64, fy_kn: f64, fz_kn: f64) -> Vec<Reaccion> {
    vec![Reaccion {
        step: step.to_owned(),
        fx: tonf(fx_kn),
        fy: tonf(fy_kn),
        fz: tonf(fz_kn),
    }]
}

fn modo(modo: i64, periodo: f64, ux: f64, uy: f64, suma_ux: f64, suma_uy: f64) -> Modo {
    Modo {
        modo,
        periodo,
        ux,
        uy,
        suma_ux,
        suma_uy,
        ..Modo::default()
    }
}

pub(super) fn combo(terminos: &[(&str, f64)]) -> Combinacion {
    Combinacion {
        tipo: "Linear Add".to_owned(),
        terms: terminos
            .iter()
            .map(|(caso, f)| ((*caso).to_owned(), *f))
            .collect(),
        nota: String::new(),
    }
}

fn textos(pares: &[(&str, &str)]) -> Vec<(String, String)> {
    pares
        .iter()
        .map(|(a, b)| ((*a).to_owned(), (*b).to_owned()))
        .collect()
}

/// El modelo del edificio inventado, como lo dejaría el lector del libro de ETABS.
pub(super) fn edificio() -> Etabs {
    let pisos = [
        ("Cubierta", 4000.0),
        ("N3", 2000.0),
        ("N2", 6000.0),
        ("N1", 6000.0),
    ];
    let mut mass_story: Vec<(String, f64, f64)> = pisos
        .iter()
        .map(|(piso, kn)| ((*piso).to_owned(), masa(*kn), masa(*kn)))
        .collect();
    mass_story.push(("Base".to_owned(), masa(500.0), masa(500.0)));
    let base: Mapa<Vec<Reaccion>> = [
        ("Dead", reaccion("", 0.0, 0.0, 14_000.0)),
        ("SDL", reaccion("", 0.0, 0.0, 4_500.0)),
        ("Live", reaccion("", 0.0, 0.0, 3_000.0)),
        // Respuesta modal combinada, sin escalar.
        ("SX", reaccion("Max", 2_960.0, 80.0, 0.0)),
        ("SY", reaccion("Max", 60.0, 3_600.0, 0.0)),
        // El estático en X se cargó sin el peso de la base: 0.2 × 18 000. El de Y, con todo.
        ("EX", reaccion("", -3_600.0, 0.0, 0.0)),
        ("EY", reaccion("", 0.0, -3_384.8, 0.0)),
        ("MT", reaccion("", 0.0, 0.0, 0.0)),
    ]
    .into_iter()
    .map(|(caso, r)| (caso.to_owned(), r))
    .collect();
    let combos: Mapa<Combinacion> = [
        ("U1", combo(&[("Dead", 1.4), ("SDL", 1.4)])),
        (
            "U6 X",
            combo(&[
                ("Dead", 1.344),
                ("SDL", 1.344),
                ("Live", 1.0),
                ("SX", 1.625),
                ("SY", 0.39),
            ]),
        ),
        (
            "U6 Y",
            combo(&[
                ("Dead", 1.344),
                ("SDL", 1.344),
                ("Live", 1.0),
                ("SX", 0.4875),
                ("SY", 1.3),
            ]),
        ),
        (
            "U7 X",
            combo(&[("Dead", 0.756), ("SDL", 0.756), ("SX", 1.625), ("SY", 0.39)]),
        ),
        (
            "U7 Y",
            combo(&[("Dead", 0.756), ("SDL", 0.756), ("SX", 0.4875), ("SY", 1.3)]),
        ),
    ]
    .into_iter()
    .map(|(nombre, c)| (nombre.to_owned(), c))
    .collect();
    let mut e = Etabs {
        modelo: "Edificio inventado".to_owned(),
        archivo: "inventado.xlsx".to_owned(),
        version: "ETABS v0".to_owned(),
        unidad_long: "m".to_owned(),
        stories: pisos
            .iter()
            .map(|(piso, _)| ((*piso).to_owned(), 4.0))
            .collect(),
        mass_source: vec![("SDL".to_owned(), 1.0)],
        cases: textos(&[
            ("Dead", "Linear Static"),
            ("SDL", "Linear Static"),
            ("Live", "Linear Static"),
            ("Modal", "Modal - Ritz"),
            ("SX", "Response Spectrum"),
            ("SY", "Response Spectrum"),
            ("EX", "Linear Static"),
            ("EY", "Linear Static"),
            ("MT", "Linear Static"),
        ]),
        combos,
        mass_story,
        base,
        // El modo 1 es el de Y, largo; el 2, el de X.
        modal: vec![
            modo(1, 0.80, 0.02, 0.70, 0.02, 0.70),
            modo(2, 0.30, 0.75, 0.01, 0.77, 0.71),
            modo(3, 0.10, 0.18, 0.22, 0.95, 0.93),
        ],
        casos_modales: vec!["Modal".to_owned(); 3],
        ..Etabs::default()
    };
    con_reacciones_modales(&mut e);
    e
}

/// El proyecto del edificio inventado: sitio clase D, riesgo III y muros especiales (M-1).
///
/// Ss = 0.90 g y S1 = 0.30 g adoptados, para que las cuentas a mano no dependan del mapa:
/// Fa = 1.2 y Fv = 1.8 (Tablas 7 y 8), SDS = 2/3 × 1.2 × 0.90 = 0.72 g,
/// SD1 = 2/3 × 1.8 × 0.30 = 0.36 g, Ts = 0.36/0.72 = 0.5 s y T0 = 0.1 s.
pub(super) fn proyecto() -> Value {
    json!({
        "nombre": "Edificio inventado",
        "sitio": {
            "lat": 18.47,
            "lon": -69.90,
            "clase": "D",
            "ss": {"valor": 0.90, "motivo": "valor redondo para la prueba"},
            "s1": {"valor": 0.30, "motivo": "valor redondo para la prueba"}
        },
        "categoria_de_riesgo": "III",
        "sistema": "M-1",
        "casos": {
            "muerta": ["Dead", "SDL"],
            "ex": "SX",
            "ey": "SY",
            "qx": "EX",
            "qy": "EY",
            "torsion_accidental": "MT",
            "modal": "Modal"
        },
        "irregularidades": {
            "H-1": {"hay": false, "motivo": "los núcleos están a los dos lados del centro de masa"},
            "H-3": {"hay": false, "motivo": "losas macizas iguales y sin huecos"},
            "H-4": {"hay": false, "motivo": "los muros de los núcleos bajan hasta la base"},
            "H-5": {"hay": false, "motivo": "todos los muros van en X o en Y"},
            "V-3": {"hay": false, "motivo": "los núcleos no cambian de dimensión en altura"},
            "V-4": {"hay": false, "motivo": "los muros de los núcleos bajan en su plano"},
            "V-5": {"hay": false, "motivo": "los mismos muros en todos los pisos"},
            "V-6": {"hay": false, "motivo": "los mismos muros en todos los pisos"}
        },
        "planta_por_vigas": {
            "motivo": "en N3 solo hay losa entre los núcleos; las columnas de punta lo cruzan"
        }
    })
}

/// Calcula el edificio inventado después de cambiarle algo al proyecto o al modelo.
pub(super) fn calcular_con(
    cambiar_proyecto: impl FnOnce(&mut Value),
    cambiar_modelo: impl FnOnce(&mut Etabs),
) -> Resultado<Salida> {
    calcular_con_sismica(cambiar_proyecto, cambiar_modelo, |_| {})
}

/// Como `calcular_con`, cambiando también lo leído para el giro y las derivas.
pub(super) fn calcular_con_sismica(
    cambiar_proyecto: impl FnOnce(&mut Value),
    cambiar_modelo: impl FnOnce(&mut Etabs),
    cambiar_sismica: impl FnOnce(&mut Sismica),
) -> Resultado<Salida> {
    let (mut p, mut e, mut g) = (proyecto(), edificio(), sismica());
    cambiar_proyecto(&mut p);
    cambiar_modelo(&mut e);
    cambiar_sismica(&mut g);
    calcular(&Proyecto::de_json(p)?, &e, &g)
}

pub(super) fn calculado() -> Salida {
    calcular_con(|_| {}, |_| {}).expect("el edificio inventado se calcula")
}

/// Igualdad de dos números con la holgura de la aritmética.
pub(super) fn igual(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs().max(1.0)
}

/// Igualdad con un valor escrito a mano con pocas cifras.
pub(super) fn cerca(a: f64, b: f64, margen: f64) -> bool {
    (a - b).abs() <= margen
}
