//! El CIT propio de un nivel sin losa: una cubierta de correas cuyo diafragma no es flexible
//! gira como una planta más (2.10.8.1.13).
//!
//! Se mide con los nudos de sus vigas y riostras que están en el cuerpo apoyado del diafragma
//! (la caja de sus apoyos verticales, sin aleros), en sus dos bordes extremos. La deriva de cada
//! esquina se toma contra el nudo de la losa más alta que esté en su vertical; si no hay
//! ninguno (un alero que vuela más allá de las losas), desde la base, y la fila lo dice en
//! `desde`. El factor de torsión es el de la losa de abajo, porque «Story Forces» no da el
//! torsor propio del nivel.
//!
//! Va aparte del giro de las losas: no entra en el CIT de la dirección ni en su Ax, y no pasa
//! a las derivas. Si la clase del diafragma está sin decidir, su CIT no cumple ni incumple:
//! se dan las dos salidas y queda por decidir.

use super::comprobaciones::{comprobacion, Comprobacion, CUMPLE, NO_CUMPLE};
use super::comprobar_escala::HAY_QUE_DECIDIR;
use super::diafragma::{Diafragma, FLEXIBLE};
use super::diafragma_flecha::del_cuerpo;
use super::giro::{de_nivel_sin_losa, FilaDeGiro, Giro, CIT, CIT_EXTREMO, CIT_IRREGULAR};
use super::pasos::{cita, Cita, Registro};
use super::planta::Geometria;
use super::sin_losa::nudos_de;
use super::torsion::Torsion;
use super::Direccion;

const EXTREMA_PROHIBIDA: Cita = cita("2.10.4.1.2.2", "", 66);
const TOPE_DEL_CIT: Cita = cita("2.10.4.1.2.1", "", 66);
const CIT_TOPE: f64 = 1.60;
/// Cercanía a un límite con que un CIT estimado no se clasifica en firme.
const MARGEN_DE_LA_ESTIMACION: f64 = 0.05;

fn suyas<'a>(cubiertas: &'a [Diafragma], letra: &'a str) -> impl Iterator<Item = &'a Diafragma> {
    let de_la_direccion = cubiertas.iter().filter(move |x| x.direccion == letra);
    // Con la clase decidida y flexible no hay giro que medir.
    de_la_direccion.filter(|x| !x.con_losa && (x.clase != FLEXIBLE || x.sin_decidir))
}

/// Las filas de giro de los niveles sin losa que no son flexibles, o cuya clase no se decidió.
pub(super) fn medir(
    geo: &Geometria,
    t: &Torsion,
    d: Direccion,
    cubiertas: &[Diafragma],
    r: &mut Registro,
) -> Vec<FilaDeGiro> {
    let mut filas = Vec::new();
    for cubierta in suyas(cubiertas, d.letra()) {
        let no_se_pudo = |r: &mut Registro, causa: &str| {
            r.avisar(format!(
                "No se pudo medir el CIT propio del nivel sin losa «{}» en {}: {causa}.",
                cubierta.nivel,
                d.letra()
            ));
        };
        // Los bordes son los del cuerpo apoyado del diafragma, no los del alero.
        let machones = geo.g.machones.as_deref().unwrap_or(&[]);
        let todos = nudos_de(geo.g, &cubierta.nivel);
        let caso = (t.estaticos[d.indice()].as_str(), d);
        let nudos = del_cuerpo(geo, caso, &todos, machones, &cubierta.nivel);
        let Some(con_ella) = geo.con_nivel_sin_losa(&cubierta.nivel, nudos) else {
            no_se_pudo(
                r,
                "no tiene barras o no queda por encima de todas las losas",
            );
            continue;
        };
        let de_abajo = geo.plantas.last().and_then(|p| t.del_nivel(&p.piso, d));
        let Some(factores) = de_abajo else {
            no_se_pudo(r, "no se conoce el factor de torsión de la losa de abajo");
            continue;
        };
        match de_nivel_sin_losa(&con_ella, t, d, factores) {
            Ok(propias) => filas.extend(propias),
            Err(causa) => no_se_pudo(r, &causa),
        }
    }
    filas
}

/// Lo que pasaría con ese CIT si el diafragma no fuera flexible, y si se permite.
pub(super) fn consecuencia(cit: f64, categoria: Option<&str>) -> (bool, String, Cita) {
    let en_la_categoria = categoria.map_or(String::new(), |c| format!(" en la categoría {c}"));
    if cit > CIT_TOPE {
        let dicho = "irregularidad torsional extrema con un CIT que pasa del tope de 1.60, que no \
                     se permite en ningún caso (2.10.4.1.2.1)";
        (false, dicho.to_owned(), TOPE_DEL_CIT)
    } else if cit > CIT_EXTREMO && matches!(categoria, Some("D" | "E" | "F")) {
        let dicho = format!(
            "irregularidad torsional extrema, que no se permite{en_la_categoria} (2.10.4.1.2.2)"
        );
        (false, dicho, EXTREMA_PROHIBIDA)
    } else if cit > CIT_IRREGULAR {
        let grado = if cit > CIT_EXTREMO {
            "extrema"
        } else {
            "moderada"
        };
        let dicho = format!(
            "irregularidad torsional {grado}, permitida{en_la_categoria}; exige amplificar su \
             torsión accidental con Ax (2.10.8.1.14) y un 25 % más en las conexiones del \
             diafragma y los colectores (2.10.4.1.1)"
        );
        (true, dicho, CIT)
    } else {
        (
            true,
            "irregularidad torsional: el CIT no pasa de 1.20".to_owned(),
            CIT,
        )
    }
}

/// Una comprobación por cada nivel sin losa con giro medido. Sin clase decidida no hay
/// veredicto de cumplimiento: hay que decidir, y el cálculo queda INCOMPLETO.
pub(super) fn comprobar(
    giro: &Giro,
    cubiertas: &[Diafragma],
    (categoria, estimacion): (Option<&str>, Option<&str>),
    r: &mut Registro,
) -> Vec<Comprobacion> {
    let mut salida = Vec::new();
    for cubierta in suyas(cubiertas, giro.direccion) {
        let peor = |f: &&FilaDeGiro| f.cit.max(f.cit_con_bordes_medios);
        let propias = giro
            .de_cubierta
            .iter()
            .filter(|f| f.nivel == cubierta.nivel);
        let Some(fila) = propias.max_by(|a, b| peor(a).total_cmp(&peor(b))) else {
            continue;
        };
        let cit = peor(&fila);
        let que = format!(
            "Irregularidad torsional de la cubierta «{}» en {}",
            cubierta.nivel, giro.direccion
        );
        // Las esquinas son un nudo de cada borde: al lado va la cifra con el promedio del borde.
        let de_estimacion = estimacion.map_or(String::new(), |razon| {
            format!("; es una estimación ({razon}) y puede quedar corto")
        });
        let medido = format!(
            "CIT propio = {cit:.4}, torsión {}, medido desde «{}» con el factor de torsión de la \
             losa de abajo; con las esquinas da {:.4} y con el promedio de cada borde, \
             {:.4}{de_estimacion}",
            fila.signo, fila.desde, fila.cit, fila.cit_con_bordes_medios
        );
        // Estimado y pegado a un límite, no se clasifica en firme: el mismo margen que las losas.
        for limite in [CIT_IRREGULAR, CIT_EXTREMO, CIT_TOPE] {
            if estimacion.is_some() && (cit / limite - 1.0).abs() <= MARGEN_DE_LA_ESTIMACION {
                let _: Option<()> = r.falta(
                    &format!(
                        "giro de la cubierta «{}» en {}",
                        cubierta.nivel, giro.direccion
                    ),
                    format!(
                        "su CIT, {cit:.4}, es una estimación y queda a menos del 5 % del límite \
                         de {limite:.2}: no se clasifica en firme"
                    ),
                    "una corrida con la torsión accidental de la cubierta aplicada en ella, en su \
                     propio caso («torsion_por_niveles»)",
                );
            }
        }
        let (se_permite, dicho, numeral) = consecuencia(cit, categoria);
        if cubierta.sin_decidir {
            let detalle = format!(
                "La clase del diafragma de «{}» no está decidida en {}: nadie la declara y la \
                 ecuación 13 no decide. {medido}. Si es flexible, la irregularidad torsional no \
                 le aplica (2.10.8.1.13) y su torsión accidental no se suma. Si no lo es, {}{dicho}.",
                cubierta.nivel,
                giro.direccion,
                if cit > CIT_IRREGULAR { "hay " } else { "no hay " }
            );
            salida.push(comprobacion(&que, HAY_QUE_DECIDIR, detalle, numeral));
            let _: Option<()> = r.falta(
                &format!(
                    "clase del diafragma de «{}» en {}",
                    cubierta.nivel, giro.direccion
                ),
                format!("{} {medido}", cubierta.por_que),
                &format!(
                    "«diafragmas» en el proyecto, con «clase_{}» («flexible», «semirrigido» o \
                     «rigido») y su «motivo»",
                    giro.direccion.to_lowercase()
                ),
            );
            continue;
        }
        let veredicto = if se_permite { CUMPLE } else { NO_CUMPLE };
        let hay = if cit > CIT_IRREGULAR { "HAY" } else { "NO HAY" };
        let detalle =
            format!("{hay} {dicho}. {medido}. Su Ax no se aplica a las losas ni a sus derivas.");
        salida.push(comprobacion(&que, veredicto, detalle, numeral));
    }
    salida
}
