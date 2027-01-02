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

mod combinaciones;
mod cortante;
mod entrada;
mod escala;
mod parametros;
mod pasos;
mod periodo;
mod peso;
mod tablas;

#[cfg(test)]
mod edificio_pruebas;
#[cfg(test)]
mod pruebas;
#[cfg(test)]
mod pruebas_faltas;

use std::path::Path;

use serde::Serialize;
use serde_json::{json, Value};

pub use combinaciones::{Combinaciones, ComboDelLibro, FactoresDelCaso};
pub use cortante::{Cortante, FilaDeReparto, Reparto};
pub use entrada::{Adopcion, NivelDeclarado, Proyecto, SitioDeclarado};
pub use escala::{Escala, EscalaDeDerivas, Estatico};
pub use parametros::{Diseno, Sitio};
pub use pasos::{Adoptado, Cita, Falta, Paso};
pub use periodo::{Periodo, PeriodoDeDireccion};
pub use peso::{CasoDePeso, Nivel, Peso};

use crate::bloques::{modos_de, Bloque, Papel, Papeles};
use crate::etabs::Etabs;
use crate::{datos, etabs, verificaciones, ErrorNucleo, Resultado};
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

/// Lo calculado en una dirección. Cada parte es `None` si le faltó un dato, que está en `faltas`.
#[derive(Debug, Clone, Serialize)]
pub struct EnDireccion {
    pub direccion: &'static str,
    pub periodo: Option<PeriodoDeDireccion>,
    pub cortante: Option<Cortante>,
    pub reparto: Option<Reparto>,
    pub escala: Option<Escala>,
    pub escala_de_derivas: Option<EscalaDeDerivas>,
    /// El caso estático del modelo, si el proyecto lo declara.
    pub estatico: Option<Estatico>,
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
    pub sitio: Sitio,
    pub diseno: Diseno,
    pub peso: Peso,
    pub periodo: Option<Periodo>,
    pub direcciones: Vec<EnDireccion>,
    pub combinaciones: Combinaciones,
    /// Resultado de los verificadores `cortante-dinamico` y `masa-modal` con estos números.
    pub verificaciones: Value,
}

/// Lee el proyecto y su libro de ETABS, y calcula.
pub fn calcular_archivo(ruta: &Path) -> Resultado<Salida> {
    let proyecto =
        Proyecto::de_json(datos::leer_json(ruta)?).map_err(|e| ErrorNucleo::formato(ruta, e))?;
    let Some(libro) = proyecto
        .etabs_xlsx
        .as_deref()
        .filter(|l| !l.trim().is_empty())
    else {
        return Err(ErrorNucleo::formato(
            ruta,
            "falta «etabs_xlsx», la ruta del libro de tablas exportado de ETABS",
        ));
    };
    let carpeta = ruta.parent().unwrap_or(Path::new(""));
    let lectura = etabs::leer_libro(&carpeta.join(libro.trim()))?;
    let mut salida = calcular(&proyecto, &lectura.etabs)?;
    let del_libro = lectura
        .avisos
        .into_iter()
        .map(|a| format!("Libro de ETABS: {a}"));
    salida.avisos.extend(del_libro);
    Ok(salida)
}

/// Calcula con un proyecto ya leído y los datos de su modelo.
pub fn calcular(p: &Proyecto, e: &Etabs) -> Resultado<Salida> {
    p.comprobar()?;
    let mut r = Registro::default();
    let papeles = papeles_del_modelo(p, e, &mut r)?;
    let sitio = parametros::sitio(&p.sitio, &mut r)?;
    let (diseno, sistema) = parametros::diseno(p, &sitio, &mut r)?;
    let peso = peso::peso(p, e, &papeles, &mut r)?;
    let periodo = periodo::periodo(p, e, &sistema.id, sitio.parametros.sd1, &mut r)?;
    if let Some(t) = &periodo {
        let categoria = diseno.categoria_de_diseno_sismico.as_deref();
        parametros::revisar_altura(&sistema, categoria, t.hn_m, &mut r);
        revisar_origen_de_alturas(p, e, &peso, t.hn_m, &mut r);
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
    let direcciones: Vec<EnDireccion> = DIRECCIONES
        .into_iter()
        .map(|d| entorno.en_direccion(d, &mut r))
        .collect();
    let escalas = [
        direcciones[0].escala.as_ref(),
        direcciones[1].escala.as_ref(),
    ];
    let combinaciones = combinaciones::combinaciones(e, &papeles, &sitio, &diseno, escalas, &mut r);
    let verificaciones = verificar(e, &papeles, periodo.as_ref(), &direcciones);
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
        sitio,
        diseno,
        peso,
        periodo,
        direcciones,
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

/// Lo que cada dirección necesita de lo ya calculado.
struct Entorno<'a> {
    p: &'a Proyecto,
    e: &'a Etabs,
    papeles: &'a Papeles,
    sitio: &'a Sitio,
    diseno: &'a Diseno,
    peso: &'a Peso,
    periodo: Option<&'a Periodo>,
}

impl Entorno<'_> {
    fn en_direccion(&self, d: Direccion, r: &mut Registro) -> EnDireccion {
        let periodo = periodo::de_direccion(self.e, self.papeles, d, self.periodo, r);
        let cortante = match (&periodo, self.peso.w_kn) {
            (Some(t), Some(w)) => Some(cortante::cortante(
                self.sitio,
                self.diseno,
                t.t_usado_s,
                self.p.sa_igual_a_sds,
                self.peso,
                w,
            )),
            _ => None,
        };
        let reparto = match (&periodo, &cortante) {
            (Some(t), Some(c)) => self.reparto(d, t.t_usado_s, c, r),
            _ => None,
        };
        let escala = cortante
            .as_ref()
            .and_then(|c| escala::escala(self.e, self.papeles, d, c, r));
        let escala_de_derivas = match (&cortante, &escala) {
            (Some(c), Some(f)) => Some(escala::escala_de_derivas(
                self.sitio,
                self.diseno,
                c.w_kn,
                f,
                d,
            )),
            _ => None,
        };
        let estatico = cortante
            .as_ref()
            .and_then(|c| escala::estatico(self.e, self.papeles, d, c, r));
        EnDireccion {
            direccion: d.letra(),
            periodo,
            cortante,
            reparto,
            escala,
            escala_de_derivas,
            estatico,
        }
    }

    fn reparto(&self, d: Direccion, t_s: f64, c: &Cortante, r: &mut Registro) -> Option<Reparto> {
        if self.peso.niveles.is_empty() {
            // La falta de las masas o de los pisos ya está anotada.
            return None;
        }
        let reparto = cortante::reparto(self.peso, d, t_s, c);
        if reparto.is_none() {
            return r.falta(
                &format!("reparto del cortante en {}", d.letra()),
                "los niveles no tienen peso por altura con que repartir",
                "tablas «Mass Summary by Story» y «Story Definitions» de ETABS",
            );
        }
        reparto
    }
}

/// Corre los verificadores que ya existen con los números de este cálculo.
fn verificar(
    e: &Etabs,
    papeles: &Papeles,
    periodo: Option<&Periodo>,
    direcciones: &[EnDireccion],
) -> Value {
    let fila = |d: &EnDireccion| {
        let (t, c, f) = (
            d.periodo.as_ref()?,
            d.cortante.as_ref()?,
            d.escala.as_ref()?,
        );
        Some(json!({
            "direccion": d.direccion,
            "periodo_modelo_s": t.t_modelo_s,
            "periodo_limite_2_10_8_1_4_s": periodo?.cu_ta_s,
            "periodo_usado_vb_s": t.t_usado_s,
            "vb_kn": c.v_kn,
            "vu_kn": f.vu_kn,
        }))
    };
    let filas: Vec<Value> = direcciones.iter().filter_map(fila).collect();
    let modos = modos_de(e, papeles.de(Papel::Modal).first());
    let acumulados: Vec<Value> = modos
        .iter()
        .map(|m| json!({"modo": m.modo, "sum_ux": m.suma_ux, "sum_uy": m.suma_uy}))
        .collect();
    json!({
        "cortante_dinamico": verificaciones::verificar(
            "cortante-dinamico", &json!({"direcciones": filas})),
        "masa_modal": verificaciones::verificar("masa-modal", &json!({"modos": acumulados})),
    })
}
