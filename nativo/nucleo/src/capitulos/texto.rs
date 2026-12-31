//! El texto de los capítulos: `**negrita**`, `*cursiva*`, `$fórmula$`, `[[clave]]`, marcas de
//! datos y símbolos declarados.
//!
//! Lo que no llega a ser una marca de formato queda como texto: un asterisco de multiplicar o
//! un signo de dólar sueltos no son errores. Lo que viene de los datos nunca se toma por formato.

use super::lector::{partir, Lector, Parte};
use super::simbolos::{self, Simbolo};
use super::Tramo;
use crate::docx::Ecuacion;

/// Una letra de la plantilla; `fija` si salió de un dato y no puede ser formato.
#[derive(Clone, Copy)]
struct Letra {
    c: char,
    fija: bool,
}

/// Lo que empieza en una letra de la plantilla.
enum Marca {
    /// Una letra corriente, o la que sigue a una barra invertida.
    Letra(char, usize),
    /// `[[clave]]`: la clave y dónde sigue el texto.
    Cita(String, usize),
    /// `$…$`: la fórmula y dónde sigue el texto.
    Formula(String, usize),
    /// Uno o dos asteriscos que abren o cierran un formato.
    Asteriscos(usize),
}

impl Lector<'_> {
    /// Una fórmula con sus marcas ya cambiadas. `None` si no se entiende; queda anotado.
    pub fn formula(&mut self, plantilla: &str) -> Option<Ecuacion> {
        let antes = self.errores.len();
        let fuente = self.sustituir(plantilla);
        if self.errores.len() > antes {
            return None;
        }
        self.analizar(&fuente)
    }

    fn analizar(&mut self, fuente: &str) -> Option<Ecuacion> {
        match Ecuacion::analizar(fuente) {
            Ok(e) => Some(e),
            Err(e) => {
                self.error(format!("la fórmula «{fuente}» no se entiende: {e}"));
                None
            }
        }
    }

    /// Un texto sin formato, con los subíndices de los símbolos declarados.
    pub fn texto_llano(&self, texto: &str) -> Vec<Tramo> {
        let mut e = Escritor::default();
        e.texto.push_str(texto);
        e.cerrar_texto(&self.simbolos);
        e.tramos
    }

    /// Los tramos de un texto con formato.
    pub fn tramos(&mut self, plantilla: &str) -> Vec<Tramo> {
        let letras = self.letras(plantilla);
        let mut e = Escritor::default();
        let mut i = 0;
        while i < letras.len() {
            match marca_en(&letras, i, &e) {
                Marca::Letra(c, sigue) => {
                    e.texto.push(c);
                    i = sigue;
                }
                Marca::Cita(clave, sigue) => {
                    self.citar(&clave);
                    e.cerrar_texto(&self.simbolos);
                    e.tramos.push(Tramo::Referencia(clave));
                    i = sigue;
                }
                Marca::Formula(fuente, sigue) => {
                    e.cerrar_texto(&self.simbolos);
                    e.tramos.extend(self.analizar(&fuente).map(Tramo::Formula));
                    i = sigue;
                }
                Marca::Asteriscos(largo) => {
                    e.cerrar_texto(&self.simbolos);
                    if largo == 2 {
                        e.negrita = !e.negrita;
                    } else {
                        e.cursiva = !e.cursiva;
                    }
                    i += largo;
                }
            }
        }
        e.cerrar_texto(&self.simbolos);
        e.tramos
    }

    /// La plantilla letra a letra, con las marcas de datos ya cambiadas y señaladas.
    fn letras(&mut self, plantilla: &str) -> Vec<Letra> {
        let partes = match partir(plantilla) {
            Ok(p) => p,
            Err(e) => {
                self.error(e);
                return Vec::new();
            }
        };
        let mut letras = Vec::with_capacity(plantilla.len());
        for parte in partes {
            match parte {
                Parte::Texto(t) => letras.extend(t.chars().map(|c| Letra { c, fija: false })),
                Parte::Marca(m) => {
                    let dato = self.texto_de_marca(m).unwrap_or_default();
                    letras.extend(dato.chars().map(|c| Letra { c, fija: true }));
                }
            }
        }
        letras
    }
}

/// Qué empieza en la letra `i`.
fn marca_en(letras: &[Letra], i: usize, e: &Escritor) -> Marca {
    let Letra { c, fija } = letras[i];
    let entre = |desde: usize, hasta: usize| -> String {
        letras[desde..hasta].iter().map(|l| l.c).collect()
    };
    if fija {
        return Marca::Letra(c, i + 1);
    }
    match c {
        '\\' if letras.get(i + 1).is_some_and(|l| "*$[]\\".contains(l.c)) => {
            Marca::Letra(letras[i + 1].c, i + 2)
        }
        '[' if marca(letras, i + 1, '[') => match cierre_de_cita(letras, i) {
            Some(fin) => Marca::Cita(entre(i + 2, fin).trim().to_owned(), fin + 2),
            None => Marca::Letra(c, i + 1),
        },
        '$' => match cierre_de_formula(letras, i) {
            Some(fin) => Marca::Formula(entre(i + 1, fin), fin + 1),
            None => Marca::Letra(c, i + 1),
        },
        '*' => {
            let largo = if marca(letras, i + 1, '*') { 2 } else { 1 };
            let abierto = if largo == 2 { e.negrita } else { e.cursiva };
            let vale = if abierto {
                cierra(letras, i, largo)
            } else {
                abre(letras, i, largo) && tiene_cierre(letras, i + largo, largo)
            };
            if vale {
                Marca::Asteriscos(largo)
            } else {
                Marca::Letra(c, i + 1)
            }
        }
        _ => Marca::Letra(c, i + 1),
    }
}

#[derive(Default)]
struct Escritor {
    tramos: Vec<Tramo>,
    texto: String,
    negrita: bool,
    cursiva: bool,
}

impl Escritor {
    /// Pasa a tramos el texto reunido, con los subíndices de los símbolos declarados.
    fn cerrar_texto(&mut self, simbolos: &[Simbolo]) {
        let texto = std::mem::take(&mut self.texto);
        for (texto, subindice) in simbolos::partir(&texto, simbolos) {
            self.tramos.push(Tramo::Texto {
                texto,
                negrita: self.negrita,
                cursiva: self.cursiva,
                subindice,
            });
        }
    }
}

fn marca(letras: &[Letra], i: usize, c: char) -> bool {
    letras.get(i).is_some_and(|l| !l.fija && l.c == c)
}

/// Dónde empieza el `]]` que cierra la cita abierta en `i`.
fn cierre_de_cita(letras: &[Letra], i: usize) -> Option<usize> {
    (i + 2..letras.len()).find(|j| marca(letras, *j, ']') && marca(letras, j + 1, ']'))
}

/// El `$` que cierra la fórmula abierta en `i`. Para ser fórmula no puede empezar ni terminar
/// con un espacio, ni cerrarse justo antes de una cifra: «$100 y $200» son dos precios.
fn cierre_de_formula(letras: &[Letra], i: usize) -> Option<usize> {
    if letras.get(i + 1).is_none_or(|l| l.c.is_whitespace()) {
        return None;
    }
    (i + 2..letras.len()).find(|j| {
        marca(letras, *j, '$')
            && letras[j - 1].c != '\\'
            && !letras[j - 1].c.is_whitespace()
            && !letras.get(j + 1).is_some_and(|l| l.c.is_ascii_digit())
    })
}

/// Los asteriscos de `i` abren un formato: no siguen a una letra y van pegados a lo que sigue.
fn abre(letras: &[Letra], i: usize, largo: usize) -> bool {
    let antes = i.checked_sub(1).map(|j| letras[j].c);
    let despues = letras.get(i + largo).map(|l| l.c);
    !antes.is_some_and(char::is_alphanumeric) && despues.is_some_and(|c| !c.is_whitespace())
}

/// Los asteriscos de `i` cierran un formato: van pegados a lo anterior y no los sigue una letra.
fn cierra(letras: &[Letra], i: usize, largo: usize) -> bool {
    let antes = i.checked_sub(1).map(|j| letras[j].c);
    let despues = letras.get(i + largo).map(|l| l.c);
    antes.is_some_and(|c| !c.is_whitespace()) && !despues.is_some_and(char::is_alphanumeric)
}

/// Más adelante hay otros asteriscos, del mismo largo, que cierran.
fn tiene_cierre(letras: &[Letra], desde: usize, largo: usize) -> bool {
    let mut j = desde;
    while j < letras.len() {
        if !marca(letras, j, '*') {
            j += 1;
            continue;
        }
        let seguidos = (j..letras.len())
            .take_while(|k| marca(letras, *k, '*'))
            .count();
        if seguidos == largo && cierra(letras, j, largo) {
            return true;
        }
        j += seguidos;
    }
    false
}

#[cfg(test)]
#[path = "texto_pruebas.rs"]
mod pruebas;
