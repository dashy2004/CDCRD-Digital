//! El modelo de análisis: niveles, cargas, casos y combinaciones.

use std::collections::BTreeSet;

use indexmap::IndexMap;

use super::super::numeros::{fijo, lista, o_falta, FALTA};
use super::super::piezas::Columna;
use super::super::Generador;
use super::{centradas, codigo, enumerar, Edificio, BASE};
use crate::bloques::{como_declarar, en_mapa, Papel};
use crate::docx::Alineacion::{Centro, Izquierda};
use crate::etabs::{Combinacion, DisenoMuros, Etabs};
use crate::texto::compacto;

/// Nombres que ETABS pone a las combinaciones que genera para pórticos y para muros.
const DE_PORTICO: &str = "DCon";
const DE_MURO: &str = "DWal";
const ESTATICOS: [Papel; 2] = [Papel::EstaticoX, Papel::EstaticoY];

impl Generador<'_> {
    pub(super) fn modelo_de_analisis(&mut self, ed: &Edificio) {
        self.niveles_y_masa(ed);
        self.secciones(ed);
        self.subseccion("Cargas");
        self.cargas_uniformes(ed);
        self.patrones(ed);
        self.sismo_estatico(ed);
        self.subseccion("Casos y combinaciones");
        self.casos_y_combinaciones(ed);
    }

    fn niveles_y_masa(&mut self, ed: &Edificio) {
        self.subseccion("Niveles y masa");
        let masas: IndexMap<&str, f64> =
            ed.e.mass_story
                .iter()
                .map(|(nivel, x, _)| (nivel.as_str(), *x))
                .collect();
        let fila = |nivel: &str, altura: String| {
            let masa = masas.get(nivel).copied();
            vec![
                nivel.to_owned(),
                altura,
                ed.s.masa().o_falta(masa.map(|m| ed.u.masa_de(m)), 2),
                ed.s.fuerza().o_falta(masa.map(|m| ed.u.peso_de(m)), 1),
            ]
        };
        let mut filas: Vec<Vec<String>> =
            ed.e.stories
                .iter()
                .map(|(nivel, altura)| fila(nivel, fijo(altura * ed.u.largo, 2)))
                .collect();
        if masas.contains_key(BASE) {
            filas.push(fila(BASE, FALTA.to_owned()));
        }
        let de_masa = [
            format!("Masa ({})", ed.s.masa().unidad),
            format!("Peso equivalente ({})", ed.s.fuerza().unidad),
        ];
        let columnas = centradas([
            ("Nivel", 4.0),
            ("Altura (m)", 4.0),
            (&de_masa[0], 4.6),
            (&de_masa[1], 4.6),
        ]);
        self.tabla(
            "Niveles del modelo y masa por nivel",
            &columnas,
            &filas,
            9.0,
        );
        let fuente: Vec<String> =
            ed.e.mass_source
                .iter()
                .map(|(patron, factor)| format!("{}·{patron}", fijo(*factor, 2)))
                .collect();
        let fuente = if fuente.is_empty() {
            "Los datos del modelo no traen su fuente de masa".to_owned()
        } else {
            format!("Fuente de masa: {}", fuente.join(" + "))
        };
        self.nota(&format!("{fuente}. Peso equivalente = masa × g."));
    }

    fn cargas_uniformes(&mut self, ed: &Edificio) {
        let mut conjuntos: IndexMap<&str, IndexMap<&str, f64>> = IndexMap::new();
        for (nombre, patron, valor) in &ed.e.loadsets {
            let conjunto = conjuntos.entry(nombre).or_default();
            conjunto.insert(patron, valor * ed.u.carga);
        }
        let patrones: BTreeSet<&str> = conjuntos.values().flat_map(|c| c.keys().copied()).collect();
        let carga = ed.s.carga();
        let titulos: Vec<String> = patrones
            .iter()
            .map(|p| format!("{p} ({})", carga.unidad))
            .collect();
        let ancho = 11.2 / titulos.len().max(1) as f64;
        let mut columnas: Vec<Columna> = vec![("Conjunto de carga uniforme", 6.0, Izquierda)];
        columnas.extend(titulos.iter().map(|t| (t.as_str(), ancho, Centro)));
        let filas: Vec<Vec<String>> = conjuntos
            .iter()
            .map(|(nombre, valores)| {
                let celdas = patrones
                    .iter()
                    .map(|p| carga.o_falta(valores.get(p).copied(), 2));
                std::iter::once((*nombre).to_owned())
                    .chain(celdas)
                    .collect()
            })
            .collect();
        self.tabla_o(
            "Cargas uniformes sobre losas (adicionales al peso propio)",
            &columnas,
            &filas,
            9.0,
            "Los datos del modelo no traen conjuntos de carga uniforme sobre losas.",
        );
    }

    fn patrones(&mut self, ed: &Edificio) {
        let filas: Vec<Vec<String>> =
            ed.e.patterns
                .iter()
                // Los que ETABS añade por su cuenta para las excentricidades.
                .filter(|p| !p.name.starts_with('~') && !p.name.contains('('))
                .map(|p| {
                    let automatica = if p.autoload.is_empty() {
                        FALTA
                    } else {
                        &p.autoload
                    };
                    [&p.name, &p.tipo, &p.sw, automatica]
                        .map(str::to_owned)
                        .to_vec()
                })
                .collect();
        let columnas = centradas([
            ("Patrón", 3.5),
            ("Tipo", 4.0),
            ("Multiplicador de peso propio", 5.0),
            ("Carga automática", 4.7),
        ]);
        self.tabla_o(
            "Patrones de carga",
            &columnas,
            &filas,
            9.0,
            "Los datos del modelo no traen patrones de carga.",
        );
    }

    fn sismo_estatico(&mut self, ed: &Edificio) {
        let del_modelo = &ed.e.auto_seis;
        let con_peso = |nombre: &str| {
            let q = en_mapa(del_modelo, nombre)?;
            Some((q, q.w?))
        };
        let filas: Vec<Vec<String>> = ESTATICOS
            .iter()
            .flat_map(|p| ed.papeles.de(*p))
            .filter_map(|nombre| {
                let (q, w) = con_peso(nombre)?;
                Some(vec![
                    nombre.clone(),
                    o_falta(q.c, 3),
                    ed.s.fuerza().fijo(w, 2),
                    ed.s.fuerza().o_falta(q.v, 2),
                ])
            })
            .collect();
        let sin_peso = |p: &Papel| {
            let nombres = ed.papeles.de(*p);
            nombres.is_empty() || nombres.iter().any(|n| con_peso(n).is_none())
        };
        // Un modelo con solo sismo espectral no tiene patrones por coeficiente.
        let esperado = |p: &Papel| !del_modelo.is_empty() || !ed.bloque.casos.de(*p).is_empty();
        let faltan: Vec<Papel> = ESTATICOS
            .into_iter()
            .filter(|p| esperado(p) && sin_peso(p))
            .collect();
        self.avisar_sin_peso(ed, &faltan);
        if filas.is_empty() {
            return;
        }
        let unidad = ed.s.fuerza().unidad;
        let de_peso = [format!("W ({unidad})"), format!("V = C·W ({unidad})")];
        let columnas = centradas([
            ("Patrón sísmico estático", 5.0),
            ("Coeficiente C", 4.0),
            (&de_peso[0], 4.1),
            (&de_peso[1], 4.1),
        ]);
        self.tabla("Sismo estático por coeficiente", &columnas, &filas, 9.0);
    }

    fn avisar_sin_peso(&mut self, ed: &Edificio, faltan: &[Papel]) {
        if faltan.is_empty() {
            return;
        }
        let buscado = |p: &Papel| match ed.papeles.de(*p) {
            [] => format!("«{}»", p.de_costumbre()),
            nombres => format!("«{}»", nombres.join("», «")),
        };
        let nombres: Vec<String> = faltan
            .iter()
            .map(|p| format!("{} ({})", p.nombre(), buscado(p)))
            .collect();
        let patrones: Vec<&String> = ed.e.auto_seis.keys().collect();
        let hay = if patrones.is_empty() {
            "El modelo no trae ninguno".to_owned()
        } else {
            format!("Los del modelo son: {}", lista(&patrones))
        };
        let por_declarar: Vec<Papel> = faltan
            .iter()
            .copied()
            .filter(|p| ed.papeles.de(*p).is_empty())
            .collect();
        let como = if por_declarar.is_empty() {
            String::new()
        } else {
            format!(" {}.", como_declarar(&por_declarar))
        };
        self.observar(ed, format!(
            "no se encontró el peso sísmico del patrón por coeficiente para {}: sale como «—» o sin fila. {hay}.{como}",
            enumerar(&nombres)
        ));
    }

    fn casos_y_combinaciones(&mut self, ed: &Edificio) {
        let casos: Vec<String> =
            ed.e.cases
                .iter()
                .map(|(nombre, tipo)| format!("{nombre} ({tipo})"))
                .collect();
        if casos.is_empty() {
            self.parrafo_de("Los datos del modelo no traen sus casos de carga.", 10.5);
        } else {
            self.parrafo_de(&format!("Casos de carga: {}.", casos.join("; ")), 10.5);
        }
        let (de_portico, otras): (Vec<_>, Vec<_>) =
            ed.e.combos
                .iter()
                .partition(|(nombre, _)| nombre.starts_with(DE_PORTICO));
        let una: Vec<[String; 2]> = de_portico
            .iter()
            .map(|(nombre, c)| [(*nombre).clone(), expresion(c)])
            .collect();
        let (izquierda, derecha) = una.split_at(una.len().div_ceil(2));
        let filas: Vec<Vec<String>> = izquierda
            .iter()
            .enumerate()
            .map(|(i, a)| {
                let b = derecha.get(i).cloned().unwrap_or_default();
                [a.clone(), b].concat()
            })
            .collect();
        let columnas: [Columna; 4] = [
            ("Combinación", 2.3, Izquierda),
            ("Expresión", 6.3, Izquierda),
            ("Combinación", 2.3, Izquierda),
            ("Expresión", 6.3, Izquierda),
        ];
        self.tabla_o(
            &format!("Combinaciones de resistencia ({})", codigo(ed.e)),
            &columnas,
            &filas,
            8.5,
            "El modelo no trae las combinaciones de resistencia que genera ETABS (DCon…).",
        );
        let otras: Vec<&String> = otras.into_iter().map(|(nombre, _)| nombre).collect();
        self.otras_combinaciones(ed, &otras);
    }

    fn otras_combinaciones(&mut self, ed: &Edificio, otras: &[&String]) {
        let del_diseno = combinaciones_de_muros(ed.e);
        let es_de_muro = |n: &&String| n.starts_with(DE_MURO) || del_diseno.contains(n);
        let (de_muros, resto): (Vec<&String>, Vec<&String>) =
            otras.iter().copied().partition(es_de_muro);
        if let (Some(primera), Some(ultima)) = (de_muros.first(), de_muros.last()) {
            self.nota(&format!(
                "El modelo incluye además {} combinaciones {primera}…{ultima} equivalentes para el diseño de muros.",
                de_muros.len()
            ));
        }
        if !resto.is_empty() {
            self.nota(&format!(
                "El modelo incluye además {} combinación(es) definidas aparte, que la tabla no muestra: {}.",
                resto.len(),
                lista(&resto)
            ));
        }
    }
}

fn combinaciones_de_muros(e: &Etabs) -> &[String] {
    match e.muros.as_ref().map(|m| &m.diseno) {
        Some(DisenoMuros::Disenado(d)) => &d.combinaciones,
        _ => &[],
    }
}

/// Los términos con su factor y su signo: «1.2 Dead + 1.6 Live».
fn expresion(c: &Combinacion) -> String {
    let terminos: Vec<String> = c
        .terms
        .iter()
        .map(|(caso, factor)| {
            let signo = if *factor >= 0.0 { "+" } else { "−" };
            format!("{signo} {} {caso}", compacto(factor.abs()))
        })
        .collect();
    let junta = terminos.join(" ");
    junta.trim_start_matches(['+', ' ']).to_owned()
}
