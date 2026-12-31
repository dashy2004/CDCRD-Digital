//! El libro de cargas y espesores: su lectura y su unión con los niveles de losas.
//!
//! La lectura guarda todas las hojas de espesor y de carga del libro, no solo las que usa cada
//! nivel. Así se puede renombrar un nivel, cambiarle las hojas o abrir el proyecto sin el libro.

use std::collections::BTreeMap;
use std::path::Path;

use serde::de::DeserializeOwned;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::datos::{Datos, FuenteNivel};
use crate::hojas::{self, normalizar, Hoja};
use crate::losas::{Carga, Espesor, Hojas, Momentos, Nivel};
use crate::{ErrorNucleo, Resultado};

/// Entrepiso y techo.
const BLOQUES: usize = 2;
/// Las hojas dan las cargas con dos decimales y el listado con tres.
const TOLERANCIA_CARGA: f64 = 0.011; // ton/m²
/// El listado da el espesor en cm con un decimal.
const TOLERANCIA_ESPESOR: f64 = 0.0006; // m
const DECIMA_DE_MILIMETRO: f64 = 0.0001; // m
/// Losas que se nombran en un aviso antes de cortar la lista.
const LOSAS_POR_AVISO: usize = 12;

/// Un bloque de «Cuantificación de sobre carga».
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Sobrecarga {
    pub titulo: Option<String>,
    /// Espesor (m), peso unitario (ton/m³), peso propio y carga muerta (ton/m²).
    pub espesores: Vec<[f64; 4]>,
    /// Terminación, espesor (m), peso unitario (ton/m³) y peso (ton/m²).
    pub pesos: Vec<(String, f64, f64, f64)>,
    /// Uso y carga viva (ton/m²).
    pub vivas: Vec<(String, f64)>,
    /// Caso, qd, ql y qu (ton/m²).
    pub resumen: Vec<(String, f64, f64, f64)>,
}

/// Lo que el libro declara de sí mismo.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Encabezado {
    pub proyecto: Option<String>,
    pub fecha: Option<String>,
    pub archivo: Option<String>,
}

/// Una hoja por nivel, con sus losas o el motivo por el que no se pudo leer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HojaLeida<T> {
    #[serde(default)]
    pub nombre: String,
    #[serde(default = "BTreeMap::new")]
    pub losas: BTreeMap<u32, T>,
    #[serde(default)]
    pub declaradas: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct LibroDeCargas {
    pub encabezado: Encabezado,
    pub sobrecarga: Vec<Sobrecarga>,
    pub espesores: Vec<HojaLeida<Espesor>>,
    pub cargas: Vec<HojaLeida<Carga>>,
    pub avisos: Vec<String>,
}

/// Qué hacer con un nivel que no tiene sus hojas en el libro.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SinHojas {
    /// El manifiesto las pide: es un error.
    Falla,
    /// En la ventana y en un proyecto: queda dicho en los avisos.
    Avisa,
}

type DelNivel<'a> = (&'a HojaLeida<Espesor>, &'a HojaLeida<Carga>);

/// Pone delante de qué archivo es el problema.
pub(crate) fn del_libro(e: &ErrorNucleo) -> ErrorNucleo {
    ErrorNucleo::Entrada(format!("libro de cargas: {e}"))
}

impl LibroDeCargas {
    /// Lee el libro entero. `niveles` puede indicar hojas con otro nombre; las de `previa` se
    /// vuelven a leer aunque ya no las use nadie, para que la lectura no cambie por eso.
    pub fn leer(ruta: &Path, niveles: &[FuenteNivel], previa: Option<&Self>) -> Resultado<Self> {
        Self::interpretar(ruta, niveles, previa).map_err(|e| del_libro(&e))
    }

    fn interpretar(ruta: &Path, niveles: &[FuenteNivel], previa: Option<&Self>) -> Resultado<Self> {
        let libro = hojas::abrir(ruta)?;
        let sobrecarga = hojas::sobrecarga_de(&libro)?
            .into_iter()
            .map(convertir)
            .collect::<Resultado<Vec<_>>>()?;
        let mut encabezado: Encabezado = convertir(hojas::encabezado_de(&libro))?;
        encabezado.archivo = ruta.file_name().map(|n| n.to_string_lossy().into_owned());
        let nombradas = |prefijo: &str, pedidas: Vec<&str>| {
            let pedidas: Vec<String> = pedidas.into_iter().map(normalizar).collect();
            let prefijo = format!("{prefijo} ");
            libro
                .hojas()
                .filter(|(n, _)| {
                    let n = normalizar(n);
                    n.starts_with(&prefijo) || pedidas.contains(&n)
                })
                .collect::<Vec<_>>()
        };
        let de_espesor = niveles.iter().filter_map(|n| n.hoja_espesor.as_deref());
        let de_carga = niveles.iter().filter_map(|n| n.hoja_carga.as_deref());
        let ya_espesor = previa.iter().flat_map(|p| nombres(&p.espesores));
        let ya_carga = previa.iter().flat_map(|p| nombres(&p.cargas));
        Ok(Self {
            encabezado,
            sobrecarga,
            espesores: nombradas("espesor", de_espesor.chain(ya_espesor).collect())
                .into_iter()
                .map(|(n, h)| leer_hoja(n, h, hojas::espesores_exactos_de))
                .collect(),
            cargas: nombradas("carga", de_carga.chain(ya_carga).collect())
                .into_iter()
                .map(|(n, h)| leer_hoja(n, h, hojas::cargas_de))
                .collect(),
            avisos: Vec::new(),
        })
    }

    /// Las dos hojas del nivel: las indicadas o, si no, «Espesor <nivel>» y «Carga <nivel>».
    pub fn hojas_del(&self, nivel: &str, fuente: Option<&FuenteNivel>) -> Resultado<DelNivel<'_>> {
        let e = buscar(
            &self.espesores,
            "Espesor",
            nivel,
            fuente.and_then(|f| f.hoja_espesor.as_deref()),
        )?;
        let c = buscar(
            &self.cargas,
            "Carga",
            nivel,
            fuente.and_then(|f| f.hoja_carga.as_deref()),
        )?;
        match e.error.as_ref().or(c.error.as_ref()) {
            Some(causa) => Err(ErrorNucleo::Entrada(causa.clone())),
            None => Ok((e, c)),
        }
    }

    /// Nombres de nivel que tienen sus dos hojas, en el orden del libro y como están escritos.
    pub fn niveles(&self) -> Vec<String> {
        let nivel = |hoja: &HojaLeida<Espesor>| {
            let (_, nivel) = hoja.nombre.trim().split_once(char::is_whitespace)?;
            let nivel = nivel.trim().to_owned();
            self.hojas_del(&nivel, None).is_ok().then_some(nivel)
        };
        self.espesores.iter().filter_map(nivel).collect()
    }

    /// Lleva la sobrecarga y las hojas de cada nivel a los datos de la memoria.
    pub fn unir(
        &self,
        mut datos: Datos,
        fuentes: &[FuenteNivel],
        sin_hojas: SinHojas,
    ) -> Resultado<Datos> {
        let mut avisos: Vec<String> = self
            .avisos
            .iter()
            .map(|a| format!("Cargas: {a}."))
            .collect();
        if self.sobrecarga.len() != BLOQUES {
            avisos.push(format!(
                "Cargas: el libro trae {} bloque(s) de sobrecarga; se esperaban dos (entrepiso y techo).",
                self.sobrecarga.len()
            ));
        }
        for nv in &mut datos.niveles {
            let fuente = fuentes.iter().find(|f| f.nombre == nv.nombre);
            if fuente.is_some_and(|f| f.sin_hojas) {
                continue;
            }
            match self.hojas_del(&nv.nombre, fuente) {
                Ok(hojas) => {
                    avisos.extend(avisos_del_nivel(nv, hojas)?);
                    poner_hojas(nv, hojas);
                }
                Err(e) if sin_hojas == SinHojas::Falla => return Err(del_libro(&e)),
                Err(e) => avisos.push(format!(
                    "Cargas, nivel {}: {e}; se dejan los datos del listado.",
                    nv.nombre
                )),
            }
        }
        datos.avisos.extend(avisos);
        datos.sobrecarga = self.sobrecarga.iter().take(BLOQUES).cloned().collect();
        datos.cargas_meta = Some(self.encabezado.clone());
        Ok(datos)
    }
}

fn nombres<T>(hojas: &[HojaLeida<T>]) -> impl Iterator<Item = &str> {
    hojas.iter().map(|h| h.nombre.as_str())
}

fn convertir<T: DeserializeOwned>(v: Value) -> Resultado<T> {
    serde_json::from_value(v).map_err(|e| ErrorNucleo::Entrada(e.to_string()))
}

fn leer_hoja<T: DeserializeOwned>(
    nombre: &str,
    hoja: &Hoja,
    lector: fn(&Hoja, &str) -> Resultado<Value>,
) -> HojaLeida<T> {
    let leida: Resultado<HojaLeida<T>> = lector(hoja, nombre).and_then(|v| {
        convertir(v)
            .map_err(|e| ErrorNucleo::Entrada(format!("no se entiende la hoja «{nombre}»: {e}")))
    });
    match leida {
        Ok(h) => HojaLeida {
            nombre: nombre.to_owned(),
            ..h
        },
        Err(e) => HojaLeida {
            nombre: nombre.to_owned(),
            losas: BTreeMap::new(),
            declaradas: None,
            error: Some(e.to_string()),
        },
    }
}

fn buscar<'a, T>(
    leidas: &'a [HojaLeida<T>],
    prefijo: &str,
    nivel: &str,
    indicada: Option<&str>,
) -> Resultado<&'a HojaLeida<T>> {
    let pedida = match indicada.filter(|i| !i.trim().is_empty()) {
        Some(i) => i.to_owned(),
        None => format!("{prefijo} {nivel}"),
    };
    let buscada = normalizar(&pedida);
    leidas
        .iter()
        .find(|h| normalizar(&h.nombre) == buscada)
        .ok_or_else(|| ErrorNucleo::Entrada(format!("el libro no tiene la hoja «{pedida}»")))
}

fn poner_hojas(nv: &mut Nivel, (e, c): DelNivel) {
    let sin_exactos = |x: &Espesor| Espesor {
        exactos: None,
        ..x.clone()
    };
    nv.esp = e
        .losas
        .iter()
        .map(|(id, x)| (*id, sin_exactos(x)))
        .collect();
    nv.carga.clone_from(&c.losas);
    nv.hojas = Some(Hojas {
        espesor: e.nombre.clone(),
        carga: c.nombre.clone(),
    });
}

/// Lo que no cuadra entre las dos hojas y el listado de diseño.
fn avisos_del_nivel(nv: &Nivel, (e, c): DelNivel) -> Resultado<Vec<String>> {
    let mut avisos = Vec::new();
    for (hoja, declaradas, leidas) in [
        (&e.nombre, e.declaradas, e.losas.len()),
        (&c.nombre, c.declaradas, c.losas.len()),
    ] {
        if let Some(d) = declaradas.filter(|d| usize::try_from(*d) != Ok(leidas)) {
            avisos.push(format!(
                "la hoja «{hoja}» declara {d} losas y trae {leidas}"
            ));
        }
    }
    if e.losas.len() != c.losas.len() {
        avisos.push(format!(
            "la hoja «{}» trae {} losas y «{}» trae {}",
            e.nombre,
            e.losas.len(),
            c.nombre,
            c.losas.len()
        ));
    }
    let luces = diferencias_de_luces(e, &nv.mom)?;
    for (clave, texto) in [
        (
            "distintas",
            format!(
                "tienen luces distintas en la hoja «{}» y en el listado de diseño",
                e.nombre
            ),
        ),
        (
            "solo_hoja",
            format!(
                "están en la hoja «{}» y no en el listado de diseño",
                e.nombre
            ),
        ),
        (
            "solo_listado",
            format!(
                "están en el listado de diseño y no en la hoja «{}»",
                e.nombre
            ),
        ),
    ] {
        let losas: Vec<&str> = luces[clave]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect();
        avisos.extend(aviso_de_losas(&losas, &texto));
    }
    avisos.extend(avisos_de_valores(nv, (e, c)));
    Ok(avisos
        .into_iter()
        .map(|a| format!("Cargas, nivel {}: {a}.", nv.nombre))
        .collect())
}

fn diferencias_de_luces(
    e: &HojaLeida<Espesor>,
    listado: &BTreeMap<u32, Momentos>,
) -> Resultado<Value> {
    let a_json = |r: serde_json::Result<Value>| r.map_err(|e| ErrorNucleo::Entrada(e.to_string()));
    hojas::diferencias_de_luces(
        &a_json(serde_json::to_value(&e.losas))?,
        &a_json(serde_json::to_value(listado))?,
    )
}

/// Los momentos salen del listado: si el libro trae otra carga u otro espesor, uno de los dos
/// está sin actualizar.
fn avisos_de_valores(nv: &Nivel, (e, c): DelNivel) -> Vec<String> {
    let numero = |s: &str| s.trim().parse::<f64>().ok();
    let del_listado = |id: u32| Some(numero(&nv.mom.get(&id)?.h_cm)? / 100.0);
    let difieren = |a: Option<f64>, b: Option<f64>, tolerancia: f64| matches!((a, b), (Some(a), Some(b)) if (a - b).abs() > tolerancia);
    let elegir = |difiere: &dyn Fn(u32, &Momentos) -> bool| -> Vec<String> {
        nv.mom
            .iter()
            .filter(|(id, m)| difiere(**id, m))
            .map(|(id, _)| id.to_string())
            .collect()
    };
    let cargas = elegir(&|id, m| {
        let hoja = c.losas.get(&id).and_then(|x| numero(&x.qu));
        difieren(hoja, numero(&m.q), TOLERANCIA_CARGA)
    });
    let exactos = |id: &u32| e.losas.get(id).and_then(|x| x.exactos).unwrap_or_default();
    let espesores = elegir(&|id, _| {
        let [_, adoptado] = exactos(&id);
        difieren(adoptado, del_listado(id), TOLERANCIA_ESPESOR)
    });
    // Se mira el espesor que sale en la memoria: el del listado y, si no está en él, el de la hoja.
    let delgadas: Vec<String> = e
        .losas
        .keys()
        .filter(|id| {
            let [calculado, adoptado] = exactos(id);
            matches!((del_listado(**id).or(adoptado), calculado), (Some(h), Some(min)) if h < min - DECIMA_DE_MILIMETRO)
        })
        .map(u32::to_string)
        .collect();
    let (sin_carga, sobran) = if c.losas.keys().eq(e.losas.keys()) {
        (Vec::new(), Vec::new()) // ya lo dicen los avisos de la hoja de espesores
    } else {
        (
            elegir(&|id, _| !c.losas.contains_key(&id)),
            c.losas
                .keys()
                .filter(|id| !nv.mom.contains_key(id))
                .map(u32::to_string)
                .collect(),
        )
    };
    [
        aviso_de_losas(&cargas, &format!("tienen una carga última distinta en la hoja «{}» y en el listado de diseño (la memoria usa la del listado)", c.nombre)),
        aviso_de_losas(&espesores, &format!("tienen un espesor distinto en la hoja «{}» y en el listado de diseño (la memoria usa el del listado)", e.nombre)),
        aviso_de_losas(&delgadas, &format!("llevan un espesor menor que el calculado en la hoja «{}»", e.nombre)),
        aviso_de_losas(&sin_carga, &format!("están en el listado de diseño y no en la hoja de cargas «{}»", c.nombre)),
        aviso_de_losas(&sobran, &format!("están en la hoja de cargas «{}» y no en el listado de diseño", c.nombre)),
    ]
    .into_iter()
    .flatten()
    .collect()
}

fn aviso_de_losas(losas: &[impl AsRef<str>], texto: &str) -> Option<String> {
    if losas.is_empty() {
        return None;
    }
    let muestra: Vec<&str> = losas
        .iter()
        .take(LOSAS_POR_AVISO)
        .map(AsRef::as_ref)
        .collect();
    let sigue = if losas.len() > LOSAS_POR_AVISO {
        "…"
    } else {
        ""
    };
    Some(format!(
        "{} losa(s) {texto}: {}{sigue}",
        losas.len(),
        muestra.join(", ")
    ))
}
