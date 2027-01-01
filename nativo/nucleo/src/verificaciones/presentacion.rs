//! Los resultados tal como se leen: en la ventana y en la memoria.
//!
//! Los motores escriben sin tildes, igual que los de Python, para poder compararlos texto a
//! texto. Las tildes se ponen aquí, al mostrar.

use std::collections::BTreeMap;

use serde_json::Value;

use super::veredicto;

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
            .map_or_else(|| FALTA.to_owned(), relacion),
        estado: c["estado"].as_str().unwrap_or("INCOMPLETO").to_owned(),
        clausula: con_exponentes(&texto("clausula").unwrap_or_default()),
        notas: [
            texto("motivo"),
            texto("nota"),
            texto("supuesto_acero"),
            factor,
            presente,
        ]
        .into_iter()
        .flatten()
        .collect(),
    }
}

/// Tres decimales, o los que hagan falta para que un exceso no se lea como 1.000.
fn relacion(r: f64) -> String {
    let corta = format!("{r:.3}");
    if r > 1.0 && corta == "1.000" {
        format!("{r:.6}")
    } else {
        corta
    }
}

const PROHIBIDO: &str = "PROHIBIDO";

/// Lo que no cumple, por su nombre, aunque el veredicto del conjunto diga otra cosa.
pub fn incumplidos(resultado: &Value) -> Vec<String> {
    let filas = renglones(resultado)
        .into_iter()
        .filter(|f| f.estado == "NO CUMPLE")
        .map(|f| f.nombre);
    let hallazgos = resultado["hallazgos"].as_array().into_iter().flatten();
    let prohibidos = hallazgos
        .filter(|h| h["nivel"] == PROHIBIDO)
        .filter_map(|h| h["clausula"].as_str())
        .map(|c| format!("condición prohibida por {c}"));
    filas.chain(prohibidos).collect()
}

/// El veredicto como se muestra. A un INCOMPLETO se le añade si algo ya no cumple: los motores
/// dan prioridad a lo que falta, y ese incumplimiento no se vería.
pub fn conclusion(resultado: &Value) -> String {
    let v = veredicto(resultado).unwrap_or("INCOMPLETO");
    if v == "INCOMPLETO" && !incumplidos(resultado).is_empty() {
        format!("{v}, con puntos que no cumplen")
    } else {
        v.to_owned()
    }
}

/// Lo que la verificación `tipo` no revisa aunque dé CUMPLE.
pub fn limites(tipo: &str) -> &'static [&'static str] {
    match tipo {
        "zapata" => &[
            "La excentricidad se revisa en cada sentido por separado, no en los dos a la vez.",
            "Con sismo se revisa la presión, no la excentricidad.",
            "No se revisa el acero mínimo junto a la columna con cortante alto (Volumen I, T5 5.8.15.2).",
            "No se revisan deslizamiento, vuelco, aplastamiento ni asentamientos.",
        ],
        "muro-especial" => &super::muro_especial::NO_COMPRUEBA,
        _ => &[],
    }
}

/// Cada verificación identifica sus chequeos con campos distintos; se unen los que traiga.
fn nombre(c: &Value) -> String {
    const CLAVES: [&str; 6] = [
        "chequeo",
        "tipo",
        "piso",
        "direccion",
        "caso",
        "comparacion",
    ];
    let partes: Vec<String> = CLAVES
        .iter()
        .filter_map(|k| suelto(&c[*k]).map(|v| (*k, v)))
        .map(|(k, v)| match k {
            "direccion" => format!("dirección {v}"),
            "piso" => format!("piso {v}"),
            "caso" => v, // lo escribió el usuario
            _ => con_tildes(&v),
        })
        .collect();
    if partes.is_empty() {
        "Entrada".to_owned()
    } else {
        con_exponentes(&partes.join(" · "))
    }
}

/// Texto o número escrito por el usuario; `None` si no hay nada que enseñar.
fn suelto(v: &Value) -> Option<String> {
    match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// Mayor CIT de cada dirección con su clasificación.
fn clasificaciones(resultado: &Value) -> Vec<String> {
    let por_direccion = resultado["CIT_por_direccion"].as_object();
    por_direccion
        .into_iter()
        .flatten()
        .filter_map(|(direccion, m)| {
            let clase = m["clasificacion"].as_str()?.to_lowercase();
            let cit = m["CIT"].as_f64()?;
            Some(format!("CIT en {direccion}: {cit:.3}, {clase}."))
        })
        .collect()
}

/// Renglones que el motor dejó fuera, agrupados por motivo.
fn descartados(resultado: &Value) -> Vec<String> {
    const MUESTRA: usize = 5;
    let mut grupos: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for d in resultado["descartados"].as_array().into_iter().flatten() {
        let motivo = d["motivo"].as_str().unwrap_or_default();
        grupos.entry(motivo).or_default().push(nombre(d));
    }
    grupos
        .into_iter()
        .map(|(motivo, nombres)| {
            let resto = match nombres.len().saturating_sub(MUESTRA) {
                0 => String::new(),
                n => format!(" y {n} más"),
            };
            format!(
                "Renglones sin usar, {}: {}{resto}.",
                con_tildes(motivo),
                nombres[..nombres.len().min(MUESTRA)].join("; ")
            )
        })
        .collect()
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
        .chain(clasificaciones(resultado))
        .chain(descartados(resultado))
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
const PALABRAS: [(&str, &str); 60] = [
    ("critico", "crítico"),
    ("declaro", "declaró"),
    ("llego", "llegó"),
    ("perimetro", "perímetro"),
    ("renglon", "renglón"),
    ("sismica", "sísmica"),
    ("traccion", "tracción"),
    ("ultimo", "último"),
    ("unico", "único"),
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

/// Pone las tildes que los motores omiten, palabra por palabra. Una clave con guiones bajos
/// cuenta como una sola palabra y queda igual.
pub fn con_tildes(texto: &str) -> String {
    let mut salida = String::with_capacity(texto.len() + 8);
    let mut resto = texto;
    while !resto.is_empty() {
        let de_palabra = |c: char| c.is_alphanumeric() || c == '_';
        let es_palabra = resto.starts_with(de_palabra);
        let corte = resto
            .find(|c: char| de_palabra(c) != es_palabra)
            .unwrap_or(resto.len());
        let (trozo, sigue) = resto.split_at(corte);
        salida.push_str(&palabra(trozo));
        resto = sigue;
    }
    salida
        .replace("no esta definida", "no está definida")
        .replace("esta presente", "está presente")
        .replace("esta fuera", "está fuera")
        .replace("columna esta a", "columna está a")
        .replace("no esta centrada", "no está centrada")
        .replace("este controlado", "esté controlado")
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
        assert_eq!(
            con_tildes("No se declaro si la columna esta a 1 m"),
            "No se declaró si la columna está a 1 m"
        );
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
    fn un_incumplimiento_no_se_tapa_con_lo_que_falta() {
        // Cortante: X no cumple y falta Y.
        let mut e = ejemplo("cortante-dinamico").unwrap();
        e["direcciones"].as_array_mut().unwrap().truncate(1);
        let r = verificar("cortante-dinamico", &e).unwrap();
        assert_eq!(veredicto(&r), Some("INCOMPLETO"));
        assert_eq!(conclusion(&r), "INCOMPLETO, con puntos que no cumplen");
        assert!(!incumplidos(&r).is_empty());
        // Torsión: extrema prohibida, sin la excentricidad accidental.
        let r = verificar(
            "irregularidad-torsional",
            &json!({"cds": "D", "derivas": [{"piso": 1, "caso": "Ex", "direccion": "X",
                                             "d_max": 1.5, "d_prom": 1.0}]}),
        )
        .unwrap();
        assert_eq!(conclusion(&r), "INCOMPLETO, con puntos que no cumplen");
        assert!(notas(&r).iter().any(|n| n.contains("CIT en X: 1.500")));
    }

    #[test]
    fn dice_que_renglones_no_uso_y_en_que_piso() {
        let r = verificar(
            "irregularidad-torsional",
            &json!({"cds": "B", "derivas": [{"piso": 2, "caso": "Sismo X", "direccion": "X",
                                             "d_max": 1.5, "d_prom": 1.0}]}),
        )
        .unwrap();
        let sin_usar = notas(&r)
            .into_iter()
            .find(|n| n.starts_with("Renglones sin usar"));
        assert!(sin_usar.unwrap().contains("piso 2 · dirección X · Sismo X"));
    }

    #[test]
    fn un_exceso_minimo_no_se_lee_como_uno() {
        assert_eq!(relacion(1.000_04), "1.000040");
        assert_eq!(relacion(1.0), "1.000");
        assert_eq!(relacion(0.9999), "1.000");
        assert_eq!(con_tildes("periodo_limite_2_10_8"), "periodo_limite_2_10_8");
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
