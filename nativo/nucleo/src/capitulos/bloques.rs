//! Del JSON de un capítulo a sus bloques, con todo lo que esté mal anotado.

use std::path::Path;

use serde_json::{Map, Value};

use super::citas::llano;
use super::lector::Lector;
use super::{Bloque, Capitulo, Clase, Figura, Lugar, Tramo};

/// Ancho útil de la página; una figura no puede pedir más.
const ANCHO_MAXIMO_CM: f64 = 17.2;
const ANCHO_DE_FIGURA_CM: f64 = 14.0;

/// Clases de bloque, por la clave que los nombra.
const CLASES: [&str; 10] = [
    "seccion",
    "subseccion",
    "parrafo",
    "lista",
    "nota",
    "aviso",
    "ecuacion",
    "figura",
    "tabla",
    "ejemplo",
];

pub(super) type Objeto = Map<String, Value>;

/// Anota las claves de `objeto` que no están entre las admitidas: suelen ser erratas.
pub(super) fn sobran(l: &mut Lector, objeto: &Objeto, admitidas: &[&str], de: &str) {
    for clave in objeto.keys().filter(|k| !admitidas.contains(&k.as_str())) {
        l.error(format!(
            "{de} no tiene «{clave}»; admite: {}",
            admitidas.join(", ")
        ));
    }
}

/// El texto de `clave`, con sus marcas cambiadas. Un número vale como texto.
pub(super) fn texto(l: &mut Lector, objeto: &Objeto, clave: &str) -> Option<String> {
    match objeto.get(clave)? {
        Value::Null => None,
        Value::String(s) => Some(l.sustituir(s)),
        Value::Number(n) => Some(l.formato.tal_cual(&n.to_string())),
        otro => {
            l.error(format!("«{clave}» debe ser un texto y llegó {otro}"));
            None
        }
    }
}

/// Como `texto`, pero si falta o queda vacío es un error.
pub(super) fn texto_obligado(l: &mut Lector, objeto: &Objeto, clave: &str, de: &str) -> String {
    let antes = l.errores.len();
    match texto(l, objeto, clave) {
        Some(t) if !t.trim().is_empty() => t,
        _ => {
            if l.errores.len() == antes {
                l.error(format!("falta «{clave}» en {de}"));
            }
            String::new()
        }
    }
}

/// El texto de `clave` con su formato, citas y fórmulas. Sin él, ningún tramo.
pub(super) fn con_formato(l: &mut Lector, objeto: &Objeto, clave: &str) -> Vec<Tramo> {
    match objeto.get(clave) {
        None | Some(Value::Null) => Vec::new(),
        Some(Value::String(s)) => l.tramos(s),
        Some(Value::Number(n)) => vec![Tramo::texto(l.formato.tal_cual(&n.to_string()))],
        Some(otro) => {
            l.error(format!("«{clave}» debe ser un texto y llegó {otro}"));
            Vec::new()
        }
    }
}

/// Un título, que es obligatorio: como se escribe y, sin formato, como se nombra en los
/// mensajes.
pub(super) fn titulo_obligado(
    l: &mut Lector,
    objeto: &Objeto,
    clave: &str,
    de: &str,
) -> (String, Vec<Tramo>) {
    let antes = l.errores.len();
    let tramos = con_formato(l, objeto, clave);
    let texto = llano(&tramos);
    if texto.trim().is_empty() && l.errores.len() == antes {
        l.error(format!("falta «{clave}» en {de}"));
    }
    (texto, tramos)
}

pub(super) fn clave_de(l: &mut Lector, objeto: &Objeto, clase: Clase) -> Option<String> {
    let clave = match objeto.get("clave")? {
        Value::String(s) => s.trim().to_owned(),
        otro => {
            l.error(format!("«clave» debe ser un texto y llegó {otro}"));
            return None;
        }
    };
    l.declarar(&clave, clase);
    Some(clave)
}

pub(super) fn capitulo(
    l: &mut Lector,
    v: &Value,
    archivo: &str,
    carpeta: &Path,
) -> Option<Capitulo> {
    l.en(archivo);
    let Some(objeto) = v.as_object() else {
        l.error("el capítulo debe ser un objeto con «titulo» y «contenido»");
        return None;
    };
    let admitidas = ["titulo", "numero", "lugar", "estado", "contenido"];
    sobran(l, objeto, &admitidas, "el capítulo");
    let (titulo, titulo_escrito) = titulo_obligado(l, objeto, "titulo", "el capítulo");
    let numero = match objeto.get("numero") {
        None | Some(Value::Null) => None,
        Some(v) => match v
            .as_u64()
            .and_then(|n| u32::try_from(n).ok())
            .filter(|n| *n > 0)
        {
            Some(n) => Some(n),
            None => {
                l.error(format!(
                    "«numero» es el número del capítulo, un entero desde 1, y llegó {v}"
                ));
                None
            }
        },
    };
    let lugar = match objeto.get("lugar").map(|v| v.as_str().unwrap_or("?")) {
        None | Some("despues_de_edificio") => Lugar::DespuesDeEdificio,
        Some("antes_de_edificio") => Lugar::AntesDeEdificio,
        Some("despues_de_proyecto") => Lugar::DespuesDeProyecto,
        Some("al_final") => Lugar::AlFinal,
        Some(_) => {
            l.error(
                "«lugar» es despues_de_proyecto, antes_de_edificio, despues_de_edificio o al_final",
            );
            Lugar::DespuesDeEdificio
        }
    };
    let provisional = match objeto.get("estado").map(|v| v.as_str().unwrap_or("?")) {
        None | Some("" | "definitivo") => false,
        Some("provisional") => true,
        Some(_) => {
            l.error("«estado» es provisional o definitivo");
            false
        }
    };
    let contenido = match objeto.get("contenido") {
        Some(Value::Array(a)) => a.as_slice(),
        _ => {
            l.error("al capítulo le falta «contenido», la lista de sus bloques");
            &[]
        }
    };
    let (mut bloques, mut con_seccion) = (Vec::new(), false);
    for (i, b) in contenido.iter().enumerate() {
        let n = i + 1;
        l.en(format!(
            "{archivo}, capítulo «{titulo}», bloque {n}{}",
            rotulo(b)
        ));
        let Some(bloque) = bloque(l, b) else { continue };
        match bloque {
            Bloque::Seccion(_) => con_seccion = true,
            Bloque::Subseccion(_) if !con_seccion => {
                l.error("una subsección necesita antes una sección en el mismo capítulo");
            }
            _ => {}
        }
        bloques.push(bloque);
    }
    Some(Capitulo {
        titulo,
        titulo_escrito,
        numero,
        lugar,
        provisional,
        bloques,
        archivo: archivo.to_owned(),
        carpeta: carpeta.to_path_buf(),
    })
}

/// La clase del bloque y su título, para que los mensajes digan cuál es.
fn rotulo(b: &Value) -> String {
    let Some((clase, contenido)) = b
        .as_object()
        .and_then(|o| CLASES.iter().find_map(|c| Some((*c, o.get(*c)?))))
    else {
        return String::new();
    };
    match contenido.get("titulo").and_then(Value::as_str) {
        Some(titulo) => format!(" ({clase} «{titulo}»)"),
        None => format!(" ({clase})"),
    }
}

/// El texto corriente de un párrafo, una nota, un aviso o una lista. Puede hablar de lo que
/// cumple, pero eso queda anotado: el programa no lo comprobó.
fn corriente(l: &mut Lector, escrito: &str) -> Vec<Tramo> {
    let tramos = l.tramos(escrito);
    l.avisar_si_afirma_que_cumple(&llano(&tramos));
    tramos
}

fn bloque(l: &mut Lector, v: &Value) -> Option<Bloque> {
    let objeto = match v {
        Value::String(s) => return Some(Bloque::Parrafo(corriente(l, s))),
        Value::Object(o) => o,
        otro => {
            l.error(format!(
                "un bloque es un objeto como {{\"parrafo\": \"…\"}} y llegó {otro}"
            ));
            return None;
        }
    };
    let presentes: Vec<&str> = CLASES
        .iter()
        .copied()
        .filter(|c| objeto.contains_key(*c))
        .collect();
    let [clase] = presentes.as_slice() else {
        let llaves: Vec<&str> = objeto.keys().map(String::as_str).collect();
        l.error(format!(
            "no se sabe qué bloque es el que lleva «{}»; cada bloque lleva una sola de estas claves: {}",
            llaves.join("», «"),
            CLASES.join(", ")
        ));
        return None;
    };
    let contenido = &objeto[*clase];
    let admitidas: &[&str] = match *clase {
        "ecuacion" => &["ecuacion", "numero", "clave"],
        "figura" | "tabla" | "ejemplo" => &[clase, "clave"],
        _ => std::slice::from_ref(clase),
    };
    sobran(l, objeto, admitidas, &format!("el bloque «{clase}»"));
    let texto = |l: &mut Lector| match contenido {
        Value::String(s) => Some(s.as_str()),
        otro => {
            l.error(format!("«{clase}» debe ser un texto y llegó {otro}"));
            None
        }
    };
    match *clase {
        "lista" => lista(l, contenido),
        "figura" | "tabla" | "ejemplo" => {
            let interior = con_clave(l, objeto, contenido, clase)?;
            match *clase {
                "figura" => figura(l, &interior),
                "tabla" => l.tabla(&interior).map(Bloque::Tabla),
                _ => l.ejemplo(&interior).map(|e| Bloque::Ejemplo(Box::new(e))),
            }
        }
        _ => {
            let t = texto(l)?;
            match *clase {
                "seccion" => Some(Bloque::Seccion(l.tramos(t))),
                "subseccion" => Some(Bloque::Subseccion(l.tramos(t))),
                "parrafo" => Some(Bloque::Parrafo(corriente(l, t))),
                "nota" => Some(Bloque::Nota(corriente(l, t))),
                "aviso" => Some(Bloque::Aviso(corriente(l, t))),
                _ => ecuacion(l, objeto, t),
            }
        }
    }
}

/// El objeto del bloque, con la `clave` que se haya escrito a su lado en vez de dentro.
fn con_clave(l: &mut Lector, bloque: &Objeto, contenido: &Value, clase: &str) -> Option<Objeto> {
    let Some(objeto) = contenido.as_object() else {
        l.error(format!("«{clase}» debe ser un objeto y llegó {contenido}"));
        return None;
    };
    let mut objeto = objeto.clone();
    if let Some(clave) = bloque.get("clave") {
        if objeto.insert("clave".into(), clave.clone()).is_some() {
            l.error("la clave está escrita dos veces, dentro y fuera del bloque");
        }
    }
    Some(objeto)
}

fn lista(l: &mut Lector, contenido: &Value) -> Option<Bloque> {
    let Some(elementos) = contenido.as_array().filter(|a| !a.is_empty()) else {
        l.error("«lista» debe ser una lista de textos con al menos uno");
        return None;
    };
    let mut textos = Vec::new();
    for e in elementos {
        match e {
            Value::String(s) => textos.push(corriente(l, s)),
            otro => l.error(format!(
                "cada elemento de la lista es un texto y llegó {otro}"
            )),
        }
    }
    Some(Bloque::Lista(textos))
}

fn ecuacion(l: &mut Lector, objeto: &Objeto, fuente: &str) -> Option<Bloque> {
    let clave = clave_de(l, objeto, Clase::Ecuacion);
    let numerada = match objeto.get("numero") {
        None | Some(Value::Null) => clave.is_some(),
        Some(Value::Bool(b)) => *b,
        Some(otro) => {
            l.error(format!("«numero» es true o false y llegó {otro}"));
            false
        }
    };
    if clave.is_some() && !numerada {
        l.error("una ecuación con clave se cita por su número: quite «numero»: false o la clave");
    }
    Some(Bloque::Ecuacion {
        formula: l.formula(fuente)?,
        numerada,
        clave,
    })
}

fn figura(l: &mut Lector, objeto: &Objeto) -> Option<Bloque> {
    sobran(
        l,
        objeto,
        &["ruta", "titulo", "ancho_cm", "fuente", "clave"],
        "la figura",
    );
    let ancho_cm = match objeto.get("ancho_cm") {
        None | Some(Value::Null) => ANCHO_DE_FIGURA_CM,
        Some(v) => match v.as_f64().filter(|a| *a > 0.0 && *a <= ANCHO_MAXIMO_CM) {
            Some(a) => a,
            None => {
                l.error(format!(
                    "«ancho_cm» va de más de 0 a {ANCHO_MAXIMO_CM}, el ancho útil de la página, y llegó {v}"
                ));
                ANCHO_DE_FIGURA_CM
            }
        },
    };
    let ruta = texto_obligado(l, objeto, "ruta", "la figura");
    let (titulo, titulo_escrito) = titulo_obligado(l, objeto, "titulo", "la figura");
    Some(Bloque::Figura(Figura {
        ruta,
        titulo,
        titulo_escrito,
        ancho_cm,
        fuente: con_formato(l, objeto, "fuente"),
        clave: clave_de(l, objeto, Clase::Figura),
    }))
}
