//! Lectura de lo que describe la sección y la cota: alas, acero concentrado, combinaciones,
//! cotas y nivel. Las distancias `x` se miden a lo largo de lw desde el extremo 1.

use super::super::numeros::{copia, malformada, Res};
use super::calculo::{potencia, suma};
use super::formato::g;
use super::lectura::{
    capas, libre, lista, logico, no_negativo, obligatorio, positivo, seccion, texto, Capas, Objeto,
    Signo,
};
use super::tipos::{Ala, Alcance, Borde, Combinacion, Fuerzas, Nivel};
use std::f64::consts::PI;

/// m: dos cotas más cerca que esto son la misma sección.
pub(super) const TOLERANCIA_COTA: f64 = 0.01;
/// m, cordura: un vuelo menor suele ser otra unidad.
const VUELO_MINIMO: f64 = 0.05;
const LADOS: [&str; 2] = ["a", "b"];

/// Cuantía que dan `capas` capas de barra `db` cada `separacion` en `espesor`; `None` si
/// falta algo.
pub(super) fn cuantia_de_barras(
    db: Option<f64>,
    separacion: Option<f64>,
    capas: Option<Capas>,
    espesor: f64,
) -> Option<f64> {
    let (db, separacion, capas) = (db?, separacion?, capas?);
    Some(capas.valor * PI * potencia(db, 2.0) / 4.0 / (espesor * separacion))
}

fn ala(padre: &Objeto, clave: &str) -> Res<Option<Ala>> {
    let Some(bruta) = seccion(padre, clave)? else {
        return Ok(None);
    };
    let espesor = obligatorio(bruta, "espesor", Signo::Positivo)?;
    let (mut vuelo, mut alma_vecina, mut sin_alma_vecina) = ([0.0; 2], [None; 2], [None; 2]);
    for (i, lado) in LADOS.into_iter().enumerate() {
        vuelo[i] = obligatorio(bruta, &format!("vuelo_{lado}"), Signo::NoNegativo)?;
        if 0.0 < vuelo[i] && vuelo[i] < VUELO_MINIMO {
            return malformada(format!(
                "{clave}.vuelo_{lado} = {} m es menor que {} m: revise las unidades, o declare 0 \
                 si a ese lado no hay ala",
                g(vuelo[i]),
                g(VUELO_MINIMO)
            ));
        }
        alma_vecina[i] = positivo(bruta, &format!("alma_vecina_{lado}"))?;
        sin_alma_vecina[i] = logico(bruta, &format!("sin_alma_vecina_{lado}"))?;
        if alma_vecina[i].is_some() && sin_alma_vecina[i] == Some(true) {
            return malformada(format!(
                "{clave}: declare alma_vecina_{lado} o sin_alma_vecina_{lado} = true, no los dos"
            ));
        }
    }
    if vuelo[0] + vuelo[1] <= 0.0 {
        return malformada(format!(
            "{clave} no tiene vuelo: sin vuelo_a ni vuelo_b no es un ala; quitela"
        ));
    }
    let rho_l_dato = no_negativo(bruta, "rho_l")?;
    let db_l = positivo(bruta, "db_l")?;
    let s_l = positivo(bruta, "s_l")?;
    let rho_l_calc = cuantia_de_barras(db_l, s_l, capas(bruta, clave)?, espesor);
    Ok(Some(Ala {
        espesor,
        vuelo,
        alma_vecina,
        sin_alma_vecina,
        rho_l_dato,
        rho_l_calc,
        rho_l: rho_l_dato.or(rho_l_calc),
    }))
}

/// Alas, área bruta y acero concentrado.
pub(super) struct Seccion {
    pub alas: [Option<Ala>; 2],
    pub area_bruta: f64,
    pub barras: Option<Vec<(f64, f64)>>,
}

fn concentrado(bruta: &Objeto, lw: f64, borde: &Borde) -> Res<Option<Vec<(f64, f64)>>> {
    let declarado = lista(bruta, "concentrado", "concentrado")?;
    let armado = borde.armado_para_c.as_ref();
    if declarado.is_some() && armado.is_some() {
        return malformada("declare seccion.concentrado o borde.armado_para_c, no los dos");
    }
    if let Some(brutas) = declarado {
        let mut barras = Vec::with_capacity(brutas.len());
        for b in brutas {
            let x = obligatorio(b, "x", Signo::NoNegativo)?;
            barras.push((x, obligatorio(b, "As_mm2", Signo::NoNegativo)?));
        }
        if barras.iter().any(|(x, _)| *x > lw) {
            return malformada("seccion.concentrado: x pasa de lw; se mide desde el extremo 1");
        }
        return Ok(Some(barras));
    }
    Ok(armado.map(|a| {
        vec![
            (a.d_extremo, a.as_extremo),
            (lw - a.d_extremo, a.as_extremo),
        ]
    }))
}

pub(super) fn leer_seccion(
    e: &Objeto,
    vacio: &Objeto,
    (lw, bw): (f64, f64),
    alcance: &Alcance,
    borde: &Borde,
) -> Res<Seccion> {
    let bruta = seccion(e, "seccion")?.unwrap_or(vacio);
    let alas = [ala(bruta, "ala_1")?, ala(bruta, "ala_2")?];
    if alas.iter().flatten().any(|a| a.espesor > lw / 2.0) {
        return malformada(
            "el espesor del ala pasa de lw/2: lw se mide de cara a cara, con las alas dentro",
        );
    }
    let de_alas = alas
        .iter()
        .flatten()
        .map(|a| a.espesor * (a.vuelo[0] + a.vuelo[1]));
    let area_bruta = lw * bw + suma(de_alas);
    let barras = concentrado(bruta, lw, borde)?;
    if alcance.seccion_rectangular == Some(true) && alas.iter().any(Option::is_some) {
        return malformada(
            "alcance.seccion_rectangular = true no concuerda con seccion.ala_1 o seccion.ala_2",
        );
    }
    Ok(Seccion {
        alas,
        area_bruta,
        barras,
    })
}

fn combinaciones(critica: &Objeto) -> Res<Option<Vec<Combinacion>>> {
    let Some(brutas) = lista(critica, "combinaciones", "combinaciones")? else {
        return Ok(None);
    };
    if brutas.is_empty() {
        return malformada("seccion_critica.combinaciones no puede ser una lista vacia");
    }
    let mut leidas = Vec::with_capacity(brutas.len());
    for b in brutas {
        // La etiqueta se escribe en la salida: una lista o un objeto no tienen texto.
        if b.get("id")
            .is_some_and(|id| id.is_array() || id.is_object())
        {
            return malformada("combinaciones.id debe ser un texto o un numero");
        }
        let pu = obligatorio(b, "Pu", Signo::Libre)?;
        let mu = obligatorio(b, "Mu", Signo::Libre)?;
        let partes = [
            libre(b, "Mu_Eh")?,
            libre(b, "Pu_Eh")?,
            libre(b, "Vu")?,
            libre(b, "Vu_Eh")?,
        ];
        let declaradas = partes.iter().flatten().count();
        if declaradas != 0 && declaradas != partes.len() {
            return malformada(
                "en una combinacion, Mu_Eh, Pu_Eh, Vu y Vu_Eh van juntos o no va ninguno",
            );
        }
        let [mu_eh, pu_eh, vu, vu_eh] = partes;
        leidas.push(Combinacion {
            id: copia(b.get("id")),
            pu,
            mu,
            mu_eh,
            pu_eh,
            vu,
            vu_eh,
        });
    }
    Ok(Some(leidas))
}

/// Cotas, combinaciones y, si se revisa un nivel, sus fuerzas.
pub(super) struct Cotas {
    pub cota_arranque: Option<f64>,
    pub cota_critica: Option<f64>,
    pub combinaciones: Option<Vec<Combinacion>>,
    pub x_referencia: Option<f64>,
    /// Las de la sección revisada: la crítica o el nivel.
    pub fuerzas: Fuerzas,
    /// Las de la sección crítica, si se revisa un nivel.
    pub critica: Option<Fuerzas>,
    pub nivel: Option<Nivel>,
    pub altura_sobre: Option<f64>,
}

fn fuerzas_del_nivel(nivel: &Objeto) -> Res<Fuerzas> {
    let mu = obligatorio(nivel, "Mu", Signo::NoNegativo)?;
    let vu = obligatorio(nivel, "Vu", Signo::Positivo)?;
    let pu = obligatorio(nivel, "Pu", Signo::Libre)?;
    let pu_min = libre(nivel, "Pu_min")?;
    if pu_min.is_some_and(|menor| menor > pu) {
        return malformada("nivel.Pu_min no puede ser mayor que nivel.Pu (compresion positiva)");
    }
    Ok(Fuerzas {
        mu: Some(mu),
        vu: Some(vu),
        pu: Some(pu),
        pu_min,
    })
}

/// Con `nivel`, las fuerzas pasan a ser las del nivel y las de la sección crítica quedan
/// aparte. `altura_sobre` es la altura del muro sobre la sección revisada.
pub(super) fn leer_cotas_y_nivel(
    e: &Objeto,
    muro: &Objeto,
    critica: &Objeto,
    (lw, hwcs): (f64, Option<f64>),
    fuerzas: Fuerzas,
) -> Res<Cotas> {
    let cota_arranque = libre(muro, "cota_arranque")?;
    let cota_critica = libre(critica, "cota")?;
    let combinaciones = combinaciones(critica)?;
    let x_referencia = no_negativo(critica, "x_referencia_momentos")?;
    if x_referencia.is_some_and(|x| x > lw) {
        return malformada(
            "seccion_critica.x_referencia_momentos pasa de lw; se mide desde el extremo 1",
        );
    }
    let mut cotas = Cotas {
        cota_arranque,
        cota_critica,
        combinaciones,
        x_referencia,
        fuerzas,
        critica: None,
        nivel: None,
        altura_sobre: hwcs,
    };
    let Some(nivel) = seccion(e, "nivel")? else {
        return Ok(cotas);
    };
    if cotas.combinaciones.is_some() {
        return malformada(
            "con nivel no se admite seccion_critica.combinaciones: la flexion se revisa con las \
             fuerzas del nivel",
        );
    }
    let cota = obligatorio(nivel, "cota", Signo::Libre)?;
    let (Some(arranque), Some(_)) = (cota_arranque, cota_critica) else {
        return malformada("nivel pide muro.cota_arranque y seccion_critica.cota");
    };
    if cota <= arranque + TOLERANCIA_COTA {
        return malformada(format!(
            "nivel.cota = {} m no esta por encima del arranque del muro ({} m): la seccion \
             critica se revisa sin nivel",
            g(cota),
            g(arranque)
        ));
    }
    if let Some(altura) = hwcs {
        if cota >= arranque + altura {
            return malformada(format!(
                "nivel.cota = {} m queda por encima del tope del muro",
                g(cota)
            ));
        }
        cotas.altura_sobre = Some(altura - (cota - arranque));
    }
    cotas.critica = Some(fuerzas);
    cotas.fuerzas = fuerzas_del_nivel(nivel)?;
    cotas.nivel = Some(Nivel {
        cota,
        altura: cota - arranque,
        especial_abajo: logico(nivel, "elemento_especial_en_seccion_critica")?,
        fuente: texto(nivel, "fuente")?,
    });
    Ok(cotas)
}
