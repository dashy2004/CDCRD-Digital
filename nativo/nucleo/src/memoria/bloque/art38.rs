//! Irregularidad torsional: desplazamiento máximo frente al promedio (Art. 38).

use std::collections::{BTreeMap, BTreeSet};

use super::super::numeros::{o_falta, FALTA};
use super::super::Generador;
use super::{centradas, Edificio};
use crate::bloques::{CasoArt38, FilaArt38};

impl Generador<'_> {
    pub(super) fn irregularidad_torsional(&mut self, ed: &Edificio) {
        let casos = &ed.bloque.art38;
        let mostrados = CASOS.map(|n| filas_del_caso(casos, n));
        let niveles: BTreeSet<i64> = mostrados.iter().flat_map(BTreeMap::keys).copied().collect();
        self.otros_casos(ed);
        if niveles.is_empty() {
            self.parrafo(
                "Las fuentes leídas para este bloque no incluyen la relación entre desplazamiento máximo y promedio \
                 (hojas «Art.38(1)» y «Art.38(2)»): la irregularidad torsional no se comprueba aquí.",
            );
            self.observar(
                ed,
                "faltan las hojas del Art. 38; la irregularidad torsional no está comprobada.",
            );
            return;
        }
        let filas: Vec<Vec<String>> = niveles
            .iter()
            .rev()
            .map(|nivel| fila_de_art38(*nivel, &mostrados))
            .collect();
        self.niveles_por_revisar(ed, &niveles, &mostrados);
        let peor = mostrados
            .iter()
            .flat_map(BTreeMap::values)
            .filter_map(|f| mayor_relacion(f))
            .reduce(f64::max);
        let columnas = centradas([
            ("Nivel", 1.8),
            ("X, caso 1 (adim.)", 3.0),
            ("Y, caso 1 (adim.)", 3.0),
            ("X, caso 2 (adim.)", 3.0),
            ("Y, caso 2 (adim.)", 3.0),
            ("Comprobación", 3.4),
        ]);
        self.tabla(
            "Relación Δmáx / Δprom por nivel y dirección (adimensional)",
            &columnas,
            &filas,
            9.0,
        );
        self.nota(&format!(
            "Δmáx y Δprom son desplazamientos laterales en las esquinas del nivel, en las mismas unidades; su cociente \
             no tiene unidades. Criterio: relación < 1.2, Ok; entre 1.2 y 1.4, reducir Rd; > 1.4, rediseñar; se calcula con la mayor del nivel. \
             Se muestra el mayor de los dos pares de esquinas. Máximo del bloque: {}. Los casos 1 y 2 son las dos \
             excentricidades accidentales; «—» en la comprobación: falta una relación o uno de los dos casos.",
            o_falta(peor, 4)
        ));
    }

    /// Los niveles cuyo veredicto no es «Ok», los que no lo tienen y los que la hoja comenta de
    /// otro modo.
    fn niveles_por_revisar(
        &mut self,
        ed: &Edificio,
        niveles: &BTreeSet<i64>,
        casos: &[BTreeMap<i64, &FilaArt38>],
    ) {
        let de_arriba_abajo = || niveles.iter().rev().map(|n| (*n, veredicto_de(*n, casos)));
        let por_revisar: Vec<String> = de_arriba_abajo()
            .filter_map(|(n, v)| Some((n, v?)))
            .filter(|(_, v)| v.texto != OK)
            .map(|(n, v)| format!("{n} (relación {})", o_falta(Some(v.mayor), 4)))
            .collect();
        if let Some(en) = en_niveles(por_revisar.len()) {
            self.observar(
                ed,
                format!(
                    "irregularidad torsional por revisar en {en} {}: la relación llega a {REDUCIR} o más.",
                    por_revisar.join(", ")
                ),
            );
        }
        self.casos_que_faltan(ed, niveles, casos);
        let sin_veredicto: Vec<String> = niveles
            .iter()
            .rev()
            .filter(|n| ilegible(**n, casos))
            .map(i64::to_string)
            .collect();
        if let Some(en) = en_niveles(sin_veredicto.len()) {
            self.observar(
                ed,
                format!(
                    "la hoja del Art. 38 trae en {en} {} una relación que no es un número (un texto o un error de \
                     fórmula): sale como «—» y sin veredicto.",
                    sin_veredicto.join(", ")
                ),
            );
        }
        let contradichos: Vec<String> = de_arriba_abajo()
            .filter_map(|(n, v)| Some((n, v?, lo_que_dice_la_hoja(n, casos)?)))
            .filter(|(_, v, conforme)| (v.texto == OK) != *conforme)
            .map(|(n, v, _)| {
                format!(
                    "{n} (relación {}, «{}»)",
                    o_falta(Some(v.mayor), 4),
                    v.texto
                )
            })
            .collect();
        if let Some(en) = en_niveles(contradichos.len()) {
            self.observar(
                ed,
                format!(
                    "el comentario de la hoja del Art. 38 no coincide con sus números en {en} {}: vale lo calculado.",
                    contradichos.join(", ")
                ),
            );
        }
    }

    /// Los niveles que no están en una de las dos excentricidades accidentales: con una sola no
    /// hay veredicto.
    fn casos_que_faltan(
        &mut self,
        ed: &Edificio,
        niveles: &BTreeSet<i64>,
        casos: &[BTreeMap<i64, &FilaArt38>],
    ) {
        for (caso, filas) in CASOS.iter().zip(casos) {
            let ausentes: Vec<String> = niveles
                .iter()
                .rev()
                .filter(|n| !filas.contains_key(*n))
                .map(i64::to_string)
                .collect();
            let Some(en) = en_niveles(ausentes.len()) else {
                continue;
            };
            self.observar(
                ed,
                format!(
                    "al Art. 38 le falta el caso {caso} (hoja «Art.38({caso})») en {en} {}: sin las dos \
                     excentricidades accidentales no hay veredicto y sale como «—».",
                    ausentes.join(", ")
                ),
            );
        }
    }

    fn otros_casos(&mut self, ed: &Edificio) {
        let otros: Vec<&CasoArt38> = ed
            .bloque
            .art38
            .iter()
            .filter(|c| !CASOS.contains(&c.caso.as_str()))
            .collect();
        if otros.is_empty() {
            return;
        }
        let nombres: Vec<&str> = otros.iter().map(|c| c.caso.as_str()).collect();
        let peor = otros
            .iter()
            .flat_map(|c| &c.filas)
            .filter_map(mayor_relacion)
            .reduce(f64::max);
        self.observar(
            ed,
            format!(
                "las hojas del Art. 38 traen además los casos {}, que la tabla no muestra (relación máxima {}).",
                nombres.join(", "),
                o_falta(peor, 4)
            ),
        );
    }
}

/// Las dos excentricidades accidentales que lleva la tabla.
const CASOS: [&str; 2] = ["1", "2"];
/// Relación desde la que hay que reducir Rd y relación por encima de la cual hay que rediseñar.
const REDUCIR: f64 = 1.2;
const REDISENAR: f64 = 1.4;
const OK: &str = "Ok";

/// El veredicto de un nivel, calculado con su mayor relación.
struct Veredicto {
    mayor: f64,
    texto: &'static str,
}

fn en_niveles(cuantos: usize) -> Option<&'static str> {
    match cuantos {
        0 => None,
        1 => Some("el nivel"),
        _ => Some("los niveles"),
    }
}

fn filas_del_caso<'a>(casos: &'a [CasoArt38], caso: &str) -> BTreeMap<i64, &'a FilaArt38> {
    let del_caso = casos.iter().filter(|c| c.caso == caso);
    del_caso
        .flat_map(|c| c.filas.iter().map(|f| (f.story, f)))
        .collect()
}

fn relaciones(f: &FilaArt38) -> [Option<f64>; 4] {
    [f.rx1, f.rx2, f.ry1, f.ry2]
}

/// La mayor de las relaciones que la hoja da como número.
fn mayor_relacion(f: &FilaArt38) -> Option<f64> {
    relaciones(f).into_iter().flatten().reduce(f64::max)
}

/// Si alguna de las relaciones que el nivel trae no es un número.
fn ilegible(nivel: i64, casos: &[BTreeMap<i64, &FilaArt38>]) -> bool {
    let mut filas = casos.iter().filter_map(|c| c.get(&nivel));
    filas.any(|f| relaciones(f).contains(&None))
}

/// `None` si al nivel le falta una relación o uno de los casos: con un dato de menos no se da
/// por conforme.
fn veredicto_de(nivel: i64, casos: &[BTreeMap<i64, &FilaArt38>]) -> Option<Veredicto> {
    let filas = || casos.iter().filter_map(|c| c.get(&nivel));
    if casos.iter().any(|c| !c.contains_key(&nivel)) || ilegible(nivel, casos) {
        return None;
    }
    let mayor = filas().filter_map(|f| mayor_relacion(f)).reduce(f64::max)?;
    let texto = if mayor < REDUCIR {
        OK
    } else if mayor <= REDISENAR {
        "Reducir Rd"
    } else {
        "Rediseñar"
    };
    Some(Veredicto { mayor, texto })
}

/// Si la hoja comenta «Ok» en todo lo que dice del nivel; `None` si no comenta nada.
fn lo_que_dice_la_hoja(nivel: i64, casos: &[BTreeMap<i64, &FilaArt38>]) -> Option<bool> {
    let filas = casos.iter().filter_map(|c| c.get(&nivel));
    let mut comentarios = filas.flat_map(|f| &f.ok).peekable();
    comentarios.peek()?;
    Some(comentarios.all(|c| c.eq_ignore_ascii_case(OK)))
}

fn fila_de_art38(nivel: i64, casos: &[BTreeMap<i64, &FilaArt38>]) -> Vec<String> {
    let del_nivel: Vec<Option<&&FilaArt38>> = casos.iter().map(|c| c.get(&nivel)).collect();
    let mayor = |par: Option<(f64, f64)>| o_falta(par.map(|(a, b)| a.max(b)), 4);
    let relaciones = del_nivel.iter().flat_map(|f| {
        [
            mayor(f.and_then(|f| f.rx1.zip(f.rx2))),
            mayor(f.and_then(|f| f.ry1.zip(f.ry2))),
        ]
    });
    let veredicto = veredicto_de(nivel, casos).map_or(FALTA, |v| v.texto);
    std::iter::once(nivel.to_string())
        .chain(relaciones)
        .chain([veredicto.to_owned()])
        .collect()
}
