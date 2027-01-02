//! El giro de una losa declarada flexible.
//!
//! Una losa que se declara flexible y que la ecuación 13 respalda no entra en el CIT de las
//! demás (2.10.8.1.13), pero su propio CIT no desaparece: solo una lámina metálica sin losa
//! queda fuera sin más (2.10.3.2). Se mide igual, se da con lo que pasa en cada caso y queda
//! por decidir, con su falta.

use super::comprobaciones::{comprobacion, Comprobacion};
use super::comprobar_escala::HAY_QUE_DECIDIR;
use super::diafragma::{Diafragma, FLEXIBLE};
use super::giro::{con_extremos, FilaDeGiro, Giro, CIT_IRREGULAR};
use super::giro_de_cubierta::consecuencia;
use super::pasos::Registro;
use super::planta::Geometria;
use super::torsion::Torsion;
use super::Direccion;

fn flexibles<'a>(diafragmas: &'a [Diafragma], letra: &'a str) -> impl Iterator<Item = &'a str> {
    let suyos = diafragmas.iter().filter(move |x| x.direccion == letra);
    let con_losa = suyos.filter(|x| x.con_losa && x.clase == FLEXIBLE);
    con_losa.map(|x| x.nivel.as_str())
}

/// Si la fila es de ese nivel, entero o de una de sus losas separadas.
fn es_de(fila: &FilaDeGiro, nivel: &str) -> bool {
    fila.nivel == nivel || fila.nivel.starts_with(&format!("{nivel}, losa "))
}

/// Las filas de giro de las losas declaradas flexibles, medidas como las demás.
pub(super) fn medir(
    geo: &Geometria,
    t: &Torsion,
    d: Direccion,
    diafragmas: &[Diafragma],
    r: &mut Registro,
) -> Vec<FilaDeGiro> {
    let suyas: Vec<&str> = flexibles(diafragmas, d.letra()).collect();
    if suyas.is_empty() {
        return Vec::new();
    }
    let todas = con_extremos(geo, t, d, &|_| false, r).unwrap_or_default();
    let de_ellas = todas.into_iter();
    de_ellas
        .filter(|f| suyas.iter().any(|nivel| es_de(f, nivel)))
        .collect()
}

/// Una comprobación por losa declarada flexible: hay que decidir, con el CIT medido.
pub(super) fn comprobar(
    giro: &Giro,
    diafragmas: &[Diafragma],
    categoria: Option<&str>,
    r: &mut Registro,
) -> Vec<Comprobacion> {
    let mut salida = Vec::new();
    for nivel in flexibles(diafragmas, giro.direccion) {
        let peor = |f: &&FilaDeGiro| f.cit.max(f.cit_con_bordes_medios);
        let propias = giro.de_losa_flexible.iter().filter(|f| es_de(f, nivel));
        let Some(fila) = propias.max_by(|a, b| peor(a).total_cmp(&peor(b))) else {
            continue;
        };
        let cit = peor(&fila);
        let (_, dicho, numeral) = consecuencia(cit, categoria);
        let medido = format!(
            "CIT = {cit:.4}, torsión {}, medido en sus bordes como el de las demás losas",
            fila.signo
        );
        let detalle = format!(
            "HAY QUE DECIDIR si la losa de «{nivel}» es flexible en {}: se declara así y la \
             ecuación 13 lo respalda, pero tiene losa, y solo una lámina metálica sin losa \
             queda fuera del CIT sin más (2.10.3.2). {medido}. Si es flexible, la irregularidad \
             torsional no le aplica (2.10.8.1.13). Si no lo es, {}{dicho}.",
            giro.direccion,
            if cit > CIT_IRREGULAR {
                "hay "
            } else {
                "no hay "
            }
        );
        let que = format!(
            "Irregularidad torsional de la losa «{nivel}», declarada flexible, en {}",
            giro.direccion
        );
        salida.push(comprobacion(&que, HAY_QUE_DECIDIR, detalle, numeral));
        let _: Option<()> = r.falta(
            &format!("clase del diafragma de «{nivel}» en {}", giro.direccion),
            format!(
                "la losa se declara flexible y la medida lo respalda, pero su {medido} no se \
                 descarta sin que alguien lo decida"
            ),
            "la decisión de quien proyecta, con la justificación de que esa losa trabaja como \
             flexible; o quitar la declaración, y entonces su CIT cuenta",
        );
    }
    salida
}
