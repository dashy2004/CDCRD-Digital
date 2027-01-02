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

pub(super) use super::clase_de_sistema::ClaseDeSistema;
pub(super) use super::diafragma_declarado::{de_las_declaraciones, es_flexible};
use super::diafragma_flecha::{medir, Ecuacion13};
use super::diafragma_lecturas::{por_la_ecuacion, COCIENTE_FLEXIBLE};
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
pub(super) const EXCEPCION: Cita = cita("2.10.3.2.1", "ecuación 13", 61);
const LOSA: Cita = cita("2.10.3.3", "", 61);
/// Límites de 2.10.3.2.1 y de 2.10.3.3.
const ASPECTO_RIGIDO: f64 = 3.0;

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
    /// Si la clase quedó sin decidir: nadie la declara y la ecuación 13 no se pudo medir o sus
    /// lecturas no coinciden. Entonces «semirrígido» es solo lo que dice el Código por defecto.
    pub sin_decidir: bool,
    /// Por qué no se aceptó la clase declarada, si no se aceptó: una declaración de «flexible»
    /// se contrasta siempre con la ecuación 13.
    pub declaracion_rechazada: Option<String>,
    /// Si no se aceptó porque la ecuación 13 no se pudo medir o no decide, y no porque dé menos.
    pub declaracion_sin_medir: bool,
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

/// De una losa: su relación de aspecto y, si no puede ser rígida, si es porque algo lo impide
/// (`true`) o porque no se pudo comprobar, con el texto.
type DeLosa = (f64, Result<(), (bool, String)>);

fn decidir(x: &mut Diafragma, clase: &'static str, cita: Cita, por_que: String) {
    x.clase = clase;
    x.cita = cita;
    x.por_que = por_que;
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
        de_losa: Option<DeLosa>,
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
            sin_decidir: false,
            declaracion_rechazada: None,
            declaracion_sin_medir: false,
            cita: SEMI,
        };
        let de_clase = declarado.and_then(|x| Some((x.clase_en(d.indice())?, x.motivo.trim())));
        if let Some((clase, motivo)) = de_clase {
            resultado.declarado = Some(motivo.to_owned());
            // Fuera de la lámina metálica de 2.10.3.2, flexible solo si se demuestra (2.10.3.2.1).
            let confirmado = por_ecuacion == Some(true);
            let es_lamina = declarado.is_some_and(|x| x.lamina_metalica);
            match clase {
                "flexible" if confirmado => {
                    let dicho = format!(
                        "Declarado flexible ({motivo}), y la ecuación 13 lo confirma. {de_la_ecuacion}"
                    );
                    decidir(&mut resultado, FLEXIBLE, EXCEPCION, dicho);
                    return resultado;
                }
                "flexible" if es_lamina => {}
                "flexible" => {
                    resultado.declaracion_sin_medir = por_ecuacion.is_none();
                    resultado.declaracion_rechazada = Some(format!(
                        "se declara flexible ({motivo}) y {}. {de_la_ecuacion} Fuera de la lámina \
                         metálica de 2.10.3.2, un diafragma solo es flexible si se demuestra que \
                         δMD / ΔPD pasa de 2 (2.10.3.2.1)",
                        if por_ecuacion.is_none() {
                            "la ecuación 13 no se pudo medir o sus lecturas no coinciden"
                        } else {
                            "la ecuación 13 no pasa de 2"
                        }
                    ));
                }
                otra => {
                    let (clase, cita) = if otra == "rigido" {
                        (RIGIDO, LOSA)
                    } else {
                        (SEMIRRIGIDO, SEMI)
                    };
                    if otra == "rigido" && d.indice() == 0 {
                        r.avisar(format!(
                            "El diafragma de «{piso}» se declara rígido ({motivo}) y se acepta \
                             así: no se contrastó con las condiciones de 2.10.3.3."
                        ));
                    }
                    let dicho = format!("Declarado en «diafragmas»: {motivo}. {de_la_ecuacion}");
                    decidir(&mut resultado, clase, cita, dicho);
                    return resultado;
                }
            }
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
        // El programa no pasa un nivel a flexible por su cuenta: hace falta declararlo. Si la
        // medida pasa de 2, se avisa y el nivel conserva su CIT y su torsión.
        let pasa = if por_ecuacion == Some(true) {
            {
                r.avisar(format!(
                    "Diafragma de {donde}: la ecuación 13 pasa de {COCIENTE_FLEXIBLE} y nadie lo \
                     declara flexible. Se trata como no flexible: conserva su CIT y su torsión \
                     accidental. Si lo es, declárelo en «diafragmas» con «clase» y su «motivo»."
                ));
            }
            " La medida pasa de 2, pero sin declararlo no se trata como flexible."
        } else {
            ""
        };
        let de_la_ecuacion = format!("{de_la_ecuacion}{pasa}");
        match (de_losa, por_ecuacion) {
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

    /// Los niveles con losa declarados flexibles, con lo que dice la ecuación 13, antes del giro.
    pub(super) fn de_losas_declaradas_flexibles(&self, r: &mut Registro) -> Vec<Diafragma> {
        let mut salida = Vec::new();
        for planta in &self.geo.plantas {
            let Some(declarado) = self.p.diafragma_de(&planta.piso) else {
                continue;
            };
            let lados = [planta.x[1] - planta.x[0], planta.y[1] - planta.y[0]];
            let aspecto = lados[0].max(lados[1]) / lados[0].min(lados[1]);
            for d in DIRECCIONES {
                if declarado.clase_en(d.indice()) == Some("flexible") {
                    let aparte = "la regla del rígido se evalúa con las irregularidades".to_owned();
                    let de_losa = Some((aspecto, Err((false, aparte))));
                    salida.push(self.clasificar(&planta.piso, d, &planta.de_la_planta, de_losa, r));
                }
            }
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
