//! Lo que el giro de una dirección dice contra el Código.

use super::comprobaciones::{comprobacion, Comprobacion, CUMPLE, NO_CUMPLE};
use super::comprobar_escala::HAY_QUE_DECIDIR;
use super::giro::{Giro, AX, CIT, CIT_EXTREMO};
use super::pasos::{cita, Cita};

const EXTREMA_PROHIBIDA: Cita = cita("2.10.4.1.2.2", "", 66);
const TOPE_DEL_CIT: Cita = cita("2.10.4.1.2.1", "", 66);
const CIT_TOPE: f64 = 1.60;

/// Lo que el giro de una dirección dice contra el Código. El veredicto es de lo permitido, no
/// de la irregularidad: el texto empieza por lo que pasa.
pub(super) fn comprobar_giro(g: &Giro, categoria: Option<&str>) -> Comprobacion {
    let que = format!("Irregularidad torsional en {}", g.direccion);
    if g.filas.is_empty() {
        if !g.de_losa_flexible.is_empty() {
            // Sin ninguna losa en el CIT y con su clase por decidir, no hay nada que cumpla.
            let detalle = "HAY QUE DECIDIR: todas las losas se declaran flexibles y su clase \
                           está por decidir. Si lo son, la irregularidad torsional no aplica \
                           (2.10.8.1.13); si no, cuenta el CIT de cada una, que va en su fila.";
            return comprobacion(&que, HAY_QUE_DECIDIR, detalle.to_owned(), CIT);
        }
        let detalle = "NO APLICA: todos los diafragmas se declaran flexibles (2.10.8.1.13).";
        return comprobacion(&que, CUMPLE, detalle.to_owned(), CIT);
    }
    let medido = format!(
        "CIT = {:.4} en el nivel «{}» ({}). Ax mayor = {:.4}; se aplica {:.4}.",
        g.cit, g.nivel, g.lectura_que_rige, g.ax_mayor, g.ax_que_se_aplica
    );
    let en_la_categoria = categoria.map_or(String::new(), |c| format!(" en la categoría {c}"));
    if g.cit > CIT_TOPE {
        let detalle = format!(
            "HAY irregularidad torsional extrema y NO SE PERMITE: el CIT no puede pasar de 1.60 \
             en ningún caso. {medido}"
        );
        return comprobacion(&que, NO_CUMPLE, detalle, TOPE_DEL_CIT);
    }
    if g.cit > CIT_EXTREMO && matches!(categoria, Some("D" | "E" | "F")) {
        let detalle = format!(
            "HAY irregularidad torsional extrema y NO SE PERMITE{en_la_categoria}, salvo en \
             viviendas unifamiliares de hasta dos niveles. {medido}"
        );
        return comprobacion(&que, NO_CUMPLE, detalle, EXTREMA_PROHIBIDA);
    }
    let detalle = if g.cit > CIT_EXTREMO {
        format!(
            "HAY irregularidad torsional extrema, permitida{en_la_categoria}; exige amplificar la \
             torsión accidental con Ax (2.10.8.1.14), medir la deriva en los bordes \
             (2.10.8.1.19) y un 25 % más en las conexiones del diafragma y los colectores \
             (2.10.4.1.1). {medido}"
        )
    } else if g.h1 {
        format!(
            "HAY irregularidad torsional moderada, permitida{en_la_categoria}; exige amplificar \
             la torsión accidental con Ax (2.10.8.1.14), medir la deriva en los bordes \
             (2.10.8.1.19) y un 25 % más en las conexiones del diafragma y los colectores \
             (2.10.4.1.1). {medido}"
        )
    } else {
        format!("NO HAY irregularidad torsional por el CIT, que no pasa de 1.20. {medido}")
    };
    comprobacion(&que, CUMPLE, detalle, if g.h1 { AX } else { CIT })
}
