//! Los resultados tal como se leen: en la ventana y en la memoria.
//!
//! Los motores escriben sin tildes, igual que los de Python, para poder compararlos texto a
//! texto. Las tildes se ponen aquí, al mostrar.

use serde_json::Value;

const FALTA: &str = "—";

/// Un chequeo listo para mostrar.
#[derive(Debug, Clone, PartialEq)]
pub struct Renglon {
    pub nombre: String,
    pub demanda: String,
    pub capacidad: String,
    pub relacion: String,
    pub estado: String,
    pub clausula: String,
    pub notas: Vec<String>,
}

pub fn renglones(resultado: &Value) -> Vec<Renglon> {
    let chequeos = resultado["chequeos"].as_array();
    chequeos.into_iter().flatten().map(renglon).collect()
}

fn renglon(c: &Value) -> Renglon {
    let unidad = match c["unidad"].as_str() {
        None | Some("fraccion") => String::new(),
        Some(u) => format!(" {}", con_exponentes(u)),
    };
    let medida = |k: &str| {
        c[k].as_f64()
            .map_or_else(|| FALTA.to_owned(), |v| format!("{}{unidad}", cifra(v)))
    };
    let texto = |k: &str| c[k].as_str().map(con_tildes);
    let factor = c["factor_requerido"]
        .as_f64()
        .filter(|f| *f > 1.0)
        .map(|f| format!("Multiplicar las fuerzas del análisis modal por {f:.3}."));
    let presente = (c["presente"] == true).then(|| "La irregularidad está presente.".to_owned());
    Renglon {
        nombre: nombre(c),
        demanda: medida("demanda"),
        capacidad: medida("capacidad"),
        relacion: c["ratio"]
            .as_f64()
            .map_or_else(|| FALTA.to_owned(), |r| format!("{r:.3}")),
        estado: c["estado"].as_str().unwrap_or("INCOMPLETO").to_owned(),
        clausula: con_exponentes(&texto("clausula").unwrap_or_default()),
        notas: [texto("motivo"), texto("nota"), factor, presente]
            .into_iter()
            .flatten()
            .collect(),
    }
}

/// Cada verificación identifica sus chequeos con campos distintos; se unen los que traiga.
fn nombre(c: &Value) -> String {
    let partes: Vec<String> = ["chequeo", "tipo", "piso", "direccion", "caso"]
        .iter()
        .filter_map(|k| c[*k].as_str().map(|v| (*k, v)))
        .map(|(k, v)| match k {
            "direccion" => format!("dirección {v}"),
            "piso" | "caso" => v.to_owned(), // los escribió el usuario
            _ => con_tildes(v),
        })
        .collect();
    if partes.is_empty() {
        "Entrada".to_owned()
    } else {
        con_exponentes(&partes.join(" · "))
    }
}

/// Lo que el resultado dice en conjunto: avisos, requisitos que quedan y conclusión.
pub fn notas(resultado: &Value) -> Vec<String> {
    let nota = resultado["nota"].as_str().map(con_tildes);
    let avisos = resultado["avisos"].as_array().into_iter().flatten();
    let hallazgos = resultado["hallazgos"].as_array().into_iter().flatten();
    let presentes: Vec<&str> = resultado["irregularidades_presentes"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    nota.into_iter()
        .chain(avisos.filter_map(Value::as_str).map(con_tildes))
        .chain(hallazgos.filter_map(|h| {
            let texto = con_tildes(h["texto"].as_str()?);
            Some(match h["clausula"].as_str() {
                Some(c) => format!("{texto} ({})", con_tildes(c)),
                None => texto,
            })
        }))
        .chain(
            (!presentes.is_empty())
                .then(|| format!("Irregularidades presentes: {}.", presentes.join(", "))),
        )
        .collect()
}

/// Cuatro cifras significativas, sin perder la parte entera.
fn cifra(v: f64) -> String {
    if v == 0.0 {
        return "0".to_owned();
    }
    let orden = v.abs().log10().floor();
    let decimales = (3.0 - orden).clamp(0.0, 6.0) as usize;
    format!("{v:.decimales$}")
}

fn con_exponentes(s: &str) -> String {
    s.replace("mm2", "mm²").replace("/m2", "/m²")
}

/// Palabras de los motores que llevan tilde o eñe. No incluye las que cambian de sentido con
/// ella («esta», «calculo», «aplico»).
const PALABRAS: [(&str, &str); 51] = [
    ("amplificacion", "amplificación"),
    ("analisis", "análisis"),
    ("categoria", "categoría"),
    ("categorias", "categorías"),
    ("clasificacion", "clasificación"),
    ("clausula", "cláusula"),
    ("comparacion", "comparación"),
    ("concentracion", "concentración"),
    ("condicion", "condición"),
    ("critica", "crítica"),
    ("demas", "demás"),
    ("dinamico", "dinámico"),
    ("direccion", "dirección"),
    ("diseno", "diseño"),
    ("division", "división"),
    ("excepcion", "excepción"),
    ("flexion", "flexión"),
    ("fraccion", "fracción"),
    ("geometria", "geometría"),
    ("hormigon", "hormigón"),
    ("interpretacion", "interpretación"),
    ("invalida", "inválida"),
    ("invalido", "inválido"),
    ("invalidos", "inválidos"),
    ("limite", "límite"),
    ("lineas", "líneas"),
    ("mamposteria", "mampostería"),
    ("maquina", "máquina"),
    ("maxima", "máxima"),
    ("minima", "mínima"),
    ("minimo", "mínimo"),
    ("ningun", "ningún"),
    ("nucleo", "núcleo"),
    ("numerica", "numérica"),
    ("numerico", "numérico"),
    ("numero", "número"),
    ("porticos", "pórticos"),
    ("posicion", "posición"),
    ("presion", "presión"),
    ("prohibicion", "prohibición"),
    ("raiz", "raíz"),
    ("seccion", "sección"),
    ("segun", "según"),
    ("tambien", "también"),
    ("titulo", "título"),
    ("torsion", "torsión"),
    ("utiles", "útiles"),
    ("valido", "válido"),
    ("tamano", "tamaño"),
    ("verificacion", "verificación"),
    ("vacio", "vacío"),
];

/// Pone las tildes que los motores omiten, palabra por palabra.
pub fn con_tildes(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len() + 8);
    let mut resto = texto;
    while !resto.is_empty() {
        let es_palabra = resto.starts_with(char::is_alphanumeric);
        let corte = resto
            .find(|c: char| c.is_alphanumeric() != es_palabra)
            .unwrap_or(resto.len());
        let (trozo, sigue) = resto.split_at(corte);
        salida.push_str(&palabra(trozo));
        resto = sigue;
    }
    salida
        .replace("no esta definida", "no está definida")
        .replace("pendiente de Emil", "pendiente del ingeniero responsable")
}

fn palabra(p: &str) -> String {
    let minusculas = p.to_lowercase();
    let Some((_, con)) = PALABRAS.iter().find(|(sin, _)| *sin == minusculas) else {
        return p.to_owned();
    };
    if p == minusculas {
        (*con).to_owned()
    } else if p.chars().all(char::is_uppercase) {
        con.to_uppercase()
    } else {
        let mut letras = con.chars();
        letras
            .next()
            .map(|c| c.to_uppercase().chain(letras).collect())
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::verificaciones::{ejemplo, verificar, NOMBRES};
    use serde_json::json;

    #[test]
    fn pone_tildes_sin_tocar_lo_demas() {
        assert_eq!(
            con_tildes("Presion de contacto en direccion X; SECCION critica (As_min)"),
            "Presión de contacto en dirección X; SECCIÓN crítica (As_min)"
        );
        assert_eq!(con_tildes("esta zapata"), "esta zapata");
        assert_eq!(con_tildes(""), "");
    }

    #[test]
    fn cada_ejemplo_da_renglones_con_nombre_y_clausula() {
        for nombre in NOMBRES {
            let r = verificar(nombre, &ejemplo(nombre).unwrap()).unwrap();
            let filas = renglones(&r);
            assert!(!filas.is_empty(), "{nombre}");
            for f in filas {
                assert!(
                    f.nombre != "Entrada" && !f.clausula.is_empty(),
                    "{nombre}: {f:?}"
                );
            }
        }
    }

    #[test]
    fn reune_los_requisitos_y_los_avisos() {
        let r = json!({"nota": "Es admisible.", "avisos": ["Falta seccion."],
            "hallazgos": [{"texto": "Con torsion.", "clausula": "T2"}],
            "irregularidades_presentes": ["V-1", "V-2"]});
        assert_eq!(
            notas(&r),
            [
                "Es admisible.",
                "Falta sección.",
                "Con torsión. (T2)",
                "Irregularidades presentes: V-1, V-2."
            ]
        );
    }

    #[test]
    fn las_cifras_conservan_la_parte_entera() {
        assert_eq!(cifra(982.4526), "982.5");
        assert_eq!(cifra(70000.0), "70000");
        assert_eq!(cifra(0.010604), "0.01060");
        assert_eq!(cifra(0.0), "0");
    }

    #[test]
    fn dice_cuanto_hay_que_escalar_el_cortante() {
        let r = verificar("cortante-dinamico", &ejemplo("cortante-dinamico").unwrap()).unwrap();
        let filas = renglones(&r);
        assert_eq!(
            filas[0].notas,
            ["Multiplicar las fuerzas del análisis modal por 1.250."]
        );
        assert!(filas[1].notas.is_empty());
    }
}
