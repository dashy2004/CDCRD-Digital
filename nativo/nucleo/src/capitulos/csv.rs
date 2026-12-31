//! Tablas en CSV: separador «;» o «,» y números con coma o punto decimal.
//!
//! Un número que se puede leer de dos maneras no se adivina: es un error hasta que el
//! proyecto declare el formato del archivo.

use indexmap::IndexMap;

use super::numeros::cuantos;
use super::valor::Valor;

/// Cómo vienen escritos los números, si el proyecto lo declara.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Declarado {
    pub decimal: Option<char>,
    pub miles: Option<char>,
}

impl Declarado {
    /// De los textos de `memoria.json`; vacíos, nada declarado.
    pub fn de(decimal: &str, miles: &str) -> Result<Self, String> {
        let marca = |texto: &str, que: &str| match texto {
            "" => Ok(None),
            "." => Ok(Some('.')),
            "," => Ok(Some(',')),
            otro => Err(format!("{que} de los datos es «.» o «,», no «{otro}»")),
        };
        let d = Self {
            decimal: marca(decimal, "el decimal")?,
            miles: marca(miles, "el separador de miles")?,
        };
        match (d.decimal, d.miles) {
            (None, Some(_)) => {
                Err("si declara el separador de miles, declare también el decimal".into())
            }
            (Some(a), Some(b)) if a == b => Err(format!(
                "el decimal y el separador de miles no pueden ser los dos «{a}»"
            )),
            _ => Ok(d),
        }
    }
}

/// Una celda con la línea y la columna de donde salió.
struct Celda<'a> {
    texto: &'a str,
    linea: usize,
    columna: &'a str,
}

impl Celda<'_> {
    fn lugar(&self) -> String {
        format!(
            "«{}» (línea {}, columna «{}»)",
            self.texto, self.linea, self.columna
        )
    }
}

/// Lee el texto de un CSV como una lista de filas, cada una con sus columnas por nombre.
pub(crate) fn leer(texto: &str, declarado: Declarado) -> Result<Valor, String> {
    let texto = texto.trim_start_matches('\u{FEFF}');
    let registros = registros(texto)?;
    let Some(((_, encabezado), filas)) = registros.split_first() else {
        return Err("está vacío".into());
    };
    let nombres: Vec<&str> = encabezado.iter().map(|n| n.trim()).collect();
    if let Some(i) = nombres.iter().position(|n| n.is_empty()) {
        return Err(format!(
            "la columna {} no tiene nombre en el encabezado",
            i + 1
        ));
    }
    if let Some(repetido) = nombres
        .iter()
        .enumerate()
        .find(|(i, n)| nombres[..*i].contains(n))
    {
        return Err(format!(
            "la columna «{}» está repetida en el encabezado",
            repetido.1
        ));
    }
    let mut celdas = Vec::new();
    for (linea, campos) in filas {
        if campos.len() != nombres.len() {
            return Err(format!(
                "la línea {linea} tiene {} y el encabezado, {}",
                cuantos(campos.len(), "campo", "campos"),
                nombres.len()
            ));
        }
        celdas.extend(campos.iter().zip(&nombres).map(|(c, columna)| Celda {
            texto: c.trim(),
            linea: *linea,
            columna,
        }));
    }
    let decimal = match declarado.decimal {
        Some(d) => Some(d),
        None => decimal_deducido(&celdas)?,
    };
    let valores = celdas
        .iter()
        .map(|c| valor(c.texto, decimal, declarado.miles));
    let filas = valores
        .collect::<Vec<Valor>>()
        .chunks(nombres.len())
        .map(|fila| {
            let pares = nombres
                .iter()
                .map(|n| (*n).to_owned())
                .zip(fila.iter().cloned());
            Valor::Grupo(pares.collect::<IndexMap<String, Valor>>())
        })
        .collect();
    Ok(Valor::Lista(filas))
}

/// Las líneas con algo, partidas en campos, con su número de línea. Un campo entre comillas
/// puede llevar el separador, saltos de línea y comillas dobladas.
fn registros(texto: &str) -> Result<Vec<(usize, Vec<String>)>, String> {
    let primera = texto.lines().find(|l| !l.trim().is_empty()).unwrap_or("");
    let separador = if fuera_de_comillas(primera).any(|c| c == ';') {
        ';'
    } else {
        ','
    };
    let (mut registros, mut campos, mut campo) = (Vec::new(), Vec::new(), String::new());
    let (mut linea, mut comienzo, mut entre_comillas, mut con_algo) = (1, 1, false, false);
    let mut letras = texto.chars().peekable();
    while let Some(c) = letras.next() {
        match c {
            '"' if entre_comillas && letras.peek() == Some(&'"') => {
                letras.next();
                campo.push('"');
            }
            '"' => {
                entre_comillas = !entre_comillas;
                con_algo = true;
            }
            c if c == separador && !entre_comillas => {
                campos.push(std::mem::take(&mut campo));
                con_algo = true;
            }
            '\n' | '\r' if !entre_comillas => {
                if c == '\r' && letras.peek() == Some(&'\n') {
                    letras.next();
                }
                if con_algo || !campo.trim().is_empty() {
                    campos.push(std::mem::take(&mut campo));
                    registros.push((comienzo, std::mem::take(&mut campos)));
                }
                campo.clear();
                con_algo = false;
                linea += 1;
                comienzo = linea;
            }
            c => {
                linea += usize::from(c == '\n');
                campo.push(c);
            }
        }
    }
    if entre_comillas {
        return Err(format!(
            "las comillas abiertas en la línea {comienzo} no se cierran"
        ));
    }
    if con_algo || !campo.trim().is_empty() {
        campos.push(campo);
        registros.push((comienzo, campos));
    }
    Ok(registros)
}

fn fuera_de_comillas(linea: &str) -> impl Iterator<Item = char> + '_ {
    let mut dentro = false;
    linea.chars().filter(move |c| {
        dentro ^= *c == '"';
        !dentro
    })
}

/// Cómo está escrita una celda que parece un número.
#[derive(Debug, PartialEq)]
enum Forma {
    Entero,
    /// Una sola marca; `dudosa` si también podría separar miles, como en «1,250».
    Decimal {
        marca: char,
        dudosa: bool,
    },
    /// Con separador de miles, como «1,234.5» o «1.234.567».
    Agrupado,
}

/// Signo, cifras con sus marcas y exponente; `None` si la celda no parece un número.
fn partes(texto: &str) -> Option<(&str, &str, &str)> {
    let sin_signo = texto.strip_prefix(['-', '+']).unwrap_or(texto);
    let signo = &texto[..texto.len() - sin_signo.len()];
    let corte = sin_signo.find(['e', 'E']).unwrap_or(sin_signo.len());
    let (cuerpo, exponente) = sin_signo.split_at(corte);
    let cifras = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let exponente_valido = match exponente.get(1..) {
        None => true,
        Some(e) => cifras(e.strip_prefix(['-', '+']).unwrap_or(e)),
    };
    let de_numero = |b: u8| b.is_ascii_digit() || b == b'.' || b == b',';
    let extremos = cuerpo.as_bytes().first().is_some_and(u8::is_ascii_digit)
        && cuerpo.as_bytes().last().is_some_and(u8::is_ascii_digit);
    (exponente_valido && extremos && cuerpo.bytes().all(de_numero))
        .then_some((signo, cuerpo, exponente))
}

fn forma(texto: &str) -> Option<Forma> {
    let (_, cuerpo, exponente) = partes(texto)?;
    let grupos: Vec<&str> = cuerpo.split(['.', ',']).collect();
    let marcas: Vec<char> = cuerpo.chars().filter(|c| matches!(c, '.' | ',')).collect();
    if grupos.iter().any(|g| g.is_empty()) {
        return None;
    }
    let de_miles =
        |g: &[&str]| g[0].len() <= 3 && g[0] != "0" && g[1..].iter().all(|x| x.len() == 3);
    match marcas.as_slice() {
        [] => Some(Forma::Entero),
        [marca] => Some(Forma::Decimal {
            marca: *marca,
            dudosa: exponente.is_empty() && de_miles(&grupos),
        }),
        [primeras @ .., ultima] => {
            let iguales = primeras.iter().all(|m| m == &primeras[0]);
            let todas = iguales && *ultima == primeras[0] && de_miles(&grupos);
            let con_decimal =
                iguales && *ultima != primeras[0] && de_miles(&grupos[..grupos.len() - 1]);
            (exponente.is_empty() && (todas || con_decimal)).then_some(Forma::Agrupado)
        }
    }
}

/// La marca decimal que usa el archivo, si sus números no dejan duda.
fn decimal_deducido(celdas: &[Celda]) -> Result<Option<char>, String> {
    let declare = "declare el formato del archivo en datos_capitulos, por ejemplo \
                   {\"ruta\": \"…\", \"decimal\": \".\", \"miles\": \",\"}";
    let con_forma = |buscada: fn(&Forma) -> bool| {
        let mut halladas = celdas
            .iter()
            .filter(move |c| forma(c.texto).is_some_and(|f| buscada(&f)));
        halladas.next()
    };
    if let Some(c) = con_forma(|f| *f == Forma::Agrupado) {
        return Err(format!(
            "{} lleva separador de miles y se puede leer de más de una manera; {declare}",
            c.lugar()
        ));
    }
    let coma = con_forma(|f| {
        matches!(
            f,
            Forma::Decimal {
                marca: ',',
                dudosa: false
            }
        )
    });
    let punto = con_forma(|f| {
        matches!(
            f,
            Forma::Decimal {
                marca: '.',
                dudosa: false
            }
        )
    });
    let dudosa_con = |marca: char| {
        celdas.iter().find(|c| {
            forma(c.texto)
                == Some(Forma::Decimal {
                    marca,
                    dudosa: true,
                })
        })
    };
    let duda = |c: &Celda| {
        let sin_marca: String = c
            .texto
            .chars()
            .filter(|x| !matches!(x, '.' | ','))
            .collect();
        let con_punto = c.texto.replace(',', ".");
        format!(
            "{} puede ser {sin_marca} o {con_punto}; {declare}",
            c.lugar()
        )
    };
    match (coma, punto) {
        (Some(a), Some(b)) => Err(format!(
            "mezcla la coma y el punto decimal: {} y {}; {declare}",
            a.lugar(),
            b.lugar()
        )),
        (Some(_), None) => dudosa_con('.').map_or(Ok(Some(',')), |c| Err(duda(c))),
        (None, Some(_)) => dudosa_con(',').map_or(Ok(Some('.')), |c| Err(duda(c))),
        (None, None) => match dudosa_con(',').or_else(|| dudosa_con('.')) {
            Some(c) => Err(duda(c)),
            None => Ok(None),
        },
    }
}

/// El valor de una celda: número si lo es con ese decimal y esos miles, y si no, texto.
fn valor(texto: &str, decimal: Option<char>, miles: Option<char>) -> Valor {
    if texto.is_empty() {
        return Valor::Vacio;
    }
    numero(texto, decimal.unwrap_or('.'), miles).map_or_else(
        || Valor::Texto(texto.to_owned()),
        |(x, escrito)| Valor::Numero(x, escrito),
    )
}

fn numero(texto: &str, decimal: char, miles: Option<char>) -> Option<(f64, String)> {
    let (signo, cuerpo, exponente) = partes(texto)?;
    let (entero, fraccion) = match cuerpo.split_once(decimal) {
        Some((e, f)) => (e, Some(f)),
        None => (cuerpo, None),
    };
    let cifras = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let entero_limpio = match miles.filter(|m| entero.contains(*m)) {
        Some(m) => {
            let grupos: Vec<&str> = entero.split(m).collect();
            let bien = grupos[0].len() <= 3 && grupos[1..].iter().all(|g| g.len() == 3);
            (bien && grupos.iter().all(|g| cifras(g))).then(|| grupos.concat())?
        }
        None => entero.to_owned(),
    };
    if !cifras(&entero_limpio) || fraccion.is_some_and(|f| !cifras(f)) {
        return None;
    }
    let signo = if signo == "-" { "-" } else { "" };
    let fraccion = fraccion.map_or_else(String::new, |f| format!(".{f}"));
    let escrito = format!("{signo}{entero_limpio}{fraccion}{exponente}");
    let x: f64 = escrito.parse().ok()?;
    x.is_finite().then_some((x, escrito))
}

#[cfg(test)]
#[path = "csv_pruebas.rs"]
mod pruebas;
