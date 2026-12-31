//! El cortante en la base del sismo estático frente al del espectral ya escalado.
//!
//! Deben coincidir si el espectral se escaló al estático. Cuando no, el reporte no dice cuál de
//! los dos está mal; solo el peso que cae en el nivel de la base, si se declara, lo explica.

use super::super::numeros::{fijo as sin_unidad, Sistema};
use super::super::Generador;
use super::{en_la_base, peso_sismico, Edificio};
use crate::bloques::Papel;
use crate::etabs::Reaccion;

/// Diferencia relativa a partir de la cual los dos cortantes no dicen lo mismo.
const TOLERANCIA: f64 = 0.01;

struct Direccion {
    eje: &'static str,
    estatico: Papel,
    espectral: Papel,
    componente: fn(&Reaccion) -> f64,
}

const DIRECCIONES: [Direccion; 2] = [
    Direccion {
        eje: "X",
        estatico: Papel::EstaticoX,
        espectral: Papel::EspectralX,
        componente: |r| r.fx,
    },
    Direccion {
        eje: "Y",
        estatico: Papel::EstaticoY,
        espectral: Papel::EspectralY,
        componente: |r| r.fy,
    },
];

fn difieren(a: f64, b: f64) -> bool {
    (a - b).abs() > TOLERANCIA * b.abs()
}

impl Generador<'_> {
    pub(super) fn contrastar_estatico_y_espectral(&mut self, ed: &Edificio) {
        for d in &DIRECCIONES {
            let en_base = |papel| en_la_base(ed.e, ed.papeles, papel, d.componente);
            let (Some(estatico), Some(espectral)) = (en_base(d.estatico), en_base(d.espectral))
            else {
                continue;
            };
            if espectral <= 0.0 || !difieren(estatico, espectral) {
                continue;
            }
            self.contrastar_direccion(ed, d, estatico, espectral);
        }
    }

    fn contrastar_direccion(
        &mut self,
        ed: &Edificio,
        d: &Direccion,
        estatico: f64,
        espectral: f64,
    ) {
        let eje = d.eje;
        // Lo que daría el estático si esa parte del peso no genera fuerza de piso.
        let peso = peso_sismico(ed.e, ed.papeles).filter(|w| *w > 0.0);
        let en_la_base = ed.bloque.peso_en_la_base.filter(|p| *p > 0.0);
        let esperado = peso
            .zip(en_la_base)
            .map(|(w, p)| (p, espectral * (1.0 - p / w)));
        let fuerza = ed.s.fuerza();
        let (fijo, ton) = (
            |x: f64, decimales: usize| fuerza.fijo(x, decimales),
            fuerza.unidad,
        );
        if let Some((p, esperado)) = esperado.filter(|(_, v)| !difieren(estatico, *v)) {
            self.nota(&format!(
                "En {eje}, el sismo estático da {} {ton} en la base y el espectral con su factor, {} {ton}: la diferencia \
                 es la del peso declarado en el nivel de la base ({} {ton}), que no da fuerza de piso; sin él se \
                 esperan {} {ton}.",
                fijo(estatico, 2),
                fijo(espectral, 2),
                fijo(p, 2),
                fijo(esperado, 2)
            ));
            return;
        }
        let con_peso = match esperado {
            Some((p, v)) => format!(
                " Con el peso declarado en la base ({} {ton}) se esperaban {} {ton}, y tampoco cuadra.",
                fijo(p, 2),
                fijo(v, 2)
            ),
            None if en_la_base.is_some() => " El peso declarado en la base no se pudo comprobar: el reporte no trae el \
                                             peso sísmico del sismo estático."
                .to_owned(),
            None if ed.s == Sistema::Si => " Si parte del peso sísmico cae en el nivel de la base, declare \
                                           «peso_en_la_base» en el bloque, en toneladas-fuerza."
                .to_owned(),
            None => " Si parte del peso sísmico cae en el nivel de la base, declare «peso_en_la_base» (ton) en el \
                     bloque."
                .to_owned(),
        };
        self.observar(
            ed,
            format!(
                "en {eje}, la reacción en la base del sismo estático {} ({} {ton}) y la del espectral {} con su factor \
                 ({} {ton}) difieren {} %. El reporte no dice cuál de las dos hay que corregir.{con_peso}",
                ed.papeles.rotulo(d.estatico),
                fijo(estatico, 2),
                ed.papeles.rotulo(d.espectral),
                fijo(espectral, 2),
                sin_unidad((estatico - espectral).abs() / espectral * 100.0, 1)
            ),
        );
    }
}
