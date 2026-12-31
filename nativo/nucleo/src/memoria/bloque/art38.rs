//! Irregularidad torsional: desplazamiento máximo frente al promedio (Art. 38).

use std::collections::{BTreeMap, BTreeSet};

use super::super::numeros::o_falta;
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
        let peor = mostrados
            .iter()
            .flat_map(BTreeMap::values)
            .map(|f| mayor_relacion(f))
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
             no tiene unidades. Criterio de la hoja: relación < 1.2, Ok; entre 1.2 y 1.4, reducir Rd; > 1.4, rediseñar. \
             Se muestra el mayor de los dos pares de esquinas. Máximo del bloque: {}. Los casos 1 y 2 son las dos \
             excentricidades accidentales.",
            o_falta(peor, 4)
        ));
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
            .map(mayor_relacion)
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

fn filas_del_caso<'a>(casos: &'a [CasoArt38], caso: &str) -> BTreeMap<i64, &'a FilaArt38> {
    let del_caso = casos.iter().filter(|c| c.caso == caso);
    del_caso
        .flat_map(|c| c.filas.iter().map(|f| (f.story, f)))
        .collect()
}

fn mayor_relacion(f: &FilaArt38) -> f64 {
    f.rx1.max(f.rx2).max(f.ry1).max(f.ry2)
}

fn fila_de_art38(nivel: i64, casos: &[BTreeMap<i64, &FilaArt38>]) -> Vec<String> {
    let del_nivel: Vec<Option<&&FilaArt38>> = casos.iter().map(|c| c.get(&nivel)).collect();
    let relaciones = del_nivel.iter().flat_map(|f| {
        [
            o_falta(f.map(|f| f.rx1.max(f.rx2)), 4),
            o_falta(f.map(|f| f.ry1.max(f.ry2)), 4),
        ]
    });
    let comentarios: Vec<&String> = del_nivel.iter().flatten().flat_map(|f| &f.ok).collect();
    let conforme =
        !comentarios.is_empty() && comentarios.iter().all(|c| c.eq_ignore_ascii_case("ok"));
    let veredicto = if conforme { "Ok" } else { "Revisar" };
    std::iter::once(nivel.to_string())
        .chain(relaciones)
        .chain([veredicto.to_owned()])
        .collect()
}
