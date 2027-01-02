//! Los casos del modelo que hacen cada papel y el aviso de las alturas de origen distinto.

use super::entrada::Proyecto;
use super::pasos::{self, Registro};
use super::peso::Peso;
use super::COTA_IGUAL;
use crate::bloques::{Bloque, Papeles};
use crate::etabs::Etabs;
use crate::Resultado;

/// Avisa, con las cotas, si la altura sísmica o la de algún nivel se adoptó y hn no coincide con
/// el nivel más alto: las dos pueden estar medidas desde bases distintas.
pub(super) fn revisar_origen_de_alturas(
    p: &Proyecto,
    e: &Etabs,
    peso: &Peso,
    hn_m: f64,
    r: &mut Registro,
) {
    let Some(alto) = peso.niveles.first() else {
        return;
    };
    let adoptada = p.hn.is_some() || p.niveles.iter().any(|nivel| nivel.altura_m.is_some());
    if !adoptada || (hn_m - alto.altura_m).abs() <= COTA_IGUAL {
        return;
    }
    let del_modelo: f64 = e.stories.iter().map(|(_, altura)| altura).sum();
    let origen = |es_adoptada: bool| if es_adoptada { "adoptada" } else { "del libro" };
    r.avisar(format!(
        "Alturas con orígenes que pueden no coincidir: hn = {} m ({}) y el nivel más alto que \
         recibe fuerza, «{}», está a {} m ({}). El libro mide desde la base del modelo, y su piso \
         más alto queda a {} m. Compruebe que hn y las alturas de nivel salen de la misma base \
         sísmica.",
        pasos::n(hn_m),
        origen(p.hn.is_some()),
        alto.nombre,
        pasos::n(alto.altura_m),
        origen(alto.origen_de_la_altura.starts_with("adoptada")),
        pasos::n(del_modelo)
    ));
}

/// Busca en el modelo los casos declarados y comprueba su tipo; lo que no se pudo comprobar
/// queda entre los avisos.
pub(super) fn papeles_del_modelo(p: &Proyecto, e: &Etabs, r: &mut Registro) -> Resultado<Papeles> {
    let bloque = Bloque {
        nombre: match p.nombre.trim() {
            "" => "el proyecto".to_owned(),
            nombre => nombre.to_owned(),
        },
        etabs: e.clone(),
        casos: p.casos.clone(),
        ..Bloque::default()
    };
    let papeles = bloque.papeles()?;
    r.avisos
        .extend(papeles.avisos().iter().map(|a| format!("Casos: {a}")));
    Ok(papeles)
}

/// Una hn adoptada menor que la altura de un nivel que recibe fuerza no puede ser: falta.
pub(super) fn hn_bajo_los_niveles(p: &Proyecto, peso: &Peso, hn_m: f64, r: &mut Registro) {
    let mas_alto = peso
        .niveles
        .iter()
        .max_by(|a, b| a.altura_m.total_cmp(&b.altura_m));
    let (Some(_), Some(alto)) = (&p.hn, mas_alto) else {
        return;
    };
    if alto.altura_m <= hn_m + COTA_IGUAL {
        return;
    }
    let _: Option<()> = r.falta(
        "altura sísmica hn",
        format!(
            "la altura sísmica adoptada, hn = {} m, es menor que la del nivel más alto que \
             recibe fuerza, «{}», a {} m: el período y el reparto salen de alturas que se \
             contradicen",
            pasos::n(hn_m),
            alto.nombre,
            pasos::n(alto.altura_m)
        ),
        "«hn» y la altura de cada nivel en «niveles», medidas desde la misma base",
    );
}
