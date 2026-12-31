//! El texto con formato de los capítulos propios: negrita, cursiva, subíndices, fórmulas y
//! remisiones.

use crate::capitulos::{Clase, Propios, Tramo};
use crate::docx::{estilo, remision, Alineacion, Parrafo, Trazo};
use crate::memoria::Generador;

/// Apariencia del texto de un párrafo.
#[derive(Debug, Clone, Copy)]
pub(super) struct Letra {
    pub fuente: &'static str,
    pub puntos: f64,
    pub color: &'static str,
    /// Todo en cursiva; lo que el texto marque como cursiva sale entonces derecho.
    pub cursiva: bool,
}

impl Letra {
    pub const CUERPO: Self = Self::nueva(estilo::CUERPO, 11.0, estilo::TINTA);
    pub const AVISO: Self = Self::nueva(estilo::CUERPO, 10.5, estilo::TINTA);
    pub const EJEMPLO: Self = Self::nueva(estilo::CUERPO, 10.5, estilo::TINTA);
    pub const NOTA: Self = Self {
        cursiva: true,
        ..Self::nueva(estilo::INTERFAZ, 8.0, estilo::GRIS)
    };

    pub const fn nueva(fuente: &'static str, puntos: f64, color: &'static str) -> Self {
        Self {
            fuente,
            puntos,
            color,
            cursiva: false,
        }
    }
}

/// Artículo y nombre con que se cita cada clase.
fn nombre_de(clase: Clase) -> (&'static str, &'static str) {
    match clase {
        Clase::Ecuacion => ("la", "ecuación"),
        Clase::Figura => ("la", "Figura"),
        Clase::Tabla => ("la", "Tabla"),
        Clase::Ejemplo => ("el", "Ejemplo"),
    }
}

/// Cómo se nombra dentro del documento lo que tiene esa clave: cada clase tiene las suyas.
pub(super) fn identidad(clase: Clase, clave: &str) -> String {
    format!("{}:{clave}", clase.prefijo())
}

fn con_mayuscula(s: &str) -> String {
    let mut letras = s.chars();
    letras
        .next()
        .map(|c| c.to_uppercase().chain(letras).collect())
        .unwrap_or_default()
}

/// «de » y «a » al final del texto, unidos al artículo «el» que sigue: «del », «al ».
fn contraer(texto: &str) -> String {
    let pares = [
        ("de ", "del "),
        ("De ", "Del "),
        ("a ", "al "),
        ("A ", "Al "),
    ];
    for (suelta, junta) in pares {
        let Some(antes) = texto.strip_suffix(suelta) else {
            continue;
        };
        if !antes.ends_with(char::is_alphanumeric) {
            return format!("{antes}{junta}");
        }
    }
    texto.to_owned()
}

/// Lo que se escribe en el sitio de una cita: «la ecuación (3.2)», «el Ejemplo 3.4»… Con
/// mayúscula si abre una frase, sin artículo tras «del» o «al» y cuando la cita va sola, como
/// en una celda. El número queda marcado hasta que el documento los conoce todos.
fn cita_escrita(propios: &Propios, cita: &str, anterior: &str, sola: bool) -> String {
    let Some((clave, clase)) = propios.destino(cita) else {
        // `capitulos::leer` ya comprobó que toda cita tiene destino.
        return remision(cita);
    };
    let (articulo, nombre) = nombre_de(clase);
    let numero = remision(&identidad(clase, clave));
    let previo = anterior.trim_end();
    if sola {
        format!("{} {numero}", con_mayuscula(nombre))
    } else if anterior.ends_with("del ") || anterior.ends_with("al ") {
        format!("{nombre} {numero}")
    } else if previo.is_empty() || previo.ends_with(['.', ':']) {
        format!("{} {nombre} {numero}", con_mayuscula(articulo))
    } else {
        format!("{articulo} {nombre} {numero}")
    }
}

/// Añade al párrafo los tramos de un texto.
pub(super) fn con_tramos(
    parrafo: Parrafo,
    tramos: &[Tramo],
    letra: Letra,
    propios: &Propios,
) -> Parrafo {
    fn trazo(texto: &str, letra: Letra) -> Trazo<'_> {
        Trazo::nuevo(texto, letra.fuente, letra.puntos, letra.color)
    }
    let masculina = |tramo: Option<&Tramo>| match tramo {
        Some(Tramo::Referencia(cita)) => {
            propios.destino(cita).map(|d| nombre_de(d.1).0) == Some("el")
        }
        _ => false,
    };
    let mut p = parrafo;
    // Lo ya escrito del párrafo, para saber si una cita abre una frase.
    let mut anterior = String::new();
    for (i, tramo) in tramos.iter().enumerate() {
        match tramo {
            Tramo::Texto {
                texto,
                negrita,
                cursiva,
                subindice,
            } => {
                let texto = if masculina(tramos.get(i + 1)) {
                    contraer(texto)
                } else {
                    texto.clone()
                };
                let mut t = trazo(&texto, letra);
                if *negrita {
                    t = t.negrita();
                }
                if *cursiva != letra.cursiva {
                    t = t.cursiva();
                }
                if *subindice {
                    t = t.subindice();
                }
                p = p.trazo(t);
                anterior.push_str(&texto);
            }
            Tramo::Formula(e) => {
                p = p.formula(e, letra.puntos, letra.color);
                anterior.push('x');
            }
            Tramo::Referencia(cita) => {
                let escrito = cita_escrita(propios, cita, &anterior, tramos.len() == 1);
                p = p.trazo(trazo(&escrito, letra));
                anterior.push('x');
            }
        }
    }
    p
}

impl Generador<'_> {
    /// Nota en letra pequeña, como las de los capítulos del programa.
    pub(super) fn nota_propia(&mut self, tramos: &[Tramo]) {
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(0.0, 9.0)
            .interlineado(1.05);
        self.doc
            .parrafo(&con_tramos(p, tramos, Letra::NOTA, self.propios));
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn une_la_preposicion_con_el_articulo() {
        assert_eq!(contraer("como en el paso de "), "como en el paso del ");
        assert_eq!(contraer("De "), "Del ");
        assert_eq!(contraer("se llega a "), "se llega al ");
        assert_eq!(contraer("(a "), "(al ");
        // «sede », «cada » y «para » no terminan en la preposición.
        for texto in ["la sede ", "cada ", "para ", "de", "nada que unir"] {
            assert_eq!(contraer(texto), texto);
        }
    }

    #[test]
    fn pone_mayuscula_a_la_primera_letra() {
        assert_eq!(con_mayuscula("ecuación"), "Ecuación");
        assert_eq!(con_mayuscula("la"), "La");
        assert_eq!(con_mayuscula(""), "");
    }
}
