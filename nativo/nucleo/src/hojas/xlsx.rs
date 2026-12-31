//! El paquete `.xlsx` / `.xlsm`: lista de hojas, textos compartidos y formatos de fecha.

use std::collections::HashMap;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::Path;

use zip::result::ZipError;
use zip::ZipArchive;

use super::limites::{Opciones, Presupuesto, HOJAS};
use super::xlsx_hoja::{leer_hoja, texto_enriquecido, Contexto, Formatos, PRINCIPAL};
use super::xml::{recorrer, Nodo};
use super::Libro;

/// Atributos, en total, de una lista (hojas, relaciones, tipos de contenido).
const ATRIBUTOS_DE_LISTA: usize = 200_000;
const CADENAS_MAXIMAS: usize = 1_000_000;

const TIPOS_LIBRO: [&str; 4] = [
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml",
    "application/vnd.ms-excel.sheet.macroEnabled.main+xml",
    "application/vnd.openxmlformats-officedocument.spreadsheetml.template.main+xml",
    "application/vnd.ms-excel.template.macroEnabled.main+xml",
];
const TIPO_CADENAS: &str =
    "application/vnd.openxmlformats-officedocument.spreadsheetml.sharedStrings+xml";

struct Paquete {
    zip: ZipArchive<BufReader<File>>,
    /// Bytes, como máximo, de una parte ya descomprimida.
    por_parte: u64,
    /// Bytes que aún se pueden descomprimir.
    restante: u64,
}

impl Paquete {
    /// `None` si el archivo no trae esa parte.
    fn parte(&mut self, nombre: &str) -> Result<Option<String>, String> {
        let tope = self.por_parte.min(self.restante);
        let entrada = match self.zip.by_name(nombre) {
            Ok(e) => e,
            Err(ZipError::FileNotFound) => return Ok(None),
            Err(e) => return Err(format!("{nombre}: {e}")),
        };
        let mut texto = String::new();
        entrada
            .take(tope + 1)
            .read_to_string(&mut texto)
            .map_err(|e| format!("{nombre}: {e}"))?;
        if texto.len() as u64 > tope {
            return Err(format!("{nombre} es demasiado grande"));
        }
        self.restante -= texto.len() as u64;
        Ok(Some(texto))
    }

    fn obligatoria(&mut self, nombre: &str) -> Result<String, String> {
        self.parte(nombre)?
            .ok_or_else(|| format!("al archivo le falta {nombre}"))
    }
}

/// Elementos `buscados` de una parte, solo con sus atributos.
fn elementos(xml: &str, buscados: &[&str]) -> Result<Vec<Nodo>, String> {
    let mut todos = Vec::new();
    let mut atributos = 0;
    recorrer(xml, None, buscados, |mut n| {
        atributos += 1 + n.cuantos_atributos();
        if atributos > ATRIBUTOS_DE_LISTA {
            return Err("el XML trae demasiados elementos".into());
        }
        n.soltar_contenido();
        todos.push(n);
        Ok(())
    })?;
    Ok(todos)
}

/// Ruta dentro del zip del destino de una relación del libro.
fn resolver(carpeta: &str, destino: &str) -> String {
    let ruta = match destino.strip_prefix('/') {
        Some(absoluta) => absoluta.to_owned(),
        None if carpeta.is_empty() => destino.to_owned(),
        None => format!("{carpeta}/{destino}"),
    };
    let mut partes: Vec<&str> = Vec::new();
    for parte in ruta.split('/') {
        match parte {
            "" | "." => {}
            ".." => {
                partes.pop();
            }
            p => partes.push(p),
        }
    }
    partes.join("/")
}

/// Ruta del libro y, si la declara, de los textos compartidos.
fn rutas_principales(paquete: &mut Paquete) -> Result<(String, Option<String>), String> {
    let tipos = paquete.obligatoria("[Content_Types].xml")?;
    let declaradas = elementos(&tipos, &["Override", "Default"])?;
    let es_de = |n: &Nodo, admitidos: &[&str]| {
        n.atributo("ContentType")
            .is_some_and(|t| admitidos.contains(&t))
    };
    let parte_de = |admitidos: &[&str]| {
        declaradas
            .iter()
            .find(|n| n.nombre == "Override" && es_de(n, admitidos))
            .and_then(|n| n.atributo("PartName"))
            .map(|p| p.trim_start_matches('/').to_owned())
    };
    let por_defecto = || {
        declaradas
            .iter()
            .any(|n| n.nombre == "Default" && es_de(n, &TIPOS_LIBRO))
            .then(|| "xl/workbook.xml".to_owned())
    };
    let libro = parte_de(&TIPOS_LIBRO)
        .or_else(por_defecto)
        .ok_or("no es un libro de Excel válido: no declara su libro")?;
    Ok((libro, parte_de(&[TIPO_CADENAS])))
}

fn textos_compartidos(paquete: &mut Paquete, ruta: Option<&str>) -> Result<Vec<String>, String> {
    let Some(ruta) = ruta else {
        return Ok(Vec::new());
    };
    let xml = paquete.obligatoria(ruta)?;
    let mut textos = Vec::new();
    recorrer(&xml, Some(PRINCIPAL), &["si"], |si| {
        if textos.len() >= CADENAS_MAXIMAS {
            return Err("el libro trae demasiados textos distintos".into());
        }
        textos.push(texto_enriquecido(&si).replace("x005F_", ""));
        Ok(())
    })?;
    Ok(textos)
}

/// `(nombre, ruta)` de cada hoja de cálculo, en el orden del libro; las de gráficos no cuentan.
fn hojas(paquete: &mut Paquete, libro: &str, xml: &str) -> Result<Vec<(String, String)>, String> {
    let (carpeta, archivo) = libro.rsplit_once('/').unwrap_or(("", libro));
    let separador = if carpeta.is_empty() { "" } else { "/" };
    let ruta_relaciones = format!("{carpeta}{separador}_rels/{archivo}.rels");
    let relaciones = paquete.obligatoria(&ruta_relaciones)?;
    let destinos: HashMap<String, (String, bool)> = elementos(&relaciones, &["Relationship"])?
        .iter()
        .filter_map(|r| {
            let grafico = r.atributo("Type").is_some_and(|t| t.contains("chartsheet"));
            let destino = resolver(carpeta, r.atributo("Target")?);
            Some((r.atributo("Id")?.to_owned(), (destino, grafico)))
        })
        .collect();
    let mut lista = Vec::new();
    for hoja in elementos(xml, &["sheet"])? {
        let (Some(nombre), Some(id)) = (hoja.atributo("name"), hoja.atributo("id")) else {
            continue;
        };
        let (ruta, grafico) = destinos
            .get(id)
            .ok_or_else(|| format!("la hoja «{nombre}» no tiene archivo asociado"))?;
        if *grafico || paquete.zip.index_for_name(ruta).is_none() {
            continue;
        }
        if lista.iter().any(|(n, r)| n == nombre || r == ruta) {
            return Err(format!("el libro repite la hoja «{nombre}» o su archivo"));
        }
        if lista.len() >= HOJAS {
            return Err("el libro trae demasiadas hojas".into());
        }
        lista.push((nombre.to_owned(), ruta.clone()));
    }
    Ok(lista)
}

pub(super) fn leer(ruta: &Path, opciones: Opciones) -> Result<Libro, String> {
    let archivo = File::open(ruta).map_err(|e| e.to_string())?;
    let zip = ZipArchive::new(BufReader::new(archivo))
        .map_err(|e| format!("no es un libro de Excel válido: {e}"))?;
    let mut paquete = Paquete {
        zip,
        por_parte: opciones.parte,
        restante: opciones.total,
    };
    let (ruta_libro, ruta_cadenas) = rutas_principales(&mut paquete)?;
    let cadenas = textos_compartidos(&mut paquete, ruta_cadenas.as_deref())?;
    let xml_libro = paquete.obligatoria(&ruta_libro)?;
    let desde_1904 = elementos(&xml_libro, &["workbookPr"])?
        .iter()
        // Como openpyxl: cualquier texto que no niegue, afirma.
        .any(|n| {
            n.atributo("date1904")
                .is_some_and(|v| !matches!(v, "" | "0" | "f" | "false"))
        });
    let formatos = match paquete.parte("xl/styles.xml")? {
        Some(xml) => Formatos::leer(&xml)?,
        None => Formatos::default(),
    };
    let contexto = Contexto {
        cadenas,
        formatos,
        desde_1904,
        errores_como_texto: opciones.errores_como_texto,
    };
    let mut libro = Libro::default();
    let mut presupuesto = Presupuesto::from(opciones);
    for (nombre, ruta_hoja) in hojas(&mut paquete, &ruta_libro, &xml_libro)? {
        let xml = paquete.obligatoria(&ruta_hoja)?;
        let hoja = leer_hoja(&xml, &contexto, &mut presupuesto)
            .map_err(|e| format!("hoja «{nombre}»: {e}"))?;
        libro.insertar(nombre, hoja);
    }
    Ok(libro)
}
