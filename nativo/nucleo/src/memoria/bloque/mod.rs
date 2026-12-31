//! Capítulo de un edificio: sismo, modelo, análisis y diseño de ETABS.

mod analisis;
mod art38;
mod cuasi;
mod diseno;
mod espectro;
mod modelo;
mod muros;
mod resumen;
mod secciones;

use std::fmt::Display;

use super::numeros::{Hoja, Unidades};
use super::piezas::Columna;
use super::{o_guion, Generador};
use crate::bloques::Bloque;
use crate::docx::Alineacion::Centro;
use crate::etabs::{Etabs, Reaccion};
use crate::Resultado;

pub(super) use resumen::origen;

/// Ancho y alto máximo de la vista del modelo, en cm.
const VISTA: (f64, f64) = (11.0, 8.2);
/// Anchos de las fichas de las hojas de cálculo, en cm.
const FICHA: (f64, f64) = (7.0, 10.2);
const BASE: &str = "Base";

/// El bloque de un capítulo y los factores de sus unidades.
#[derive(Clone, Copy)]
struct Edificio<'a> {
    bloque: &'a Bloque,
    e: &'a Etabs,
    u: Unidades,
    con_masa: usize,
}

impl<'a> Edificio<'a> {
    fn nuevo(bloque: &'a Bloque) -> Resultado<Self> {
        let e = &bloque.etabs;
        Ok(Self {
            bloque,
            e,
            u: Unidades::de(&e.unidad_long)?,
            con_masa: niveles_con_masa(e),
        })
    }
}

fn niveles_con_masa(e: &Etabs) -> usize {
    let con_masa = |(nivel, x, _): &&(String, f64, f64)| nivel != BASE && *x > 0.0;
    e.mass_story.iter().filter(con_masa).count()
}

/// Columnas centradas, que son casi todas las de este capítulo.
fn centradas<const N: usize>(columnas: [(&str, f64); N]) -> [Columna<'_>; N] {
    columnas.map(|(titulo, ancho)| (titulo, ancho, Centro))
}

impl Generador<'_> {
    pub(super) fn capitulo_de_bloque(&mut self, n: u32, bloque: &Bloque) -> Resultado<()> {
        let ed = Edificio::nuevo(bloque)?;
        self.abrir_capitulo(&n.to_string(), &format!("{n}  {}", bloque.nombre));
        self.vista_del_modelo(&ed);
        self.ficha_del_modelo(&ed);
        self.seccion(&format!("{n}.1"), "Parámetros sísmicos (R-001)");
        self.espectro(&ed);
        self.seccion(
            &format!("{n}.2"),
            "Reducción de la constante de torsión en vigas",
        );
        self.torsion_en_vigas(&ed);
        self.seccion(&format!("{n}.3"), "Irregularidad torsional (Art. 38)");
        self.irregularidad_torsional(&ed);
        self.seccion(
            &format!("{n}.4"),
            "Cortante basal cuasiestático y factor de escala",
        );
        self.cuasiestatico(&ed);
        self.seccion(&format!("{n}.5"), "Modelo de análisis (ETABS)");
        self.modelo_de_analisis(&ed);
        self.seccion(&format!("{n}.6"), "Resultados del análisis");
        self.resultados_del_analisis(&ed);
        self.seccion(
            &format!("{n}.7"),
            &format!("Diseño de elementos ({})", codigo(ed.e)),
        );
        self.diseno_de_elementos(&ed);
        Ok(())
    }

    fn vista_del_modelo(&mut self, ed: &Edificio) {
        let nombre = &ed.bloque.nombre;
        let ruta = self.cfg.vistas_bloque.get(nombre).cloned();
        if let Some(vista) = ruta.and_then(|r| self.imagen(&r)) {
            let titulo = format!("Vista isométrica del modelo de análisis — {nombre}");
            self.imagen_centrada(vista, VISTA.0, VISTA.1, &titulo);
            self.rotulo_figura(&titulo);
        }
    }

    fn ficha_del_modelo(&mut self, ed: &Edificio) {
        let e = ed.e;
        self.ficha_de(
            &[
                (
                    "Modelo de ETABS",
                    format!("{} ({})", o_guion(&e.modelo), programa(e)),
                ),
                (
                    "Niveles definidos / con masa",
                    format!("{} / {}", e.stories.len(), ed.con_masa),
                ),
                (
                    "Elementos diseñados",
                    format!(
                        "{} columnas · {} vigas · {} nudos",
                        e.n_col, e.n_beam, e.n_joint
                    ),
                ),
            ],
            (6.0, 11.2),
            9.5,
        );
    }

    /// Deja una observación en el apartado del bloque.
    fn observar(&mut self, ed: &Edificio, texto: impl Display) {
        let nombre = &ed.bloque.nombre;
        self.observaciones.push(format!("{nombre}: {texto}"));
    }

    /// Lo que se sabe del bloque sin mirar sus tablas.
    pub(super) fn observaciones_de_bloque(&mut self, b: &Bloque) {
        let (nombre, e) = (&b.nombre, &b.etabs);
        if e.tiene_viento == Some(false) {
            self.observaciones.push(format!(
                "{nombre}: el modelo de ETABS no define ningún patrón de carga de viento."
            ));
        }
        let sin_valor: usize = e.joint.values().map(|j| j.bc_sin_valor).sum();
        if sin_valor > 0 {
            self.observaciones.push(format!(
                "{nombre}: en {sin_valor} nudo(s) ETABS indica que la relación de capacidad viga/columna excede el \
                 límite sin reportar su valor; el máximo de la tabla solo considera los nudos con valor."
            ));
        }
        if e.origen_diseno == "recalculado" && !e.version.is_empty() {
            self.observaciones.push(format!(
                "{nombre}: análisis y diseño recalculados con {} sobre una copia del modelo; pueden diferir de los de \
                 la versión con que se guardó.",
                e.version
            ));
        }
    }
}

fn programa(e: &Etabs) -> &str {
    match e.version.as_str() {
        "" => "ETABS",
        v => v,
    }
}

/// El código con que ETABS diseñó, que no siempre es el de costumbre.
fn codigo(e: &Etabs) -> &str {
    match e.codigo_concreto.as_str() {
        "" => "ACI 318-19",
        c => c,
    }
}

fn geometria(h: &Hoja) -> String {
    format!(
        "{} piso(s) · altura total {} m · planta {} × {} m",
        h.fijo("pisos", 0),
        h.fijo("htotal", 2),
        h.fijo("dx", 2),
        h.fijo("dy", 2)
    )
}

/// Mayor valor absoluto de una componente entre los pasos de un caso.
pub(super) fn maximo(pasos: &[Reaccion], componente: impl Fn(&Reaccion) -> f64) -> Option<f64> {
    pasos.iter().map(|r| componente(r).abs()).reduce(f64::max)
}
