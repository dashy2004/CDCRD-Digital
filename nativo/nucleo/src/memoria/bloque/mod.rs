//! Capítulo de un edificio: sismo, modelo, análisis y diseño de ETABS.

mod analisis;
mod art38;
mod contraste;
mod cuasi;
mod diseno;
mod espectro;
mod estado;
mod modelo;
mod muros;
mod reacciones;
mod resumen;
mod secciones;

use std::fmt::Display;

use super::numeros::{Hoja, Sistema, Unidades};
use super::piezas::Columna;
use super::{o_guion, Generador};
use crate::bloques::{en_mapa, Bloque, Papel, Papeles};
use crate::docx::Alineacion::Centro;
use crate::etabs::{Etabs, Reaccion};
use crate::Resultado;

pub(super) use resumen::origen;
use secciones::hay_torsion;

/// Ancho y alto máximo de la vista del modelo, en cm.
const VISTA: (f64, f64) = (11.0, 8.2);
/// Anchos de las fichas de las hojas de cálculo, en cm.
const FICHA: (f64, f64) = (7.0, 10.2);
const BASE: &str = "Base";

/// El bloque de un capítulo y los factores de sus unidades.
struct Edificio<'a> {
    bloque: &'a Bloque,
    e: &'a Etabs,
    papeles: &'a Papeles,
    u: Unidades,
    /// En qué unidades se imprime.
    s: Sistema,
    con_masa: usize,
}

impl<'a> Edificio<'a> {
    fn nuevo(bloque: &'a Bloque, papeles: &'a Papeles, s: Sistema) -> Resultado<Self> {
        let e = &bloque.etabs;
        Ok(Self {
            bloque,
            e,
            papeles,
            u: Unidades::de(&e.unidad_long)?,
            s,
            con_masa: niveles_con_masa(e),
        })
    }
}

fn niveles_con_masa(e: &Etabs) -> usize {
    let con_masa = |(nivel, x, _): &&(String, f64, f64)| nivel != BASE && *x > 0.0;
    e.mass_story.iter().filter(con_masa).count()
}

/// Lo que escribe una sección del capítulo.
type Escribir<'g> = fn(&mut Generador<'g>, &Edificio);

/// Columnas centradas, que son casi todas las de este capítulo.
fn centradas<const N: usize>(columnas: [(&str, f64); N]) -> [Columna<'_>; N] {
    columnas.map(|(titulo, ancho)| (titulo, ancho, Centro))
}

impl<'g> Generador<'g> {
    pub(super) fn capitulo_de_bloque(
        &mut self,
        n: u32,
        bloque: &Bloque,
        papeles: &Papeles,
    ) -> Resultado<()> {
        let sistema = Sistema::de(&self.cfg.unidades)?;
        let ed = Edificio::nuevo(bloque, papeles, sistema)?;
        self.abrir_capitulo(&n.to_string(), &format!("{n}  {}", bloque.nombre));
        self.vista_del_modelo(&ed);
        self.ficha_del_modelo(&ed);
        let diseno = format!("Diseño de elementos ({})", codigo(ed.e));
        // Las hojas de cálculo son opcionales: sin ellas no se abre su sección.
        let secciones: [(bool, &str, Escribir<'g>); 7] = [
            (
                !bloque.espectro.is_empty() || !bloque.tabla_espectro.is_empty(),
                "Parámetros sísmicos (R-001)",
                Self::espectro,
            ),
            (
                hay_torsion(&ed),
                "Reducción de la constante de torsión en vigas",
                Self::torsion_en_vigas,
            ),
            (
                !bloque.art38.is_empty(),
                "Irregularidad torsional (Art. 38)",
                Self::irregularidad_torsional,
            ),
            (
                !bloque.cuasi.is_empty(),
                "Cortante basal cuasiestático y factor de escala",
                Self::cuasiestatico,
            ),
            (true, "Modelo de análisis (ETABS)", Self::modelo_de_analisis),
            (
                true,
                "Resultados del análisis",
                Self::resultados_del_analisis,
            ),
            (true, &diseno, Self::diseno_de_elementos),
        ];
        let presentes = secciones.into_iter().filter(|(hay, ..)| *hay);
        for (k, (_, titulo, escribir)) in (1..).zip(presentes) {
            self.seccion(&format!("{n}.{k}"), titulo);
            escribir(self, &ed);
        }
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
        // Con el papel de viento declarado, los casos están aunque sus patrones sean de otro tipo.
        if e.tiene_viento == Some(false) && b.casos.viento.is_empty() {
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
        let sin_comprobar = no_comprobado(b);
        if !sin_comprobar.is_empty() {
            self.observaciones.push(format!(
                "{nombre}: no comprobado en este documento: {}.",
                enumerar(&sin_comprobar)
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

/// Lo que el documento deja sin comprobar porque el bloque no trae la hoja que lo hace. Se dice
/// sin citar la norma: sin la hoja, el documento no la nombra.
fn no_comprobado(b: &Bloque) -> Vec<String> {
    let sin_minimo = cuasi::direcciones_sin_escalado(&b.cuasi);
    let minimo = format!(
        "el mínimo del cortante dinámico frente al cortante por coeficiente en {} (falta su fila en la hoja de \
         cortante basal)",
        sin_minimo.join(" y en ")
    );
    let pendientes = [
        (
            b.torsion.is_empty(),
            "la reducción de la constante de torsión de las vigas (falta la hoja de torsión)"
                .to_owned(),
        ),
        (
            b.art38.is_empty(),
            "la irregularidad torsional (faltan las hojas de desplazamiento máximo y promedio)"
                .to_owned(),
        ),
        (!sin_minimo.is_empty(), minimo),
    ];
    let faltan = pendientes.into_iter().filter(|(falta, _)| *falta);
    faltan.map(|(_, que)| que).collect()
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
fn maximo(pasos: &[Reaccion], componente: impl Fn(&Reaccion) -> f64) -> Option<f64> {
    pasos.iter().map(|r| componente(r).abs()).reduce(f64::max)
}

/// Mayor reacción en la base entre los casos de un papel, tal como se leyó.
fn leida_en_la_base(
    e: &Etabs,
    papeles: &Papeles,
    papel: Papel,
    componente: fn(&Reaccion) -> f64,
) -> Option<f64> {
    let casos = papeles.de(papel).iter();
    casos
        .filter_map(|c| maximo(en_mapa(&e.base, c)?, componente))
        .reduce(f64::max)
}

/// Mayor reacción en la base entre los casos de un papel, cada uno con su factor declarado.
fn en_la_base(
    e: &Etabs,
    papeles: &Papeles,
    papel: Papel,
    componente: fn(&Reaccion) -> f64,
) -> Option<f64> {
    let casos = papeles.de(papel).iter();
    casos
        .filter_map(|c| Some(maximo(en_mapa(&e.base, c)?, componente)? * papeles.factor(c)))
        .reduce(f64::max)
}

/// Mayor deriva de un nivel, o de todos, entre los casos de un papel, cada uno con su factor
/// declarado.
fn deriva(
    e: &Etabs,
    papeles: &Papeles,
    papel: Papel,
    eje: &str,
    nivel: Option<&str>,
) -> Option<f64> {
    let casos = papeles.de(papel);
    // El factor del caso de una clave, si es de este papel, eje y nivel.
    let factor_de = |clave: &str| {
        let mut partes = clave.rsplitn(3, '|');
        let (direccion, caso, piso) = (partes.next()?, partes.next()?, partes.next());
        let propia = direccion == eje
            && casos.iter().any(|x| x == caso)
            && (nivel.is_none() || piso == nivel);
        propia.then(|| papeles.factor(caso))
    };
    let valores = e.drift.iter().filter_map(|(k, d)| Some(*d * factor_de(k)?));
    valores.reduce(f64::max)
}

/// El peso sísmico que ETABS usa en el sismo estático. Es del edificio: si difiere entre
/// patrones, vale el mayor.
fn peso_sismico(e: &Etabs, papeles: &Papeles) -> Option<f64> {
    let patrones = papeles.de(Papel::EstaticoX).iter();
    patrones
        .filter_map(|n| en_mapa(&e.auto_seis, n)?.w)
        .reduce(f64::max)
}

/// «A», «A y B», «A, B y C».
fn enumerar(nombres: &[impl AsRef<str>]) -> String {
    let nombres: Vec<&str> = nombres.iter().map(AsRef::as_ref).collect();
    match nombres.split_last() {
        Some((ultimo, otros)) if !otros.is_empty() => format!("{} y {ultimo}", otros.join(", ")),
        _ => nombres.concat(),
    }
}
