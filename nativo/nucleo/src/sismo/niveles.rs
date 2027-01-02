//! Los niveles que reciben fuerza: la masa que el modelo da a cada piso, su altura y el peso que
//! queda en el nivel de la base.
//!
//! Cada fila de «Mass Summary by Story» tiene que ser un piso de «Story Definitions» o la base.
//! Los nombres se comparan sin mirar mayúsculas ni espacios sobrantes. Una fila que no es ni lo
//! uno ni lo otro, un piso sin fila y un nombre repetido dejan el resultado INCOMPLETO: ninguna
//! masa se pierde ni cambia de sitio en silencio.

use super::entrada::{Adopcion, NivelDeclarado, Proyecto};
use super::entrada_comprobar::TOPE_DE_ALTURA_M;
use super::pasos::Registro;
use super::peso::{a_peso, normal, Nivel, TABLA_DE_MASAS, TABLA_DE_PISOS};
use crate::etabs::Etabs;
use crate::{ErrorNucleo, Resultado};

/// Como llama ETABS al nivel de la base en «Mass Summary by Story».
const BASE: &str = "base";
/// Masa de un piso, en tonf·s²/m, por encima de la cual el dato no es posible: mil millones de
/// kN de peso. Es un tope físico y amplio, no del Código.
const TOPE_DE_MASA: f64 = 1e9 / (9.806_65 * 9.806_65);

fn error<T>(mensaje: String) -> Resultado<T> {
    Err(ErrorNucleo::Entrada(mensaje))
}

/// La masa de cada piso y la del nivel de la base, en tonf·s²/m, en X y en Y.
pub(super) struct Masas {
    /// Piso, elevación sobre la base del modelo (m) y masa. De arriba abajo.
    pub pisos: Vec<(String, f64, [f64; 2])>,
    pub base: [f64; 2],
    pub filas_de_la_base: Vec<String>,
}

impl Masas {
    /// `Ok(None)` si falta algo, que queda anotado; `Err` si un número no es posible.
    pub fn leer(p: &Proyecto, e: &Etabs, r: &mut Registro) -> Resultado<Option<Self>> {
        comprobar_numeros(e)?;
        if e.mass_story.is_empty() {
            return Ok(r.falta(
                "peso de cada nivel",
                "el libro no trae la masa de cada piso",
                TABLA_DE_MASAS,
            ));
        }
        let mut completo = sin_repetidos(e, r);
        let es_piso = |fila: &str| {
            e.stories
                .iter()
                .any(|(piso, _)| normal(piso) == normal(fila))
        };
        let mut base = [0.0; 2];
        let mut filas_de_la_base = Vec::new();
        for (fila, ux, uy) in &e.mass_story {
            if es_piso(fila) {
                continue;
            }
            if normal(fila) == BASE {
                base = [base[0] + ux, base[1] + uy];
                filas_de_la_base.push(fila.clone());
                continue;
            }
            completo = false;
            let _: Option<()> = r.falta(
                "peso de cada nivel",
                format!(
                    "la fila «{fila}» de «Mass Summary by Story» no es un piso de «Story \
                     Definitions» ni la base: su masa no se puede poner en ningún nivel"
                ),
                "las tablas «Story Definitions» y «Mass Summary by Story» del mismo modelo",
            );
        }
        let aceptados = p
            .pisos_sin_masa
            .as_ref()
            .map_or(&[][..], |x| &x.nombres[..]);
        let mut elevacion = 0.0;
        let mut pisos: Vec<(String, f64, [f64; 2])> = Vec::new();
        // «Story Definitions» va de arriba abajo: la elevación se acumula desde el último.
        for (nombre, altura) in e.stories.iter().rev() {
            elevacion += altura;
            let suya = e
                .mass_story
                .iter()
                .find(|(f, _, _)| normal(f) == normal(nombre));
            let masa = match suya {
                Some((_, ux, uy)) => [*ux, *uy],
                None if aceptados.iter().any(|a| normal(a) == normal(nombre)) => [0.0; 2],
                None => {
                    completo = false;
                    let _: Option<()> = r.falta(
                        "peso de cada nivel",
                        format!(
                            "el piso «{nombre}» no tiene fila en «Mass Summary by Story»: no se \
                             sabe si pesa"
                        ),
                        "la tabla completa, o «pisos_sin_masa» en el proyecto, con su motivo",
                    );
                    [0.0; 2]
                }
            };
            pisos.push((nombre.clone(), elevacion, masa));
        }
        pisos.reverse();
        Ok(completo.then_some(Self {
            pisos,
            base,
            filas_de_la_base,
        }))
    }

    pub fn suma_kn(&self) -> [f64; 2] {
        let total = self
            .pisos
            .iter()
            .fold(self.base, |s, (_, _, m)| [s[0] + m[0], s[1] + m[1]]);
        total.map(a_peso)
    }
}

/// Alturas y masas que no pueden ser: son errores, con el nombre del dato.
fn comprobar_numeros(e: &Etabs) -> Resultado<()> {
    for (piso, altura) in &e.stories {
        if !altura.is_finite() || *altura <= 0.0 || *altura > TOPE_DE_ALTURA_M {
            return error(format!(
                "la altura del piso «{piso}» en «Story Definitions» es {altura} m: debe ser mayor \
                 que cero y no pasar de {TOPE_DE_ALTURA_M} m, que es un tope físico y no del Código"
            ));
        }
    }
    for (fila, ux, uy) in &e.mass_story {
        for (eje, masa) in [("UX", ux), ("UY", uy)] {
            if !masa.is_finite() || *masa < 0.0 || *masa > TOPE_DE_MASA {
                return error(format!(
                    "la masa {eje} de la fila «{fila}» de «Mass Summary by Story» es {masa} \
                     tonf·s²/m: debe ser un número mayor o igual que cero y posible en un edificio"
                ));
            }
        }
    }
    Ok(())
}

/// Anota los nombres repetidos y dice si no hay ninguno.
fn sin_repetidos(e: &Etabs, r: &mut Registro) -> bool {
    let repetido = |nombres: Vec<String>| {
        let mut vistos = std::collections::BTreeSet::new();
        nombres.into_iter().find(|n| !vistos.insert(n.clone()))
    };
    let mut limpio = true;
    if let Some(piso) = repetido(e.stories.iter().map(|(n, _)| normal(n)).collect()) {
        limpio = false;
        let _: Option<()> = r.falta(
            "peso de cada nivel",
            format!(
                "el piso «{piso}» está más de una vez en «Story Definitions»: el modelo tiene más \
                 de una torre, o pisos con el mismo nombre, y este cálculo es de una sola"
            ),
            "un libro con una sola torre y un nombre distinto para cada piso",
        );
    }
    if let Some(fila) = repetido(e.mass_story.iter().map(|(n, _, _)| normal(n)).collect()) {
        limpio = false;
        let _: Option<()> = r.falta(
            "peso de cada nivel",
            format!(
                "la fila «{fila}» está más de una vez en «Mass Summary by Story»: no se sabe cuál \
                 es la masa del piso"
            ),
            TABLA_DE_MASAS,
        );
    }
    limpio
}

/// Los niveles que reciben fuerza, de arriba abajo, y los pisos que quedan sin masa.
pub(super) fn niveles(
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
        let suyo = |nivel: &Nivel| nivel.pisos.iter().any(|x| normal(x) == normal(piso));
        niveles.iter().any(suyo)
    };
    let sueltos = masas.pisos.iter().filter(|(piso, _, _)| !en_un_nivel(piso));
    let (con, sin): (Vec<_>, Vec<_>) = sueltos.partition(|(_, _, m)| con_masa(m));
    if let Some((piso, _, _)) = con.first() {
        return error(format!(
            "el piso «{piso}» tiene masa y no está en ningún nivel de «niveles»: su peso se perdería"
        ));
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
        let mut pisos = Vec::with_capacity(d.pisos.len());
        for piso in &d.pisos {
            let hallado = masas
                .pisos
                .iter()
                .find(|(x, _, _)| normal(x) == normal(piso));
            let Some((del_libro, elevacion, m)) = hallado else {
                return error(format!(
                    "el nivel «{nombre}» nombra el piso «{piso}», que no está en la {TABLA_DE_PISOS}"
                ));
            };
            masa = [masa[0] + m[0], masa[1] + m[1]];
            mas_alto = mas_alto.max(*elevacion);
            pisos.push(del_libro.clone());
        }
        if masa[0] <= 0.0 && masa[1] <= 0.0 {
            return error(format!(
                "el nivel «{nombre}» no tiene masa en el modelo: no puede recibir fuerza"
            ));
        }
        let origen = format!("elevación del piso más alto del nivel en la {TABLA_DE_PISOS}");
        let adopcion = d.altura_m.map(|valor| Adopcion {
            valor,
            motivo: d.motivo.clone(),
        });
        let dato = format!("altura del nivel «{nombre}»");
        let altura = r.adoptar(&dato, "m", Some(mas_alto), &origen, adopcion.as_ref());
        niveles.push(Nivel {
            nombre: nombre.to_owned(),
            pisos,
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

/// El peso que cae en el nivel de la base y de dónde sale.
pub(super) fn peso_en_la_base(
    p: &Proyecto,
    masas: Option<&Masas>,
    r: &mut Registro,
) -> (Option<f64>, String) {
    let medido = masas.filter(|m| !m.filas_de_la_base.is_empty());
    let origen = match medido {
        Some(m) => format!(
            "{TABLA_DE_MASAS}: fila «{}», que es el nivel de la base",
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
