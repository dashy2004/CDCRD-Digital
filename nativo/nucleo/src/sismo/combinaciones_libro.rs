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
        let concuerda = desacuerdos.is_empty();
        let (mut lectura, mut cubre) = (None, None);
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
            lectura = Some(format!(
                "combinación {en_el_codigo}, {} al 100 %{ev}{sola}",
                ["X", "Y"][direccion]
            ));
            cubre = (!sin_ev && !con_omega).then_some((numero, direccion));
        }
        ComboDelLibro {
            nombre: nombre.to_owned(),
            anidada,
            terminos,
            lectura,
            concuerda,
            desacuerdos,
            cubre,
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
        let (_, _, x100, y30) = lecturas[0];
        let (_, _, x30, y100) = lecturas[1];
        desacuerdos.push(if a == 0.0 || b == 0.0 {
            let falta = if a == 0.0 { &x.caso } else { &y.caso };
            format!("no lleva «{falta}»: falta el 30 % de la dirección ortogonal (2.10.7.1.1)")
        } else if cerca(a, x30) && cerca(b, y30) {
            "las dos direcciones van al 30 %: ninguna va al 100 %".to_owned()
        } else if cerca(a, x100) && cerca(b, y100) {
            "las dos direcciones van al 100 %: 2.10.7.1.1 pide el 100 % de una y el 30 % de la otra"
                .to_owned()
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
pub(super) fn sin_cubrir(del_libro: &[ComboDelLibro]) -> Vec<String> {
    let pedidas = [(6, 0), (6, 1), (7, 0), (7, 1)];
    pedidas
        .into_iter()
        .filter(|pedida| !del_libro.iter().any(|c| c.cubre == Some(*pedida)))
        .map(|(numero, d)| format!("la {numero} con {} al 100 %", ["X", "Y"][d]))
        .collect()
}
