//! Cálculo sísmico con el CDCRD, Tomo I, Título 2, a partir de pocos datos del proyecto y del
//! libro de tablas de ETABS: peso sísmico, período, cortante en la base, reparto por niveles,
//! factor de escala del análisis espectral y factores de las combinaciones.
//!
//! Reglas del módulo:
//!
//! - Lo que sale del libro dice de qué tabla y de qué fila. Lo que el libro o el Código no dan
//!   queda en `faltas` y el estado es INCOMPLETO; nunca se rellena con un supuesto.
//! - Lo que el proyecto adopta en vez de lo medido lleva su motivo, y se informan los dos valores.
//! - Cada resultado trae sus pasos, con la fórmula, los números, el numeral y la página del PDF.
//! - Un dato contradictorio, de otro tipo o fuera de rango es un error y no da resultado.
//!
//! Todo va en kN, m, s y g. El libro se lee en las unidades en que se exportó.
//!
//! Las ecuaciones y las tablas están cotejadas con la imagen de las páginas del PDF de la
//! edición de julio de 2026; el texto de `md/vol-1/T02.md` pierde varios símbolos (vea
//! `nativo/README.md`).

mod bordes;
mod clase_de_sistema;
mod columnas;
mod combinaciones;
mod combinaciones_libro;
mod comprobaciones;
mod comprobar_escala;
mod cortante;
mod cqc;
mod derivas;
mod derivas_centro;
mod derivas_pasos;
mod derivas_resumen;
mod diafragma;
mod diafragma_flecha;
mod diafragma_lecturas;
mod direccion;
mod entrada;
mod entrada_comprobar;
mod entrada_irregular;
mod escala;
mod espectral;
mod etapa2;
mod giro;
mod giro_bordes;
mod giro_de_cubierta;
mod giro_resumen;
mod huella;
mod irregularidades;
mod limite;
mod muros;
mod niveles;
mod parametros;
mod partes_de_losa;
mod pasos;
mod periodo;
mod periodo_fila;
mod peso;
mod planta;
mod publico;
mod rigidez;
mod sin_losa;
mod tablas;
mod techo;
mod torsion;
mod torsion_sin_fila;
mod unidad;

#[cfg(test)]
mod edificio_pruebas;
#[cfg(test)]
mod edificio_sismica;
#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_alero;
#[cfg(test)]
mod pruebas_cubierta;
#[cfg(test)]
mod pruebas_derivas;
#[cfg(test)]
mod pruebas_derivas_faltas;
#[cfg(test)]
mod pruebas_faltas;
#[cfg(test)]
mod pruebas_giro;
#[cfg(test)]
mod pruebas_revision;
#[cfg(test)]
mod pruebas_revision_combos;
#[cfg(test)]
mod pruebas_segunda_revision;
#[cfg(test)]
mod pruebas_techo;
#[cfg(test)]
mod pruebas_tercera;

use std::path::Path;

use serde::Serialize;
use serde_json::Value;

pub use combinaciones::{Combinaciones, ComboDelLibro, FactoresDelCaso};
pub use comprobaciones::{Comprobacion, CUMPLE, NO_CUMPLE};
pub use comprobar_escala::{HAY_QUE_APLICAR, HAY_QUE_DECIDIR};
pub use cortante::{Cortante, FilaDeReparto, Reparto};
pub use derivas::FilaDeDeriva;
pub use derivas_resumen::{Contraste, Derivas};
pub use diafragma::Diafragma;
pub use diafragma_flecha::{Ecuacion13, Flecha, NudoLocal};
pub use direccion::EnDireccion;
pub use entrada::{
    Adopcion, ArchivosDeDesplazamientos, Excepcion, Motivo, NivelDeclarado, Proyecto,
    SitioDeclarado,
};
pub use escala::{Escala, EscalaDeDerivas, Estatico};
pub use espectral::Espectral;
pub use etapa2::GiroYDerivas;
pub use giro::{Esquina, FilaDeGiro, Giro};
pub use limite::Limite;
pub use parametros::{Diseno, Sitio};
pub use pasos::{Adoptado, Cita, Falta, Paso};
pub use periodo::{ModoParecido, Periodo, PeriodoDeDireccion, SinLoDeclarado};
pub use peso::{CasoDePeso, Nivel, Peso};
pub use planta::Planta;
pub use publico::{
    calcular_proyecto, filas_de_la_tabla_16, filas_de_la_tabla_19, sistemas_de_la_tabla_11, Opcion,
};
pub use sin_losa::Dimension;
pub use techo::CotaDelTecho;
pub use torsion::{Torsion, TorsionDeNivel, TorsionDePiso};

use crate::bloques::{Bloque, Papeles};
use crate::etabs::{Etabs, Sismica};
use crate::{ErrorNucleo, Resultado};
use direccion::Entorno;
use pasos::Registro;

const CODIGO: &str = "CDCRD, Tomo I, Título 2";
/// Edición con la que están cotejadas las ecuaciones y las tablas: la de `datos/machine`.
const EDICION: &str = "julio de 2026 (versión 2026-07)";
const UNIDADES: &str = "fuerzas en kN, longitudes en m, períodos en s y aceleraciones en g; las \
                        páginas son las del PDF, la impresa más 3";
pub const COMPLETO: &str = "COMPLETO";
pub const INCOMPLETO: &str = "INCOMPLETO";
/// Diferencia, en m, por debajo de la cual dos cotas son la misma.
const COTA_IGUAL: f64 = 1e-6;

/// Una dirección horizontal de análisis.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direccion {
    X,
    Y,
}

pub(crate) const DIRECCIONES: [Direccion; 2] = [Direccion::X, Direccion::Y];

impl Direccion {
    pub(crate) fn indice(self) -> usize {
        match self {
            Self::X => 0,
            Self::Y => 1,
        }
    }

    pub(crate) fn letra(self) -> &'static str {
        match self {
            Self::X => "X",
            Self::Y => "Y",
        }
    }
}

/// De qué modelo salieron los números.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Modelo {
    pub archivo: String,
    pub nombre: String,
    pub version: String,
}

#[derive(Debug, Clone, Serialize)]
pub struct Salida {
    /// COMPLETO solo si no faltó ningún dato.
    pub estado: &'static str,
    pub codigo: &'static str,
    /// Edición del Código con la que se calculó.
    pub edicion_del_codigo: &'static str,
    pub unidades: &'static str,
    pub nombre: String,
    pub modelo: Modelo,
    pub faltas: Vec<Falta>,
    pub avisos: Vec<String>,
    pub adoptados: Vec<Adoptado>,
    /// Lo comprobado contra el Código, con su veredicto.
    pub comprobaciones: Vec<Comprobacion>,
    pub sitio: Sitio,
    pub diseno: Diseno,
    pub peso: Peso,
    pub periodo: Option<Periodo>,
    pub direcciones: Vec<EnDireccion>,
    /// Giro de la planta (CIT y Ax) y derivas de diseño.
    pub giro_y_derivas: GiroYDerivas,
    pub combinaciones: Combinaciones,
    /// Resultado de los verificadores `cortante-dinamico` y `masa-modal` con estos números.
    pub verificaciones: Value,
}

impl Salida {
    /// Si alguna comprobación contra el Código no cumple.
    pub fn no_cumple(&self) -> bool {
        self.comprobaciones.iter().any(|c| c.veredicto == NO_CUMPLE)
    }
}

/// Lee el proyecto y su libro de ETABS, y calcula.
pub fn calcular_archivo(ruta: &Path) -> Resultado<Salida> {
    let texto = std::fs::read_to_string(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
    let proyecto = Proyecto::de_texto(&texto).map_err(|e| ErrorNucleo::formato(ruta, e))?;
    let carpeta = ruta.parent().unwrap_or(Path::new(""));
    match calcular_proyecto(&proyecto, carpeta) {
        Ok((salida, _)) => Ok(salida),
        Err(ErrorNucleo::Entrada(e)) if e.starts_with("falta «etabs_xlsx»") => {
            Err(ErrorNucleo::formato(ruta, e))
        }
        Err(otro) => Err(otro),
    }
}

/// Calcula con un proyecto ya leído, los datos de su modelo y lo leído para el giro y las
/// derivas.
pub fn calcular(p: &Proyecto, e: &Etabs, g: &Sismica) -> Resultado<Salida> {
    p.comprobar()?;
    let mut r = Registro::default();
    unidad::contrastar(e, g, &mut r)?;
    let papeles = papeles_del_modelo(p, e, &mut r)?;
    let sitio = parametros::sitio(&p.sitio, &mut r)?;
    let (diseno, sistema) = parametros::diseno(p, &sitio, &mut r)?;
    let mut peso = peso::peso(p, e, &papeles, &mut r)?;
    techo::revisar(e, g, &mut peso, &mut r);
    let periodo = periodo::periodo(p, e, &sistema.id, sitio.parametros.sd1, &mut r)?;
    let mut comprobaciones = Vec::new();
    let cu = p.cu.as_ref().map(|a| a.valor);
    comprobaciones.extend(comprobaciones::cu_adoptado(cu, sitio.parametros.sd1));
    if let Some(t) = &periodo {
        let categoria = diseno.categoria_de_diseno_sismico.as_deref();
        comprobaciones.extend(comprobaciones::altura(&sistema, categoria, t.hn_m, &mut r));
        revisar_origen_de_alturas(p, e, &peso, t.hn_m, &mut r);
        let sobre_hn = |x: &&Nivel| {
            x.origen_de_la_altura.starts_with("adoptada") && x.altura_m > t.hn_m + COTA_IGUAL
        };
        if let Some(alto) = peso.niveles.iter().find(sobre_hn) {
            return Err(ErrorNucleo::Entrada(format!(
                "la altura adoptada del nivel «{}», {} m, queda por encima de la altura sísmica, \
                 hn = {} m: las dos se miden desde la base sísmica",
                alto.nombre,
                pasos::n(alto.altura_m),
                pasos::n(t.hn_m)
            )));
        }
    }
    if let Some(rampa) = &p.usar_la_rampa {
        r.avisar(format!(
            "Si el período queda por debajo de T0, el cortante se calcula con la rama ascendente \
             del espectro, como declara «usar_la_rampa»: {}",
            rampa.motivo.trim()
        ));
    }
    let entorno = Entorno {
        p,
        e,
        papeles: &papeles,
        sitio: &sitio,
        diseno: &diseno,
        peso: &peso,
        periodo: periodo.as_ref(),
    };
    let direcciones = DIRECCIONES
        .into_iter()
        .map(|d| entorno.en_direccion(d, &mut r))
        .collect::<Resultado<Vec<EnDireccion>>>()?;
    let escalas = [
        direcciones[0].escala.as_ref(),
        direcciones[1].escala.as_ref(),
    ];
    let combinaciones = combinaciones::combinaciones(e, &papeles, &sitio, &diseno, escalas, &mut r);
    comprobaciones.extend(comprobar_escala::escalado(&direcciones, &combinaciones));
    let verificaciones = comprobaciones::verificar(e, &papeles, periodo.as_ref(), &direcciones);
    comprobaciones.extend(comprobaciones::de_los_verificadores(
        &verificaciones,
        &mut r,
    ));
    let segunda = etapa2::Entrada {
        p,
        e,
        g,
        papeles: &papeles,
        sitio: &sitio,
        diseno: &diseno,
        escalas,
        niveles: &peso.niveles,
        reparto: [
            direcciones[0].reparto.as_ref(),
            direcciones[1].reparto.as_ref(),
        ],
        factores_de_derivas: [0, 1].map(|i| {
            let escala = direcciones[i].escala_de_derivas.as_ref();
            escala.map_or(1.0, |x| x.factor)
        }),
    };
    let (giro_y_derivas, de_la_segunda) = etapa2::calcular(&segunda, &mut r)?;
    comprobaciones.extend(de_la_segunda);
    let extrema = DIRECCIONES.map(|d| giro_y_derivas.giro_en(d).map(|x| x.extrema));
    comprobaciones.extend(comprobaciones::redundancia_con_giro(
        &diseno, extrema, &mut r,
    ));
    Ok(Salida {
        estado: if r.faltas.is_empty() {
            COMPLETO
        } else {
            INCOMPLETO
        },
        codigo: CODIGO,
        edicion_del_codigo: EDICION,
        unidades: UNIDADES,
        nombre: p.nombre.trim().to_owned(),
        modelo: Modelo {
            archivo: e.archivo.clone(),
            nombre: e.modelo.clone(),
            version: e.version.clone(),
        },
        faltas: r.faltas,
        avisos: r.avisos,
        adoptados: r.adoptados,
        comprobaciones,
        sitio,
        diseno,
        peso,
        periodo,
        direcciones,
        giro_y_derivas,
        combinaciones,
        verificaciones,
    })
}

/// Avisa, con las cotas, si la altura sísmica o la de algún nivel se adoptó y hn no coincide con
/// el nivel más alto: las dos pueden estar medidas desde bases distintas.
fn revisar_origen_de_alturas(p: &Proyecto, e: &Etabs, peso: &Peso, hn_m: f64, r: &mut Registro) {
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
fn papeles_del_modelo(p: &Proyecto, e: &Etabs, r: &mut Registro) -> Resultado<Papeles> {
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
