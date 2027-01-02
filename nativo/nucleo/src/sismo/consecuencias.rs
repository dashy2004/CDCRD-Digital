//! Lo que el Código exige o prohíbe a este edificio por sus irregularidades, según su
//! categoría de diseño sísmico (2.10.4.1.1 a 2.10.4.1.3 y 2.10.4.2.1 a 2.10.4.2.4, p. 66 a 68
//! del PDF). El veredicto es de lo permitido, no de la irregularidad: una irregularidad
//! permitida CUMPLE y dice lo que exige; una prohibida NO CUMPLE.

use super::comprobaciones::{comprobacion, Comprobacion, CUMPLE, NO_CUMPLE};
use super::entrada::Proyecto;
use super::irregularidades::{Exigencia, Irregularidad, Irregularidades, HAY, NO_HAY};
use super::pasos::{cita, Cita};
use crate::verificaciones::UmbralesVerticales;

const MAS_25: Cita = cita("2.10.4.1.1", "", 66);
const H4_PROHIBIDA: Cita = cita("2.10.4.1.3", "", 66);
const H4_EXCEPCION: Cita = cita("2.10.4.1.3.1", "", 66);
const V_PROHIBIDAS: Cita = cita("2.10.4.2.1", "y 2.10.4.2.2", 66);
const V4_PROHIBIDA: Cita = cita("2.10.4.2.3", "", 67);
const V4_EXCEPCION: Cita = cita("2.10.4.2.3.1", "", 68);
const V3_MAS_25: Cita = cita("2.10.4.2.4", "", 68);
const OMEGA: Cita = cita("2.10.6.4", "ecuación 20", 72);
const REDUNDANCIA: Cita = cita("2.10.5.1.2", "", 70);
const METODO: Cita = cita("2.10.8", "", 73);
const SIN_REQUISITO: Cita = cita("2.10.4.1", "nota de la Tabla 12", 63);

/// Lo que se declaró de la excepción de la columna para un desfase.
fn excepcion(p: &Proyecto, id: &str, categoria: &str, u: &UmbralesVerticales) -> (bool, String) {
    let admite = u.excepcion_de_columna.iter().any(|c| c == categoria);
    let declarada = p.irregularidades.get(id);
    let es_columna = declarada.and_then(|d| d.el_elemento_discontinuo_es_columna);
    let con_omega = declarada.and_then(|d| d.soportes_con_omega0);
    match (admite, es_columna, con_omega) {
        (false, _, _) => (
            false,
            format!("en la categoría {categoria} no tiene excepción"),
        ),
        (true, Some(true), Some(true)) => (
            true,
            "se declara que el elemento discontinuo es una columna y que sus soportes y \
             conexiones se diseñaron con Ω0 (2.10.6.4), que es la excepción"
                .to_owned(),
        ),
        _ => (
            false,
            "la excepción pide que el elemento discontinuo sea una columna y que sus soportes y \
             conexiones se diseñen con Ω0 (2.10.6.4), y no está declarado: \
             «el_elemento_discontinuo_es_columna» y «soportes_con_omega0» en «irregularidades»"
                .to_owned(),
        ),
    }
}

/// La comprobación de una irregularidad: si se permite en la categoría y lo que exige.
fn de_una(
    i: &Irregularidad,
    p: &Proyecto,
    categoria: Option<&str>,
    u: &UmbralesVerticales,
) -> Option<Comprobacion> {
    let que = format!("{}, {}", i.id, i.nombre);
    if !i.aplica || (i.estado != HAY && i.estado != NO_HAY) {
        return None;
    }
    if i.estado == NO_HAY {
        return Some(comprobacion(&que, CUMPLE, i.detalle.clone(), i.cita));
    }
    let categoria = categoria.unwrap_or("");
    let en = format!("en la categoría {categoria}");
    let (se_permite, dicho, numeral) = match i.id {
        "H-2" | "H-3" => (
            true,
            format!(
                "Se permite {en}; exige un 25 % más en las fuerzas de las conexiones del \
                     diafragma con los elementos verticales y con los colectores."
            ),
            MAS_25,
        ),
        "H-4" => {
            let (vale, razon) = excepcion(p, "H-4", categoria, u);
            let numeral = if vale { H4_EXCEPCION } else { H4_PROHIBIDA };
            (
                vale,
                format!("Está prohibida de la C a la F (2.10.4.1.3): {razon}."),
                numeral,
            )
        }
        "V-4" => {
            let (vale, razon) = excepcion(p, "V-4", categoria, u);
            let numeral = if vale { V4_EXCEPCION } else { V4_PROHIBIDA };
            (
                vale,
                format!("Está prohibida de la C a la F (2.10.4.2.3): {razon}."),
                numeral,
            )
        }
        "H-5" => (
            true,
            "No tiene requisitos propios; cuenta para evaluar el factor de redundancia ρ."
                .to_owned(),
            SIN_REQUISITO,
        ),
        "V-1" => (
            true,
            "No tiene limitaciones (nota de la Tabla 14).".to_owned(),
            i.cita,
        ),
        "V-3" => (
            true,
            format!(
                "Se permite {en}; exige un 25 % más en las fuerzas de las conexiones del \
                     diafragma y en las de los colectores y sus conexiones."
            ),
            V3_MAS_25,
        ),
        id => {
            let prohibida = u.prohibida(id, categoria);
            let dicho = if prohibida {
                format!("No se permite {en}.")
            } else {
                format!("Se permite {en}.")
            };
            (!prohibida, dicho, V_PROHIBIDAS)
        }
    };
    let veredicto = if se_permite { CUMPLE } else { NO_CUMPLE };
    Some(comprobacion(
        &que,
        veredicto,
        format!("{} {dicho}", i.detalle),
        numeral,
    ))
}

/// Las comprobaciones de H-2 a H-5 y de V-1 a V-6; H-1 ya tiene la suya con el giro.
pub(super) fn comprobar(
    x: &Irregularidades,
    p: &Proyecto,
    categoria: Option<&str>,
    u: &UmbralesVerticales,
) -> Vec<Comprobacion> {
    let todas = x.todas().filter(|i| i.id != "H-1");
    todas.filter_map(|i| de_una(i, p, categoria, u)).collect()
}

/// Lo que el Código exige por lo hallado.
pub(super) fn exigencias(x: &Irregularidades, omega0: f64) -> Vec<Exigencia> {
    let con = |ids: &[&'static str]| -> Vec<&'static str> {
        ids.iter().copied().filter(|id| x.cuenta(id)).collect()
    };
    let mut salida = Vec::new();
    let mut exigir = |por: Vec<&'static str>, que: String, cita: Cita| {
        if !por.is_empty() {
            salida.push(Exigencia { por, que, cita });
        }
    };
    exigir(
        con(&["H-1", "H-2", "H-3", "H-4"]),
        "Amplificar un 25 % las fuerzas de diseño de las conexiones del diafragma con los \
         elementos verticales y con los colectores."
            .to_owned(),
        MAS_25,
    );
    exigir(
        con(&["V-3"]),
        "Amplificar un 25 % las fuerzas de diseño de las conexiones del diafragma y las de los \
         colectores y sus conexiones."
            .to_owned(),
        V3_MAS_25,
    );
    exigir(
        con(&["H-4", "V-4"]),
        format!(
            "Diseñar los elementos que soportan al elemento vertical discontinuo, y sus \
             conexiones, con los efectos sísmicos con sobrerresistencia, Ω0 = {omega0}. Solo se \
             permite si el elemento discontinuo es una columna y la categoría es C, D o E."
        ),
        OMEGA,
    );
    exigir(
        con(&["H-1", "H-2", "H-3", "H-4", "H-5"]),
        "Con irregularidades horizontales no vale la condición 2 de 2.10.5.1.2 para tomar ρ = 1.0: \
         pide que la estructura no las tenga."
            .to_owned(),
        REDUNDANCIA,
    );
    salida
}

/// Lecturas del Código que admiten otra interpretación, con su efecto.
pub(super) fn lecturas() -> Vec<String> {
    vec![
        format!(
            "Método de análisis: el texto de 2.10.8 (p. {} del PDF) enumera los cuatro métodos y \
             no trae una tabla que limite el de las fuerzas laterales equivalentes por las \
             irregularidades. Lo que cambia con H-1 es la torsión accidental: amplificada con Ax \
             en el estático y en el modal (2.10.8.1.14 y 2.10.8.2.1.10).",
            METODO.pagina_pdf
        ),
        "Cubiertas: la Tabla 14 no exceptúa las cubiertas ni los áticos, como sí hacen otras \
         normas. Aquí un nivel sin losa no es un piso y no entra en el piso suave, el piso débil \
         ni la irregularidad geométrica; contándolo, un tramo ligero sobre la última losa bajaría \
         la rigidez media de los tres pisos superiores y escondería un piso suave."
            .to_owned(),
        "Masa: la Tabla 14 del CDCRD no trae irregularidad de masa; se da la relación de pesos \
         entre pisos solo para información."
            .to_owned(),
        "H-3: «una abertura» de más del 25 % se mide con la suma de las aberturas cerradas de la \
         losa, que es lo más desfavorable; la mayor sola va al lado."
            .to_owned(),
        "H-5: se toma como paralelo lo que se aparta hasta 1° de X o de Y, que son las \
         direcciones del análisis; el Código no da tolerancia."
            .to_owned(),
        "V-4 y H-4: un muro sin ningún muro debajo en su plano se cuenta como desfase en el \
         plano (V-4), porque su vuelco cae sobre lo que lo soporta; solo es H-4 si debajo hay un \
         muro paralelo corrido fuera de su plano."
            .to_owned(),
    ]
}
