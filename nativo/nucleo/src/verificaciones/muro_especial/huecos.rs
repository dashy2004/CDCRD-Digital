//! La entrada sin lo que el formulario deja en blanco.
//!
//! El formulario guarda cada campo vacío como nulo dentro de su objeto. Al motor le importa
//! si un objeto está o no: un `nivel` con todo en nulo pediría su cota, y un renglón en blanco
//! de una tabla pediría sus datos. Aquí se quitan los objetos y renglones que solo traen
//! nulos. Lo que llegó vacío de origen (`{}` o `[]`) se deja: `concentrado: []` declara que
//! no hay acero concentrado.

use serde_json::{Map, Value};

/// El valor podado, o `None` si era un objeto o una lista que quedó sin nada que decir.
fn podar(valor: &Value) -> Option<Value> {
    match valor {
        Value::Object(objeto) if !objeto.is_empty() => {
            let podado: Map<String, Value> = objeto
                .iter()
                .filter_map(|(clave, hijo)| Some((clave.clone(), podar(hijo)?)))
                .collect();
            let dice_algo = podado.values().any(|hijo| !hijo.is_null());
            dice_algo.then_some(Value::Object(podado))
        }
        Value::Array(lista) if !lista.is_empty() => {
            let podada: Vec<Value> = lista.iter().filter_map(podar).collect();
            (!podada.is_empty()).then_some(Value::Array(podada))
        }
        otro => Some(otro.clone()),
    }
}

/// La entrada sin los objetos y renglones que solo traen nulos.
pub(in crate::verificaciones) fn sin_huecos(entrada: &Value) -> Value {
    match entrada {
        Value::Object(_) => podar(entrada).unwrap_or_else(|| Value::Object(Map::new())),
        otro => otro.clone(),
    }
}

#[cfg(test)]
mod pruebas {
    use super::sin_huecos;
    use serde_json::json;

    #[test]
    fn quita_lo_que_solo_trae_nulos_y_deja_lo_vacio_de_origen() {
        let entrada = json!({
            "id": "M-1",
            "nivel": {"cota": null, "fuente": null},
            "borde": {"metodo": "esfuerzo", "extremo_1": {"elemento": {"b": null}}},
            "seccion": {"concentrado": [], "ala_1": {"espesor": null}},
            "seccion_critica": {"combinaciones": [{"id": null, "Pu": null}], "Mu": 5},
            "flexocompresion": {},
        });
        let esperada = json!({
            "id": "M-1",
            "borde": {"metodo": "esfuerzo"},
            "seccion": {"concentrado": []},
            "seccion_critica": {"Mu": 5},
            "flexocompresion": {},
        });
        assert_eq!(sin_huecos(&entrada), esperada);
        assert_eq!(sin_huecos(&json!({"muro": {"lw": null}})), json!({}));
        assert_eq!(sin_huecos(&json!([1])), json!([1]));
    }
}
