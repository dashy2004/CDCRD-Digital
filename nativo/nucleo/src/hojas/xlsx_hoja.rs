//! Las celdas de una hoja `.xlsx`, con las mismas reglas que `openpyxl` en modo de solo
//! lectura y solo valores: el último valor calculado de cada fórmula.

use std::collections::{HashMap, HashSet};

use super::celda::{recortar, Celda, Hoja};
use super::fecha::Fecha;
use super::limites::Presupuesto;
use super::xml::{recorrer, Nodo};

pub(super) const PRINCIPAL: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
const FILA_MAXIMA: usize = 1_048_576;
const COLUMNA_MAXIMA: usize = 16_384;
/// Excel admite 255 caracteres en un formato de número.
const FORMATO_MAXIMO: usize = 1_000;
const ERRORES_DE_CELDA: [&str; 7] = [
    "#DIV/0!", "#N/A", "#NAME?", "#NULL!", "#NUM!", "#REF!", "#VALUE!",
];

/// Estilos de celda que muestran un número como fecha o como duración.
#[derive(Default)]
pub(super) struct Formatos {
    fechas: HashSet<usize>,
    duraciones: HashSet<usize>,
}

impl Formatos {
    pub fn leer(xml: &str) -> Result<Self, String> {
        let mut propios: HashMap<u32, String> = HashMap::new();
        let mut estilos: Vec<u32> = Vec::new();
        recorrer(xml, Some(PRINCIPAL), &["numFmts", "cellXfs"], |lista| {
            for n in &lista.hijos {
                let id = n.atributo("numFmtId").and_then(|i| i.parse().ok());
                match n.nombre.as_str() {
                    "numFmt" => {
                        if let (Some(id), Some(codigo)) = (id, n.atributo("formatCode")) {
                            propios.insert(id, codigo.to_owned());
                        }
                    }
                    "xf" => estilos.push(id.unwrap_or(0)),
                    _ => {}
                }
            }
            Ok(())
        })?;
        if propios.values().any(|c| c.len() > FORMATO_MAXIMO) {
            return Err("el libro trae un formato de número demasiado largo".into());
        }
        // Cada formato propio se examina una sola vez, aunque lo usen miles de estilos.
        let clases: HashMap<u32, (bool, bool)> = propios
            .iter()
            .map(|(id, codigo)| (*id, (es_fecha(codigo), es_duracion(codigo))))
            .collect();
        let mut formatos = Self::default();
        for (indice, id) in estilos.iter().enumerate() {
            let (fecha, duracion) = clases
                .get(id)
                .copied()
                .unwrap_or((matches!(id, 14..=22 | 45..=47), *id == 46));
            if fecha {
                formatos.fechas.insert(indice);
            }
            if duracion {
                formatos.duraciones.insert(indice);
            }
        }
        Ok(formatos)
    }
}

/// Solo cuenta la primera sección del formato, sin textos entre comillas ni colores.
fn es_fecha(codigo: &str) -> bool {
    let mut resto = codigo.split(';').next().unwrap_or_default();
    let mut limpio = String::new();
    while let Some(c) = resto.chars().next() {
        let cierre = match c {
            '"' => resto[1..].find('"'),
            '[' => resto[1..]
                .find(']')
                .filter(|f| !matches!(&resto[1..=*f], "h" | "hh" | "m" | "mm" | "s" | "ss")),
            _ => None,
        };
        match cierre {
            Some(f) => resto = &resto[f + 2..],
            None => {
                limpio.push(c);
                resto = &resto[c.len_utf8()..];
            }
        }
    }
    let mut anterior = ' ';
    limpio.chars().any(|c| {
        let letra = "dmhysDMHYS".contains(c) && !matches!(anterior, '_' | '\\');
        anterior = c;
        letra
    })
}

/// Horas, minutos o segundos acumulados: `[h]:mm`, `[mm]`, `[ss]`.
fn es_duracion(codigo: &str) -> bool {
    let primera = codigo.split(';').next().unwrap_or_default().to_lowercase();
    ["[h]", "[hh]", "[m]", "[mm]", "[s]", "[ss]"]
        .iter()
        .any(|m| primera.contains(m))
}

/// Texto de un `<si>` o `<is>`: el simple y el de cada tramo con formato, sin la fonética.
pub(super) fn texto_enriquecido(nodo: &Nodo) -> String {
    let mut texto = String::new();
    for hijo in &nodo.hijos {
        match hijo.nombre.as_str() {
            "t" => texto.push_str(&hijo.texto),
            "r" => texto.extend(hijo.hijo("t").map(|t| t.texto.as_str())),
            _ => {}
        }
    }
    texto
}

pub(super) struct Contexto {
    pub cadenas: Vec<String>,
    pub formatos: Formatos,
    pub desde_1904: bool,
    /// La hoja la escribió un programa: lo que `openpyxl` pasa por alto es un error.
    pub estricta: bool,
}

/// Columna (desde 1) de una referencia como `BC12`.
fn columna_de(referencia: &str) -> Option<usize> {
    let corte = referencia.find(|c: char| !c.is_ascii_alphabetic())?;
    let (letras, fila) = referencia.split_at(corte);
    if !(1..=3).contains(&letras.len()) || !fila.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let columna = letras.bytes().fold(0, |n, b| {
        n * 26 + usize::from(b.to_ascii_uppercase() - b'A' + 1)
    });
    (columna <= COLUMNA_MAXIMA).then_some(columna)
}

/// Un número como lo convierte `openpyxl`: decimal solo si trae punto o exponente.
fn numero(texto: &str) -> Option<Celda> {
    let limpio = recortar(texto);
    if texto.contains(['.', 'e', 'E']) {
        let x: f64 = limpio.parse().ok()?;
        x.is_finite().then_some(Celda::Real(x))
    } else {
        limpio.parse().ok().map(Celda::Entero)
    }
}

fn valor_de(celda: &Nodo, ctx: &Contexto) -> Result<Celda, String> {
    let tipo = celda.atributo("t").unwrap_or("n");
    if tipo == "inlineStr" {
        let texto = celda.hijo("is").map(texto_enriquecido);
        return Ok(texto.map_or(Celda::Vacia, Celda::Texto));
    }
    let Some(v) = celda.hijo("v").map(|v| v.texto.as_str()) else {
        return Ok(Celda::Vacia);
    };
    if v.is_empty() {
        return Ok(Celda::Vacia);
    }
    let malo = || format!("valor de celda no válido: «{v}»");
    Ok(match tipo {
        "n" => {
            let estilo = celda
                .atributo("s")
                .filter(|s| !s.is_empty())
                .map(|s| {
                    s.parse::<usize>()
                        .map_err(|_| format!("estilo no válido: «{s}»"))
                })
                .transpose()?
                .unwrap_or(0);
            let leido = numero(v).ok_or_else(malo)?;
            match leido.numero() {
                Some(serie) if ctx.formatos.fechas.contains(&estilo) => {
                    let duracion = ctx.formatos.duraciones.contains(&estilo);
                    // Fuera de rango, openpyxl la trata como celda con error.
                    Fecha::desde_serie(serie, ctx.desde_1904, duracion)
                        .map_or(Celda::Error, Celda::Fecha)
                }
                _ => leido,
            }
        }
        "s" => {
            let indice: usize = recortar(v).parse().map_err(|_| malo())?;
            Celda::Texto(ctx.cadenas.get(indice).ok_or_else(malo)?.clone())
        }
        "b" => Celda::Logico(recortar(v).parse::<i64>().map_err(|_| malo())? != 0),
        "d" => Celda::Fecha(Fecha::desde_iso(v).ok_or_else(malo)?),
        _ => Celda::Texto(v.to_owned()),
    })
}

fn sin_error_de_celda(celda: Celda) -> Celda {
    match celda.texto() {
        Some(s) if ERRORES_DE_CELDA.contains(&s) => Celda::Error,
        _ => celda,
    }
}

/// Una fórmula cuyo resultado no está en el archivo; Excel sí guarda el que es un texto vacío.
fn sin_calcular(celda: &Nodo) -> bool {
    let valor = celda.hijo("v").map(|v| v.texto.as_str());
    let texto_vacio = valor == Some("") && celda.atributo("t") == Some("str");
    celda.hijo("f").is_some() && valor.unwrap_or_default().is_empty() && !texto_vacio
}

/// Rechaza una celda sin calcular, repetida o que no va detrás de la columna `previa`.
fn comprobar_celda(c: &Nodo, numero: usize, columna: usize, previa: usize) -> Result<(), String> {
    let referencia = c.atributo("r").filter(|r| !r.is_empty());
    let sitio = || match referencia {
        Some(r) => format!("la celda {r}"),
        None => format!("la columna {columna} de la fila {numero}"),
    };
    let otra_fila = referencia.is_some_and(|r| {
        let cifras = r.trim_start_matches(|l: char| l.is_ascii_alphabetic());
        cifras.parse() != Ok(numero)
    });
    if otra_fila || columna <= previa {
        return Err(format!(
            "{} está repetida o fuera de orden en la fila {numero}; vuelva a exportar el libro",
            sitio()
        ));
    }
    if sin_calcular(c) {
        return Err(format!(
            "{} tiene una fórmula sin su valor guardado: abra el libro en Excel y guárdelo",
            sitio()
        ));
    }
    Ok(())
}

/// Las celdas de un `<row>`; la fila llega hasta la columna de la última que aparece.
fn fila_de(
    fila: &Nodo,
    numero: usize,
    ctx: &Contexto,
    presupuesto: &mut Presupuesto,
) -> Result<Vec<Celda>, String> {
    let mut celdas: Vec<(usize, Celda)> = Vec::new();
    let mut columna = 0;
    for c in fila.hijos.iter() {
        let valor = valor_de(c, ctx)?;
        // Un texto compartido se copia en cada celda que lo usa.
        presupuesto.texto(valor.texto().map_or(0, str::len))?;
        let previa = columna;
        columna = match c.atributo("r").filter(|r| !r.is_empty()) {
            Some(r) => columna_de(r).ok_or_else(|| format!("celda no válida: «{r}»"))?,
            None => columna + 1,
        };
        let valor = if ctx.estricta {
            comprobar_celda(c, numero, columna, previa)?;
            valor
        } else {
            sin_error_de_celda(valor)
        };
        celdas.push((columna, valor));
    }
    let ancho = celdas.last().map_or(0, |(c, _)| *c);
    presupuesto.celdas(ancho)?;
    let mut salida = vec![Celda::Vacia; ancho];
    for (c, valor) in celdas {
        if c <= ancho {
            salida[c - 1] = valor;
        }
    }
    Ok(salida)
}

/// Número de fila declarado; admite «3.0» como `openpyxl`.
fn indice_de(texto: &str) -> Option<usize> {
    let x: f64 = recortar(texto).parse().ok()?;
    (x.fract() == 0.0 && (0.0..=FILA_MAXIMA as f64).contains(&x)).then_some(x as usize)
}

/// La primera celda escrita de la hoja, buscada en el comienzo de su XML: en la primera fila si
/// es A1 y, si no, en la segunda. `None` si ninguna fila cabe entera en él.
pub(super) fn comienzo_de(xml: &str, ctx: &Contexto) -> Option<Hoja> {
    let mut hoja = None;
    let mut indice = 0;
    // El XML está cortado: lo que importa es si dio tiempo a cerrar esa fila.
    let _ = recorrer(xml, Some(PRINCIPAL), &["row"], |fila| {
        indice = fila
            .atributo("r")
            .map_or(Some(indice + 1), indice_de)
            .ok_or("número de fila no válido")?;
        let mut celdas = Vec::new();
        for (i, c) in fila.hijos.iter().enumerate() {
            let columna = c.atributo("r").map_or(Some(i + 1), columna_de);
            celdas.push((columna.ok_or("celda no válida")?, valor_de(c, ctx)?));
        }
        celdas.retain(|(_, c)| !c.vacia());
        let Some((columna, primera)) = celdas.into_iter().next() else {
            return Ok(());
        };
        // Solo importa si es A1: rellenar hasta su sitio costaría memoria en un libro hostil.
        hoja = Some(match (indice, columna) {
            (0 | 1, 1) => vec![vec![primera]],
            _ => vec![Vec::new(), vec![primera]],
        });
        Err("ya está".into())
    });
    hoja
}

pub(super) fn leer_hoja(
    xml: &str,
    ctx: &Contexto,
    presupuesto: &mut Presupuesto,
) -> Result<Hoja, String> {
    let mut hoja = Hoja::new();
    let mut indice = 0;
    recorrer(xml, Some(PRINCIPAL), &["row"], |fila| {
        indice = match fila.atributo("r") {
            Some(r) => indice_de(r).ok_or_else(|| format!("número de fila no válido: «{r}»"))?,
            None => indice + 1,
        };
        if ctx.estricta && indice <= hoja.len() {
            return Err(format!(
                "la fila {indice} está repetida o fuera de orden; vuelva a exportar el libro"
            ));
        }
        let celdas = fila_de(&fila, indice, ctx, presupuesto)?;
        // Una fila repetida o fuera de orden no se cuenta, como en openpyxl.
        if indice > hoja.len() {
            presupuesto.celdas(indice - hoja.len())?;
            hoja.resize(indice - 1, Vec::new());
            hoja.push(celdas);
        }
        Ok(())
    })?;
    Ok(hoja)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn reconoce_formatos_de_fecha() {
        for f in [
            "dd/mm/yyyy",
            "h:mm",
            "[h]:mm:ss",
            "[$-409]d-mmm",
            "0;yyyy;m",
        ] {
            assert_eq!(es_fecha(f), f != "0;yyyy;m", "{f}");
        }
        for f in [
            "General",
            "0.00",
            "#,##0 \"días\"",
            "[Red]0.00",
            "0\\ \\m",
            "@",
        ] {
            assert!(!es_fecha(f), "{f}");
        }
        assert!(es_duracion("[h]:mm") && !es_duracion("h:mm"));
    }

    #[test]
    fn columnas_de_una_referencia() {
        assert_eq!(columna_de("A1"), Some(1));
        assert_eq!(columna_de("bc12"), Some(55));
        assert_eq!(columna_de("XFD1"), Some(16_384));
        for mala in ["1", "A", "XFE1", "ABCD1", "A1B", "Á1", ""] {
            assert_eq!(columna_de(mala), None, "{mala}");
        }
    }
}
