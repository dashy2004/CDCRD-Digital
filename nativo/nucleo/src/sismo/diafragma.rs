//! Clasificación del diafragma de cada nivel, en X y en Y (2.10.3, p. 60 y 61 del PDF).
//!
//! - **Flexible** (2.10.3.2): una lámina metálica acanalada, si el sistema es de pórticos de
//!   acero arriostrados o de muros de corte (condición 1). El libro no dice si una lámina
//!   lleva concreto: se declara en «diafragmas». Si el nivel tiene riostras en su plano o vigas
//!   diagonales trabaja como una cercha y la condición no basta: decide la ecuación 13.
//! - **Flexible por la excepción** (2.10.3.2.1): δMD / ΔPD > 2 con el caso estático, en las
//!   dos lecturas de `diafragma_flecha`. Si una pasa de 2 y la otra no, no se decide.
//! - **Rígido** (2.10.3.3): losa de concreto, relación de aspecto de 3 o menos, sin esquina
//!   reentrante (H-2), sin discontinuidad del diafragma (H-3) y con un sistema sin desfase
//!   fuera del plano (H-4) ni elementos no paralelos (H-5).
//! - **Semirrígido** (2.10.3.1) en todo lo demás, que es lo que dice el Código cuando el
//!   diafragma no se clasifica como rígido ni como flexible.

use serde::Serialize;

use super::diafragma_flecha::{medir, Ecuacion13};
use super::entrada::Proyecto;
use super::irregularidades::{CERCA_DEL_LIMITE, HAY, NO_HAY};
use super::pasos::{cita, Cita, Registro};
use super::peso::normal;
use super::planta::Geometria;
use super::sin_losa::{arriostramiento_en_el_plano, nudos_de};
use super::{Direccion, DIRECCIONES};
use crate::etabs::{Etabs, Sismica};

pub const FLEXIBLE: &str = "flexible";
pub const RIGIDO: &str = "rígido";
pub const SEMIRRIGIDO: &str = "semirrígido";
const SEMI: Cita = cita("2.10.3.1", "", 60);
const LAMINA: Cita = cita("2.10.3.2", "condición 1", 60);
const EXCEPCION: Cita = cita("2.10.3.2.1", "ecuación 13", 61);
const LOSA: Cita = cita("2.10.3.3", "", 61);
/// Límites de 2.10.3.2.1 y de 2.10.3.3.
const COCIENTE_FLEXIBLE: f64 = 2.0;
const ASPECTO_RIGIDO: f64 = 3.0;

/// De qué está hecho el sistema de la Tabla 11, por su clave y su nombre.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ClaseDeSistema {
    pub muros: bool,
    /// Tiene columnas que son del sistema: pórticos, duales y columnas en voladizo.
    pub porticos: bool,
    pub arriostrado: bool,
}

impl ClaseDeSistema {
    pub(super) fn de(id: &str, nombre: &str) -> Self {
        let nombre = nombre.to_lowercase();
        Self {
            muros: nombre.contains("muros"),
            porticos: !id.trim().to_uppercase().starts_with("M-"),
            arriostrado: nombre.contains("arriostr"),
        }
    }

    /// La condición 1 de 2.10.3.2: pórticos de acero arriostrados o muros de corte.
    fn admite_lamina_flexible(self, id: &str) -> bool {
        let id = id.trim().to_uppercase();
        id.starts_with("M-") || id.starts_with("PA-")
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Diafragma {
    pub nivel: String,
    pub direccion: &'static str,
    pub con_losa: bool,
    /// «flexible», «rígido» o «semirrígido».
    pub clase: &'static str,
    /// La regla que decide y sus números.
    pub por_que: String,
    /// Largo entre ancho de la planta; `None` en un nivel sin losa.
    pub relacion_de_aspecto: Option<f64>,
    pub ecuacion_13: Option<Ecuacion13>,
    /// El motivo de lo declarado en «diafragmas», si decidió.
    pub declarado: Option<String>,
    pub cita: Cita,
}

/// Lo que ya se sabe de las irregularidades que impiden el diafragma rígido.
pub(super) struct Condiciones<'a> {
    /// Los niveles con esquina reentrante.
    pub con_entrante: &'a [String],
    pub h2: &'static str,
    pub h3: &'static str,
    pub h4: &'static str,
    pub h5: &'static str,
}

pub(super) struct Entrada<'a> {
    pub p: &'a Proyecto,
    pub e: &'a Etabs,
    pub g: &'a Sismica,
    pub geo: &'a Geometria<'a>,
    pub sistema: (&'a str, ClaseDeSistema),
    /// Casos estáticos de X y de Y, si hay uno solo de cada uno.
    pub estaticos: [Option<&'a str>; 2],
}

fn decidir(x: &mut Diafragma, clase: &'static str, cita: Cita, por_que: String) {
    x.clase = clase;
    x.cita = cita;
    x.por_que = por_que;
}

/// Lo que dice la ecuación 13: `Some(true)` si todas las lecturas pasan de 2, `Some(false)`
/// si ninguna, `None` si no coinciden o no se midió.
fn por_la_ecuacion(
    e13: Option<&Ecuacion13>,
    donde: &str,
    r: &mut Registro,
) -> (Option<bool>, String) {
    let Some(e13) = e13 else {
        return (
            None,
            "La ecuación 13 no se pudo medir: faltan los desplazamientos del caso \
                       estático en los nudos del nivel, o hay menos de tres líneas de nudos."
                .to_owned(),
        );
    };
    let lecturas: Vec<String> = e13
        .lecturas()
        .map(|f| {
            format!(
                "entre {}, δMD / ΔPD = {:.3} / {:.3} mm = {:.4}",
                f.entre, f.deflexion_mm, f.promedio_mm, f.cociente
            )
        })
        .collect();
    for f in e13.lecturas() {
        if (f.cociente / COCIENTE_FLEXIBLE - 1.0).abs() <= CERCA_DEL_LIMITE {
            r.avisar(format!(
                "Diafragma de {donde}: δMD / ΔPD = {:.4} entre {}, a menos del 2 % del límite de \
                 {COCIENTE_FLEXIBLE}. El resultado cambia de lado con una diferencia muy pequeña.",
                f.cociente, f.entre
            ));
        }
    }
    let pasan = e13
        .lecturas()
        .filter(|f| f.cociente > COCIENTE_FLEXIBLE)
        .count();
    let todas = e13.lecturas().count();
    let dicho = format!(
        "Ecuación 13 con el caso «{}»: {}.",
        e13.caso,
        lecturas.join("; ")
    );
    match pasan {
        0 => (Some(false), dicho),
        k if k == todas => (Some(true), dicho),
        _ => (
            None,
            format!(
                "{dicho} Una lectura pasa de {COCIENTE_FLEXIBLE} y la otra no: el Código no dice \
             entre qué puntos se mide y no se decide."
            ),
        ),
    }
}

impl Entrada<'_> {
    fn medir(&self, piso: &str, nudos: &[String], d: Direccion) -> Option<Ecuacion13> {
        let machones = self.g.machones.as_deref().unwrap_or(&[]);
        medir(
            self.geo,
            (self.estaticos[d.indice()]?, d),
            nudos,
            machones,
            piso,
        )
    }

    /// El diafragma de un nivel en una dirección. `de_losa` trae lo que hace falta para la regla
    /// del rígido: la relación de aspecto y lo que la impide, si se sabe.
    fn clasificar(
        &self,
        piso: &str,
        d: Direccion,
        nudos: &[String],
        de_losa: Option<(f64, Result<(), (bool, String)>)>,
        r: &mut Registro,
    ) -> Diafragma {
        let declarado = self.p.diafragma_de(piso);
        let donde = format!("«{piso}» en {}", d.letra());
        let e13 = self.medir(piso, nudos, d);
        let (por_ecuacion, de_la_ecuacion) = por_la_ecuacion(e13.as_ref(), &donde, r);
        let mut resultado = Diafragma {
            nivel: piso.to_owned(),
            direccion: d.letra(),
            con_losa: de_losa.is_some(),
            clase: SEMIRRIGIDO,
            por_que: String::new(),
            relacion_de_aspecto: de_losa.as_ref().map(|x| x.0),
            ecuacion_13: e13,
            declarado: None,
            cita: SEMI,
        };
        if let Some((clase, motivo)) =
            declarado.and_then(|x| Some((x.clase.as_deref()?, &x.motivo)))
        {
            let (clase, cita) = match clase {
                "flexible" => (FLEXIBLE, EXCEPCION),
                "rigido" => (RIGIDO, LOSA),
                _ => (SEMIRRIGIDO, SEMI),
            };
            decidir(
                &mut resultado,
                clase,
                cita,
                format!(
                    "Declarado en «diafragmas»: {}. {de_la_ecuacion}",
                    motivo.trim()
                ),
            );
            resultado.declarado = Some(motivo.trim().to_owned());
            return resultado;
        }
        if let Some(lamina) = declarado.filter(|x| x.lamina_metalica) {
            let [riostras, diagonales] = arriostramiento_en_el_plano(self.g, piso);
            let admite = self.sistema.1.admite_lamina_flexible(self.sistema.0);
            resultado.declarado = Some(lamina.motivo.trim().to_owned());
            if admite && riostras + diagonales == 0 {
                decidir(
                    &mut resultado,
                    FLEXIBLE,
                    LAMINA,
                    format!(
                        "Lámina metálica acanalada, declarada ({}), con un sistema {} de muros de \
                     corte o de pórticos de acero arriostrados, y sin riostras en su plano: \
                     2.10.3.2, condición 1.",
                        lamina.motivo.trim(),
                        self.sistema.0
                    ),
                );
                return resultado;
            }
            let estorbo = if admite {
                let aviso = format!(
                    "El nivel «{piso}» se declara de lámina metálica, pero tiene {riostras} \
                     riostras en su plano y {diagonales} vigas diagonales: trabaja como una \
                     cercha horizontal y la condición 1 de 2.10.3.2 no basta por sí sola. Decide \
                     la cuenta de 2.10.3.2.1 (ecuación 13)."
                );
                // Una vez por nivel, no una por dirección.
                if d.indice() == 0 {
                    r.avisar(aviso.clone());
                }
                aviso
            } else {
                format!(
                    "Lámina metálica declarada, pero el sistema {} no es de muros de corte ni de \
                     pórticos de acero arriostrados: no cumple la condición 1 de 2.10.3.2.",
                    self.sistema.0
                )
            };
            match por_ecuacion {
                Some(true) => decidir(&mut resultado, FLEXIBLE, EXCEPCION, format!("{estorbo} {de_la_ecuacion}")),
                _ => decidir(&mut resultado, SEMIRRIGIDO, SEMI, format!(
                    "{estorbo} {de_la_ecuacion} No se demuestra que sea flexible: queda semirrígido."
                )),
            }
            return resultado;
        }
        match (de_losa, por_ecuacion) {
            (_, Some(true)) => decidir(
                &mut resultado,
                FLEXIBLE,
                EXCEPCION,
                format!(
                    "{de_la_ecuacion} Pasa de {COCIENTE_FLEXIBLE} en todas las lecturas: se puede \
                 idealizar como flexible."
                ),
            ),
            (Some((aspecto, Ok(()))), _) => decidir(
                &mut resultado,
                RIGIDO,
                LOSA,
                format!(
                "Losa de concreto con relación de aspecto {aspecto:.4}, que no pasa de \
                 {ASPECTO_RIGIDO}, sin esquina reentrante ni discontinuidad del diafragma, y con \
                 un sistema sin desfase fuera del plano ni elementos no paralelos. {de_la_ecuacion}"
            ),
            ),
            (Some((aspecto, Err((_, impide)))), _) => decidir(
                &mut resultado,
                SEMIRRIGIDO,
                SEMI,
                format!(
                    "No se puede idealizar como rígido (2.10.3.3): {impide}. Relación de aspecto \
                 {aspecto:.4}. {de_la_ecuacion} Sin ser rígido ni flexible, es semirrígido."
                ),
            ),
            (None, _) => decidir(
                &mut resultado,
                SEMIRRIGIDO,
                SEMI,
                format!(
                "El nivel no tiene losa y el libro no dice de qué es su cubierta: declárela en \
                 «diafragmas». {de_la_ecuacion} Mientras no se clasifique, es semirrígido y su \
                 torsión accidental se suma."
            ),
            ),
        }
        resultado
    }

    /// Los niveles sin losa que tienen barras o están declarados, de abajo arriba.
    pub(super) fn de_cubiertas(&self, r: &mut Registro) -> Vec<Diafragma> {
        let con_losa = |piso: &str| {
            self.geo
                .plantas
                .iter()
                .any(|p| normal(&p.piso) == normal(piso))
        };
        let mut salida = Vec::new();
        for (piso, _) in self.e.stories.iter().rev().filter(|(p, _)| !con_losa(p)) {
            let nudos = nudos_de(self.g, piso);
            if nudos.is_empty() && self.p.diafragma_de(piso).is_none() {
                continue;
            }
            salida.extend(DIRECCIONES.map(|d| self.clasificar(piso, d, &nudos, None, r)));
        }
        salida
    }

    /// Los niveles con losa, de abajo arriba.
    pub(super) fn de_losas(&self, c: &Condiciones, r: &mut Registro) -> Vec<Diafragma> {
        let mut salida = Vec::new();
        for planta in &self.geo.plantas {
            let lados = [planta.x[1] - planta.x[0], planta.y[1] - planta.y[0]];
            let aspecto = lados[0].max(lados[1]) / lados[0].min(lados[1]);
            if (aspecto / ASPECTO_RIGIDO - 1.0).abs() <= CERCA_DEL_LIMITE {
                r.avisar(format!(
                    "Diafragma de «{}»: su relación de aspecto es {aspecto:.4} ({} m entre {} m), \
                     a menos del 2 % del límite de {ASPECTO_RIGIDO} de 2.10.3.3. El resultado \
                     cambia de lado con una diferencia muy pequeña.",
                    planta.piso,
                    lados[0].max(lados[1]),
                    lados[0].min(lados[1])
                ));
            }
            let tipos = |tipo: &str| {
                let suya = |a: &crate::etabs::AreaAsignada| {
                    normal(&a.piso) == normal(&planta.piso) && a.tipo == tipo
                };
                self.g.areas.iter().any(suya)
            };
            let mut impiden: Vec<String> = Vec::new();
            let mut sin_saber: Vec<&str> = Vec::new();
            if !tipos("Slab") {
                if tipos("Deck") {
                    sin_saber.push(
                        "si la lámina del nivel lleva losa de concreto (el libro solo dice «Deck»)",
                    );
                } else {
                    sin_saber
                        .push("de qué es la losa (falta «Area Assignments - Section Properties»)");
                }
            }
            if aspecto > ASPECTO_RIGIDO {
                impiden.push(format!(
                    "la relación de aspecto, {aspecto:.4}, pasa de {ASPECTO_RIGIDO}"
                ));
            }
            if c.con_entrante
                .iter()
                .any(|p| normal(p) == normal(&planta.piso))
            {
                impiden.push("tiene esquina reentrante (H-2)".to_owned());
            } else if c.h2 != NO_HAY && c.h2 != HAY {
                sin_saber.push("la esquina reentrante (H-2)");
            }
            let globales = [
                (c.h3, "discontinuidad del diafragma (H-3)"),
                (c.h4, "desfase fuera del plano (H-4)"),
                (c.h5, "sistema no paralelo (H-5)"),
            ];
            for (estado, nombre) in globales {
                match estado {
                    HAY => impiden.push(format!("hay {nombre}")),
                    NO_HAY => {}
                    _ => sin_saber.push(nombre),
                }
            }
            let veredicto = if !impiden.is_empty() {
                Err((true, impiden.join("; ")))
            } else if !sin_saber.is_empty() {
                Err((
                    false,
                    format!("no se pudo comprobar {}", sin_saber.join(", ")),
                ))
            } else {
                Ok(())
            };
            for d in DIRECCIONES {
                let de_losa = Some((aspecto, veredicto.clone()));
                salida.push(self.clasificar(&planta.piso, d, &planta.de_la_planta, de_losa, r));
            }
        }
        salida
    }
}

/// Si el diafragma del nivel es flexible en las dos direcciones.
pub(super) fn es_flexible(diafragmas: &[Diafragma], piso: &str) -> bool {
    let mut suyos = diafragmas
        .iter()
        .filter(|x| normal(&x.nivel) == normal(piso))
        .peekable();
    suyos.peek().is_some() && suyos.all(|x| x.clase == FLEXIBLE)
}
