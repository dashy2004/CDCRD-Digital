//! Diseño de muros por pilas.

use indexmap::IndexMap;

use super::super::numeros::{fijo, lista, o_falta, FALTA};
use super::super::Generador;
use super::{centradas, Edificio};
use crate::etabs::{DisenoMuros, Muros, MurosDisenados, Pila};

/// Relación D/C admitida si las preferencias no dan otra.
const LIMITE: f64 = 1.0;

impl MurosDisenados {
    fn limite(&self) -> f64 {
        let declarado = self.preferencias.get("DCLimit");
        let numero = declarado.and_then(|x| x.trim().parse::<f64>().ok());
        numero.filter(|x| *x != 0.0).unwrap_or(LIMITE)
    }
}

impl Pila {
    fn excede(&self, limite: f64) -> bool {
        self.dc.is_some_and(|dc| dc > limite)
    }

    fn con_poca_cuantia(&self) -> bool {
        self.rho_insuficiente > 0 || self.en_la_de_mayor_requerida()
    }

    /// Si queda corta la estación de mayor cuantía requerida, que es la que muestra la tabla.
    fn en_la_de_mayor_requerida(&self) -> bool {
        let par = self.rho_req.zip(self.rho_act);
        par.is_some_and(|(requerida, colocada)| requerida > colocada)
    }

    /// Texto de flexocompresión y su nivel crítico, según cómo diseñe ETABS la pila.
    fn verificacion(&self) -> (String, &str) {
        let relacion = self.dc.map(|dc| format!("D/C = {}", fijo(dc, 3)));
        let cuantia = self.rho_req.map(|rho| {
            format!(
                "ρ req. {} % (col. {} %)",
                fijo(rho, 2),
                o_falta(self.rho_act, 2)
            )
        });
        let nivel = match (&relacion, &cuantia) {
            (Some(_), _) if !self.dc_nivel.is_empty() => self.dc_nivel.as_str(),
            (_, Some(_)) => self.rho_nivel.as_str(),
            _ => "",
        };
        let partes: Vec<String> = [relacion, cuantia].into_iter().flatten().collect();
        let texto = if partes.is_empty() {
            FALTA.to_owned()
        } else {
            partes.join("; ")
        };
        (texto, nivel)
    }
}

impl Generador<'_> {
    /// Nada si el modelo no tiene pilas.
    pub(super) fn muros(&mut self, ed: &Edificio) {
        let Some(m) = &ed.e.muros else {
            return;
        };
        self.subseccion("Muros");
        match &m.diseno {
            DisenoMuros::SinDiseno { motivo } => {
                self.parrafo_de(
                    &format!("No se incluye el diseño de muros: {motivo}."),
                    10.0,
                );
                self.observar(ed, format!("falta el diseño de muros de ETABS ({motivo})."));
            }
            DisenoMuros::Disenado(d) => {
                self.criterios_de_muros(d);
                self.tabla_de_pilas(ed, d);
                if !d.sin_diseno.is_empty() {
                    self.nota(&format!(
                        "Pilas asignadas sin resultado de diseño: {}.",
                        lista(&d.sin_diseno)
                    ));
                }
                if m.sin_pila > 0 {
                    self.nota(&format!(
                        "{} área(s) con sección de muro no tienen pila asignada; ETABS no las diseña.",
                        m.sin_pila
                    ));
                }
                self.observaciones_de_muros(ed, m, d);
            }
        }
    }

    fn criterios_de_muros(&mut self, d: &MurosDisenados) {
        let p = |clave: &str| d.preferencias.get(clave).map_or(FALTA, String::as_str);
        let refuerzo = match d.preferencias.get("RebarMat") {
            Some(r) if !r.is_empty() => format!(" y refuerzo {r}"),
            _ => String::new(),
        };
        let codigo = match d.codigo.as_str() {
            "" => "el código del modelo",
            c => c,
        };
        let combinaciones = match (d.combinaciones.first(), d.combinaciones.last()) {
            (Some(a), Some(b)) => format!("{a}…{b} ({})", d.combinaciones.len()),
            _ => FALTA.to_owned(),
        };
        self.parrafo_de(
            &format!(
                "ETABS diseña los muros por pilas con {codigo}{refuerzo}. Sistema: {}; categoría de diseño sísmico {}; \
                 R = {}, Ω₀ = {}, Cd = {}; φ de cortante sísmico = {}. Combinaciones de diseño: {combinaciones}.",
                p("Ductility"),
                p("SDC"),
                p("R"),
                p("Omega0"),
                p("Cd"),
                p("PhiShrSeis"),
            ),
            10.0,
        );
    }

    fn tabla_de_pilas(&mut self, ed: &Edificio, d: &MurosDisenados) {
        let limite = d.limite();
        let filas: Vec<Vec<String>> = d
            .pilas
            .iter()
            .map(|(nombre, p)| fila_de_pila(ed, nombre, p))
            .collect();
        let sombreadas: Vec<usize> = d
            .pilas
            .values()
            .enumerate()
            .filter(|(_, p)| p.excede(limite) || p.cortante > 0 || p.con_poca_cuantia())
            .map(|(i, _)| i)
            .collect();
        let columnas = centradas([
            ("Pila", 1.7),
            ("Sección o tipo", 2.4),
            ("Niveles", 1.4),
            ("Tramos", 1.3),
            ("t (m)", 1.1),
            ("Flexocompresión", 3.0),
            ("Nivel crítico", 1.9),
            ("Av/s máx. (cm²/m)", 2.1),
            ("Cortante > máx.", 2.3),
        ]);
        self.tabla_sombreada(
            "Diseño de muros por pila",
            &columnas,
            &filas,
            8.5,
            &sombreadas,
        );
        self.nota(&format!(
            "Flexocompresión: con sección de Section Designer, relación demanda/capacidad (D/C) con el armado definido, \
             límite {}; con refuerzo uniforme, cuantía vertical requerida frente a la colocada (ρ). Máximo entre \
             niveles, estaciones y tramos de la pila. Av/s: acero horizontal requerido por cortante. «Cortante > máx.»: \
             estaciones en que ETABS reporta que el cortante excede el máximo permitido por la sección. Las filas \
             sombreadas superan el límite, no alcanzan la cuantía requerida o tienen esas estaciones.",
            fijo(limite, 2)
        ));
    }

    fn observaciones_de_muros(&mut self, ed: &Edificio, m: &Muros, d: &MurosDisenados) {
        let con = |criterio: &dyn Fn(&Pila) -> bool| -> Vec<(&String, &Pila)> {
            d.pilas.iter().filter(|(_, p)| criterio(p)).collect()
        };
        let nombres = |pilas: &[(&String, &Pila)]| {
            let nombres: Vec<&String> = pilas.iter().map(|(n, _)| *n).collect();
            lista(&nombres)
        };
        let estaciones: usize = d.pilas.values().map(|p| p.estaciones).sum();
        let limite = d.limite();

        let cortante = con(&|p| p.cortante > 0);
        if !cortante.is_empty() {
            let n: usize = cortante.iter().map(|(_, p)| p.cortante).sum();
            self.observar(ed, format!(
                "en {n} de {estaciones} estaciones de muro ETABS reporta que el cortante excede el máximo permitido \
                 (pilas {}).",
                nombres(&cortante)
            ));
        }
        let altas = con(&|p| p.excede(limite));
        if !altas.is_empty() {
            let detalle = altas
                .iter()
                .map(|(n, p)| format!("{n} ({})", o_falta(p.dc, 3)));
            self.observar(
                ed,
                format!(
                    "pilas con relación D/C por encima del límite de {}: {}.",
                    fijo(limite, 2),
                    detalle.collect::<Vec<_>>().join(", ")
                ),
            );
        }
        let cortas = con(&Pila::con_poca_cuantia);
        if !cortas.is_empty() {
            let detalle = cortas.iter().map(|(n, p)| {
                let (requerida, colocada) = (o_falta(p.rho_req, 2), o_falta(p.rho_act, 2));
                if p.en_la_de_mayor_requerida() {
                    format!("{n} ({requerida} % frente a {colocada} %)")
                } else {
                    format!(
                        "{n} ({} estación(es) con la colocada por debajo; en la de mayor requerida, {requerida} % \
                         frente a {colocada} %)",
                        p.rho_insuficiente
                    )
                }
            });
            self.observar(
                ed,
                format!(
                    "pilas con cuantía vertical requerida mayor que la colocada: {}.",
                    detalle.collect::<Vec<_>>().join(", ")
                ),
            );
        }
        let sin_acero = con(&|p| p.sin_av > 0);
        if !sin_acero.is_empty() {
            let n: usize = sin_acero.iter().map(|(_, p)| p.sin_av).sum();
            self.observar(ed, format!(
                "en {n} de {estaciones} estaciones de muro ETABS no da el acero requerido por cortante (pilas {}).",
                nombres(&sin_acero)
            ));
        }
        self.mensajes_de_muros(ed, m, d);
    }

    fn mensajes_de_muros(&mut self, ed: &Edificio, m: &Muros, d: &MurosDisenados) {
        let mut otros: IndexMap<&str, usize> = IndexMap::new();
        for (mensaje, veces) in d.pilas.values().flat_map(|p| &p.mensajes) {
            *otros.entry(mensaje).or_default() += veces;
        }
        otros.sort_by(|_, a, _, b| b.cmp(a));
        for (mensaje, veces) in otros {
            self.observar(
                ed,
                format!("{veces} estación(es) de muro con el mensaje «{mensaje}»."),
            );
        }
        if !d.sin_diseno.is_empty() {
            self.observar(
                ed,
                format!(
                    "pilas sin resultado de diseño de muros: {}.",
                    lista(&d.sin_diseno)
                ),
            );
        }
        if m.sin_pila > 0 {
            self.observar(
                ed,
                format!(
                    "{} área(s) de muro sin pila asignada no se diseñan en ETABS.",
                    m.sin_pila
                ),
            );
        }
        for aviso in &d.avisos {
            self.observar(
                ed,
                format!("aviso de ETABS durante el diseño de muros: «{aviso}»."),
            );
        }
    }
}

fn fila_de_pila(ed: &Edificio, nombre: &str, p: &Pila) -> Vec<String> {
    let (verificacion, nivel) = p.verificacion();
    let seccion = [&p.secciones, &p.tipos]
        .into_iter()
        .find(|x| !x.is_empty())
        .map_or_else(|| FALTA.to_owned(), |x| x.join(", "));
    let acero = (p.sin_av == 0 || p.sin_av < p.estaciones).then_some(p.av);
    vec![
        nombre.to_owned(),
        seccion,
        p.niveles.to_string(),
        p.tramos.max(1).to_string(),
        fijo(p.t * ed.u.largo, 2),
        verificacion,
        if nivel.is_empty() { FALTA } else { nivel }.to_owned(),
        o_falta(acero.map(|a| a * ed.u.acero_por_metro), 2),
        if p.cortante > 0 {
            format!("{} de {}", p.cortante, p.estaciones)
        } else {
            FALTA.to_owned()
        },
    ]
}
