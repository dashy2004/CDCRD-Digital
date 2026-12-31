//! Las hojas «Espesor …» y «Carga …» de cada nivel, y su cruce con el listado de diseño.

use serde_json::{json, Map, Value};

use super::celda::{entero_como_texto, recortar, Celda, Hoja};
use super::rotulos::{en, norma, normalizar, rotulos};
use super::{error, Libro};
use crate::Resultado;

/// Dos luces «iguales» escritas con dos decimales.
const TOLERANCIA_LUZ: f64 = 0.011; // m
const RAYA: &str = "—";

/// Fila de encabezado de una tabla de losas: su índice y `(encabezado, columna)`.
struct Encabezado {
    fila: usize,
    columnas: Vec<(String, usize)>,
}

impl Encabezado {
    /// La primera fila que rotula LOSA y Lx. Si un encabezado se repite, vale el primero.
    fn buscar(hoja: &Hoja, nombre: &str) -> Resultado<Self> {
        for (fila, celdas) in hoja.iter().enumerate() {
            let mut columnas: Vec<(String, usize)> = Vec::new();
            for (c, v) in celdas.iter().enumerate() {
                if v.texto().is_none() {
                    continue;
                }
                let rotulo = norma(v);
                if !columnas.iter().any(|(k, _)| *k == rotulo) {
                    columnas.push((rotulo, c));
                }
            }
            let hay_lx = columnas
                .iter()
                .any(|(k, _)| k.split(' ').next() == Some("lx"));
            if hay_lx && columnas.iter().any(|(k, _)| k == "losa") {
                return Ok(Self { fila, columnas });
            }
        }
        Err(error(format!(
            "la hoja «{nombre}» no tiene el encabezado LOSA / Lx"
        )))
    }

    /// Primera columna cuyo encabezado empieza por alguno de los prefijos.
    fn columna(&self, prefijos: &[&str]) -> Option<usize> {
        prefijos.iter().find_map(|p| {
            self.columnas
                .iter()
                .find(|(k, _)| k.starts_with(p))
                .map(|(_, c)| *c)
        })
    }

    fn losa(&self) -> usize {
        self.columnas
            .iter()
            .find(|(k, _)| k == "losa")
            .map_or(0, |(_, c)| *c)
    }
}

/// `"%.2f"` si la celda es un número; una raya si no.
fn dos(celda: &Celda) -> String {
    celda
        .numero()
        .map_or_else(|| RAYA.to_owned(), |x| format!("{x:.2}"))
}

/// Si las celdas pedidas son números; se detiene en la primera que no lo es.
fn son_numeros(fila: &[Celda], columnas: &[usize], hoja: &str) -> Resultado<bool> {
    for &c in columnas {
        if en(fila, c, hoja)?.numero().is_none() {
            return Ok(false);
        }
    }
    Ok(true)
}

fn id_de_losa(celda: &Celda) -> String {
    celda.numero().map(entero_como_texto).unwrap_or_default()
}

/// Cantidad de losas que declara la hoja; `null` si la celda junto al rótulo no es un número.
fn declaradas(hoja: &Hoja, nombre: &str) -> Resultado<Value> {
    let cantidad = rotulos(hoja, "Cant. de Losas")
        .next()
        .and_then(|(r, c)| hoja[r].get(c + 1)?.numero());
    match cantidad {
        None => Ok(Value::Null),
        Some(x) if x.abs() < i64::MAX as f64 => Ok(Value::from(x.trunc() as i64)),
        Some(_) => Err(error(format!(
            "la hoja «{nombre}» declara una cantidad de losas fuera de rango"
        ))),
    }
}

/// Hoja «Espesor …»: una fila por losa con luces, condición y espesor calculado y adoptado.
pub fn espesores_de(hoja: &Hoja, nombre: &str) -> Resultado<Value> {
    leer_espesores(hoja, nombre, None)
}

/// Como `espesores_de`, con `exactos` en cada losa: el espesor calculado y el adoptado sin
/// redondear al centímetro, en m.
pub(crate) fn espesores_exactos_de(hoja: &Hoja, nombre: &str) -> Resultado<Value> {
    leer_espesores(hoja, nombre, Some("exactos"))
}

fn leer_espesores(hoja: &Hoja, nombre: &str, exactos: Option<&str>) -> Resultado<Value> {
    let enc = Encabezado::buscar(hoja, nombre)?;
    let c_id = enc.losa();
    let (c_cond, c_k, c_ln) = (
        enc.columna(&["cond"]),
        enc.columna(&["k"]),
        enc.columna(&["ln"]),
    );
    let (Some(c_lx), Some(c_ly), Some(c_h)) = (
        enc.columna(&["lx"]),
        enc.columna(&["ly"]),
        enc.columna(&["h ["]),
    ) else {
        return Err(error(format!(
            "la hoja «{nombre}» no tiene las columnas Lx, Ly y h"
        )));
    };
    let mut losas = Map::new();
    for fila in &hoja[enc.fila + 1..] {
        if fila.len() <= c_h || !son_numeros(fila, &[c_id, c_lx, c_ly], nombre)? {
            continue;
        }
        if fila[c_lx].numero().is_some_and(|x| x <= 0.0) {
            continue;
        }
        let adoptado = fila
            .windows(2)
            .find(|par| norma(&par[0]).starts_with("usar h") && par[1].numero().is_some())
            .map(|par| &par[1]);
        let opcional = |c: Option<usize>| c.map(|c| en(fila, c, nombre)).transpose();
        let cond = match opcional(c_cond)? {
            Some(v) if !v.vacia() => recortar(&v.como_texto()).to_owned(),
            _ => RAYA.to_owned(),
        };
        let k = match opcional(c_k)? {
            Some(v) if v.numero().is_some() => dos(v),
            Some(v) if !v.vacia() => recortar(&v.como_texto()).to_owned(),
            _ => RAYA.to_owned(),
        };
        let ln = opcional(c_ln)?.map_or_else(|| RAYA.to_owned(), dos);
        let mut losa = json!({
            "Lx": dos(&fila[c_lx]), "Ly": dos(&fila[c_ly]),
            "cond": cond, "K": k, "Ln": ln,
            "hcalc": dos(&fila[c_h]),
            "h": adoptado.map_or_else(|| RAYA.to_owned(), dos),
        });
        if let Some(clave) = exactos {
            losa[clave] = json!([fila[c_h].numero(), adoptado.and_then(Celda::numero)]);
        }
        losas.insert(id_de_losa(&fila[c_id]), losa);
    }
    if losas.is_empty() {
        return Err(error(format!(
            "la hoja «{nombre}» no tiene ninguna losa con luces"
        )));
    }
    Ok(json!({"losas": losas, "declaradas": declaradas(hoja, nombre)?}))
}

/// Claves de cada losa de la hoja de carga, con los prefijos de su encabezado.
const COLUMNAS_DE_CARGA: [(&str, &[&str]); 9] = [
    ("Lx", &["lx"]),
    ("Ly", &["ly"]),
    ("h", &["espesor (m)"]),
    ("area", &["area"]),
    ("qmamp_ton", &["q mamp"]),
    ("qmamp", &["qmap", "qmamp"]),
    ("qd", &["q muerta"]),
    ("ql", &["q viva"]),
    ("qu", &["q ultima"]),
];
const CARGA_OBLIGATORIAS: [&str; 5] = ["Lx", "Ly", "qd", "ql", "qu"];

/// Hoja «Carga …»: una fila por losa con área, mampostería y cargas muerta, viva y última.
pub fn cargas_de(hoja: &Hoja, nombre: &str) -> Resultado<Value> {
    let enc = Encabezado::buscar(hoja, nombre)?;
    let c_id = enc.losa();
    let columnas: Vec<(&str, Option<usize>)> = COLUMNAS_DE_CARGA
        .iter()
        .map(|(clave, prefijos)| (*clave, enc.columna(prefijos)))
        .collect();
    let columna = |clave: &str| columnas.iter().find(|(k, _)| *k == clave)?.1;
    let faltan: Vec<&str> = CARGA_OBLIGATORIAS
        .into_iter()
        .filter(|k| columna(k).is_none())
        .collect();
    let (Some(c_lx), Some(c_ly), Some(c_qu), true) = (
        columna("Lx"),
        columna("Ly"),
        columna("qu"),
        faltan.is_empty(),
    ) else {
        return Err(error(format!(
            "la hoja «{nombre}» no tiene las columnas: {}",
            faltan.join(", ")
        )));
    };
    let mut losas = Map::new();
    for fila in &hoja[enc.fila + 1..] {
        if fila.len() <= c_qu || !son_numeros(fila, &[c_id, c_lx, c_ly, c_qu], nombre)? {
            continue;
        }
        if fila[c_lx].numero().is_some_and(|x| x <= 0.0) {
            continue;
        }
        let mut losa = Map::new();
        for (clave, c) in &columnas {
            let texto = match c {
                Some(c) => dos(en(fila, *c, nombre)?),
                None => RAYA.to_owned(),
            };
            losa.insert((*clave).to_owned(), Value::from(texto));
        }
        losas.insert(id_de_losa(&fila[c_id]), Value::Object(losa));
    }
    if losas.is_empty() {
        return Err(error(format!(
            "la hoja «{nombre}» no tiene ninguna losa con carga"
        )));
    }
    Ok(json!({"losas": losas, "declaradas": declaradas(hoja, nombre)?}))
}

/// Hoja «<prefijo> <nivel>» (sin distinguir mayúsculas), o la indicada en el manifiesto.
pub fn hoja_del_nivel<'a>(
    libro: &'a Libro,
    prefijo: &str,
    nivel: &str,
    indicada: Option<&str>,
) -> Resultado<(&'a str, &'a Hoja)> {
    let pedida = match indicada.filter(|i| !i.is_empty()) {
        Some(i) => i.to_owned(),
        None => format!("{prefijo} {nivel}"),
    };
    let buscado = normalizar(&pedida);
    libro
        .hojas()
        .find(|(nombre, _)| normalizar(nombre) == buscado)
        .ok_or_else(|| error(format!("el libro no tiene la hoja «{pedida}»")))
}

/// `float()` admite un guion bajo entre dos cifras.
fn texto_a_flotante(s: &str) -> Option<f64> {
    let t = recortar(s);
    let b = t.as_bytes();
    let entre_cifras = |i: usize| {
        i > 0 && b[i - 1].is_ascii_digit() && b.get(i + 1).is_some_and(u8::is_ascii_digit)
    };
    if (0..b.len()).any(|i| b[i] == b'_' && !entre_cifras(i)) {
        return None;
    }
    t.replace('_', "").parse().ok()
}

/// Un número escrito como texto, como lo acepta `float()`.
fn flotante(v: &Value) -> Option<f64> {
    match v {
        Value::String(s) => texto_a_flotante(s),
        Value::Number(n) => n.as_f64(),
        Value::Bool(b) => Some(f64::from(u8::from(*b))),
        _ => None,
    }
}

/// Números de losa en orden numérico.
fn en_orden<'a>(claves: impl Iterator<Item = &'a String>) -> Resultado<Vec<&'a str>> {
    let mut numeradas = claves
        .map(|k| {
            recortar(k)
                .parse::<i64>()
                .map(|n| (n, k.as_str()))
                .map_err(|_| error(format!("«{k}» no es un número de losa")))
        })
        .collect::<Resultado<Vec<_>>>()?;
    numeradas.sort_by_key(|(n, _)| *n);
    Ok(numeradas.into_iter().map(|(_, k)| k).collect())
}

/// Losas cuyas luces en la hoja no coinciden con las del listado de diseño, y las que faltan en
/// cada lado. Ambos son objetos `{número: {"Lx", "Ly", …}}`.
pub fn diferencias_de_luces(hoja: &Value, listado: &Value) -> Resultado<Value> {
    let (Some(hoja), Some(listado)) = (hoja.as_object(), listado.as_object()) else {
        return Err(error("las losas deben venir como un objeto por número"));
    };
    let difiere = |e: &Value, m: &Value| {
        let luz = |v: &Value, k: &str| v.get(k).and_then(flotante);
        let dx = (luz(e, "Lx")? - luz(m, "Lx")?).abs();
        let dy = (luz(e, "Ly")? - luz(m, "Ly")?).abs();
        Some(dx > TOLERANCIA_LUZ || dy > TOLERANCIA_LUZ)
    };
    let distintas = hoja.iter().filter_map(|(k, e)| {
        let m = listado.get(k)?;
        difiere(e, m).unwrap_or(false).then_some(k)
    });
    Ok(json!({
        "distintas": en_orden(distintas)?,
        "solo_hoja": en_orden(hoja.keys().filter(|k| !listado.contains_key(*k)))?,
        "solo_listado": en_orden(listado.keys().filter(|k| !hoja.contains_key(*k)))?,
    }))
}
