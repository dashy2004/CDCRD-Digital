//! Lee el listado `.TXT` de Losas.exe (v5.x) y lo contrasta con su archivo de datos `.DL`.
//!
//! Nada se descarta en silencio: toda fila con aspecto de dato que no se pudo leer, repetida
//! o incoherente queda en `sin_leer` o en `avisos`, y la memoria las lleva al documento.

mod dl;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;
use std::sync::LazyLock;

use regex_lite::Regex;
use serde::{Deserialize, Serialize};

use crate::texto::{compactar, decodificar, es_numero, lineas};
use crate::{ErrorNucleo, Resultado};

pub use dl::{completar, interpretar_dl, leer_dl, DatosLosas, FilaDatos};

/// Los valores se guardan como texto para transcribirlos tal como los entregó el programa.
type PorLosa<T> = BTreeMap<u32, T>;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Meta {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sistema: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archivo: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reglamento: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fecha: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fc: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub fy: Option<String>,
    /// Motor de cálculo cuando los datos no vienen de Losas.exe.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub motor: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Momentos {
    pub tipo: String,
    pub q: String,
    #[serde(rename = "H")]
    pub h_cm: String,
    #[serde(rename = "Lx")]
    pub lx: String,
    #[serde(rename = "Ly")]
    pub ly: String,
    #[serde(rename = "Mfx")]
    pub mfx: String,
    #[serde(rename = "Mfy")]
    pub mfy: String,
    #[serde(rename = "Msx")]
    pub msx: String,
    #[serde(rename = "Msy")]
    pub msy: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Armadura {
    pub d: String,
    #[serde(rename = "Mu")]
    pub mu: String,
    #[serde(rename = "As")]
    pub acero: String,
    pub barra: String,
    #[serde(rename = "Asd")]
    pub acero_dispuesto: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Apoyo {
    pub i: u32,
    pub j: u32,
    #[serde(rename = "MuI")]
    pub mu_i: String,
    #[serde(rename = "MuJ")]
    pub mu_j: String,
    #[serde(rename = "Mu")]
    pub mu: String,
    pub d: String,
    #[serde(rename = "As")]
    pub acero: String,
    #[serde(rename = "DAs")]
    pub acero_adicional: String,
    pub barra: String,
}

/// Del `.DL` o de la hoja «Espesor …» del libro de cargas, que además trae el cálculo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Espesor {
    #[serde(rename = "Lx")]
    pub lx: String,
    #[serde(rename = "Ly")]
    pub ly: String,
    pub cond: String,
    /// Espesor adoptado, en m.
    pub h: String,
    #[serde(rename = "K", default, skip_serializing_if = "Option::is_none")]
    pub k: Option<String>,
    #[serde(rename = "Ln", default, skip_serializing_if = "Option::is_none")]
    pub ln: Option<String>,
    /// Espesor calculado, en m.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hcalc: Option<String>,
    /// Los dos espesores de la hoja sin redondear, calculado y adoptado, en m. Solo están en la
    /// lectura del libro: no pasan a `data.json`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exactos: Option<[Option<f64>; 2]>,
}

/// Del `.DL`, solo `qu`; de la hoja «Carga …» del libro de cargas, todo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Carga {
    pub qu: String,
    #[serde(flatten, default, skip_serializing_if = "Option::is_none")]
    pub detalle: Option<DetalleDeCarga>,
}

/// Cargas en ton/m²; `qmamp_ton`, en ton.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct DetalleDeCarga {
    #[serde(rename = "Lx")]
    pub lx: String,
    #[serde(rename = "Ly")]
    pub ly: String,
    pub h: String,
    pub area: String,
    pub qmamp_ton: String,
    pub qmamp: String,
    pub qd: String,
    pub ql: String,
}

/// Hojas del libro de cargas de las que salieron `esp` y `carga`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Hojas {
    pub espesor: String,
    pub carga: String,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Nivel {
    pub nombre: String,
    pub fuente: String,
    pub esp: PorLosa<Espesor>,
    pub carga: PorLosa<Carga>,
    pub mom: PorLosa<Momentos>,
    pub ax: PorLosa<Armadura>,
    pub ay: PorLosa<Armadura>,
    pub apx: Vec<Apoyo>,
    pub apy: Vec<Apoyo>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub hojas: Option<Hojas>,
    pub meta: Meta,
    pub sin_leer: Vec<String>,
    pub avisos: Vec<String>,
}

#[derive(Clone, Copy, PartialEq)]
enum Seccion {
    Ninguna,
    Momentos,
    ArmaduraX,
    ArmaduraY,
    ApoyosX,
    ApoyosY,
}

struct Patrones {
    momentos: Regex,
    armaduras: Regex,
    direccion: Regex,
    fila_armadura: Regex,
    fila_apoyo: Regex,
    inicio_apoyo: Regex,
    sistema: Regex,
    archivo: Regex,
    version: Regex,
    reglamento: Regex,
    fecha: Regex,
    fc: Regex,
    fy: Regex,
}

fn patron(p: &str) -> Regex {
    Regex::new(p).expect("patrón fijo del programa")
}

// El punto en lugar de la vocal acentuada tolera listados en otra codificación.
static PATRONES: LazyLock<Patrones> = LazyLock::new(|| {
    let barra = r"(\S+\s*@\s*\d+(?:\.\d+)?\s*cm)";
    Patrones {
        momentos: patron(r"(?i)C.LCULO DE MOMENTOS"),
        armaduras: patron(r"(?i)ARMADURAS SEG"),
        direccion: patron(r"(?i)ARMADURAS SEG.N .?(X|Y)\b.?( SOBRE.*)?$"),
        fila_armadura: patron(&format!(
            r"^(\d+) ([\d.]+) ([\d.]+) ([\d.]+) {barra} ([\d.]+)$"
        )),
        fila_apoyo: patron(&format!(
            r"^(\d+)- ?(\d+) {}{barra}$",
            r"([\d.]+) ".repeat(8)
        )),
        inicio_apoyo: patron(r"^\d+- ?\d+ "),
        sistema: patron(r"SISTEMA DE LOSAS : (.+)$"),
        archivo: patron(r"Archivo de datos: (.+)$"),
        version: patron(r"Ver\. (\d+(?:\.\d+)*)"),
        reglamento: patron(r"reglamento (.+)$"),
        fecha: patron(r"DISE.O DE SISTEMAS DE LOSAS (.+)$"),
        fc: patron(r"f'c : ([\d.]+\d|\d+)"),
        fy: patron(r"\bfy : ([\d.]+\d|\d+) ton/cm"),
    }
});

fn leer(ruta: &Path) -> Resultado<String> {
    std::fs::read(ruta)
        .map(|b| decodificar(&b))
        .map_err(|e| ErrorNucleo::archivo(ruta, e))
}

fn nombre_de(ruta: &Path) -> String {
    ruta.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Lee el listado `.TXT` de un nivel.
pub fn leer_txt(nombre: &str, ruta: &Path) -> Resultado<Nivel> {
    Ok(interpretar_txt(nombre, &nombre_de(ruta), &leer(ruta)?))
}

/// Interpreta el contenido del listado; `fuente` es el nombre de archivo que se cita.
pub fn interpretar_txt(nombre: &str, fuente: &str, contenido: &str) -> Nivel {
    let mut nivel = Nivel {
        nombre: nombre.to_owned(),
        fuente: fuente.to_owned(),
        ..Nivel::default()
    };
    let mut seccion = Seccion::Ninguna;
    let mut abiertas = Vec::new();
    for l in lineas(contenido).map(compactar).filter(|l| !l.is_empty()) {
        if let Some(nueva) = seccion_que_abre(&l) {
            if nueva == Seccion::Ninguna {
                nivel
                    .sin_leer
                    .push(format!("encabezado no reconocido: {l}"));
            }
            seccion = nueva;
            abiertas.push(nueva);
            continue;
        }
        leer_encabezado(&mut nivel.meta, &l);
        leer_fila(&mut nivel, seccion, &l);
    }
    avisar_faltantes(&mut nivel);
    avisar_de_apoyos(&mut nivel, &abiertas);
    nivel
}

/// Un encabezado de armaduras ilegible cierra la sección: sus filas no deben sumarse a la anterior.
fn seccion_que_abre(l: &str) -> Option<Seccion> {
    if PATRONES.momentos.is_match(l) {
        return Some(Seccion::Momentos);
    }
    if !PATRONES.armaduras.is_match(l) {
        return None;
    }
    let Some(c) = PATRONES.direccion.captures(l) else {
        return Some(Seccion::Ninguna);
    };
    let en_x = c[1].eq_ignore_ascii_case("x");
    Some(match (en_x, c.get(2).is_some()) {
        (true, false) => Seccion::ArmaduraX,
        (false, false) => Seccion::ArmaduraY,
        (true, true) => Seccion::ApoyosX,
        (false, true) => Seccion::ApoyosY,
    })
}

fn leer_encabezado(meta: &mut Meta, l: &str) {
    let p = &*PATRONES;
    let campos = [
        (&p.sistema, &mut meta.sistema),
        (&p.archivo, &mut meta.archivo),
        (&p.version, &mut meta.version),
        (&p.reglamento, &mut meta.reglamento),
        (&p.fecha, &mut meta.fecha),
        (&p.fc, &mut meta.fc),
        (&p.fy, &mut meta.fy),
    ];
    for (patron, campo) in campos {
        if let Some(c) = patron.captures(l) {
            *campo = Some(c[1].trim().to_owned());
        }
    }
}

fn leer_fila(nivel: &mut Nivel, seccion: Seccion, l: &str) {
    // Losas.exe imprime asteriscos cuando un número no cabe en su columna.
    let desbordada = l.contains("**") && l.bytes().any(|b| b.is_ascii_digit());
    let parece_dato = match seccion {
        Seccion::Ninguna => return,
        _ if desbordada => true,
        Seccion::ApoyosX | Seccion::ApoyosY => PATRONES.inicio_apoyo.is_match(l),
        _ => l
            .split(' ')
            .next()
            .is_some_and(|t| t.bytes().all(|b| b.is_ascii_digit())),
    };
    let leida = match seccion {
        Seccion::Momentos => fila_momentos(l).map(|(id, m)| guardar(&mut nivel.mom, id, m)),
        Seccion::ArmaduraX => fila_armadura(l).map(|(id, a)| guardar(&mut nivel.ax, id, a)),
        Seccion::ArmaduraY => fila_armadura(l).map(|(id, a)| guardar(&mut nivel.ay, id, a)),
        Seccion::ApoyosX => fila_apoyo(l).map(|a| {
            nivel.apx.push(a);
            Ok(())
        }),
        Seccion::ApoyosY => fila_apoyo(l).map(|a| {
            nivel.apy.push(a);
            Ok(())
        }),
        Seccion::Ninguna => None,
    };
    match leida {
        Some(Ok(())) => {}
        Some(Err(id)) => nivel
            .sin_leer
            .push(format!("losa {id} repetida en {}: {l}", clave(seccion))),
        None if parece_dato => nivel.sin_leer.push(l.to_owned()),
        None => {}
    }
}

fn clave(seccion: Seccion) -> &'static str {
    match seccion {
        Seccion::Momentos => "mom",
        Seccion::ArmaduraX => "ax",
        Seccion::ArmaduraY => "ay",
        _ => "",
    }
}

/// Una losa repetida no pisa a la anterior: se devuelve su número para reportarla.
fn guardar<T>(mapa: &mut PorLosa<T>, id: u32, valor: T) -> Result<(), u32> {
    if mapa.contains_key(&id) {
        return Err(id);
    }
    mapa.insert(id, valor);
    Ok(())
}

fn fila_momentos(l: &str) -> Option<(u32, Momentos)> {
    let t: Vec<&str> = l.split(' ').collect();
    let [id, tipo, q, h, lx, ly, mfx, mfy, msx, msy] = t.as_slice() else {
        return None;
    };
    if !t.iter().all(|x| es_numero(x)) {
        return None;
    }
    let momentos = Momentos {
        tipo: (*tipo).to_owned(),
        q: (*q).to_owned(),
        h_cm: (*h).to_owned(),
        lx: (*lx).to_owned(),
        ly: (*ly).to_owned(),
        mfx: (*mfx).to_owned(),
        mfy: (*mfy).to_owned(),
        msx: (*msx).to_owned(),
        msy: (*msy).to_owned(),
    };
    Some((id.parse().ok()?, momentos))
}

fn fila_armadura(l: &str) -> Option<(u32, Armadura)> {
    if let Some(c) = PATRONES.fila_armadura.captures(l) {
        let armadura = Armadura {
            d: c[2].to_owned(),
            mu: c[3].to_owned(),
            acero: c[4].to_owned(),
            barra: c[5].to_owned(),
            acero_dispuesto: c[6].to_owned(),
        };
        return Some((c[1].parse().ok()?, armadura));
    }
    // Losas a las que el programa no les dispone barra: la fila trae solo números.
    let t: Vec<&str> = l.split(' ').collect();
    let [id, d, mu, acero, dispuesto] = t.as_slice() else {
        return None;
    };
    if !t.iter().all(|x| es_numero(x)) {
        return None;
    }
    let armadura = Armadura {
        d: (*d).to_owned(),
        mu: (*mu).to_owned(),
        acero: (*acero).to_owned(),
        barra: "—".to_owned(),
        acero_dispuesto: (*dispuesto).to_owned(),
    };
    Some((id.parse().ok()?, armadura))
}

fn fila_apoyo(l: &str) -> Option<Apoyo> {
    let c = PATRONES.fila_apoyo.captures(l)?;
    Some(Apoyo {
        i: c[1].parse().ok()?,
        j: c[2].parse().ok()?,
        mu_i: c[3].to_owned(),
        mu_j: c[4].to_owned(),
        mu: c[5].to_owned(),
        d: c[6].to_owned(),
        acero: c[7].to_owned(),
        acero_adicional: c[10].to_owned(),
        barra: c[11].to_owned(),
    })
}

fn avisar_faltantes(nivel: &mut Nivel) {
    if nivel.mom.is_empty() {
        nivel.avisos.push(format!(
            "el listado {} no contiene ninguna fila de momentos legible",
            nivel.fuente
        ));
        return;
    }
    for (armaduras, nombre) in [(&nivel.ax, "X"), (&nivel.ay, "Y")] {
        let faltan = diferencia(&nivel.mom, armaduras);
        if !faltan.is_empty() {
            nivel.avisos.push(format!(
                "losas con momentos pero sin fila de armaduras según \"{nombre}\": {faltan}"
            ));
        }
        let sobran = diferencia(armaduras, &nivel.mom);
        if !sobran.is_empty() {
            nivel.avisos.push(format!(
                "losas con armadura según \"{nombre}\" pero sin fila de momentos legible: {sobran}"
            ));
        }
    }
}

/// Un par repetido, o una sola de las dos secciones, delata un encabezado o una fila perdidos.
fn avisar_de_apoyos(nivel: &mut Nivel, abiertas: &[Seccion]) {
    for (apoyos, nombre) in [(&nivel.apx, "X"), (&nivel.apy, "Y")] {
        let mut vistos = BTreeSet::new();
        let repetidos: Vec<String> = apoyos
            .iter()
            .filter(|a| !vistos.insert(par(a.i, a.j)))
            .map(|a| format!("{}-{}", a.i, a.j))
            .collect();
        if !repetidos.is_empty() {
            nivel.avisos.push(format!(
                "bordes repetidos en la dirección {nombre}: {}",
                repetidos.join(", ")
            ));
        }
    }
    for (una, otra, nombre) in [
        (Seccion::ApoyosX, Seccion::ApoyosY, "Y"),
        (Seccion::ApoyosY, Seccion::ApoyosX, "X"),
    ] {
        if abiertas.contains(&una) && !abiertas.contains(&otra) {
            nivel.avisos.push(format!(
                "el listado no trae la armadura sobre los apoyos en la dirección {nombre}"
            ));
        }
    }
}

/// El mismo borde se puede nombrar desde cualquiera de sus dos losas.
fn par(i: u32, j: u32) -> (u32, u32) {
    (i.min(j), i.max(j))
}

/// Números de losa que están en `a` y no en `b`, separados por comas.
fn diferencia<A, B>(a: &PorLosa<A>, b: &PorLosa<B>) -> String {
    enumerar(a.keys().filter(|k| !b.contains_key(k)))
}

fn enumerar<'a>(ids: impl Iterator<Item = &'a u32>) -> String {
    ids.map(u32::to_string).collect::<Vec<_>>().join(", ")
}

/// Nivel completo: listado `.TXT` más, si se da, el `.DL` (aporta espesor, carga y materiales).
pub fn nivel(nombre: &str, txt: &Path, dl: Option<&Path>) -> Resultado<Nivel> {
    let nv = leer_txt(nombre, txt)?;
    match dl {
        Some(ruta) => Ok(completar(nv, &leer_dl(ruta)?, &nombre_de(ruta))),
        None => Ok(nv),
    }
}
