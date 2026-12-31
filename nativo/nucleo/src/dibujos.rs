//! Compara dos versiones de un dibujo, objeto por objeto, a partir de sus DXF.
//!
//! De cada objeto se guarda solo su huella y su sitio en el archivo; se vuelve a leer si difiere.
//! Así caben dibujos de cientos de MB en un equipo con poca memoria.

use std::collections::hash_map::{DefaultHasher, Entry};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::fs::File;
use std::hash::Hasher;
use std::io::{BufRead, BufReader, Read, Seek, SeekFrom};
use std::path::Path;

use serde::Serialize;

use crate::solidos::{self, Diferencia};
use crate::texto::decodificar;
use crate::{ErrorNucleo, Resultado};

/// Diferencia de posición que no cuenta como cambio, en unidades del dibujo.
pub const TOLERANCIA: f64 = 1e-6;

/// Por debajo de esta parte de objetos en común, los dibujos no son versiones uno del otro.
const PARTE_COMUN_MINIMA: f64 = 0.10;

const CAPA: u16 = 8;
const IDENTIFICADOR: u16 = 5;
const ESPACIO: [u16; 2] = [67, 410];

/// Desde AutoCAD 2013 la geometría de un sólido no va en el objeto, sino en registros aparte que lo
/// señalan por su identificador.
const SECCION_DE_SOLIDOS: &str = "ACDSDATA";
const REGISTRO_DE_SOLIDO: &[u8] = b"ACDSRECORD";
const DUENO_DEL_SOLIDO: u16 = 320;
const DATOS_BINARIOS: u16 = 310;
const MARCA_BINARIA: &[u8] = b"AutoCAD Binary DXF";

/// Lo que la comparación no mira, para decirlo siempre junto al resultado.
pub const ALCANCE: &str = "Se comparan los objetos del dibujo y de los bloques. No se comparan \
las tablas de capas y estilos, las presentaciones, las unidades, los grupos, el orden de dibujo, \
las definiciones de imágenes ni los datos que un programa guarda fuera del objeto.";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Objeto {
    pub id: String,
    pub tipo: String,
    pub capa: String,
    pub en_bloque: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Cambio {
    #[serde(flatten)]
    pub objeto: Objeto,
    /// Qué cambió, en palabras.
    pub cambios: Vec<String>,
}

#[derive(Debug, Default, Serialize)]
pub struct Comparacion {
    pub alcance: &'static str,
    pub tolerancia: f64,
    pub objetos_antes: usize,
    pub objetos_despues: usize,
    pub faltan: Vec<Objeto>,
    pub nuevos: Vec<Objeto>,
    pub cambian: Vec<Cambio>,
    /// Objetos de otro programa (Civil 3D y similares) que difieren; su interior no se interpreta.
    pub propios_distintos: Vec<Objeto>,
    /// Iguales salvo en sus enlaces internos: dueño, diccionarios, estilos enlazados.
    pub solo_enlaces: Vec<Objeto>,
    /// Solo cambia el espacio modelo o presentación. Suele venir de guardar con otra lámina a la
    /// vista, sin que nadie tocara el objeto.
    pub solo_espacio: Vec<Objeto>,
    /// Sólidos con otros bytes y la misma forma: solo se volvieron a guardar.
    pub solidos_regrabados: usize,
    pub avisos: Vec<String>,
}

impl Comparacion {
    /// No hay ninguna diferencia, ni siquiera de enlaces, ni nada que quedara sin comparar.
    pub fn son_iguales(&self) -> bool {
        self.faltan.is_empty()
            && self.nuevos.is_empty()
            && self.cambian.is_empty()
            && self.propios_distintos.is_empty()
            && self.solo_enlaces.is_empty()
            && self.solo_espacio.is_empty()
            && self.avisos.is_empty()
    }
}

/// Compara dos DXF de texto. Los objetos se emparejan por su identificador (handle).
pub fn comparar(antes: &Path, despues: &Path, tolerancia: f64) -> Resultado<Comparacion> {
    if !(tolerancia.is_finite() && tolerancia >= 0.0) {
        return Err(ErrorNucleo::Entrada(
            "la tolerancia debe ser un número positivo o cero".into(),
        ));
    }
    let (a, b) = (Indice::leer(antes)?, Indice::leer(despues)?);
    let mut r = Comparacion {
        alcance: ALCANCE,
        tolerancia,
        objetos_antes: a.total(),
        objetos_despues: b.total(),
        avisos: avisos(&a, &b),
        ..Comparacion::default()
    };
    let mut par = Par {
        antes: Lado::abrir(antes, &a)?,
        despues: Lado::abrir(despues, &b)?,
    };
    let ids: BTreeSet<u64> = a.fichas.keys().chain(b.fichas.keys()).copied().collect();
    for id in ids {
        match (a.fichas.get(&id), b.fichas.get(&id)) {
            (Some(x), Some(y)) if a.tipo(x) == b.tipo(y) => {
                let solido = par.solido(id)?;
                r.solidos_regrabados += usize::from(solido == Some(Diferencia::Ninguna));
                let solido = solido.and_then(cambio_del_solido);
                if solido.is_none() && x.sitio.igual(&y.sitio) {
                    continue;
                }
                let campos = (par.antes.campos(&x.sitio)?, par.despues.campos(&y.sitio)?);
                let codigos = codigos_distintos(a.tipo(x), &campos.0, &campos.1, tolerancia);
                if !codigos.is_empty() || solido.is_some() {
                    r.anotar(b.objeto(id, y), &codigos, solido);
                } else if enlaces(&campos.0) != enlaces(&campos.1) {
                    r.solo_enlaces.push(b.objeto(id, y));
                }
            }
            // El mismo identificador en otro tipo de objeto es otro objeto.
            (x, y) => {
                r.faltan.extend(x.map(|x| a.objeto(id, x)));
                r.nuevos.extend(y.map(|y| b.objeto(id, y)));
            }
        }
    }
    Ok(r)
}

/// Los dos archivos abiertos, para volver a leer lo que difiere.
struct Par<'a> {
    antes: Lado<'a>,
    despues: Lado<'a>,
}

struct Lado<'a> {
    ruta: &'a Path,
    archivo: File,
    indice: &'a Indice,
}

impl<'a> Lado<'a> {
    fn abrir(ruta: &'a Path, indice: &'a Indice) -> Resultado<Self> {
        Ok(Self {
            ruta,
            archivo: abrir(ruta)?,
            indice,
        })
    }

    fn campos(&mut self, s: &Sitio) -> Resultado<Vec<Campo>> {
        campos_de(&mut self.archivo, s).map_err(|e| ErrorNucleo::archivo(self.ruta, e))
    }

    fn solidos(&self, id: u64) -> &'a [Sitio] {
        self.indice.solidos.get(&id).map_or(&[], Vec::as_slice)
    }

    fn bytes(&mut self, s: &Sitio) -> Resultado<Option<Vec<u8>>> {
        Ok(bytes_de(&self.campos(s)?))
    }
}

impl Par<'_> {
    /// Diferencia entre los sólidos guardados aparte; `None` si no hay o son los mismos bytes.
    fn solido(&mut self, id: u64) -> Resultado<Option<Diferencia>> {
        let (a, b) = (self.antes.solidos(id), self.despues.solidos(id));
        if a.len() != b.len() {
            // Puede ser el mismo sólido guardado de otra manera, dentro del objeto o aparte.
            return Ok(Some(Diferencia::SinEntender));
        }
        let mut peor = None;
        for (x, y) in a.iter().zip(b).filter(|(x, y)| !x.igual(y)) {
            let d = match (self.antes.bytes(x)?, self.despues.bytes(y)?) {
                (Some(x), Some(y)) if x == y => continue,
                (Some(x), Some(y)) => solidos::comparar(&x, &y),
                _ => None,
            };
            peor = peor.max(Some(d.unwrap_or(Diferencia::SinEntender)));
        }
        Ok(peor)
    }
}

fn cambio_del_solido(d: Diferencia) -> Option<&'static str> {
    match d {
        Diferencia::Ninguna => None,
        Diferencia::Atributos => Some("datos que cuelgan del sólido, no su forma"),
        Diferencia::SinEntender => Some("datos del sólido, sin poder comprobar si cambia su forma"),
        Diferencia::Forma => Some("geometría del sólido"),
    }
}

/// Los datos binarios de un registro, escritos en hexadecimal.
fn bytes_de(campos: &[Campo]) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    for (_, valor) in campos.iter().filter(|(c, _)| *c == DATOS_BINARIOS) {
        let cifras: Option<Vec<u8>> = valor
            .trim()
            .chars()
            .map(|c| c.to_digit(16).map(|d| d as u8))
            .collect();
        for par in cifras?.chunks(2) {
            let [alto, bajo] = par else { return None };
            bytes.push(alto << 4 | bajo);
        }
    }
    Some(bytes)
}

impl Comparacion {
    fn anotar(&mut self, objeto: Objeto, codigos: &BTreeSet<u16>, solido: Option<&str>) {
        if solido.is_none() && codigos.iter().all(|c| ESPACIO.contains(c)) {
            self.solo_espacio.push(objeto);
        } else if es_propio(&objeto.tipo) {
            self.propios_distintos.push(objeto);
        } else {
            let cambios: BTreeSet<String> = codigos
                .iter()
                .map(|c| nombre_de(*c))
                .chain(solido.map(str::to_owned))
                .collect();
            self.cambian.push(Cambio {
                objeto,
                cambios: cambios.into_iter().collect(),
            });
        }
    }
}

fn avisos(a: &Indice, b: &Indice) -> Vec<String> {
    let mut avisos = Vec::new();
    for (cual, i) in [("primer", a), ("segundo", b)] {
        if i.total() == 0 {
            avisos.push(format!("el {cual} dibujo no trae ningún objeto."));
        }
        if i.sin_identificador > 0 {
            avisos.push(format!(
                "{} objeto(s) del {cual} dibujo no tienen identificador y no se compararon.",
                i.sin_identificador
            ));
        }
        if i.repetidos > 0 {
            avisos.push(format!(
                "{} objeto(s) del {cual} dibujo repiten el identificador de otro y no se compararon.",
                i.repetidos
            ));
        }
    }
    let comunes = a.fichas.keys().filter(|k| b.fichas.contains_key(k)).count();
    let menor = a.fichas.len().min(b.fichas.len());
    if menor > 0 && (comunes as f64) < PARTE_COMUN_MINIMA * menor as f64 {
        avisos.push(format!(
            "solo {comunes} objeto(s) tienen el mismo identificador en los dos dibujos: no parecen \
             versiones del mismo archivo, y «faltan» y «nuevos» pueden ser los mismos objetos."
        ));
    }
    avisos
}

/// Dónde está un objeto en el archivo y la huella de su contenido.
struct Ficha {
    sitio: Sitio,
    grupo: u32,
}

/// Un tramo del archivo y la huella de su contenido.
#[derive(Clone, Copy)]
struct Sitio {
    huella: u64,
    desde: u64,
    largo: u64,
}

impl Sitio {
    fn igual(&self, otro: &Self) -> bool {
        self.huella == otro.huella && self.largo == otro.largo
    }
}

/// Tipo, capa y si está dentro de un bloque.
type Grupo = (String, String, bool);

#[derive(Default)]
struct Indice {
    fichas: HashMap<u64, Ficha>,
    grupos: Vec<Grupo>,
    numeros: HashMap<Grupo, u32>,
    /// Registros con la geometría guardada aparte, por identificador del sólido.
    solidos: HashMap<u64, Vec<Sitio>>,
    sin_identificador: usize,
    repetidos: usize,
}

/// Objeto que se está leyendo.
struct EnCurso {
    tipo: String,
    capa: Option<String>,
    id: Option<u64>,
    huella: DefaultHasher,
    desde: u64,
}

impl Indice {
    fn leer(ruta: &Path) -> Resultado<Self> {
        let mut pares = Pares::abrir(ruta)?;
        let mut indice = Self::default();
        let mut seccion: Option<String> = None;
        let mut abre_seccion = false;
        let mut objeto: Option<EnCurso> = None;
        let mut solido: Option<(Option<u64>, DefaultHasher, u64)> = None;
        loop {
            let inicio = pares.posicion;
            let Some(codigo) = pares.siguiente()? else {
                return Err(ErrorNucleo::formato(
                    ruta,
                    "termina antes de tiempo (falta la marca EOF); vuelva a exportarlo",
                ));
            };
            let valor = &pares.valor;
            if codigo == 0 {
                if let Some(o) = objeto.take() {
                    indice.guardar(o, inicio, seccion.as_deref() == Some("BLOCKS"));
                }
                if let Some((Some(id), huella, desde)) = solido.take() {
                    indice.solidos.entry(id).or_default().push(Sitio {
                        huella: huella.finish(),
                        desde,
                        largo: inicio - desde,
                    });
                }
                abre_seccion = false;
                match valor.trim_ascii() {
                    b"EOF" => return Ok(indice),
                    b"SECTION" => abre_seccion = true,
                    b"ENDSEC" => seccion = None,
                    REGISTRO_DE_SOLIDO if seccion.as_deref() == Some(SECCION_DE_SOLIDOS) => {
                        solido = Some((None, DefaultHasher::new(), pares.posicion));
                    }
                    tipo if matches!(seccion.as_deref(), Some("ENTITIES" | "BLOCKS")) => {
                        objeto = Some(EnCurso {
                            tipo: decodificar(tipo),
                            capa: None,
                            id: None,
                            huella: DefaultHasher::new(),
                            desde: pares.posicion,
                        });
                    }
                    _ => {}
                }
            } else if abre_seccion && codigo == 2 {
                seccion = Some(decodificar(valor.trim_ascii()));
                abre_seccion = false;
            } else if let Some(o) = &mut objeto {
                o.huella.write_u16(codigo);
                o.huella.write_usize(valor.len());
                o.huella.write(valor);
                if codigo == IDENTIFICADOR && o.id.is_none() {
                    o.id = identificador_de(valor);
                } else if codigo == CAPA && o.capa.is_none() {
                    o.capa = Some(decodificar(valor));
                }
            } else if let Some((id, huella, _)) = &mut solido {
                match codigo {
                    DUENO_DEL_SOLIDO if id.is_none() => *id = identificador_de(valor),
                    DATOS_BINARIOS => huella.write(valor),
                    _ => {}
                }
            }
        }
    }

    fn guardar(&mut self, o: EnCurso, hasta: u64, en_bloque: bool) {
        let Some(id) = o.id else {
            self.sin_identificador += 1;
            return;
        };
        let grupo = self.numero_de((o.tipo, o.capa.unwrap_or_default(), en_bloque));
        match self.fichas.entry(id) {
            Entry::Occupied(_) => self.repetidos += 1,
            Entry::Vacant(v) => {
                v.insert(Ficha {
                    sitio: Sitio {
                        huella: o.huella.finish(),
                        desde: o.desde,
                        largo: hasta - o.desde,
                    },
                    grupo,
                });
            }
        }
    }

    fn numero_de(&mut self, grupo: Grupo) -> u32 {
        if let Some(n) = self.numeros.get(&grupo) {
            return *n;
        }
        let n = self.grupos.len() as u32;
        self.grupos.push(grupo.clone());
        self.numeros.insert(grupo, n);
        n
    }

    fn total(&self) -> usize {
        self.fichas.len() + self.sin_identificador + self.repetidos
    }

    fn tipo(&self, f: &Ficha) -> &str {
        &self.grupos[f.grupo as usize].0
    }

    fn objeto(&self, id: u64, f: &Ficha) -> Objeto {
        let (tipo, capa, en_bloque) = self.grupos[f.grupo as usize].clone();
        Objeto {
            id: format!("{id:X}"),
            tipo,
            capa,
            en_bloque,
        }
    }
}

/// Pares «código, valor» de un DXF, uno por uno y sin cargar el archivo.
struct Pares<'a> {
    ruta: &'a Path,
    lector: BufReader<File>,
    codigo: Vec<u8>,
    valor: Vec<u8>,
    posicion: u64,
    linea: u64,
}

impl<'a> Pares<'a> {
    fn abrir(ruta: &'a Path) -> Resultado<Self> {
        let mut lector = BufReader::with_capacity(1 << 20, abrir(ruta)?);
        let principio = lector
            .fill_buf()
            .map_err(|e| ErrorNucleo::archivo(ruta, e))?;
        if principio.starts_with(MARCA_BINARIA) {
            return Err(ErrorNucleo::formato(
                ruta,
                "es un DXF binario; expórtelo como DXF de texto (ASCII)",
            ));
        }
        if principio.starts_with(b"AC10") {
            return Err(ErrorNucleo::formato(
                ruta,
                "es un DWG; guárdelo antes como DXF",
            ));
        }
        let marca_utf8 = principio.starts_with(b"\xEF\xBB\xBF");
        let mut pares = Self {
            ruta,
            lector,
            codigo: Vec::new(),
            valor: Vec::new(),
            posicion: 0,
            linea: 0,
        };
        if marca_utf8 {
            pares.lector.consume(3);
            pares.posicion = 3;
        }
        Ok(pares)
    }

    /// Lee el par siguiente: devuelve su código y deja el valor en `valor`.
    fn siguiente(&mut self) -> Resultado<Option<u16>> {
        let error = |e| ErrorNucleo::archivo(self.ruta, e);
        let n = leer_linea(&mut self.lector, &mut self.codigo).map_err(error)?;
        if n == 0 {
            return Ok(None);
        }
        let m = leer_linea(&mut self.lector, &mut self.valor).map_err(error)?;
        self.linea += 2;
        self.posicion += (n + m) as u64;
        if m == 0 {
            return Ok(None);
        }
        codigo_de(&self.codigo).map(Some).ok_or_else(|| {
            ErrorNucleo::formato(
                self.ruta,
                format!("la línea {} no es un código de DXF", self.linea - 1),
            )
        })
    }
}

fn abrir(ruta: &Path) -> Resultado<File> {
    File::open(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))
}

/// Lee una línea sin su fin de línea; devuelve los bytes que ocupaba.
fn leer_linea(lector: &mut impl BufRead, linea: &mut Vec<u8>) -> std::io::Result<usize> {
    linea.clear();
    let n = lector.read_until(b'\n', linea)?;
    if linea.last() == Some(&b'\n') {
        linea.pop();
        if linea.last() == Some(&b'\r') {
            linea.pop();
        }
    }
    Ok(n)
}

fn identificador_de(valor: &[u8]) -> Option<u64> {
    u64::from_str_radix(std::str::from_utf8(valor).ok()?.trim(), 16).ok()
}

fn codigo_de(linea: &[u8]) -> Option<u16> {
    std::str::from_utf8(linea).ok()?.trim().parse().ok()
}

type Campo = (u16, String);

fn campos_de(archivo: &mut File, s: &Sitio) -> std::io::Result<Vec<Campo>> {
    archivo.seek(SeekFrom::Start(s.desde))?;
    let mut lector = BufReader::new(archivo.take(s.largo));
    let (mut codigo, mut valor) = (Vec::new(), Vec::new());
    let mut campos = Vec::new();
    while leer_linea(&mut lector, &mut codigo)? > 0 {
        leer_linea(&mut lector, &mut valor)?;
        // Los códigos ya se comprobaron al indexar.
        if let Some(c) = codigo_de(&codigo) {
            campos.push((c, decodificar(&valor)));
        }
    }
    Ok(campos)
}

/// Códigos que solo apuntan a otros objetos, según la referencia de DXF.
fn es_enlace(codigo: u16) -> bool {
    matches!(codigo, 102 | 320..=369 | 390..=399 | 480 | 481 | 1005)
}

/// Lo que se compara de un objeto: sin enlaces ni valores por defecto.
fn comparables<'a>(tipo: &str, campos: &'a [Campo]) -> Vec<&'a Campo> {
    campos
        .iter()
        .filter(|(c, v)| !es_enlace(*c) && !es_por_defecto(tipo, *c, v))
        .collect()
}

/// Valores que la referencia de DXF permite omitir: unos programas los escriben y otros no.
fn es_por_defecto(tipo: &str, codigo: u16, valor: &str) -> bool {
    let por_defecto = match (tipo, codigo) {
        ("LWPOLYLINE", 38 | 40..=43 | 70) => 0.0,
        ("MTEXT", 48) => return false, // ahí es el ancho de columna
        (_, 39 | 60 | 67 | 210 | 220) => 0.0,
        (_, 48 | 230) => 1.0,
        (_, 62) => 256.0,
        (_, 370) => -1.0,
        _ => return false,
    };
    !es_propio(tipo) && valor.trim().parse() == Ok(por_defecto)
}

fn enlaces(campos: &[Campo]) -> Vec<&Campo> {
    campos.iter().filter(|(c, _)| es_enlace(*c)).collect()
}

fn es_propio(tipo: &str) -> bool {
    tipo.starts_with("ACAD_PROXY") || tipo.starts_with("AEC")
}

/// Códigos cuyo valor cambia, sin contar los enlaces. Cero es «los mismos datos en otro orden».
fn codigos_distintos(tipo: &str, a: &[Campo], b: &[Campo], tolerancia: f64) -> BTreeSet<u16> {
    let (a, b) = (&comparables(tipo, a), &comparables(tipo, b));
    let igual = |codigo, x: &str, y: &str| {
        x == y || son_iguales(codigo, x, y, tolerancia_de(tipo, codigo, tolerancia))
    };
    if a.iter().map(|c| c.0).eq(b.iter().map(|c| c.0)) {
        return a
            .iter()
            .zip(b)
            .filter(|(x, y)| !igual(x.0, &x.1, &y.1))
            .map(|(x, _)| x.0)
            .collect();
    }
    // Con otra cantidad de datos (un vértice más), se compara la lista de cada código.
    let (de_a, de_b) = (por_codigo(a), por_codigo(b));
    let distintos: BTreeSet<u16> = de_a
        .keys()
        .chain(de_b.keys())
        .filter(|c| match (de_a.get(c), de_b.get(c)) {
            (Some(x), Some(y)) => {
                x.len() != y.len() || x.iter().zip(y).any(|(x, y)| !igual(**c, x, y))
            }
            _ => true,
        })
        .copied()
        .collect();
    // El orden solo dice algo si hay datos repetidos, como los vértices. La marca 100 no es un dato.
    let hay_repetidos = de_a.iter().any(|(c, v)| *c != 100 && v.len() > 1);
    if distintos.is_empty() && hay_repetidos {
        BTreeSet::from([0])
    } else {
        distintos
    }
}

fn por_codigo<'a>(campos: &[&'a Campo]) -> BTreeMap<u16, Vec<&'a str>> {
    let mut m: BTreeMap<u16, Vec<&str>> = BTreeMap::new();
    for (codigo, valor) in campos {
        m.entry(*codigo).or_default().push(valor);
    }
    m
}

/// La tolerancia pedida vale para las posiciones. En ángulos, escalas, curvaturas y vectores de
/// dirección, que no son longitudes, se usa la fija.
fn tolerancia_de(tipo: &str, codigo: u16, pedida: f64) -> f64 {
    let es_direccion = matches!(codigo % 10, 1) && matches!(tipo, "MTEXT" | "RAY" | "XLINE");
    match codigo {
        10..=39 if !es_direccion => pedida,
        _ => pedida.min(TOLERANCIA),
    }
}

/// Solo los códigos numéricos se comparan como número: un rótulo «2.50» no es igual a «2.5».
fn son_iguales(codigo: u16, a: &str, b: &str, tolerancia: f64) -> bool {
    let numeros = || Some((a.trim().parse::<f64>().ok()?, b.trim().parse::<f64>().ok()?));
    match codigo {
        10..=59 | 110..=149 | 210..=239 | 460..=469 | 1010..=1059 => {
            numeros().is_some_and(|(x, y)| (x - y).abs() <= tolerancia)
        }
        60..=99
        | 160..=179
        | 270..=289
        | 370..=389
        | 400..=409
        | 420..=429
        | 440..=459
        | 1060..=1071 => numeros().is_some_and(|(x, y)| x == y),
        _ => false,
    }
}

fn nombre_de(codigo: u16) -> String {
    match codigo {
        0 => "orden de los datos".into(),
        1 | 3 => "texto".into(),
        2 => "nombre".into(),
        6 => "tipo de línea".into(),
        7 => "estilo de texto".into(),
        8 => "capa".into(),
        10..=39 => "posición".into(),
        48 => "escala del tipo de línea".into(),
        60 => "visibilidad".into(),
        62 | 420 | 430 => "color".into(),
        67 | 410 => "espacio modelo o presentación".into(),
        370 => "grosor de línea".into(),
        440 => "transparencia".into(),
        1000..=1071 => "datos añadidos por un programa".into(),
        _ => format!("código {codigo}"),
    }
}
