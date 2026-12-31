//! Archivo de datos `.DL` y su contraste con el listado.

use std::collections::BTreeSet;
use std::path::Path;

use super::{diferencia, enumerar, guardar, leer, par, Apoyo, Carga, Espesor, Nivel, PorLosa};
use crate::texto::{compactar, compacto, es_numero, lineas};
use crate::Resultado;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct DatosLosas {
    pub sistema: Option<String>,
    pub fc: Option<f64>,
    pub fy: Option<f64>,
    pub nlosa: Option<u32>,
    pub losas: PorLosa<FilaDatos>,
    pub repetidas: Vec<u32>,
    /// Bordes entre losas: primero los de la dirección X y después los de Y.
    pub bordes: Vec<Bordes>,
    pub sin_leer: Vec<String>,
}

/// Bordes de una dirección: cuántos declara el archivo y los pares que trae.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Bordes {
    pub declarados: usize,
    pub pares: Vec<(u32, u32)>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilaDatos {
    pub tipo: String,
    pub q: f64,
    pub h: f64,
    pub lx: f64,
    pub ly: f64,
}

/// Lee el archivo de datos `.DL`.
pub fn leer_dl(ruta: &Path) -> Resultado<DatosLosas> {
    Ok(interpretar_dl(&leer(ruta)?))
}

pub fn interpretar_dl(contenido: &str) -> DatosLosas {
    let mut d = DatosLosas::default();
    for l in lineas(contenido).map(compactar) {
        if l.is_empty() || l.starts_with('$') {
            continue;
        }
        let t: Vec<&str> = l.split(' ').collect();
        let numerica = t.iter().all(|x| es_numero(x));
        if d.sistema.is_none() && !numerica {
            d.sistema = Some(l);
            continue;
        }
        let leida = fila_de_bordes(&mut d, &t)
            || numerica && (fila_general(&mut d, &t) || fila_datos(&mut d, &t));
        if !leida {
            d.sin_leer.push(l);
        }
    }
    d
}

fn fila_general(d: &mut DatosLosas, t: &[&str]) -> bool {
    let [nlosa, fc, fy, _adicionales] = t else {
        return false;
    };
    if d.fc.is_some() {
        return false;
    }
    d.nlosa = nlosa.parse::<f64>().ok().map(|n| n as u32);
    d.fc = fc.parse().ok();
    d.fy = fy.parse().ok();
    true
}

/// Tras las losas, cada dirección trae la cantidad de bordes y una fila por borde: `11 12 S`.
fn fila_de_bordes(d: &mut DatosLosas, t: &[&str]) -> bool {
    match t {
        [cantidad] if d.bordes.len() < 2 => match cantidad.parse() {
            Ok(declarados) => {
                d.bordes.push(Bordes {
                    declarados,
                    ..Bordes::default()
                });
                true
            }
            Err(_) => false,
        },
        [i, j, marca] if marca.chars().all(char::is_alphabetic) => {
            match (d.bordes.last_mut(), i.parse(), j.parse()) {
                (Some(b), Ok(i), Ok(j)) => {
                    b.pares.push((i, j));
                    true
                }
                _ => false,
            }
        }
        _ => false,
    }
}

fn fila_datos(d: &mut DatosLosas, t: &[&str]) -> bool {
    let [id, tipo, q, h, lx, ly, _recubrimiento] = t else {
        return false;
    };
    let (Ok(id), Ok(q), Ok(h), Ok(lx), Ok(ly)) = (
        id.parse::<u32>(),
        q.parse(),
        h.parse(),
        lx.parse(),
        ly.parse(),
    ) else {
        return false;
    };
    let fila = FilaDatos {
        tipo: (*tipo).to_owned(),
        q,
        h,
        lx,
        ly,
    };
    if guardar(&mut d.losas, id, fila).is_err() {
        d.repetidas.push(id);
    }
    true
}

/// Completa un nivel con el archivo de datos y anota lo que no cuadra entre los dos.
pub fn completar(mut nv: Nivel, d: &DatosLosas, archivo: &str) -> Nivel {
    let avisos = avisos_del_dl(&nv, d, archivo);
    nv.avisos.extend(avisos);
    nv.esp = d.losas.iter().map(|(k, f)| (*k, espesor_de(f))).collect();
    nv.carga = d
        .losas
        .iter()
        .map(|(k, f)| {
            (
                *k,
                Carga {
                    qu: format!("{:.2}", f.q),
                    ..Carga::default()
                },
            )
        })
        .collect();
    let meta = &mut nv.meta;
    meta.archivo.get_or_insert_with(|| archivo.to_owned());
    if let (None, Some(fy)) = (&meta.fy, d.fy) {
        meta.fy = Some(compacto(fy));
    }
    if let (None, Some(fc)) = (&meta.fc, d.fc) {
        meta.fc = Some(compacto(fc * KG_POR_TON));
    }
    nv
}

/// El `.DL` trae f'c en ton/cm² y el listado en kg/cm².
const KG_POR_TON: f64 = 1000.0;

fn espesor_de(f: &FilaDatos) -> Espesor {
    Espesor {
        lx: format!("{:.2}", f.lx),
        ly: format!("{:.2}", f.ly),
        cond: "—".to_owned(),
        h: format!("{:.2}", f.h),
        ..Espesor::default()
    }
}

fn avisos_del_dl(nv: &Nivel, d: &DatosLosas, archivo: &str) -> Vec<String> {
    let mut avisos = Vec::new();
    if !d.repetidas.is_empty() {
        avisos.push(format!(
            "losas repetidas en {archivo}: {}",
            enumerar(d.repetidas.iter())
        ));
    }
    if let Some(n) = d.nlosa.filter(|n| *n as usize != d.losas.len()) {
        avisos.push(format!(
            "{archivo} declara {n} losas y trae {} filas",
            d.losas.len()
        ));
    }
    let solo_dl = diferencia(&d.losas, &nv.mom);
    if !solo_dl.is_empty() {
        avisos.push(format!(
            "losas del archivo de datos sin resultado en el listado: {solo_dl}"
        ));
    }
    let solo_txt = diferencia(&nv.mom, &d.losas);
    if !solo_txt.is_empty() {
        avisos.push(format!(
            "losas del listado que no están en el archivo de datos: {solo_txt}"
        ));
    }
    avisos.extend(aviso_de_materiales(nv, d, archivo));
    avisos.extend(aviso_de_valores(nv, d, archivo));
    for (i, (apoyos, nombre)) in [(&nv.apx, "X"), (&nv.apy, "Y")].into_iter().enumerate() {
        if let Some(b) = d.bordes.get(i) {
            avisos.extend(avisos_de_bordes(apoyos, b, nombre, archivo));
        }
    }
    if !d.sin_leer.is_empty() {
        avisos.push(format!(
            "{} fila(s) de {archivo} no se pudieron leer: {}",
            d.sin_leer.len(),
            d.sin_leer.join(" | ")
        ));
    }
    avisos
}

/// Si difieren, el listado se calculó con otros datos y sus momentos no corresponden al `.DL`.
fn difieren(listado: &str, datos: f64, tolerancia: f64) -> bool {
    listado
        .parse::<f64>()
        .map_or(true, |x| (x - datos).abs() > tolerancia)
}

fn aviso_de_materiales(nv: &Nivel, d: &DatosLosas, archivo: &str) -> Vec<String> {
    [
        (
            "f'c (kg/cm²)",
            &nv.meta.fc,
            d.fc.map(|v| v * KG_POR_TON),
            0.51,
        ),
        ("fy (ton/cm²)", &nv.meta.fy, d.fy, 0.051),
    ]
    .into_iter()
    .filter_map(|(que, listado, datos, tolerancia)| {
        let (listado, datos) = (listado.as_deref()?, datos?);
        difieren(listado, datos, tolerancia).then(|| {
            format!(
                "{que}: el listado dice {listado} y {archivo}, {}",
                compacto(datos)
            )
        })
    })
    .collect()
}

/// Compara lo que ambos archivos traen de cada losa. Las tolerancias son las del último
/// decimal que imprime el listado.
fn aviso_de_valores(nv: &Nivel, d: &DatosLosas, archivo: &str) -> Option<String> {
    let mut distintos = Vec::new();
    for (id, f) in &d.losas {
        let Some(m) = nv.mom.get(id) else { continue };
        if m.tipo != f.tipo {
            distintos.push(format!("losa {id}, tipo {} y {}", m.tipo, f.tipo));
        }
        for (que, listado, datos, tolerancia) in [
            ("carga", &m.q, f.q, 0.000_51),
            ("H en cm", &m.h_cm, f.h * 100.0, 0.051),
            ("Lx", &m.lx, f.lx, 0.000_51),
            ("Ly", &m.ly, f.ly, 0.000_51),
        ] {
            if difieren(listado, datos, tolerancia) {
                distintos.push(format!("losa {id}, {que} {listado} y {}", compacto(datos)));
            }
        }
    }
    (!distintos.is_empty()).then(|| {
        format!(
            "valores distintos en el listado y en {archivo}, en ese orden (la memoria usa los del listado): {}",
            distintos.join("; ")
        )
    })
}

fn avisos_de_bordes(apoyos: &[Apoyo], b: &Bordes, nombre: &str, archivo: &str) -> Vec<String> {
    let mut avisos = Vec::new();
    if b.declarados != b.pares.len() {
        avisos.push(format!(
            "{archivo} declara {} bordes entre losas en la dirección {nombre} y trae {}",
            b.declarados,
            b.pares.len()
        ));
    }
    let listado: BTreeSet<_> = apoyos.iter().map(|a| par(a.i, a.j)).collect();
    let datos: BTreeSet<_> = b.pares.iter().map(|&(i, j)| par(i, j)).collect();
    let distintos: Vec<String> = listado
        .symmetric_difference(&datos)
        .map(|(i, j)| format!("{i}-{j}"))
        .collect();
    if !distintos.is_empty() {
        avisos.push(format!(
            "bordes que no coinciden entre el listado y {archivo} en la dirección {nombre}: {}",
            distintos.join(", ")
        ));
    }
    avisos
}
