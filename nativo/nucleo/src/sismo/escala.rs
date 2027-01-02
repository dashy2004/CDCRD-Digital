//! Factor de escala de las fuerzas del análisis espectral (2.10.8.2.1.6), escala de las derivas
//! (2.10.8.2.1.7) y contraste del sismo estático del modelo con el cortante calculado.

use serde::Serialize;

use super::cortante::{Cortante, FRACCION_DE_S1, S1_DE_LA_ECUACION_24};
use super::parametros::{Diseno, Sitio};
use super::pasos::{acotado, cita, n, n1, paso, Cita, Paso, Registro};
use super::peso::{KN_POR_TONF, TOLERANCIA};
use super::Direccion;
use crate::bloques::{en_mapa, Papel, Papeles};
use crate::etabs::Etabs;
use crate::sitio::alcanza;

const ESCALA: Cita = cita("2.10.8.2.1.6", "", 80);
const DERIVAS: Cita = cita("2.10.8.2.1.7", "", 81);
const TABLA_DE_REACCIONES: &str = "tabla «Base Reactions» de ETABS";
/// Parte del cortante que puede ir en la otra dirección sin que se dude del papel del caso.
const ORTOGONAL_ADMITIDA: f64 = 0.5;
/// Factor de escala por encima del cual el cortante del caso espectral no puede ser el del
/// modelo: es un tope de sentido común, no del Código.
const ESCALA_CREIBLE: f64 = 100.0;

#[derive(Debug, Clone, Serialize)]
pub struct Escala {
    pub caso: String,
    /// Cortante en la base de la respuesta modal combinada, en kN, como lo da el libro.
    pub vu_kn: f64,
    pub vb_kn: f64,
    /// máx(1, Vb/Vu). Multiplica las fuerzas, no las derivas.
    pub factor: f64,
    pub se_aplica_a: &'static str,
    pub paso: Paso,
}

/// El cortante en la base de un caso en su dirección y en la otra, en kN y sin signo.
fn cortante_del_caso(e: &Etabs, papeles: &Papeles, caso: &str, d: Direccion) -> Option<[f64; 2]> {
    let reacciones = en_mapa(&e.base, caso)?;
    let mayor = |de: fn(&crate::etabs::Reaccion) -> f64| {
        let valores = reacciones.iter().map(|x| de(x).abs());
        valores.fold(0.0_f64, f64::max) * papeles.factor(caso) * KN_POR_TONF
    };
    let (fx, fy) = (mayor(|x| x.fx), mayor(|x| x.fy));
    (!reacciones.is_empty()).then_some(match d {
        Direccion::X => [fx, fy],
        Direccion::Y => [fy, fx],
    })
}

/// El único caso de un papel, o la falta que deja la escala sin calcular.
fn caso_unico<'a>(papeles: &'a Papeles, papel: Papel, r: &mut Registro) -> Option<&'a str> {
    match papeles.de(papel) {
        [uno] => Some(uno.as_str()),
        varios => r.falta(
            &format!("cortante del {}", papel.nombre()),
            format!(
                "se declararon {} casos para «{}» y el factor de escala pide uno solo",
                varios.len(),
                papel.clave()
            ),
            "«casos» en el proyecto",
        ),
    }
}

pub(super) fn escala(
    e: &Etabs,
    papeles: &Papeles,
    d: Direccion,
    c: &Cortante,
    r: &mut Registro,
) -> Option<Escala> {
    let papel = match d {
        Direccion::X => Papel::EspectralX,
        Direccion::Y => Papel::EspectralY,
    };
    let caso = caso_unico(papeles, papel, r)?;
    let leido = cortante_del_caso(e, papeles, caso, d).filter(|v| v[0] > 0.0);
    let Some([vu_kn, ortogonal]) = leido else {
        return r.falta(
            &format!("cortante modal combinado en {}", d.letra()),
            format!("el caso «{caso}» no tiene reacción en la base en esa dirección"),
            TABLA_DE_REACCIONES,
        );
    };
    if ortogonal > vu_kn {
        return r.falta(
            &format!("cortante modal combinado en {}", d.letra()),
            format!(
                "el caso «{caso}», declarado como {}, da {} kN en su dirección y {} kN en la \
                 otra: los casos espectrales están cruzados o el caso no es de esa dirección",
                papel.nombre(),
                n(vu_kn),
                n(ortogonal)
            ),
            "«casos.ex» y «casos.ey» en el proyecto, cada uno con el caso de su dirección",
        );
    }
    if ortogonal > ORTOGONAL_ADMITIDA * vu_kn {
        r.avisar(format!(
            "El caso «{caso}», declarado como {}, da {} kN en su dirección y {} kN en la otra: \
             revise que sea el de esa dirección.",
            papel.nombre(),
            n(vu_kn),
            n(ortogonal)
        ));
    }
    let factor = (c.v_kn / vu_kn).max(1.0);
    if !vu_kn.is_finite() || factor > ESCALA_CREIBLE {
        return r.falta(
            &format!("cortante modal combinado en {}", d.letra()),
            format!(
                "el caso «{caso}» da {vu_kn:e} kN en la base y el cortante calculado es {} kN: un \
                 factor de escala de más de {ESCALA_CREIBLE} no es creíble; revise el número y \
                 su unidad",
                n(c.v_kn)
            ),
            TABLA_DE_REACCIONES,
        );
    }
    Some(Escala {
        caso: caso.to_owned(),
        vu_kn,
        vb_kn: c.v_kn,
        factor,
        se_aplica_a: "las fuerzas; las derivas se rigen por 2.10.8.2.1.7",
        paso: paso(
            &format!("Factor de escala de las fuerzas en {}", d.letra()),
            "f = Vb/Vt ≥ 1",
            format!(
                "{}; Vt es el del caso «{caso}»",
                acotado(
                    format!("{} / {}", n(c.v_kn), n(vu_kn)),
                    c.v_kn / vu_kn,
                    factor
                )
            ),
            factor,
            "",
            ESCALA,
        ),
    })
}

#[derive(Debug, Clone, Serialize)]
pub struct EscalaDeDerivas {
    /// Solo con S1 ≥ 0.6 g.
    pub aplica: bool,
    pub factor: f64,
    pub nota: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub paso: Option<Paso>,
}

pub(super) fn escala_de_derivas(
    s: &Sitio,
    ds: &Diseno,
    w_kn: f64,
    escala: &Escala,
    d: Direccion,
) -> EscalaDeDerivas {
    if !alcanza(s.s1, S1_DE_LA_ECUACION_24) {
        return EscalaDeDerivas {
            aplica: false,
            factor: 1.0,
            nota: format!(
                "S1 = {} g es menor que 0.6 g: las derivas no se escalan (2.10.8.2.1.7, pp. 80 y 81 del PDF).",
                n(s.s1)
            ),
            paso: None,
        };
    }
    let minimo_kn = FRACCION_DE_S1 * s.s1 * ds.ie / ds.r * w_kn;
    let factor = (minimo_kn / escala.vu_kn).max(1.0);
    EscalaDeDerivas {
        aplica: true,
        factor,
        nota: format!("S1 = {} g llega a 0.6 g: las derivas se escalan.", n(s.s1)),
        paso: Some(paso(
            &format!("Factor de escala de las derivas en {}", d.letra()),
            "f = (0.5·S1·Ie/R)·W / Vt ≥ 1",
            format!(
                "máx(1, 0.5 × {} × {} / {} × {} / {})",
                n(s.s1),
                n(ds.ie),
                n(ds.r),
                n(w_kn),
                n(escala.vu_kn)
            ),
            factor,
            "",
            DERIVAS,
        )),
    }
}

/// El cortante del caso estático del modelo frente al calculado.
#[derive(Debug, Clone, Serialize)]
pub struct Estatico {
    pub caso: String,
    pub v_kn: f64,
    /// Cortante del caso entre Vb.
    pub razon_con_vb: f64,
    pub concuerda_con: &'static str,
    /// Qué significa esa concordancia, en una frase.
    pub nota: String,
}

/// `None` si el proyecto no declara un caso estático para la dirección o el libro no lo trae.
pub(super) fn estatico(
    e: &Etabs,
    papeles: &Papeles,
    d: Direccion,
    c: &Cortante,
    r: &mut Registro,
) -> Option<Estatico> {
    let papel = match d {
        Direccion::X => Papel::EstaticoX,
        Direccion::Y => Papel::EstaticoY,
    };
    let [caso] = papeles.de(papel) else {
        return None;
    };
    let [v_kn, _] = cortante_del_caso(e, papeles, caso, d)?;
    let cerca = |otro: f64| (v_kn / otro - 1.0).abs() <= TOLERANCIA;
    let sin_base = c.v_sin_el_peso_en_la_base_kn;
    let mut nota = String::new();
    let concuerda_con = if cerca(c.v_kn) {
        nota = "El caso estático del modelo lleva el mismo cortante que el calculado.".to_owned();
        "Vb con todo el peso sísmico"
    } else if sin_base.is_some_and(cerca) {
        nota = format!(
            "El caso estático del modelo da {} kN, que es Cs por el peso de los niveles sin el \
             del nivel de la base: ETABS no le pone fuerza a la masa de la base. No es un fallo: \
             el cortante calculado, {} kN, lleva todo el peso sísmico.",
            n1(v_kn),
            n1(c.v_kn)
        );
        "Vb sin el peso del nivel de la base"
    } else {
        r.avisar(format!(
            "El caso estático «{caso}» da {} kN en la base en {} y el cortante calculado es {} kN{}: \
             no concuerdan.",
            n1(v_kn),
            d.letra(),
            n1(c.v_kn),
            sin_base.map_or(String::new(), |v| format!(
                " ({} kN sin el peso del nivel de la base)",
                n1(v)
            ))
        ));
        "ninguno de los dos"
    };
    Some(Estatico {
        caso: caso.clone(),
        v_kn,
        razon_con_vb: v_kn / c.v_kn,
        concuerda_con,
        nota,
    })
}
