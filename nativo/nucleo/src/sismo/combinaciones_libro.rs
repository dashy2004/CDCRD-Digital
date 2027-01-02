//! Contraste de las combinaciones del libro con las que pide el Código, una por una y enteras.
//!
//! Una combinación con sismo concuerda si, a la vez: lleva todas las cargas muertas declaradas
//! con un mismo factor, ese factor es el de la combinación 6 (1.2 + 0.2·SDS) o el de la 7
//! (0.9 − 0.2·SDS) y corresponde a que lleve o no otras cargas, y el sismo va con una dirección
//! al 100 % y la otra al 30 % (2.10.7.1.1), las dos con ρ o las dos con Ω0. Sin Ev solo vale en
//! la 7 y en la 9, y solo para la interfaz entre el suelo y la estructura (2.10.6.3.1, p. 72 del
//! PDF). Cada desacuerdo se dice con su razón.

use serde::Serialize;

use super::combinaciones::FactoresDelCaso;
use super::pasos::n;
use super::peso::TOLERANCIA;

const MUERTA_QUE_CARGA: f64 = 1.2;
const MUERTA_QUE_DESCARGA: f64 = 0.9;

/// Una combinación del libro que lleva un caso espectral, y cómo se lee.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ComboDelLibro {
    pub nombre: String,
    /// Si nombra a otras combinaciones, que se abrieron para leer sus casos.
    pub anidada: bool,
    /// Caso, factor y qué papel hace en la combinación; `None` si no es muerta ni sismo.
    pub terminos: Vec<(String, f64, Option<String>)>,
    /// A qué combinación del Código corresponde; `None` si no corresponde a ninguna.
    pub lectura: Option<String>,
    pub concuerda: bool,
    /// Por qué no concuerda; vacío si concuerda.
    pub desacuerdos: Vec<String>,
    /// Cuál de las que el Código pide cubre: la 6 o la 7, con X (0) o con Y (1) al 100 %.
    #[serde(skip)]
    pub(super) cubre: Option<(u8, usize)>,
    /// Si lleva las dos direcciones al 100 %: cubre también la otra, y cubre de más.
    #[serde(skip)]
    pub(super) las_dos_al_100: bool,
}

/// Lo que hace falta para leer una combinación.
pub(super) struct Esperado<'a> {
    /// Casos de carga muerta con su factor declarado.
    pub muertas: Vec<(&'a str, f64)>,
    /// 1.2 + 0.2·SDS y 0.9 − 0.2·SDS.
    pub carga: f64,
    pub descarga: f64,
    /// Un elemento por dirección con factor de escala calculado, X primero.
    pub casos: &'a [FactoresDelCaso],
    /// El factor declarado de cada caso espectral, que el libro tiene que llevar dentro.
    pub declarados: [f64; 2],
}

/// Índice de dirección de una combinación que lleva las dos al 100 %.
const LAS_DOS: usize = 2;

fn cerca(a: f64, b: f64) -> bool {
    b != 0.0 && (a / b - 1.0).abs() <= TOLERANCIA
}

impl Esperado<'_> {
    pub fn leer(&self, nombre: &str, anidada: bool, abierta: &[(String, f64)]) -> ComboDelLibro {
        let mut desacuerdos = Vec::new();
        let es_sismo = |caso: &str| self.casos.iter().any(|c| c.caso == caso);
        let es_muerta = |caso: &str| self.muertas.iter().any(|(m, _)| *m == caso);
        let lleva_otras = abierta
            .iter()
            .any(|(caso, f)| *f != 0.0 && !es_sismo(caso) && !es_muerta(caso));
        let tipo = self.tipo_por_la_muerta(abierta, lleva_otras, &mut desacuerdos);
        let sismo = self.sismo(abierta, &mut desacuerdos);
        let papel_de = |caso: &str| {
            if es_muerta(caso) {
                Some("carga muerta".to_owned())
            } else if es_sismo(caso) {
                Some("sismo espectral".to_owned())
            } else {
                None
            }
        };
        let terminos = abierta
            .iter()
            .map(|(caso, f)| (caso.clone(), *f, papel_de(caso)))
            .collect();
        // Las de esfuerzos admisibles de 2.4.3.1.2 tienen otra forma: se prueban si no es la 6
        // ni la 7.
        let admisible = if desacuerdos.is_empty() {
            None
        } else {
            self.admisible(abierta)
        };
        if admisible.is_some() {
            desacuerdos.clear();
        }
        let concuerda = desacuerdos.is_empty();
        let (mut lectura, mut cubre) = (None, None);
        let mut las_dos_al_100 = false;
        if let Some((numero, direccion)) = admisible {
            let de_donde = if numero > 10 {
                "con Ω0 (2.4.3.1.3), que no se reconoce entre las que se contrastan"
            } else {
                "(2.4.3.1.2)"
            };
            lectura = Some(format!(
                "combinación {numero} de esfuerzos admisibles {de_donde}, {} al 100 %",
                ["X", "Y"][direccion]
            ));
        }
        if let (true, Some((numero, sin_ev)), Some((direccion, con_omega))) =
            (concuerda, tipo, sismo)
        {
            let en_el_codigo = if con_omega { numero + 2 } else { numero };
            let ev = if sin_ev {
                ", con Ev = 0: solo para la interfaz entre el suelo y la estructura (2.10.6.3.1)"
            } else {
                ""
            };
            let sola = if numero == 6 && !lleva_otras {
                ", sin otras cargas"
            } else {
                ""
            };
            las_dos_al_100 = direccion == LAS_DOS;
            let cual = match direccion {
                LAS_DOS => "X e Y al 100 %, que cubre de más: 2.10.7.1.1 pide el 100 % de una y \
                            el 30 % de la otra"
                    .to_owned(),
                una => format!("{} al 100 %", ["X", "Y"][una]),
            };
            lectura = Some(format!("combinación {en_el_codigo}, {cual}{ev}{sola}"));
            cubre = (!sin_ev && !con_omega).then_some((numero, direccion.min(1)));
        }
        ComboDelLibro {
            nombre: nombre.to_owned(),
            anidada,
            terminos,
            lectura,
            concuerda,
            desacuerdos,
            cubre,
            las_dos_al_100,
        }
    }

    /// 6 o 7 según el factor común de las cargas muertas, y si va sin Ev.
    fn tipo_por_la_muerta(
        &self,
        abierta: &[(String, f64)],
        lleva_otras: bool,
        desacuerdos: &mut Vec<String>,
    ) -> Option<(u8, bool)> {
        let mut factores = Vec::with_capacity(self.muertas.len());
        for (caso, declarado) in &self.muertas {
            match abierta.iter().find(|(c, _)| c == caso) {
                Some((_, f)) if *declarado != 0.0 => factores.push((*caso, f / declarado)),
                _ => desacuerdos.push(format!("no lleva la carga muerta «{caso}»")),
            }
        }
        if factores.len() < self.muertas.len() {
            return None;
        }
        let (_, primero) = *factores.first()?;
        if factores.iter().any(|(_, f)| !cerca(*f, primero)) {
            let lista: Vec<String> = factores
                .iter()
                .map(|(caso, f)| format!("{caso} {}", n(*f)))
                .collect();
            desacuerdos.push(format!(
                "las cargas muertas no llevan el mismo factor: {}",
                lista.join(", ")
            ));
            return None;
        }
        let (carga, descarga) = (self.carga, self.descarga);
        if cerca(primero, carga) {
            return Some((6, false));
        }
        if cerca(primero, descarga) || cerca(primero, MUERTA_QUE_DESCARGA) {
            if lleva_otras {
                desacuerdos.push(format!(
                    "lleva otras cargas además de la muerta y el sismo, como la 6, y su carga \
                     muerta va con {}, que es de la 7; con ellas corresponde 1.2 + 0.2·SDS = {}",
                    n(primero),
                    n(carga)
                ));
                return None;
            }
            return Some((7, !cerca(primero, descarga)));
        }
        desacuerdos.push(if cerca(primero, MUERTA_QUE_CARGA) {
            format!(
                "la carga muerta va con 1.2, sin Ev: 2.10.6.3.1 solo permite Ev = 0 en las \
                 combinaciones 7 y 9; corresponde 1.2 + 0.2·SDS = {}",
                n(carga)
            )
        } else {
            format!(
                "la carga muerta va con {}, que no es 1.2 + 0.2·SDS = {} ni 0.9 − 0.2·SDS = {}",
                n(primero),
                n(carga),
                n(descarga)
            )
        });
        None
    }

    /// Qué dirección va al 100 % y si los factores llevan Ω0 en vez de ρ.
    fn sismo(
        &self,
        abierta: &[(String, f64)],
        desacuerdos: &mut Vec<String>,
    ) -> Option<(usize, bool)> {
        let [x, y] = self.casos else {
            desacuerdos.push(
                "no se pudo comprobar el sismo: falta el factor de escala de alguna dirección"
                    .to_owned(),
            );
            return None;
        };
        let del_libro = |caso: &str| {
            let suyo = abierta.iter().find(|(c, _)| c == caso);
            suyo.map_or(0.0, |(_, f)| f.abs())
        };
        let (a, b) = (del_libro(&x.caso), del_libro(&y.caso));
        let [fx, fy] = self.declarados;
        let lecturas = [
            (0, false, x.al_100 * fx, y.al_30 * fy),
            (1, false, x.al_30 * fx, y.al_100 * fy),
            (0, true, x.con_omega_al_100 * fx, y.con_omega_al_30 * fy),
            (1, true, x.con_omega_al_30 * fx, y.con_omega_al_100 * fy),
        ];
        let hallada = lecturas
            .iter()
            .find(|(_, _, ex, ey)| cerca(a, *ex) && cerca(b, *ey));
        if let Some((direccion, con_omega, _, _)) = hallada {
            return Some((*direccion, *con_omega));
        }
        // Las dos al 100 % cubren de más: no es un desacuerdo.
        if cerca(a, lecturas[0].2) && cerca(b, lecturas[1].3) {
            return Some((LAS_DOS, false));
        }
        let (_, _, x100, y30) = lecturas[0];
        let (_, _, x30, y100) = lecturas[1];
        desacuerdos.push(if a == 0.0 || b == 0.0 {
            let falta = if a == 0.0 { &x.caso } else { &y.caso };
            format!("no lleva «{falta}»: falta el 30 % de la dirección ortogonal (2.10.7.1.1)")
        } else if cerca(a, x30) && cerca(b, y30) {
            "las dos direcciones van al 30 %: ninguna va al 100 %".to_owned()
        } else {
            format!(
                "el sismo va con {} de «{}» y {} de «{}»; corresponden {} y {} con X al 100 %, o \
                 {} y {} con Y al 100 % (ρ × escala, con el factor declarado del caso dentro)",
                n(a),
                x.caso,
                n(b),
                y.caso,
                n(x100),
                n(y30),
                n(x30),
                n(y100)
            )
        });
        None
    }
}

/// Las combinaciones que el Código pide y ninguna del libro cubre: la 6 y la 7, cada una con
/// cada dirección al 100 %.
impl Esperado<'_> {
    /// Si es una combinación de esfuerzos admisibles con sismo (2.4.3.1.2, p. 29 del PDF):
    /// 8) 1.0·D + 0.7·Ev + 0.7·Eh; 9) 1.0·D + 0.525·Ev + 0.75·L + 0.525·Eh; 10) 0.6·D − 0.7·Ev +
    /// 0.7·Eh. Devuelve su número y la dirección que va al 100 %.
    fn admisible(&self, abierta: &[(String, f64)]) -> Option<(u8, usize)> {
        let [x, y] = self.casos else {
            return None;
        };
        let ev = self.carga - MUERTA_QUE_CARGA;
        let formas = [
            (8, 1.0 + 0.7 * ev, 0.7),
            (9, 1.0 + 0.525 * ev, 0.525),
            (10, 0.6 - 0.7 * ev, 0.7),
        ];
        let del_libro = |caso: &str| {
            let suyo = abierta.iter().find(|(c, _)| c == caso);
            suyo.map_or(0.0, |(_, f)| f.abs())
        };
        let (a, b) = (del_libro(&x.caso), del_libro(&y.caso));
        let [fx, fy] = self.declarados;
        formas
            .into_iter()
            .find_map(|(numero, de_muerta, de_sismo)| {
                let con_la_muerta = self.muertas.iter().all(|(caso, declarado)| {
                    let suyo = abierta.iter().find(|(c, _)| c == caso);
                    suyo.is_some_and(|(_, f)| cerca(f / declarado, de_muerta))
                });
                if !con_la_muerta {
                    return None;
                }
                // Con ρ son la 8, la 9 y la 10; con Ω0, la 11, la 12 y la 13 (2.4.3.1.3).
                let con_rho = [x.al_100, x.al_30, y.al_100, y.al_30];
                let con_omega = [
                    x.con_omega_al_100,
                    x.con_omega_al_30,
                    y.con_omega_al_100,
                    y.con_omega_al_30,
                ];
                [(numero, con_rho), (numero + 3, con_omega)]
                    .into_iter()
                    .find_map(|(cual, [x100, x30, y100, y30])| {
                        let va = |de_x: f64, de_y: f64| {
                            cerca(a, de_sismo * de_x * fx) && cerca(b, de_sismo * de_y * fy)
                        };
                        match (va(x100, y30), va(x30, y100)) {
                            (true, _) => Some((cual, 0)),
                            (_, true) => Some((cual, 1)),
                            _ => None,
                        }
                    })
            })
    }
}

pub(super) fn sin_cubrir(del_libro: &[ComboDelLibro]) -> Vec<String> {
    let pedidas = [(6, 0), (6, 1), (7, 0), (7, 1)];
    pedidas
        .into_iter()
        .filter(|pedida| {
            let la_cubre = |c: &ComboDelLibro| {
                c.cubre == Some(*pedida)
                    || (c.las_dos_al_100 && c.cubre.is_some_and(|x| x.0 == pedida.0))
            };
            !del_libro.iter().any(la_cubre)
        })
        .map(|(numero, d)| format!("la {numero} con {} al 100 %", ["X", "Y"][d]))
        .collect()
}
