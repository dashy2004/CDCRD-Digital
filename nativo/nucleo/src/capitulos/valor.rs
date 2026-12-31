//! Los datos de un archivo, ya leídos, y cómo se llega a uno de ellos por su ruta.

use indexmap::IndexMap;
use serde_json::Value;

/// Cuántos nombres se listan al decir que uno no existe.
const NOMBRES_EN_UN_MENSAJE: usize = 8;

#[derive(Debug, Clone, PartialEq)]
pub(crate) enum Valor {
    Vacio,
    Texto(String),
    /// El número y cómo venía escrito, con punto decimal y sin separador de miles.
    Numero(f64, String),
    Logico(bool),
    Lista(Vec<Valor>),
    Grupo(IndexMap<String, Valor>),
}

impl Valor {
    pub fn de_json(v: &Value) -> Self {
        match v {
            Value::Null => Self::Vacio,
            Value::Bool(b) => Self::Logico(*b),
            Value::String(s) if s.trim().is_empty() => Self::Vacio,
            Value::String(s) => Self::Texto(s.clone()),
            // Sin precisión arbitraria, todo número de JSON cabe en un f64.
            Value::Number(n) => Self::Numero(n.as_f64().unwrap_or(f64::NAN), n.to_string()),
            Value::Array(a) => Self::Lista(a.iter().map(Self::de_json).collect()),
            Value::Object(o) => Self::Grupo(
                o.iter()
                    .map(|(k, v)| (k.clone(), Self::de_json(v)))
                    .collect(),
            ),
        }
    }

    /// El texto con que se compara al buscar una fila por su nombre.
    fn como_nombre(&self) -> Option<&str> {
        match self {
            Self::Texto(s) | Self::Numero(_, s) => Some(s),
            _ => None,
        }
    }

    /// Baja por los `tramos` de una ruta. En un grupo, cada tramo es una clave; en una lista,
    /// `#n` es la posición contada desde 1 y cualquier otro tramo, el valor de la primera
    /// columna de la fila. Una clave puede llevar puntos: se prueba primero la más larga.
    pub fn buscar(&self, tramos: &[&str]) -> Result<&Self, String> {
        if tramos.is_empty() {
            return Ok(self);
        }
        match self {
            Self::Grupo(g) => {
                let hallado = (1..=tramos.len())
                    .rev()
                    .find_map(|n| Some((g.get(&tramos[..n].join("."))?, n)));
                match hallado {
                    Some((v, n)) => v.buscar(&tramos[n..]),
                    None => Err(format!(
                        "no existe «{}»; hay: {}",
                        tramos[0],
                        algunos(g.keys().map(String::as_str))
                    )),
                }
            }
            Self::Lista(l) => {
                if let Some(posicion) = tramos[0].strip_prefix('#') {
                    let fila = posicion
                        .parse::<usize>()
                        .ok()
                        .and_then(|n| l.get(n.checked_sub(1)?));
                    return match fila {
                        Some(v) => v.buscar(&tramos[1..]),
                        None => Err(format!(
                            "no existe la posición «{}»: hay {} y se cuentan desde #1",
                            tramos[0],
                            l.len()
                        )),
                    };
                }
                let (fila, n) = fila_por_nombre(l, tramos)?;
                fila.buscar(&tramos[n..])
            }
            _ => Err(format!(
                "«{}» no se puede buscar dentro de un valor suelto",
                tramos[0]
            )),
        }
    }

    /// Las filas de una tabla con el nombre de cada una: los elementos de una lista, con su
    /// posición, o los de un grupo, con su clave.
    pub fn filas(&self) -> Option<Vec<(String, &Self)>> {
        match self {
            Self::Lista(l) => Some(
                l.iter()
                    .enumerate()
                    .map(|(i, v)| ((i + 1).to_string(), v))
                    .collect(),
            ),
            Self::Grupo(g) if g.values().all(|v| matches!(v, Self::Grupo(_))) => {
                Some(g.iter().map(|(k, v)| (k.clone(), v)).collect())
            }
            _ => None,
        }
    }
}

/// Nombre de una fila: el valor de su primera columna.
fn nombre_de_fila(fila: &Valor) -> Option<&str> {
    match fila {
        Valor::Grupo(g) => g.values().next()?.como_nombre(),
        _ => None,
    }
}

/// La única fila cuyo nombre coincide con el comienzo de `tramos`, y cuántos tramos ocupa.
fn fila_por_nombre<'a>(lista: &'a [Valor], tramos: &[&str]) -> Result<(&'a Valor, usize), String> {
    for n in (1..=tramos.len()).rev() {
        let nombre = tramos[..n].join(".");
        let mut con_ese_nombre = lista
            .iter()
            .filter(|f| nombre_de_fila(f) == Some(nombre.as_str()));
        match (con_ese_nombre.next(), con_ese_nombre.count()) {
            (Some(fila), 0) => return Ok((fila, n)),
            (Some(_), otras) => {
                return Err(format!(
                    "hay {} filas que se llaman «{nombre}»; use su posición, como «#1»",
                    otras + 1
                ))
            }
            (None, _) => {}
        }
    }
    Err(format!(
        "no hay ninguna fila «{}»; las hay: {}",
        tramos[0],
        algunos(lista.iter().filter_map(nombre_de_fila))
    ))
}

fn algunos<'a>(nombres: impl Iterator<Item = &'a str>) -> String {
    let todos: Vec<&str> = nombres.collect();
    if todos.is_empty() {
        return "ninguno".to_owned();
    }
    let corte = if todos.len() > NOMBRES_EN_UN_MENSAJE {
        "…"
    } else {
        ""
    };
    let primeros: Vec<&str> = todos.into_iter().take(NOMBRES_EN_UN_MENSAJE).collect();
    format!("{}{corte}", primeros.join(", "))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use serde_json::json;

    fn datos() -> Valor {
        Valor::de_json(&json!({
            "M3": {"Vu": 1180, "phiVn": 1462.2, "nota": "  ", "ok": true},
            "V-1.2": {"Mu": 185.0},
            "pisos": [{"piso": "N2", "deriva": 0.004}, {"piso": 3, "deriva": 0.006},
                      {"piso": "N2", "deriva": 0.005}],
            "lista": [10, 20]
        }))
    }

    #[test]
    fn baja_por_grupos_y_listas() {
        let d = datos();
        assert_eq!(
            d.buscar(&["M3", "Vu"]),
            Ok(&Valor::Numero(1180.0, "1180".into()))
        );
        assert_eq!(d.buscar(&["M3", "nota"]), Ok(&Valor::Vacio));
        assert_eq!(d.buscar(&["M3", "ok"]), Ok(&Valor::Logico(true)));
        // Una clave con punto, y una fila por el valor de su primera columna o por su posición.
        assert!(matches!(d.buscar(&["V-1", "2", "Mu"]), Ok(Valor::Numero(x, _)) if *x == 185.0));
        assert!(
            matches!(d.buscar(&["pisos", "3", "deriva"]), Ok(Valor::Numero(x, _)) if *x == 0.006)
        );
        assert!(
            matches!(d.buscar(&["pisos", "#3", "deriva"]), Ok(Valor::Numero(x, _)) if *x == 0.005)
        );
        assert_eq!(
            d.buscar(&["lista", "#2"]),
            Ok(&Valor::Numero(20.0, "20".into()))
        );
    }

    #[test]
    fn dice_que_no_existe_y_que_hay() {
        let d = datos();
        let error = |ruta: &[&str]| d.buscar(ruta).unwrap_err();
        assert_eq!(
            error(&["M9", "Vu"]),
            "no existe «M9»; hay: M3, V-1.2, pisos, lista"
        );
        assert_eq!(
            error(&["M3", "Vx"]),
            "no existe «Vx»; hay: Vu, phiVn, nota, ok"
        );
        assert!(error(&["pisos", "N2", "deriva"]).contains("hay 2 filas que se llaman «N2»"));
        assert_eq!(
            error(&["pisos", "N9"]),
            "no hay ninguna fila «N9»; las hay: N2, 3, N2"
        );
        assert!(error(&["lista", "#3"]).contains("hay 2 y se cuentan desde #1"));
        assert!(error(&["lista", "#0"]).contains("«#0»"));
        assert!(error(&["lista", "x"]).contains("las hay: ninguno"));
        assert!(error(&["M3", "Vu", "x"]).contains("valor suelto"));
    }

    #[test]
    fn un_mensaje_no_lista_cientos_de_nombres() {
        let muchos: IndexMap<String, Valor> =
            (1..=30).map(|i| (format!("M{i}"), Valor::Vacio)).collect();
        let e = Valor::Grupo(muchos).buscar(&["X"]).unwrap_err();
        assert!(e.ends_with("M7, M8…"), "{e}");
    }

    #[test]
    fn da_las_filas_de_una_lista_o_de_un_grupo_de_grupos() {
        let d = datos();
        let pisos = d.buscar(&["pisos"]).unwrap().filas().unwrap();
        assert_eq!(pisos.len(), 3);
        assert_eq!(pisos[1].0, "2");
        let por_nombre = Valor::de_json(&json!({"M1": {"Vu": 1}, "M2": {"Vu": 2}}));
        let filas = por_nombre.filas().unwrap();
        assert_eq!((filas[1].0.as_str(), filas.len()), ("M2", 2));
        assert!(d.filas().is_none(), "mezcla grupos y listas");
        assert!(d.buscar(&["M3", "Vu"]).unwrap().filas().is_none());
    }
}
