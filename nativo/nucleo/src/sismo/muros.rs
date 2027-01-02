//! Los muros del sistema, piso a piso, de «Pier Section Properties»: en qué dirección trabaja
//! cada uno, si el de arriba tiene muro debajo y cuánto mide el sistema en planta.
//!
//! Un muro es el segmento que va de su centro a medio largo a cada lado, en el ángulo de su
//! eje. Para saber si baja se compara la sección de abajo del machón de un piso con la de
//! arriba de los machones del piso inferior. Un muro sin apoyo en su plano está corrido fuera
//! de él si debajo hay un muro paralelo que no tiene ya un muro encima en el suyo; si no, es un
//! muro que no baja.

use serde::Serialize;

use super::peso::normal;
use crate::etabs::{Etabs, Machon};

/// Ángulo con X o con Y, en grados, hasta el que un muro es paralelo al eje.
pub(super) const PARALELO_GRADOS: f64 = 1.0;
/// Holgura, en m, con que un punto está sobre un muro o dos muros en la misma línea.
const SOBRE_EL_MURO: f64 = 0.05;
/// Parte del largo del muro que puede quedar sin muro debajo sin que sea una discontinuidad.
const SIN_APOYO_ADMITIDO: f64 = 0.01;
const ABAJO: usize = 0;
const ARRIBA: usize = 1;

/// Ángulo de un eje llevado a [0, 180).
fn angulo_de_eje(grados: f64) -> f64 {
    grados.rem_euclid(180.0)
}

/// Cuánto se aparta el muro del eje X o del Y más cercano, en grados.
pub(super) fn desvio(m: &Machon) -> f64 {
    let a = angulo_de_eje(m.angulo);
    a.min((a - 90.0).abs()).min(180.0 - a)
}

/// La dirección en que resiste el muro: 0 si va en X y 1 si va en Y; `None` si no es paralelo.
pub(super) fn direccion_de(m: &Machon) -> Option<usize> {
    let a = angulo_de_eje(m.angulo);
    if desvio(m) > PARALELO_GRADOS {
        None
    } else if (a - 90.0).abs() <= PARALELO_GRADOS {
        Some(1)
    } else {
        Some(0)
    }
}

/// Posición de un punto respecto del muro: a lo largo de su eje y perpendicular a él, en m.
fn respecto_a(m: &Machon, extremo: usize, x: f64, y: f64) -> (f64, f64) {
    let (seno, coseno) = m.angulo.to_radians().sin_cos();
    let (dx, dy) = (x - m.centro[extremo][0], y - m.centro[extremo][1]);
    (dx * coseno + dy * seno, -dx * seno + dy * coseno)
}

/// Si el punto está sobre la sección de arriba del muro.
pub(super) fn sobre_el_muro(m: &Machon, x: f64, y: f64) -> bool {
    let (a_lo_largo, fuera) = respecto_a(m, ARRIBA, x, y);
    fuera.abs() <= m.espesor[ARRIBA] / 2.0 + SOBRE_EL_MURO
        && a_lo_largo.abs() <= m.ancho[ARRIBA] / 2.0 + SOBRE_EL_MURO
}

pub(super) fn del_piso<'a>(
    machones: &'a [Machon],
    piso: &'a str,
) -> impl Iterator<Item = &'a Machon> {
    machones
        .iter()
        .filter(move |m| normal(&m.piso) == normal(piso))
}

/// Un muro que no sigue igual en el piso de abajo.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Discontinuidad {
    pub muro: String,
    pub piso: String,
    pub piso_de_abajo: String,
    /// «en el plano», «fuera del plano» o «no baja».
    pub tipo: &'static str,
    pub largo_m: f64,
    /// Largo del muro que queda sin muro debajo en su mismo plano, en m.
    pub sin_muro_debajo_m: f64,
    /// Distancia, en m, al muro paralelo de abajo que lo recoge fuera de su plano.
    pub desfase_m: Option<f64>,
}

/// Largo del intervalo [−w/2, w/2] que cubren los tramos dados.
fn cubierto(medio: f64, mut tramos: Vec<[f64; 2]>) -> f64 {
    tramos.sort_by(|a, b| a[0].total_cmp(&b[0]));
    let (mut suma, mut hasta) = (0.0, -medio);
    for [a, b] in tramos {
        let (a, b) = (a.max(hasta), b.min(medio));
        if b > a {
            suma += b - a;
            hasta = b;
        }
    }
    suma
}

/// Los muros que no tienen debajo un muro en su mismo plano y en todo su largo. Los pisos van
/// de arriba abajo, como en «Story Definitions»; los del piso más bajo llegan a la base.
pub(super) fn discontinuidades(e: &Etabs, machones: &[Machon]) -> Vec<Discontinuidad> {
    let mut halladas = Vec::new();
    for par in e.stories.windows(2) {
        let (piso, abajo) = (&par[0].0, &par[1].0);
        let de_abajo: Vec<&Machon> = del_piso(machones, abajo).collect();
        for m in del_piso(machones, piso) {
            let medio = m.ancho[ABAJO] / 2.0;
            let paralelos = de_abajo.iter().filter(|q| {
                let giro = (angulo_de_eje(q.angulo) - angulo_de_eje(m.angulo)).abs();
                giro.min(180.0 - giro) <= PARALELO_GRADOS
            });
            // Un muro de abajo que ya tiene encima un muro en su plano no es este muro corrido.
            let libre = |q: &Machon| {
                !del_piso(machones, piso).any(|otro| {
                    let (x, y) = (otro.centro[ABAJO][0], otro.centro[ABAJO][1]);
                    let (centro, fuera) = respecto_a(q, ARRIBA, x, y);
                    let holgura = (otro.espesor[ABAJO] + q.espesor[ARRIBA]) / 2.0 + SOBRE_EL_MURO;
                    let alcance = (otro.ancho[ABAJO] + q.ancho[ARRIBA]) / 2.0;
                    fuera.abs() <= holgura && centro.abs() < alcance
                })
            };
            // Cada muro paralelo de abajo: su tramo sobre el eje de este, a qué distancia, con
            // qué holgura están en el mismo plano y si está libre por arriba.
            let vistos: Vec<([f64; 2], f64, f64, bool)> = paralelos
                .map(|q| {
                    let (x, y) = (q.centro[ARRIBA][0], q.centro[ARRIBA][1]);
                    let (centro, fuera) = respecto_a(m, ABAJO, x, y);
                    let mitad = q.ancho[ARRIBA] / 2.0;
                    let holgura = (m.espesor[ABAJO] + q.espesor[ARRIBA]) / 2.0 + SOBRE_EL_MURO;
                    (
                        [centro - mitad, centro + mitad],
                        fuera.abs(),
                        holgura,
                        libre(q),
                    )
                })
                .collect();
            let en_su_plano = vistos
                .iter()
                .filter(|(_, fuera, holgura, _)| fuera <= holgura);
            let apoyado = cubierto(medio, en_su_plano.map(|x| x.0).collect());
            let sin_apoyo = (m.ancho[ABAJO] - apoyado).max(0.0);
            if sin_apoyo <= SOBRE_EL_MURO.max(SIN_APOYO_ADMITIDO * m.ancho[ABAJO]) {
                continue;
            }
            let desfasados = vistos.iter().filter(|(tramo, fuera, holgura, libre)| {
                *libre && fuera > holgura && tramo[1].min(medio) > tramo[0].max(-medio)
            });
            let desfase = desfasados.map(|x| x.1).min_by(f64::total_cmp);
            let tipo = match (apoyado > SOBRE_EL_MURO, desfase) {
                (true, _) => "en el plano",
                (false, Some(_)) => "fuera del plano",
                (false, None) => "no baja",
            };
            halladas.push(Discontinuidad {
                muro: m.nombre.clone(),
                piso: piso.clone(),
                piso_de_abajo: abajo.clone(),
                tipo,
                largo_m: m.ancho[ABAJO],
                sin_muro_debajo_m: sin_apoyo,
                desfase_m: desfase.filter(|_| tipo == "fuera del plano"),
            });
        }
    }
    halladas
}

/// Lo que mide el sistema de muros de un piso a lo largo de X y de Y, en m: la envolvente de
/// los extremos de sus muros. `None` si el piso no tiene muros.
pub(super) fn envolvente(machones: &[Machon], piso: &str) -> Option<[f64; 2]> {
    let mut caja = [
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
    ];
    let mut hay = false;
    for m in del_piso(machones, piso) {
        hay = true;
        let (seno, coseno) = m.angulo.to_radians().sin_cos();
        for lado in [-0.5, 0.5] {
            let x = m.centro[ARRIBA][0] + lado * m.ancho[ARRIBA] * coseno;
            let y = m.centro[ARRIBA][1] + lado * m.ancho[ARRIBA] * seno;
            caja = [
                caja[0].min(x),
                caja[1].max(x),
                caja[2].min(y),
                caja[3].max(y),
            ];
        }
    }
    hay.then_some([caja[1] - caja[0], caja[3] - caja[2]])
}

#[cfg(test)]
mod pruebas {
    use super::*;

    pub(crate) fn machon(
        piso: &str,
        nombre: &str,
        angulo: f64,
        ancho: f64,
        x: f64,
        y: f64,
    ) -> Machon {
        Machon {
            piso: piso.to_owned(),
            nombre: nombre.to_owned(),
            angulo,
            ancho: [ancho; 2],
            espesor: [0.3; 2],
            centro: [[x, y, 0.0]; 2],
        }
    }

    fn dos_pisos() -> Etabs {
        Etabs {
            stories: vec![("P2".to_owned(), 3.0), ("P1".to_owned(), 3.0)],
            ..Etabs::default()
        }
    }

    #[test]
    fn un_muro_a_90_grados_resiste_en_y_y_uno_girado_no_es_paralelo() {
        assert_eq!(
            direccion_de(&machon("P1", "a", 90.0, 4.0, 0.0, 0.0)),
            Some(1)
        );
        assert_eq!(
            direccion_de(&machon("P1", "b", 180.0, 4.0, 0.0, 0.0)),
            Some(0)
        );
        let girado = machon("P1", "c", 75.0, 4.0, 0.0, 0.0);
        assert_eq!(direccion_de(&girado), None);
        assert!((desvio(&girado) - 15.0).abs() < 1e-12);
    }

    #[test]
    fn un_muro_con_el_mismo_muro_debajo_es_continuo() {
        let muros = [
            machon("P2", "M", 90.0, 4.0, 5.0, 2.0),
            machon("P1", "M", 90.0, 6.0, 5.0, 2.0),
        ];
        assert!(discontinuidades(&dos_pisos(), &muros).is_empty());
    }

    #[test]
    fn un_muro_corrido_en_su_plano_deja_parte_sin_apoyo() {
        // Arriba va de y = 0 a y = 4; abajo, de y = 3 a y = 7: 3 m quedan sin muro debajo.
        let muros = [
            machon("P2", "M", 90.0, 4.0, 5.0, 2.0),
            machon("P1", "M", 90.0, 4.0, 5.0, 5.0),
        ];
        let d = discontinuidades(&dos_pisos(), &muros);
        assert_eq!(d.len(), 1);
        assert_eq!(d[0].tipo, "en el plano");
        assert!((d[0].sin_muro_debajo_m - 3.0).abs() < 1e-9);
    }

    #[test]
    fn un_muro_corrido_fuera_de_su_plano_dice_el_desfase() {
        // El de abajo está 2 m más allá, en x = 7.
        let muros = [
            machon("P2", "M", 90.0, 4.0, 5.0, 2.0),
            machon("P1", "N", 90.0, 4.0, 7.0, 2.0),
        ];
        let d = discontinuidades(&dos_pisos(), &muros);
        assert_eq!(d[0].tipo, "fuera del plano");
        assert!((d[0].desfase_m.unwrap() - 2.0).abs() < 1e-9);
    }

    #[test]
    fn un_muro_sin_nada_debajo_no_baja() {
        let muros = [machon("P2", "M", 0.0, 4.0, 5.0, 2.0)];
        let d = discontinuidades(&dos_pisos(), &muros);
        assert_eq!((d[0].tipo, d[0].sin_muro_debajo_m), ("no baja", 4.0));
    }

    #[test]
    fn la_envolvente_del_sistema_sale_de_los_extremos_de_sus_muros() {
        // Un muro en Y de 4 m en x = 2 y otro en X de 6 m centrado en (10, 8).
        let muros = [
            machon("P1", "a", 90.0, 4.0, 2.0, 2.0),
            machon("P1", "b", 0.0, 6.0, 10.0, 8.0),
        ];
        let [en_x, en_y] = envolvente(&muros, "P1").unwrap();
        assert!((en_x - 11.0).abs() < 1e-9 && (en_y - 8.0).abs() < 1e-9);
        assert!(envolvente(&muros, "P2").is_none());
    }
}
