//! Las tablas de muros del modelo inventado.

use serde_json::json;

use super::{Hojas, SIN};

pub const CORTANTE: &str = "Shear force exceeds maximum allowed at top of pier leg";

/// Las tablas que se añaden cuando el modelo tiene pilas.
pub fn muros() -> Hojas {
    vec![
        (
            "Pier Label Definitions",
            json!([["Name"], [], ["P1"], ["MH1"], ["MH2"], ["MH3"]]),
        ),
        (
            "Area Assignments - Pier Labels",
            json!([
                ["Story", "UniqueName", "Pier Name"],
                [],
                ["N2", 40, "MH1"],
                ["N1", 41, "MH2"],
                ["N1", 42, "None"],
                ["N1", 43, "MH3"]
            ]),
        ),
        (
            "Shear Wall Pier Design Summary - ACI 318-19",
            json!([
                [
                    "Story",
                    "Pier Label",
                    "Design Type",
                    "Pier Section",
                    "Required Reinf. Percentage",
                    "Current Reinf. Percentage",
                    "D/C Ratio",
                    "Pier Leg",
                    "Length",
                    "Thickness",
                    "Shear Rebar",
                    "Boundary Zone Left",
                    "Warnings",
                    "Errors"
                ],
                [null, null, null, null, "%", "%", null, null, "mm", "mm", "mm²/m", "mm"],
                [
                    "N2",
                    "MH1",
                    "Section Designer",
                    "S1",
                    null,
                    null,
                    0.235,
                    "Top Leg 1",
                    5000,
                    250,
                    1500,
                    null,
                    SIN,
                    SIN
                ],
                [
                    "N1",
                    "MH1",
                    "Section Designer",
                    "S1",
                    null,
                    null,
                    0.407,
                    "Bottom Leg 2",
                    5000,
                    250,
                    2200,
                    250,
                    SIN,
                    format!("{CORTANTE} ; Delta_ns exceeds limit")
                ],
                [
                    "N1",
                    "MH2",
                    "Uniform",
                    null,
                    0.4,
                    0.35,
                    null,
                    "Top Leg 1",
                    1200,
                    300,
                    3000,
                    null,
                    SIN,
                    SIN
                ]
            ]),
        ),
        (
            "Shear Wall Design Preferences - ACI 318-14",
            json!([["Rebar Material", "System Cd"], [], ["Otro", 9]]),
        ),
        (
            "Shear Wall Design Preferences - ACI 318-19",
            json!([
                [
                    "Rebar Material",
                    "Seismic Design Category",
                    "Design System R",
                    "System Cd",
                    "Ductility Type"
                ],
                [],
                ["A615", "D", 5, 4.75, "Special"]
            ]),
        ),
        (
            "Shear Wall Design Load Combination Data",
            json!([
                ["Combo Type", "Combo Name"],
                [],
                ["Strength", "DWal1"],
                ["Service", "DWal2"]
            ]),
        ),
    ]
}
