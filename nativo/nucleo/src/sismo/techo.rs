//! A qué altura está de verdad la masa del nivel más alto.
//!
//! ETABS asigna a un piso todos los nudos que quedan entre él y el de abajo. En una cubierta
//! inclinada o con cumbrera, la masa del piso más alto está repartida en altura y no en la cota
//! del piso. Si el libro trae la masa de cada nudo, se usa la cota media pesada con la masa. Si
//! no, y los nudos están a cotas distintas, se dice entre cuáles y cuánto cambian las fuerzas:
//! no se elige una media en silencio. Una altura adoptada con su motivo manda sobre todo esto.

use serde::Serialize;

use super::cortante::{self, Cortante};
use super::pasos::{n, Registro};
use super::peso::{normal, Nivel, Peso};
use super::Direccion;
use crate::etabs::{Etabs, Sismica};

/// Diferencia de cota, en m, por debajo de la cual los nudos están a la misma altura.
const MISMA_COTA: f64 = 0.01;

/// Entre qué alturas sobre la base están los nudos del nivel más alto.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CotaDelTecho {
    pub nivel: String,
    pub minima_m: f64,
    pub maxima_m: f64,
    /// Con la masa de cada nudo; `None` si el libro no trae «Assembled Joint Masses».
    pub media_pesada_con_la_masa_m: Option<f64>,
    /// La que llevaba el nivel: la cota del piso.
    pub del_piso_m: f64,
}

/// La cota de la base del modelo: la de los nudos del piso que no está en «Story Definitions».
pub(super) fn cota_de_la_base(e: &Etabs, g: &Sismica) -> Option<f64> {
    let es_piso = |nombre: &str| e.stories.iter().any(|(p, _)| normal(p) == normal(nombre));
    let de_la_base = g.puntos.values().filter(|p| !es_piso(&p.piso));
    de_la_base.map(|p| p.z).min_by(f64::total_cmp)
}

/// Mira dónde están los nudos del nivel más alto y, si el libro da su masa, corrige la altura.
pub(super) fn revisar(e: &Etabs, g: &Sismica, peso: &mut Peso, r: &mut Registro) {
    let Some(alto) = peso.niveles.first().cloned() else {
        return;
    };
    let Some(base) = cota_de_la_base(e, g) else {
        return;
    };
    if alto.origen_de_la_altura.starts_with("adoptada") {
        return;
    }
    let suyo = |piso: &str| alto.pisos.iter().any(|p| normal(p) == normal(piso));
    let nudos: Vec<(&String, f64)> = g
        .puntos
        .iter()
        .filter(|(_, p)| suyo(&p.piso))
        .map(|(nombre, p)| (nombre, p.z - base))
        .collect();
    let minima = nudos.iter().map(|(_, h)| *h).fold(f64::INFINITY, f64::min);
    let maxima = nudos
        .iter()
        .map(|(_, h)| *h)
        .fold(f64::NEG_INFINITY, f64::max);
    if nudos.is_empty() || maxima - minima <= MISMA_COTA {
        return;
    }
    let media = g.masas_de_nudo.as_ref().and_then(|masas| {
        let altura_de = |nudo: &str| nudos.iter().find(|(x, _)| x.as_str() == nudo).map(|x| x.1);
        let con_masa = masas.iter().filter(|(_, m)| *m > 0.0);
        let (suma, momento) = con_masa
            .filter_map(|(nudo, m)| Some((*m, m * altura_de(nudo)?)))
            .fold((0.0, 0.0), |(s, t), (m, mh)| (s + m, t + mh));
        (suma > 0.0).then_some((momento / suma, suma, momento))
    });
    let cota = CotaDelTecho {
        nivel: alto.nombre.clone(),
        minima_m: minima,
        maxima_m: maxima,
        media_pesada_con_la_masa_m: media.map(|m| m.0),
        del_piso_m: alto.altura_m,
    };
    if let Some((media, suma, momento)) = media {
        r.avisar(format!(
            "Los nudos del nivel más alto, «{}», están entre {} m y {} m sobre la base. Su masa se \
             pone en la cota media pesada con la masa de cada nudo (tabla «Assembled Joint \
             Masses»): Σ m·h / Σ m = {} / {} = {} m, en vez de los {} m de la cota del piso.",
            alto.nombre,
            n(minima),
            n(maxima),
            n(momento),
            n(suma),
            n(media),
            n(alto.altura_m)
        ));
        peso.niveles[0].altura_m = media;
        peso.niveles[0].origen_de_la_altura =
            "cota media de los nudos del nivel, pesada con su masa («Assembled Joint Masses»)"
                .to_owned();
        peso.niveles
            .sort_by(|a: &Nivel, b: &Nivel| b.altura_m.total_cmp(&a.altura_m));
    }
    peso.cota_del_nivel_mas_alto = Some(cota);
}

/// El peso con el nivel más alto a otra altura.
fn con_el_techo_a(peso: &Peso, nivel: &str, altura_m: f64) -> Peso {
    let mut otro = peso.clone();
    for x in otro.niveles.iter_mut().filter(|x| x.nombre == nivel) {
        x.altura_m = altura_m;
    }
    otro.niveles
        .sort_by(|a: &Nivel, b: &Nivel| b.altura_m.total_cmp(&a.altura_m));
    otro
}

/// Si los nudos del nivel más alto están a cotas distintas y el libro no da su masa, dice las
/// fuerzas por nivel con la cota más baja y con la más alta.
pub(super) fn avisar_de_la_cota(
    peso: &Peso,
    d: Direccion,
    t_s: f64,
    c: &Cortante,
    r: &mut Registro,
) {
    let Some(cota) = &peso.cota_del_nivel_mas_alto else {
        return;
    };
    if cota.media_pesada_con_la_masa_m.is_some() {
        return;
    }
    let fuerzas = |altura: f64| {
        let reparto = cortante::reparto(&con_el_techo_a(peso, &cota.nivel, altura), d, t_s, c);
        let filas = reparto.map(|x| x.niveles).unwrap_or_default();
        let dichas: Vec<String> = filas
            .iter()
            .map(|f| format!("{} {} kN", f.nivel, n(f.fuerza_kn)))
            .collect();
        dichas.join(", ")
    };
    r.avisar(format!(
        "Los nudos del nivel más alto, «{}», están entre {} m y {} m sobre la base, y su masa se \
         puso a {} m, la cota del piso. En {}, con la cota más baja las fuerzas serían: {}; con la \
         más alta: {}. La tabla «Assembled Joint Masses» daría la cota media pesada con la masa; \
         sin ella, declare la altura del nivel en «niveles», con su motivo.",
        cota.nivel,
        n(cota.minima_m),
        n(cota.maxima_m),
        n(cota.del_piso_m),
        d.letra(),
        fuerzas(cota.minima_m),
        fuerzas(cota.maxima_m)
    ));
}
