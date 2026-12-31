//! Diseño de columnas, vigas y nudos.

use super::super::numeros::{fijo, lista, o_falta, orden_de_nivel, FALTA};
use super::super::Generador;
use super::estado::{no_utilizable, COLUMNAS, NUDOS, VIGAS};
use super::{centradas, Edificio};
use crate::etabs::{Columnas, Mapa, Nudos, Vigas, NUDO_EXCEDE};

const LIMITE: f64 = 1.0;
/// Cómo se llama en la memoria cada elemento de los mensajes de diseño.
const ELEMENTOS: [(&str, &str); 3] = [("viga", "viga"), ("col", "columna"), ("nudo", "nudo")];

/// Un grupo de elementos de un nivel con la misma sección.
struct Grupo<'a, T> {
    nivel: &'a str,
    seccion: &'a str,
    datos: &'a T,
}

/// Los grupos de arriba abajo y, en cada nivel, por sección.
fn ordenados<T>(grupos: &Mapa<T>) -> Vec<Grupo<'_, T>> {
    let mut lista: Vec<Grupo<T>> = grupos
        .iter()
        .map(|(clave, datos)| {
            let (nivel, seccion) = clave.split_once('|').unwrap_or((clave, ""));
            Grupo {
                nivel,
                seccion,
                datos,
            }
        })
        .collect();
    lista.sort_by_key(|g| (orden_de_nivel(g.nivel), g.seccion));
    lista
}

/// Si ETABS dio ese valor en algún elemento del grupo.
fn con_valor(sin_valor: &Mapa<usize>, clave: &str, elementos: usize) -> bool {
    sin_valor.get(clave).is_none_or(|n| *n < elementos)
}

impl Columnas {
    /// Relación P-M-M máxima del grupo, si ETABS la da. Una relación en cero es que no la hay:
    /// los datos que no llevan la cuenta de ausentes ponen cero donde ETABS no da nada.
    pub(super) fn relacion(&self) -> Option<f64> {
        let dada = con_valor(&self.sin_valor, "PMMRatio", self.n).then_some(self.pmm);
        dada.filter(|r| *r > 0.0)
    }

    fn acero(&self) -> Option<f64> {
        con_valor(&self.sin_valor, "As", self.n).then_some(self.area_acero)
    }
}

impl Generador<'_> {
    pub(super) fn diseno_de_elementos(&mut self, ed: &Edificio) {
        self.subseccion("Columnas");
        self.columnas(ed);
        self.subseccion("Vigas");
        self.vigas(ed);
        self.subseccion("Nudos viga-columna");
        self.nudos(ed);
        self.muros(ed);
        self.errores_de_diseno(ed);
        self.mensajes_de_diseno(ed);
    }

    fn columnas(&mut self, ed: &Edificio) {
        if let Some(causa) = no_utilizable(ed.e, COLUMNAS) {
            self.sin_tabla_de_diseno(ed, "columnas", &causa);
            return;
        }
        let grupos = ordenados(&ed.e.col);
        let excede = |g: &Grupo<Columnas>| g.datos.relacion().is_some_and(|r| r > LIMITE);
        let sombreadas: Vec<usize> = (0..grupos.len()).filter(|i| excede(&grupos[*i])).collect();
        let filas: Vec<Vec<String>> = grupos.iter().map(|g| fila_de_columnas(ed, g)).collect();
        let columnas = centradas([
            ("Nivel", 2.4),
            ("Sección", 2.8),
            ("Cant.", 1.6),
            ("Relación P-M-M máx.", 3.3),
            ("Combinación", 2.8),
            ("As (cm²)", 2.2),
            ("ρ (%)", 2.1),
        ]);
        if filas.is_empty() {
            self.parrafo_de("Los datos del modelo no traen diseño de columnas.", 10.0);
            return;
        }
        self.tabla_sombreada(
            "Verificación de columnas por nivel y sección",
            &columnas,
            &filas,
            9.0,
            &sombreadas,
        );
        let sin_relacion = grupos.iter().all(|g| g.datos.relacion().is_none());
        if sin_relacion && self.columnas_en_modo_diseno(ed) {
            return;
        }
        self.nota(
            "Columnas en modo de verificación (armado definido en la sección). Relación P-M-M = demanda / capacidad; \
             debe ser ≤ 1.00.",
        );
        let sin_relacion = grupos.iter().filter_map(|g| {
            let c = g.datos;
            sin_dato(
                g.nivel,
                g.seccion,
                c.sin_valor.get("PMMRatio").copied(),
                c.n,
            )
        });
        self.avisar_sin_dato(ed, "columnas", "relación P-M-M", sin_relacion.collect());
        let excedidas: Vec<String> = sombreadas
            .iter()
            .map(|i| &grupos[*i])
            .map(|g| {
                format!(
                    "{} {} ({})",
                    g.nivel,
                    g.seccion,
                    o_falta(g.datos.relacion(), 3)
                )
            })
            .collect();
        if !excedidas.is_empty() {
            self.observar(
                ed,
                format!(
                    "columnas con relación P-M-M por encima de 1.00, por nivel y sección: {}.",
                    lista(&excedidas)
                ),
            );
        }
    }

    fn vigas(&mut self, ed: &Edificio) {
        if let Some(causa) = no_utilizable(ed.e, VIGAS) {
            self.sin_tabla_de_diseno(ed, "vigas", &causa);
            return;
        }
        let grupos = ordenados(&ed.e.beam);
        let filas: Vec<Vec<String>> = grupos.iter().map(|g| fila_de_vigas(ed, g)).collect();
        let columnas = centradas([
            ("Nivel", 2.8),
            ("Sección", 3.2),
            ("Cant.", 2.0),
            ("As sup. máx. (cm²)", 3.1),
            ("As inf. máx. (cm²)", 3.1),
            ("Av/s máx. (cm²/m)", 3.0),
        ]);
        if filas.is_empty() {
            self.parrafo_de("Los datos del modelo no traen diseño de vigas.", 10.0);
            return;
        }
        self.tabla(
            "Acero requerido en vigas por nivel y sección",
            &columnas,
            &filas,
            9.0,
        );
        self.nota(
            "Envolvente del acero requerido por flexión y cortante en todas las estaciones de las vigas de cada nivel y \
             sección.",
        );
        let sin_acero = grupos.iter().filter_map(|g| {
            let v = g.datos;
            sin_dato(g.nivel, g.seccion, v.sin_valor.values().copied().max(), v.n)
        });
        self.avisar_sin_dato(ed, "vigas", "algún acero requerido", sin_acero.collect());
    }

    /// Los grupos con elementos a los que ETABS no da un dato: el valor de la tabla es solo de
    /// los que lo traen.
    fn avisar_sin_dato(&mut self, ed: &Edificio, que: &str, dato: &str, grupos: Vec<String>) {
        if grupos.is_empty() {
            return;
        }
        self.observar(
            ed,
            format!(
                "{que} sin {dato} en ETABS, por nivel y sección: {}. El valor de la tabla solo considera las que lo \
                 traen.",
                grupos.join(", ")
            ),
        );
    }

    fn nudos(&mut self, ed: &Edificio) {
        let mut niveles: Vec<(&String, &Nudos)> = ed.e.joint.iter().collect();
        niveles.sort_by_key(|(nivel, _)| orden_de_nivel(nivel));
        if niveles.is_empty() {
            self.parrafo_de("Los datos del modelo no traen verificación de nudos.", 10.0);
            return;
        }
        if let Some(causa) = no_utilizable(ed.e, NUDOS) {
            self.sin_tabla_de_diseno(ed, "nudos", &causa);
            return;
        }
        let sombreadas: Vec<usize> = (0..niveles.len())
            .filter(|i| niveles[*i].1.bc_gt1 + niveles[*i].1.js_gt1 > 0)
            .collect();
        let filas: Vec<Vec<String>> = niveles
            .iter()
            .map(|(nivel, j)| {
                vec![
                    (*nivel).clone(),
                    j.n.to_string(),
                    relacion_de_nudo(j.bc),
                    j.bc_gt1.to_string(),
                    relacion_de_nudo(j.js),
                    j.js_gt1.to_string(),
                ]
            })
            .collect();
        let columnas = centradas([
            ("Nivel", 2.6),
            ("Nudos", 1.8),
            ("Capacidad viga/columna máx.", 4.1),
            ("Nudos > 1.00", 2.3),
            ("Cortante en nudo máx.", 4.1),
            ("Nudos > 1.00", 2.3),
        ]);
        self.tabla_sombreada(
            "Verificación de nudos por nivel",
            &columnas,
            &filas,
            9.0,
            &sombreadas,
        );
        self.nota(
            "Relaciones reportadas por ETABS: capacidad viga/columna (criterio 6/5 de columna fuerte–viga débil) y \
             cortante en el nudo. Las filas sombreadas tienen nudos por encima de 1.00.",
        );
        self.nudos_excedidos(ed);
    }

    fn nudos_excedidos(&mut self, ed: &Edificio) {
        let nudos = || ed.e.joint.values();
        let por_capacidad: usize = nudos().map(|j| j.bc_gt1).sum();
        let por_cortante: usize = nudos().map(|j| j.js_gt1).sum();
        if por_capacidad + por_cortante == 0 {
            return;
        }
        let maximo = |r: fn(&Nudos) -> f64| relacion_de_nudo(nudos().map(r).fold(0.0, f64::max));
        self.observar(ed, format!(
            "ETABS reporta {por_capacidad} nudo(s) con relación de capacidad viga/columna > 1.00 y {por_cortante} con \
             cortante en el nudo > 1.00 (máximos {} y {}).",
            maximo(|j| j.bc),
            maximo(|j| j.js)
        ));
    }

    fn mensajes_de_diseno(&mut self, ed: &Edificio) {
        let mut mensajes: Vec<(&String, &usize)> = ed.e.msgs.iter().collect();
        mensajes.sort_by_key(|(_, veces)| std::cmp::Reverse(**veces));
        for (clave, veces) in mensajes {
            let Some((elemento, mensaje)) = clave.split_once(": ") else {
                continue;
            };
            let Some((_, nombre)) = ELEMENTOS.iter().find(|(e, _)| *e == elemento) else {
                continue;
            };
            let mensaje = mensaje.replace(" No Message", "");
            if elemento == "nudo" && mensaje.contains(NUDO_EXCEDE) {
                continue; // ya salen contados, nudo por nudo
            }
            self.observar(
                ed,
                format!("{veces} estación(es) de {nombre} con el mensaje «{mensaje}»."),
            );
        }
    }
}

fn fila_de_columnas(ed: &Edificio, g: &Grupo<Columnas>) -> Vec<String> {
    let c = g.datos;
    let seccion = ed.e.frame.get(g.seccion).map(|s| s.area);
    let cuantia = c
        .acero()
        .zip(seccion.filter(|a| *a > 0.0))
        .map(|(acero, area)| acero / area * 100.0);
    vec![
        g.nivel.to_owned(),
        g.seccion.to_owned(),
        c.n.to_string(),
        o_falta(c.relacion(), 3),
        match c.relacion() {
            Some(_) => c.combo.clone(),
            None => FALTA.to_owned(),
        },
        o_falta(c.acero().map(|a| a * ed.u.area_cm2), 1),
        o_falta(cuantia, 2),
    ]
}

fn fila_de_vigas(ed: &Edificio, g: &Grupo<Vigas>) -> Vec<String> {
    let v = g.datos;
    let valor = |clave: &str, x: f64, factor: f64| {
        let dado = con_valor(&v.sin_valor, clave, v.n).then_some(x * factor);
        o_falta(dado, 2)
    };
    vec![
        g.nivel.to_owned(),
        g.seccion.to_owned(),
        v.n.to_string(),
        valor("AsTop", v.superior, ed.u.area_cm2),
        valor("AsBot", v.inferior, ed.u.area_cm2),
        valor("VRebar", v.cortante, ed.u.acero_por_metro),
    ]
}

/// «N2 C1 (1 de 3)» si a alguno de los elementos del grupo le falta el dato.
fn sin_dato(nivel: &str, seccion: &str, sin_valor: Option<usize>, n: usize) -> Option<String> {
    let faltan = sin_valor.filter(|f| *f > 0)?;
    Some(format!("{nivel} {seccion} ({faltan} de {n})"))
}

/// ETABS deja en blanco lo que no calcula, y al leerlo queda en cero.
fn relacion_de_nudo(r: f64) -> String {
    if r == 0.0 {
        FALTA.to_owned()
    } else {
        fijo(r, 3)
    }
}
