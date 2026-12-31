//! Apoyo compartido por las pruebas unitarias de las verificaciones.

use super::numeros::PREFIJO_MALFORMADA;
use serde_json::Value;

/// Valor que, puesto en `con`, borra la clave en vez de asignarla.
pub(crate) const QUITAR: &str = "(quitar)";

/// Copia de `base` con cada ruta (puntero JSON) de `cambios` puesta en su valor.
pub(crate) fn con(base: &Value, cambios: &Value) -> Value {
    let mut copia = base.clone();
    for (ruta, valor) in cambios.as_object().expect("cambios es un objeto") {
        let (padre, clave) = ruta.rsplit_once('/').expect("ruta con /");
        match copia.pointer_mut(padre).expect("existe el padre") {
            Value::Object(objeto) if valor == QUITAR => drop(objeto.remove(clave)),
            Value::Object(objeto) => drop(objeto.insert(clave.to_owned(), valor.clone())),
            Value::Array(lista) => lista[clave.parse::<usize>().expect("indice")] = valor.clone(),
            _ => panic!("la ruta {ruta} no lleva a un contenedor"),
        }
    }
    copia
}

pub(crate) fn es_malformada(resultado: &Value) -> bool {
    let filas = resultado["chequeos"].as_array().expect("chequeos");
    let motivo = |c: &Value| {
        c["motivo"]
            .as_str()
            .map(|m| m.starts_with(PREFIJO_MALFORMADA))
    };
    filas.iter().any(|c| motivo(c) == Some(true))
}

/// Qué se espera de un caso: el veredicto y si la entrada cuenta como malformada.
pub(crate) type Esperado = (&'static str, bool);
pub(crate) const INCOMPLETO: Esperado = ("INCOMPLETO", false);
pub(crate) const MALFORMADA: Esperado = ("INCOMPLETO", true);

/// Corre `motor` sobre `base` con cada grupo de cambios y compara con lo esperado.
pub(crate) fn comprobar(motor: fn(&Value) -> Value, base: &Value, casos: &[(Value, Esperado)]) {
    for (cambios, (veredicto, malformada)) in casos {
        let resultado = motor(&con(base, cambios));
        assert_eq!(super::veredicto(&resultado), Some(*veredicto), "{cambios}");
        assert_eq!(es_malformada(&resultado), *malformada, "{cambios}");
    }
}
