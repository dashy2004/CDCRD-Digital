//! Qué no alcanza a calcular el modelo según dónde está la columna y qué momentos hay.
//! La carga última se reparte uniforme; lo que cumpliría con ese supuesto favorable no se
//! da por bueno.

use super::entrada::{Eje, Posicion, Zapata};
use super::Objeto;
use serde_json::{json, Value};

pub(super) const MOTIVO_EXCENTRICA: &str =
    "Columna en borde o esquina: el volado y la presion no son los de una columna centrada, \
     que es lo unico que este modelo calcula.";
pub(super) const MOTIVO_TRANSFERENCIA: &str =
    "Columna en borde o esquina: falta el momento transferido por excentricidad del cortante \
     (ACI 318-19 8.4.4.2).";

/// Direcciones en las que la columna choca con un borde, y motivo si no se saben.
pub(super) struct Ubicacion {
    x: bool,
    y: bool,
    pub sin_ubicar: Option<&'static str>,
}

impl Ubicacion {
    pub fn de(z: &Zapata) -> Self {
        let (x, y, sin_ubicar) = match (z.posicion, z.borde_perpendicular_a) {
            (None, _) => (
                true,
                true,
                Some("columna.posicion debe ser interior, borde o esquina."),
            ),
            (Some(Posicion::Borde), None) => (
                true,
                true,
                Some("Declare columna.borde_perpendicular_a: \"X\" o \"Y\"."),
            ),
            (Some(Posicion::Borde), Some(eje)) => (eje == Eje::X, eje == Eje::Y, None),
            (Some(Posicion::Interior), _) => (false, false, None),
            (Some(Posicion::Esquina), _) => (true, true, None),
        };
        Self { x, y, sin_ubicar }
    }

    pub fn choca(&self, eje: Eje) -> bool {
        match eje {
            Eje::X => self.x,
            Eje::Y => self.y,
        }
    }

    /// Por qué la carga de servicio no puede tomarse como centrada en `ejes`.
    pub fn motivo_centro(&self, z: &Zapata, ejes: &[Eje], sufijo: &str) -> Option<String> {
        if let Some(motivo) = self.sin_ubicar {
            return Some(motivo.to_owned());
        }
        [(Eje::X, "My_serv"), (Eje::Y, "Mx_serv")]
            .into_iter()
            .map(|(eje, clave)| (eje, format!("{clave}{sufijo}")))
            .find(|(eje, clave)| {
                ejes.contains(eje)
                    && self.choca(*eje)
                    && z.cargas.get(clave).is_none_or(Value::is_null)
            })
            .map(|(eje, clave)| {
                format!(
                    "La columna no esta centrada en {}: declare {clave} en el centro de la \
                     zapata, o cero si una viga de amarre lo resiste.",
                    eje.nombre()
                )
            })
    }
}

/// Por qué la presión última uniforme no basta; `None` si no hay momentos.
pub(super) fn motivo_momentos(z: &Zapata) -> Option<String> {
    if z.mux != 0.0 || z.muy != 0.0 {
        return Some(
            "Mux o Muy no son cero y este modelo reparte Pu uniforme: faltan la presion \
             trapezoidal (CDCRD T4 4.4.5.9) y el momento transferido (ACI 318-19 8.4.4.2)."
                .to_owned(),
        );
    }
    [
        ("Mux", "Mx_serv", z.mx_serv),
        ("Muy", "My_serv", z.my_serv),
        ("Mux", "Mx_serv_sismo", z.mx_serv_sismo),
        ("Muy", "My_serv_sismo", z.my_serv_sismo),
    ]
    .into_iter()
    .find(|(.., momento)| *momento != 0.0)
    .map(|(ultimo, servicio, _)| format!("Hay {servicio} y {ultimo} es cero o no se declaro."))
}

/// Un CUMPLE obtenido con un modelo favorable pasa a INCOMPLETO; lo demás no cambia.
pub(super) fn sin_conformidad(mut fila: Objeto, motivo: Option<&str>) -> Objeto {
    if let (Some(motivo), true) = (motivo, fila.get("estado").is_some_and(|e| e == "CUMPLE")) {
        fila.insert("estado".to_owned(), json!("INCOMPLETO"));
        fila.insert("motivo".to_owned(), json!(motivo));
    }
    fila
}
