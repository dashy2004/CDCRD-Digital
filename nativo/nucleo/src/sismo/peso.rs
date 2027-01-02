//! Peso sísmico efectivo (2.10.10.7) y cómo se reparte por niveles.
//!
//! W sale de las reacciones verticales de los casos declarados como carga muerta. El peso de
//! cada nivel sale de la masa que el modelo da a cada piso, por la gravedad. Las dos cuentas
//! deben coincidir; si no, se avisa.

use serde::Serialize;

use super::entrada::{NivelDeclarado, Proyecto};
use super::pasos::{cita, n, paso, Cita, Paso, Registro};
use super::{Direccion, DIRECCIONES};
use crate::bloques::{en_mapa, Papel, Papeles};
use crate::etabs::Etabs;
use crate::{ErrorNucleo, Resultado};

/// Gravedad normal, en m/s². Es también los kN que hay en una tonelada-fuerza.
pub(super) const GRAVEDAD: f64 = 9.806_65;
pub(super) const KN_POR_TONF: f64 = GRAVEDAD;
/// Diferencia, en tanto por uno, desde la que dos cuentas del mismo peso no concuerdan.
pub(super) const TOLERANCIA: f64 = 0.005;

const PESO_SISMICO: Cita = cita("2.10.10.7", "", 94);
const TABLA_DE_REACCIONES: &str = "tabla «Base Reactions» de ETABS";
const TABLA_DE_MASAS: &str = "tabla «Mass Summary by Story» de ETABS";
const TABLA_DE_PISOS: &str = "tabla «Story Definitions» de ETABS";

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct CasoDePeso {
    pub caso: String,
    /// Fracción del caso que entra en W; 1 si el proyecto no declara otra.
    pub factor: f64,
    pub reaccion_vertical_kn: f64,
}

/// Un nivel que recibe fuerza sísmica.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Nivel {
    pub nombre: String,
    /// Pisos del modelo cuya masa se suma aquí.
    pub pisos: Vec<String>,
    /// Altura sobre la base sísmica, en m.
    pub altura_m: f64,
    pub origen_de_la_altura: String,
    /// Peso en X y en Y, en kN: masa del piso por la gravedad.
    pub peso_kn: [f64; 2],
}

#[derive(Debug, Clone, Serialize)]
pub struct Peso {
    pub casos: Vec<CasoDePeso>,
    /// Peso sísmico efectivo W, en kN. `None` si falta la reacción de algún caso.
    pub w_kn: Option<f64>,
    /// De arriba abajo. Vacío si el libro no trae las masas por piso.
    pub niveles: Vec<Nivel>,
    /// Pisos del modelo sin masa: no son nivel y no reciben fuerza.
    pub pisos_sin_masa: Vec<String>,
    /// Peso que el modelo concentra en el nivel de la base, en kN: no recibe fuerza.
    pub peso_en_la_base_kn: Option<f64>,
    pub origen_del_peso_en_la_base: String,
    /// Suma de las masas de todos los pisos y de la base por la gravedad, en X y en Y (kN).
    pub suma_de_masas_kn: Option<[f64; 2]>,
    pub pasos: Vec<Paso>,
}

impl Peso {
    /// Peso de los niveles que reciben fuerza, en esa dirección.
    pub(super) fn de_los_niveles(&self, d: Direccion) -> f64 {
        self.niveles
            .iter()
            .map(|nivel| nivel.peso_kn[d.indice()])
            .sum()
    }
}

pub(super) fn peso(
    p: &Proyecto,
    e: &Etabs,
    papeles: &Papeles,
    r: &mut Registro,
) -> Resultado<Peso> {
    let casos = casos_de_peso(e, papeles, r);
    let w_kn = casos
        .as_ref()
        .map(|c| c.iter().map(|x| x.reaccion_vertical_kn).sum::<f64>());
    let w_kn = w_kn.and_then(|w| {
        if w > 0.0 {
            return Some(w);
        }
        r.falta(
            "peso sísmico W",
            "las reacciones verticales de los casos de carga muerta no suman un peso mayor que cero",
            TABLA_DE_REACCIONES,
        )
    });
    let masas = Masas::leer(e, r);
    let niveles = match &masas {
        Some(m) => niveles(p, e, m, r)?,
        None => (Vec::new(), Vec::new()),
    };
    let (base, origen_base) = peso_en_la_base(p, masas.as_ref(), r);
    let suma = masas.as_ref().map(Masas::suma_kn);
    contrastar(e, papeles, w_kn, suma, r);
    let casos = casos.unwrap_or_default();
    Ok(Peso {
        pasos: pasos(&casos, w_kn),
        casos,
        w_kn,
        niveles: niveles.0,
        pisos_sin_masa: niveles.1,
        peso_en_la_base_kn: base,
        origen_del_peso_en_la_base: origen_base,
        suma_de_masas_kn: suma,
    })
}

fn casos_de_peso(e: &Etabs, papeles: &Papeles, r: &mut Registro) -> Option<Vec<CasoDePeso>> {
    let mut casos = Vec::new();
    let mut completo = true;
    for caso in papeles.de(Papel::Muerta) {
        let reacciones = en_mapa(&e.base, caso).map_or(&[][..], Vec::as_slice);
        let [reaccion] = reacciones else {
            completo = false;
            let _: Option<()> = r.falta(
                "peso sísmico W",
                format!(
                    "el caso «{caso}» tiene {} reacciones en la base y debe tener una sola",
                    reacciones.len()
                ),
                TABLA_DE_REACCIONES,
            );
            continue;
        };
        let factor = papeles.factor(caso);
        casos.push(CasoDePeso {
            caso: caso.clone(),
            factor,
            reaccion_vertical_kn: factor * reaccion.fz * KN_POR_TONF,
        });
    }
    completo.then_some(casos)
}

fn pasos(casos: &[CasoDePeso], w_kn: Option<f64>) -> Vec<Paso> {
    let Some(w) = w_kn else {
        return Vec::new();
    };
    let sumandos: Vec<String> = casos
        .iter()
        .map(|c| format!("{} ({})", n(c.reaccion_vertical_kn), c.caso))
        .collect();
    vec![paso(
        "Peso sísmico efectivo",
        "W = Σ reacción vertical de las cargas muertas",
        sumandos.join(" + "),
        w,
        "kN",
        PESO_SISMICO,
    )]
}

/// La masa de cada piso y la del nivel de la base, en tonf·s²/m, en X y en Y.
struct Masas {
    /// Piso, elevación sobre la base del modelo (m) y masa. De arriba abajo.
    pisos: Vec<(String, f64, [f64; 2])>,
    base: [f64; 2],
    filas_de_la_base: Vec<String>,
}

impl Masas {
    fn leer(e: &Etabs, r: &mut Registro) -> Option<Self> {
        if e.mass_story.is_empty() {
            return r.falta(
                "peso de cada nivel",
                "el libro no trae la masa de cada piso",
                TABLA_DE_MASAS,
            );
        }
        let masa_de = |piso: &str| {
            let suyas = e.mass_story.iter().filter(|(nombre, _, _)| nombre == piso);
            suyas.fold([0.0; 2], |m, (_, ux, uy)| [m[0] + ux, m[1] + uy])
        };
        let mut elevacion = 0.0;
        let mut pisos: Vec<(String, f64, [f64; 2])> = Vec::new();
        // «Story Definitions» va de arriba abajo: la elevación se acumula desde el último.
        for (nombre, altura) in e.stories.iter().rev() {
            elevacion += altura;
            pisos.push((nombre.clone(), elevacion, masa_de(nombre)));
        }
        pisos.reverse();
        let es_piso = |nombre: &str| e.stories.iter().any(|(piso, _)| piso == nombre);
        let de_la_base = e
            .mass_story
            .iter()
            .filter(|(nombre, _, _)| !es_piso(nombre));
        let base = de_la_base
            .clone()
            .fold([0.0; 2], |m, (_, ux, uy)| [m[0] + ux, m[1] + uy]);
        Some(Self {
            pisos,
            base,
            filas_de_la_base: de_la_base.map(|(nombre, _, _)| nombre.clone()).collect(),
        })
    }

    fn suma_kn(&self) -> [f64; 2] {
        let total = self
            .pisos
            .iter()
            .fold(self.base, |s, (_, _, m)| [s[0] + m[0], s[1] + m[1]]);
        total.map(a_peso)
    }
}

/// De masa en tonf·s²/m a peso en kN.
fn a_peso(masa: f64) -> f64 {
    masa * GRAVEDAD * KN_POR_TONF
}

/// Los niveles que reciben fuerza, de arriba abajo, y los pisos que quedan sin masa.
fn niveles(
    p: &Proyecto,
    e: &Etabs,
    masas: &Masas,
    r: &mut Registro,
) -> Resultado<(Vec<Nivel>, Vec<String>)> {
    if e.stories.is_empty() {
        let _: Option<()> = r.falta(
            "altura de cada nivel",
            "el libro no trae los pisos del modelo",
            TABLA_DE_PISOS,
        );
        return Ok((Vec::new(), Vec::new()));
    }
    let con_masa = |m: &[f64; 2]| m[0] > 0.0 || m[1] > 0.0;
    let mut niveles = if p.niveles.is_empty() {
        let pisos = masas.pisos.iter().filter(|(_, _, m)| con_masa(m));
        pisos.map(nivel_del_libro).collect()
    } else {
        niveles_declarados(&p.niveles, masas, r)?
    };
    niveles.sort_by(|a: &Nivel, b: &Nivel| b.altura_m.total_cmp(&a.altura_m));
    let en_un_nivel = |piso: &str| {
        niveles
            .iter()
            .any(|nivel| nivel.pisos.iter().any(|x| x == piso))
    };
    let sueltos = masas.pisos.iter().filter(|(piso, _, _)| !en_un_nivel(piso));
    let (con, sin): (Vec<_>, Vec<_>) = sueltos.partition(|(_, _, m)| con_masa(m));
    if let Some((piso, _, _)) = con.first() {
        return Err(ErrorNucleo::Entrada(format!(
            "el piso «{piso}» tiene masa y no está en ningún nivel de «niveles»: su peso se perdería"
        )));
    }
    Ok((
        niveles,
        sin.into_iter().map(|(piso, _, _)| piso.clone()).collect(),
    ))
}

fn nivel_del_libro((piso, elevacion, masa): &(String, f64, [f64; 2])) -> Nivel {
    Nivel {
        nombre: piso.clone(),
        pisos: vec![piso.clone()],
        altura_m: *elevacion,
        origen_de_la_altura: format!("{TABLA_DE_PISOS}: suma de «Height» desde la base del modelo"),
        peso_kn: masa.map(a_peso),
    }
}

fn niveles_declarados(
    declarados: &[NivelDeclarado],
    masas: &Masas,
    r: &mut Registro,
) -> Resultado<Vec<Nivel>> {
    let mut niveles = Vec::with_capacity(declarados.len());
    for d in declarados {
        let nombre = d.nombre.trim();
        let mut masa = [0.0; 2];
        let mut mas_alto: f64 = 0.0;
        for piso in &d.pisos {
            let hallado = masas.pisos.iter().find(|(x, _, _)| x == piso.trim());
            let Some((_, elevacion, m)) = hallado else {
                return Err(ErrorNucleo::Entrada(format!(
                    "el nivel «{nombre}» nombra el piso «{piso}», que no está en la {TABLA_DE_PISOS}"
                )));
            };
            masa = [masa[0] + m[0], masa[1] + m[1]];
            mas_alto = mas_alto.max(*elevacion);
        }
        if masa[0] <= 0.0 && masa[1] <= 0.0 {
            return Err(ErrorNucleo::Entrada(format!(
                "el nivel «{nombre}» no tiene masa en el modelo: no puede recibir fuerza"
            )));
        }
        let origen = format!("elevación del piso más alto del nivel en la {TABLA_DE_PISOS}");
        let adopcion = d.altura_m.map(|valor| super::entrada::Adopcion {
            valor,
            motivo: d.motivo.clone(),
        });
        let dato = format!("altura del nivel «{nombre}»");
        let altura = r.adoptar(&dato, "m", Some(mas_alto), &origen, adopcion.as_ref());
        niveles.push(Nivel {
            nombre: nombre.to_owned(),
            pisos: d.pisos.iter().map(|x| x.trim().to_owned()).collect(),
            altura_m: altura.unwrap_or(mas_alto),
            origen_de_la_altura: match d.altura_m {
                Some(_) => format!("adoptada: {}", d.motivo.trim()),
                None => origen,
            },
            peso_kn: masa.map(a_peso),
        });
    }
    Ok(niveles)
}

fn peso_en_la_base(p: &Proyecto, masas: Option<&Masas>, r: &mut Registro) -> (Option<f64>, String) {
    let medido = masas.filter(|m| !m.filas_de_la_base.is_empty());
    let origen = match medido {
        Some(m) => format!(
            "{TABLA_DE_MASAS}: fila «{}», que no es un piso de «Story Definitions»",
            m.filas_de_la_base.join("», «")
        ),
        None => "el libro no trae una fila de masa para el nivel de la base".to_owned(),
    };
    let medido = medido.map(|m| a_peso(m.base[0].max(m.base[1])));
    let base = r.adoptar(
        "peso en la base",
        "kN",
        medido,
        &origen,
        p.peso_en_la_base.as_ref(),
    );
    if base.is_none() {
        let _: Option<()> = r.falta(
            "peso en la base",
            "no se sabe qué parte del peso sísmico cae en el nivel de la base y no recibe fuerza",
            "fila «Base» de «Mass Summary by Story», o «peso_en_la_base» en el proyecto",
        );
    }
    (base, origen)
}

/// Avisa si W, la suma de masas y la fuente de masa del modelo no cuentan lo mismo.
fn contrastar(
    e: &Etabs,
    papeles: &Papeles,
    w_kn: Option<f64>,
    suma: Option<[f64; 2]>,
    r: &mut Registro,
) {
    if let (Some(w), Some(suma)) = (w_kn, suma) {
        for d in DIRECCIONES {
            let de_masas = suma[d.indice()];
            if (de_masas / w - 1.0).abs() > TOLERANCIA {
                r.avisar(format!(
                    "El peso sísmico de los casos declarados, {} kN, no concuerda con la masa del \
                     modelo en {} por la gravedad, {} kN: la fuente de masa de ETABS y las cargas \
                     muertas declaradas no son lo mismo.",
                    n(w),
                    d.letra(),
                    n(de_masas)
                ));
            }
        }
    }
    let muertas = papeles.de(Papel::Muerta);
    for (patron, multiplicador) in &e.mass_source {
        let declarado = muertas.iter().find(|c| c.eq_ignore_ascii_case(patron));
        match declarado {
            None => r.avisar(format!(
                "La fuente de masa de ETABS incluye el patrón «{patron}», que el proyecto no \
                 declara entre las cargas muertas del peso sísmico."
            )),
            Some(caso) if (papeles.factor(caso) - multiplicador).abs() > 1e-9 => r.avisar(format!(
                "La fuente de masa de ETABS toma «{patron}» con factor {} y el proyecto lo \
                 declara con {}.",
                n(*multiplicador),
                n(papeles.factor(caso))
            )),
            Some(_) => {}
        }
    }
}
