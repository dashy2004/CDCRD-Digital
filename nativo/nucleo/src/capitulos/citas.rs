//! Cómo se escribe una cita `[[clave]]` y cómo queda un texto con formato cuando solo cabe
//! texto corrido: un título, una entrada de índice, un texto de `memoria.json`.

use super::lector::destino;
use super::{Clase, Tramo};
use crate::docx::remision;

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
pub(crate) fn identidad(clase: Clase, clave: &str) -> String {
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
pub(crate) fn contraer(texto: &str) -> String {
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

/// El tramo es una cita de algo que lleva el artículo «el».
pub(crate) fn es_cita_masculina(tramo: Option<&Tramo>, claves: &[(Clase, String)]) -> bool {
    match tramo {
        Some(Tramo::Referencia(cita)) => {
            destino(claves, cita).is_ok_and(|d| nombre_de(d.1).0 == "el")
        }
        _ => false,
    }
}

/// Lo que se escribe en el sitio de una cita: «la ecuación (3.2)», «el Ejemplo 3.4»… Con
/// mayúscula si abre una frase, sin artículo tras «del» o «al» y cuando la cita va sola, como
/// en una celda. El número queda marcado hasta que el documento los conoce todos.
pub(crate) fn cita_escrita(
    claves: &[(Clase, String)],
    cita: &str,
    anterior: &str,
    sola: bool,
) -> String {
    let Ok((clave, clase)) = destino(claves, cita) else {
        // `capitulos::leer` ya comprobó que toda cita tiene destino; si aun así faltara, la
        // marca queda sin número y el documento no se emite.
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

/// El texto de unos tramos sin su formato, para un mensaje: una fórmula sale en una línea y
/// una cita, por su clave.
pub(crate) fn llano(tramos: &[Tramo]) -> String {
    let uno = |tramo: &Tramo| match tramo {
        Tramo::Texto { texto, .. } => texto.clone(),
        Tramo::Formula(e) => e.llano(),
        Tramo::Referencia(cita) => cita.clone(),
    };
    tramos.iter().map(uno).collect()
}

/// Los tramos como texto corrido del documento: sin negritas ni subíndices, con las fórmulas
/// en una línea y las citas escritas con su nombre y su número.
pub(crate) fn en_texto(tramos: &[Tramo], claves: &[(Clase, String)]) -> String {
    let mut s = String::new();
    for (i, tramo) in tramos.iter().enumerate() {
        match tramo {
            Tramo::Texto { texto, .. } if es_cita_masculina(tramos.get(i + 1), claves) => {
                s.push_str(&contraer(texto));
            }
            Tramo::Texto { texto, .. } => s.push_str(texto),
            Tramo::Formula(e) => s.push_str(&e.llano()),
            Tramo::Referencia(cita) => {
                let escrita = cita_escrita(claves, cita, &s, tramos.len() == 1);
                s.push_str(&escrita);
            }
        }
    }
    s
}

#[cfg(test)]
mod pruebas {
    use super::*;
    use crate::docx::Ecuacion;

    fn claves() -> Vec<(Clase, String)> {
        vec![
            (Clase::Ecuacion, "vn".to_owned()),
            (Clase::Figura, "muro".to_owned()),
            (Clase::Ejemplo, "muro".to_owned()),
        ]
    }

    /// El texto con las marcas de remisión a la vista: `<fig:muro>`.
    fn visible(tramos: &[Tramo]) -> String {
        en_texto(tramos, &claves())
            .replace('\u{E000}', "<")
            .replace('\u{E001}', ">")
    }

    fn cita(clave: &str) -> Tramo {
        Tramo::Referencia(clave.to_owned())
    }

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

    #[test]
    fn escribe_la_cita_con_su_articulo_segun_donde_cae() {
        let texto = |t: &str| Tramo::texto(t);
        assert_eq!(
            visible(&[texto("Base: "), cita("fig:muro"), texto(".")]),
            "Base: La Figura <fig:muro>."
        );
        assert_eq!(
            visible(&[
                texto("Con "),
                cita("vn"),
                texto(" y los datos de "),
                cita("ej:muro")
            ]),
            "Con la ecuación <ec:vn> y los datos del Ejemplo <ej:muro>"
        );
        assert_eq!(visible(&[cita("ej:muro")]), "Ejemplo <ej:muro>");
        assert_eq!(
            visible(&[cita("ec:vn"), texto(" manda.")]),
            "La ecuación <ec:vn> manda."
        );
        // Una cita sin destino conserva su marca: el documento no se emite con ella.
        assert_eq!(visible(&[texto("ver "), cita("nada")]), "ver <nada>");
    }

    #[test]
    fn deja_las_formulas_en_una_linea_y_quita_el_formato() {
        let formula = Tramo::Formula(Ecuacion::analizar(r"\phi V_n \geq \frac{a+b}{2}").unwrap());
        let fuerte = Tramo::Texto {
            texto: "V".into(),
            negrita: true,
            cursiva: false,
            subindice: false,
        };
        let abajo = Tramo::Texto {
            texto: "u".into(),
            negrita: false,
            cursiva: false,
            subindice: true,
        };
        let tramos = [fuerte, abajo, Tramo::texto(" y "), formula, cita("vn")];
        assert_eq!(llano(&tramos), "Vu y ϕVn≥(a+b)/2vn");
        assert_eq!(visible(&tramos), "Vu y ϕVn≥(a+b)/2la ecuación <ec:vn>");
    }
}
