//! Audita las piezas de un modelo a partir de una tabla CSV, sin abrir Revit.
//!
//! Mira la caja que envuelve a cada pieza, no su geometría: una columna inclinada que pasa junto
//! a un piso sale como hallazgo y lo juzga una persona.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::Path;

use regex_lite::Regex;
use serde::Serialize;

use crate::hojas::normalizar;
use crate::texto::decodificar;
use crate::{ErrorNucleo, Resultado};

/// Columnas de la tabla, separadas por «;». Cotas en m y volumen en m³.
pub const COLUMNAS: [&str; 14] = [
    "id",
    "categoria",
    "familia",
    "tipo",
    "nivel",
    "marca",
    "comentarios",
    "volumen_m3",
    "x_min",
    "y_min",
    "z_min",
    "x_max",
    "y_max",
    "z_max",
];

/// Lo que una pieza debe sobresalir a cada lado de un nivel para que lo cruce, en m.
pub const HOLGURA: f64 = 0.30;

/// Dos cajas que difieren menos que esto están en el mismo sitio, en m.
pub const MISMO_SITIO: f64 = 0.02;

/// Rastros de herramientas en los nombres, que no deben llegar a una entrega. El guion bajo separa
/// palabras: «CDX_L15» también cuenta.
const MARCAS_INTERNAS: &str =
    r"(?i)(^|[^a-z0-9])(cdx|mcp|agente|frente[ _-]?\d+)([^a-z0-9]|$)|codex|claude|chatgpt";

/// Categorías que se parten por nivel, como las deja `categoria_de`.
const VERTICALES: [&str; 3] = ["structural columns", "columns", "walls"];

#[derive(Debug, Clone, Default)]
pub struct Pieza {
    pub id: String,
    pub categoria: String,
    pub familia: String,
    pub tipo: String,
    pub nivel: String,
    pub marca: String,
    pub comentarios: String,
    pub volumen: Option<f64>,
    /// x, y, z mínimos y x, y, z máximos.
    pub caja: Option<[f64; 6]>,
}

#[derive(Debug, PartialEq, Serialize)]
pub struct Cruce {
    pub id: String,
    pub categoria: String,
    pub tipo: String,
    pub niveles: Vec<f64>,
}

#[derive(Debug, Default, Serialize)]
pub struct Auditoria {
    /// Elevaciones contra las que se comprobó.
    pub niveles: Vec<f64>,
    pub piezas: usize,
    /// Columnas y muros de la tabla; con cero, no se comprobó ningún cruce.
    pub verticales: usize,
    /// Las demás categorías, que no se miran al buscar cruces, y sus piezas.
    pub otras_categorias: BTreeMap<String, usize>,
    /// Niveles por encima o por debajo de todas las piezas: pueden estar en otro origen.
    pub niveles_fuera: Vec<f64>,
    pub cruzan_niveles: Vec<Cruce>,
    /// Columnas y muros sin cotas: no se sabe si cruzan un nivel.
    pub verticales_sin_cotas: Vec<String>,
    pub sin_tipo: Vec<String>,
    /// Tipo genérico y cuántas piezas lo usan.
    pub tipo_generico: BTreeMap<String, usize>,
    pub nivel_ajeno: Vec<String>,
    pub sin_marca: Vec<String>,
    pub marcas_internas: Vec<String>,
    /// Columnas y muros sin volumen o con volumen cero.
    pub sin_volumen: Vec<String>,
    /// Identificadores que aparecen más de una vez en la tabla.
    pub id_repetido: Vec<String>,
}

impl Auditoria {
    pub fn limpia(&self) -> bool {
        self.verticales > 0
            && self.tipo_generico.is_empty()
            && self.cruzan_niveles.is_empty()
            && self.niveles_fuera.is_empty()
            && [
                &self.verticales_sin_cotas,
                &self.sin_tipo,
                &self.nivel_ajeno,
                &self.sin_marca,
                &self.marcas_internas,
                &self.sin_volumen,
                &self.id_repetido,
            ]
            .iter()
            .all(|v| v.is_empty())
    }
}

/// Piezas que están en dos modelos a la vez.
#[derive(Debug, Default, PartialEq, Serialize)]
pub struct Repetidas {
    /// Piezas que traía el otro modelo.
    pub piezas_del_otro: usize,
    /// Piezas de los dos modelos sin cotas: no se buscaron por sitio.
    pub sin_cotas: usize,
    /// Mismo identificador, misma categoría y mismo sitio.
    pub mismo_id: Vec<String>,
    /// Mismo identificador y categoría, en otro sitio.
    pub mismo_id_en_otro_sitio: Vec<String>,
    /// Mismo identificador y categoría, pero alguna no trae cotas.
    pub mismo_id_sin_cotas: Vec<String>,
    /// Misma categoría y mismo sitio con otro identificador: el de aquí y el del otro modelo.
    pub mismo_sitio: Vec<[String; 2]>,
}

impl Repetidas {
    pub fn ninguna(&self) -> bool {
        self.mismo_id.is_empty()
            && self.mismo_id_en_otro_sitio.is_empty()
            && self.mismo_id_sin_cotas.is_empty()
            && self.mismo_sitio.is_empty()
    }
}

pub fn leer(ruta: &Path) -> Resultado<Vec<Pieza>> {
    let bytes = std::fs::read(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    interpretar(&decodificar(&bytes)).map_err(|e| ErrorNucleo::formato(ruta, e))
}

/// La marca U+FEFF se quita en todas partes: hay tablas que la llevan en cada fila, y dentro del
/// id haría pasar por distintas las piezas repetidas.
fn interpretar(texto: &str) -> Result<Vec<Pieza>, String> {
    let mut filas = filas_csv(&texto.replace('\u{FEFF}', ""))?.into_iter();
    let (_, cabecera) = filas.next().ok_or("la tabla está vacía")?;
    let mut lugar = [0; COLUMNAS.len()];
    for (l, columna) in lugar.iter_mut().zip(COLUMNAS) {
        *l = cabecera
            .iter()
            .position(|c| c.trim() == columna)
            .ok_or_else(|| format!("falta la columna «{columna}» (se separan con «;»)"))?;
    }
    let piezas: Vec<Pieza> = filas
        .map(|(linea, fila)| {
            if fila.len() != cabecera.len() {
                return Err(format!(
                    "la línea {linea} tiene {} celdas y la cabecera {}",
                    fila.len(),
                    cabecera.len()
                ));
            }
            pieza_de(&lugar.map(|l| fila[l].trim())).map_err(|e| format!("línea {linea}: {e}"))
        })
        .collect::<Result<_, String>>()?;
    if piezas.is_empty() {
        return Err("la tabla no trae ninguna pieza".into());
    }
    Ok(piezas)
}

fn pieza_de(celdas: &[&str; COLUMNAS.len()]) -> Result<Pieza, String> {
    let texto = |i: usize| celdas[i].to_owned();
    if celdas[0].is_empty() {
        return Err("la pieza no tiene id".into());
    }
    let mut cotas = [None; 6];
    for (i, c) in cotas.iter_mut().enumerate() {
        *c = numero(celdas[8 + i], COLUMNAS[8 + i])?;
    }
    let caja = match cotas {
        [Some(a), Some(b), Some(c), Some(d), Some(e), Some(f)] => {
            if a > d || b > e || c > f {
                return Err("una cota mínima es mayor que su máxima".into());
            }
            Some([a, b, c, d, e, f])
        }
        [None, None, None, None, None, None] => None,
        _ => return Err("faltan algunas de las seis cotas".into()),
    };
    Ok(Pieza {
        id: texto(0),
        categoria: texto(1),
        familia: texto(2),
        tipo: texto(3),
        nivel: texto(4),
        marca: texto(5),
        comentarios: texto(6),
        volumen: numero(celdas[7], COLUMNAS[7])?,
        caja,
    })
}

/// Número con punto o coma decimal; vacío si la celda lo está.
fn numero(celda: &str, columna: &str) -> Result<Option<f64>, String> {
    if celda.is_empty() {
        return Ok(None);
    }
    match celda.replace(',', ".").parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(Some(x)),
        _ => Err(format!("«{celda}» no es un número ({columna})")),
    }
}

/// Filas de un CSV con «;» y comillas, cada una con la línea en que empieza. Salta las vacías.
fn filas_csv(texto: &str) -> Result<Vec<(usize, Vec<String>)>, String> {
    let mut filas = Vec::new();
    let mut fila: Vec<String> = Vec::new();
    let mut celda = String::new();
    let (mut linea, mut empieza, mut entre_comillas) = (1, 1, false);
    let mut cerrada = false;
    let mut letras = texto.chars().peekable();
    while let Some(c) = letras.next() {
        linea += usize::from(c == '\n');
        // Tras cerrar las comillas solo puede acabar la celda; si no, eran comillas sueltas y las
        // filas de en medio se perderían dentro de una celda.
        if cerrada && !matches!(c, ';' | '\r' | '\n') {
            return Err(format!("la línea {empieza} trae unas comillas sueltas"));
        }
        cerrada = false;
        match c {
            '"' if entre_comillas && letras.peek() == Some(&'"') => {
                letras.next();
                celda.push('"');
            }
            '"' if entre_comillas => (entre_comillas, cerrada) = (false, true),
            _ if entre_comillas => celda.push(c),
            '"' if celda.is_empty() => entre_comillas = true,
            ';' => fila.push(std::mem::take(&mut celda)),
            '\r' => {}
            '\n' => {
                cerrar_fila(&mut filas, &mut fila, &mut celda, empieza);
                empieza = linea;
            }
            _ => celda.push(c),
        }
    }
    if entre_comillas {
        return Err(format!(
            "la línea {empieza} abre unas comillas que no cierra"
        ));
    }
    cerrar_fila(&mut filas, &mut fila, &mut celda, empieza);
    Ok(filas)
}

fn cerrar_fila(
    filas: &mut Vec<(usize, Vec<String>)>,
    fila: &mut Vec<String>,
    celda: &mut String,
    linea: usize,
) {
    if fila.is_empty() && celda.trim().is_empty() {
        celda.clear();
        return;
    }
    fila.push(std::mem::take(celda));
    filas.push((linea, std::mem::take(fila)));
}

/// Audita las piezas contra las elevaciones de los niveles, en m y en el mismo origen.
pub fn auditar(piezas: &[Pieza], niveles: &[f64], ajenos: &[&str]) -> Resultado<Auditoria> {
    if niveles.is_empty() || niveles.iter().any(|z| !z.is_finite()) {
        return Err(ErrorNucleo::Entrada(
            "indique la elevación de cada nivel, en m".into(),
        ));
    }
    let internas = Regex::new(MARCAS_INTERNAS).map_err(|e| ErrorNucleo::Entrada(e.to_string()))?;
    let ajenos: Vec<String> = ajenos.iter().map(|n| normalizar(n)).collect();
    let elegir = |cumple: &dyn Fn(&Pieza) -> bool| -> Vec<String> {
        let elegidas = piezas.iter().filter(|p| cumple(p));
        elegidas.map(|p| p.id.clone()).collect()
    };
    let mut tipo_generico = BTreeMap::new();
    for p in piezas.iter().filter(|p| es_generico(&p.tipo)) {
        *tipo_generico.entry(p.tipo.clone()).or_insert(0) += 1;
    }
    let mut otras_categorias = BTreeMap::new();
    for p in piezas.iter().filter(|p| !es_vertical(p)) {
        *otras_categorias.entry(p.categoria.clone()).or_insert(0) += 1;
    }
    Ok(Auditoria {
        niveles: niveles.to_vec(),
        otras_categorias,
        niveles_fuera: niveles_fuera(piezas, niveles),
        piezas: piezas.len(),
        verticales: piezas.iter().filter(|p| es_vertical(p)).count(),
        cruzan_niveles: piezas.iter().filter_map(|p| cruce(p, niveles)).collect(),
        verticales_sin_cotas: elegir(&|p| es_vertical(p) && p.caja.is_none()),
        sin_tipo: elegir(&|p| p.tipo.is_empty()),
        tipo_generico,
        nivel_ajeno: elegir(&|p| ajenos.contains(&normalizar(&p.nivel))),
        sin_marca: elegir(&|p| p.marca.is_empty()),
        marcas_internas: elegir(&|p| {
            [&p.familia, &p.tipo, &p.nivel, &p.comentarios, &p.marca]
                .iter()
                .any(|t| internas.is_match(t))
        }),
        sin_volumen: elegir(&|p| es_vertical(p) && !p.volumen.is_some_and(|v| v > 0.0)),
        id_repetido: repetidos(piezas),
    })
}

fn es_vertical(p: &Pieza) -> bool {
    VERTICALES.contains(&categoria_de(p).as_str())
}

/// Categoría sin tildes ni mayúsculas y con un solo nombre en los dos idiomas, para que se crucen
/// un modelo exportado en inglés y otro en español.
fn categoria_de(p: &Pieza) -> String {
    let c = normalizar(&p.categoria);
    match c.as_str() {
        "pilares estructurales" | "columnas estructurales" => "structural columns".into(),
        "pilares" | "columnas" => "columns".into(),
        "muros" => "walls".into(),
        "suelos" | "pisos" => "floors".into(),
        "armazon estructural" => "structural framing".into(),
        _ => c,
    }
}

fn niveles_fuera(piezas: &[Pieza], niveles: &[f64]) -> Vec<f64> {
    let cajas = || piezas.iter().filter_map(|p| p.caja);
    let abajo = cajas().map(|c| c[2]).fold(f64::INFINITY, f64::min) - HOLGURA;
    let arriba = cajas().map(|c| c[5]).fold(f64::NEG_INFINITY, f64::max) + HOLGURA;
    if abajo > arriba {
        return Vec::new(); // sin cotas; ya lo dice otro apartado
    }
    let fuera = niveles.iter().copied();
    fuera.filter(|z| *z < abajo || *z > arriba).collect()
}

fn es_generico(tipo: &str) -> bool {
    normalizar(tipo).starts_with("generic")
}

fn cruce(p: &Pieza, niveles: &[f64]) -> Option<Cruce> {
    let [_, _, abajo, _, _, arriba] = p.caja.filter(|_| es_vertical(p))?;
    let cruzados: Vec<f64> = niveles
        .iter()
        .copied()
        .filter(|z| abajo < z - HOLGURA && arriba > z + HOLGURA)
        .collect();
    (!cruzados.is_empty()).then(|| Cruce {
        id: p.id.clone(),
        categoria: p.categoria.clone(),
        tipo: p.tipo.clone(),
        niveles: cruzados,
    })
}

fn repetidos(piezas: &[Pieza]) -> Vec<String> {
    let mut vistos = BTreeSet::new();
    let dobles: BTreeSet<&str> = piezas
        .iter()
        .map(|p| p.id.as_str())
        .filter(|id| !vistos.insert(*id))
        .collect();
    dobles.into_iter().map(str::to_owned).collect()
}

/// Busca en `otras` las piezas de `piezas`, por identificador y por sitio.
pub fn repetidas(piezas: &[Pieza], otras: &[Pieza]) -> Repetidas {
    let mut por_id: HashMap<(&str, String), Vec<&Pieza>> = HashMap::new();
    for p in otras {
        let clave = (p.id.as_str(), categoria_de(p));
        por_id.entry(clave).or_default().push(p);
    }
    let mut por_x: Vec<(&[f64; 6], &Pieza)> = otras
        .iter()
        .filter_map(|p| Some((p.caja.as_ref()?, p)))
        .collect();
    por_x.sort_by(|a, b| a.0[0].total_cmp(&b.0[0]));

    let sin_cotas = |p: &[Pieza]| p.iter().filter(|p| p.caja.is_none()).count();
    let mut r = Repetidas {
        piezas_del_otro: otras.len(),
        sin_cotas: sin_cotas(piezas) + sin_cotas(otras),
        ..Repetidas::default()
    };
    for p in piezas {
        let categoria = categoria_de(p);
        if let Some(gemelas) = por_id.get(&(p.id.as_str(), categoria.clone())) {
            let en_su_sitio =
                |o: &&Pieza| matches!((&p.caja, &o.caja), (Some(a), Some(b)) if coinciden(a, b));
            let lista = if gemelas.iter().any(en_su_sitio) {
                &mut r.mismo_id
            } else if p.caja.is_none() || gemelas.iter().any(|o| o.caja.is_none()) {
                &mut r.mismo_id_sin_cotas
            } else {
                &mut r.mismo_id_en_otro_sitio
            };
            lista.push(p.id.clone());
        }
        let Some(caja) = &p.caja else { continue };
        let desde = por_x.partition_point(|(b, _)| b[0] < caja[0] - MISMO_SITIO);
        r.mismo_sitio.extend(
            por_x[desde..]
                .iter()
                .take_while(|(b, _)| b[0] <= caja[0] + MISMO_SITIO)
                .filter(|(b, o)| o.id != p.id && coinciden(caja, b) && categoria_de(o) == categoria)
                .map(|(_, o)| [p.id.clone(), o.id.clone()]),
        );
    }
    r
}

fn coinciden(a: &[f64; 6], b: &[f64; 6]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() <= MISMO_SITIO)
}
