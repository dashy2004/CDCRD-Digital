//! Reacciones en la base: una fila por caso asignado, el total de las cargas de gravedad, el
//! factor declarado de cada caso y lo que queda sin papel.

use super::super::numeros::{fijo, lista};
use super::super::piezas::Columna;
use super::super::Generador;
use super::{enumerar, maximo, Edificio};
use crate::bloques::{casos_para, clase_de, como_declarar, en_mapa, tipo_de, Clase, Papel};
use crate::docx::Alineacion::{Centro, Izquierda};
use crate::etabs::Reaccion;

/// Papeles que un edificio suele tener; el sismo estático puede no estar.
const HABITUALES: [Papel; 5] = [
    Papel::Muerta,
    Papel::Viva,
    Papel::VivaTecho,
    Papel::EspectralX,
    Papel::EspectralY,
];
/// Papeles cuyos casos se suman: las cargas de gravedad, que actúan a la vez. El viento y el sismo
/// son alternativas, y un caso espectral no tiene signo.
const SUMABLES: [Papel; 3] = [Papel::Muerta, Papel::Viva, Papel::VivaTecho];
const ESPECTRALES: [Papel; 2] = [Papel::EspectralX, Papel::EspectralY];
/// Reacción, en ton, hasta la que un caso no carga la base: es la mitad de la última cifra de la
/// tabla, que con dos decimales la escribe «0.00». Deja fuera el ruido numérico del análisis.
const REACCION_NULA: f64 = 0.005;

type Componente = fn(&Reaccion) -> f64;

fn fx(r: &Reaccion) -> f64 {
    r.fx
}

fn fy(r: &Reaccion) -> f64 {
    r.fy
}

fn fz(r: &Reaccion) -> f64 {
    r.fz
}

/// En el orden de las columnas.
const COMPONENTES: [Componente; 3] = [fx, fy, fz];
const NOMBRES: [&str; 3] = ["FX", "FY", "FZ"];

impl Generador<'_> {
    pub(super) fn reacciones(&mut self, ed: &Edificio) {
        let casos = casos_de_la_tabla(ed);
        let filas = filas_de_reacciones(ed);
        let unidad = ed.s.fuerza().unidad;
        let titulos = ["|FX|", "|FY|", "FZ"].map(|f| format!("{f} ({unidad})"));
        let columnas: [Columna; 5] = [
            ("Caso", 2.6, Izquierda),
            ("Tipo", 5.0, Izquierda),
            (&titulos[0], 3.2, Centro),
            (&titulos[1], 3.2, Centro),
            (&titulos[2], 3.2, Centro),
        ];
        self.tabla_o(
            "Reacciones totales en la base por caso de carga",
            &columnas,
            &filas,
            9.0,
            "Ninguno de los casos con reacciones en la base tiene un nombre que la memoria reconozca.",
        );
        self.papel_de_cada_caso(ed);
        self.notas_de_totales(ed);
        if let Some(escala) = frase_de_escala(ed) {
            self.nota(&escala);
        }
        let mostrado = |k: &&String| casos.iter().any(|c| c.to_lowercase() == k.to_lowercase());
        let otros: Vec<&String> = ed.e.base.keys().filter(|k| !mostrado(k)).collect();
        if !otros.is_empty() {
            self.nota(&format!(
                "El reporte trae además las reacciones de {} caso(s) que la tabla no muestra: {}.",
                otros.len(),
                lista(&otros)
            ));
        }
        for aviso in ed.papeles.avisos() {
            self.observar(ed, aviso);
        }
        self.avisar_sin_caso(ed);
        self.avisar_sin_reacciones(ed);
        self.avisar_sin_papel(ed);
        self.avisar_reaccion_nula(ed);
    }

    /// Con nombres propios, el de un caso no dice qué es.
    fn papel_de_cada_caso(&mut self, ed: &Edificio) {
        let papeles: Vec<String> = Papel::TODOS
            .into_iter()
            .filter(|p| !ed.bloque.casos.asignados(*p).is_empty())
            .map(|p| format!("{}, {}", p.nombre(), enumerar(ed.papeles.de(p))))
            .collect();
        if !papeles.is_empty() {
            self.nota(&format!("Casos del modelo: {}.", papeles.join("; ")));
        }
    }

    /// Qué es la fila de total y, si un papel con varios casos no la lleva, por qué.
    fn notas_de_totales(&mut self, ed: &Edificio) {
        let con_varios = |p: &Papel| ed.papeles.de(*p).len() > 1;
        let varios: Vec<Papel> = SUMABLES.into_iter().filter(con_varios).collect();
        if varios.iter().any(|p| total_del_papel(ed, *p).is_some()) {
            self.nota(
                "Total: suma con signo de los casos estáticos de un mismo papel, que actúan a la vez. El viento y el \
                 sismo no se suman.",
            );
        }
        for papel in varios {
            let casos = ed.papeles.de(papel).iter();
            let sin_signo: Vec<&String> =
                casos.filter(|c| paso_con_signo(ed, c).is_none()).collect();
            if !sin_signo.is_empty() {
                self.nota(&format!(
                    "No se suma la {}: {} no trae una reacción única con signo (caso no estático, envolvente o sin \
                     reacciones).",
                    papel.nombre(),
                    enumerar(&sin_signo)
                ));
            }
        }
    }

    /// Los que no se declararon y el modelo no llama como de costumbre.
    fn avisar_sin_caso(&mut self, ed: &Edificio) {
        let faltan: Vec<Papel> = HABITUALES
            .into_iter()
            .filter(|p| ed.papeles.de(*p).is_empty())
            .collect();
        if faltan.is_empty() {
            return;
        }
        let nombres: Vec<String> = faltan
            .iter()
            .map(|p| format!("{} («{}»)", p.nombre(), p.de_costumbre()))
            .collect();
        let propios = casos_para(ed.e, Papel::Muerta);
        let hay = if propios.is_empty() {
            "Los datos del modelo no traen casos de carga".to_owned()
        } else {
            format!("Los casos del modelo son: {}", propios.join(", "))
        };
        self.observar(ed, format!(
            "no se encontró ningún caso con el nombre de costumbre para {}: lo que da ese caso sale como «—» o sin \
             fila. {hay}. {}.",
            enumerar(&nombres),
            como_declarar(&faltan)
        ));
    }

    fn avisar_sin_reacciones(&mut self, ed: &Edificio) {
        let sin_reacciones: Vec<&str> = casos_de_la_tabla(ed)
            .into_iter()
            .filter(|c| en_mapa(&ed.e.base, c).is_none_or(Vec::is_empty))
            .collect();
        if !sin_reacciones.is_empty() {
            self.observar(
                ed,
                format!(
                    "el reporte no trae las reacciones en la base de {}: la tabla no los muestra.",
                    enumerar(&sin_reacciones)
                ),
            );
        }
    }

    /// Los casos que cargan la base y no hacen ningún papel, en una sola observación. No cuentan
    /// los modales, las combinaciones ni los que ETABS crea para sí.
    fn avisar_sin_papel(&mut self, ed: &Edificio) {
        let e = ed.e;
        let libre = |c: &&String| ed.papeles.papel_de(c).is_none() && !e.casos_modales.contains(*c);
        let propios = casos_para(e, Papel::Muerta);
        let sueltos: Vec<String> = propios
            .iter()
            .filter(libre)
            .filter_map(|c| {
                let (componente, valor) = mayor_reaccion(ed, c)?;
                (valor > REACCION_NULA)
                    .then(|| format!("{c} ({} en {componente})", en_fuerza(ed, valor)))
            })
            .collect();
        if sueltos.is_empty() {
            return;
        }
        self.observar(ed, format!(
            "{} caso(s) con reacción en la base no tienen papel asignado y la memoria no los usa: {}. Si alguno \
             es carga muerta, viva, de viento o de sismo, declárelo en «casos».",
            sueltos.len(),
            sueltos.join(", ")
        ));
    }

    /// Los asignados que no cargan la base. La torsión accidental es un momento: no da fuerza.
    fn avisar_reaccion_nula(&mut self, ed: &Edificio) {
        let con_fuerza = |p: &Papel| !matches!(p, Papel::Modal | Papel::TorsionAccidental);
        let papeles = Papel::TODOS.into_iter().filter(con_fuerza);
        let nulos: Vec<&String> = papeles
            .flat_map(|p| ed.papeles.de(p))
            .filter(|c| mayor_reaccion(ed, c).is_some_and(|(_, valor)| valor <= REACCION_NULA))
            .collect();
        if !nulos.is_empty() {
            self.observar(ed, format!(
                "{} tiene(n) papel asignado y reacción nula en la base: conviene comprobar que el modelo lo(s) \
                 carga y que el reporte se exportó con el análisis corrido.",
                enumerar(&nulos)
            ));
        }
    }
}

/// Qué factor declarado multiplica lo leído de cada caso, y qué casos espectrales van sin escalar.
pub(super) fn frase_de_escala(ed: &Edificio) -> Option<String> {
    let con_factor: Vec<String> = ed
        .papeles
        .factores()
        .iter()
        .map(|(caso, factor)| format!("{caso} × {}", fijo(*factor, 4)))
        .collect();
    let espectrales = ESPECTRALES.iter().flat_map(|p| ed.papeles.de(*p));
    let sin_factor: Vec<&String> = espectrales
        .filter(|c| ed.papeles.factor_declarado(c).is_none())
        .collect();
    let declarado = (!con_factor.is_empty()).then(|| {
        format!(
            "Factor de escala declarado en el proyecto: {}. Multiplica las reacciones, los cortantes y las derivas \
             que ETABS reporta para esos casos.",
            enumerar(&con_factor)
        )
    });
    let sin_escalar = (!sin_factor.is_empty()).then(|| {
        format!(
            "Casos espectrales sin escalar: el proyecto no declara factor para {}, y sus valores son los que \
             reporta ETABS.",
            enumerar(&sin_factor)
        )
    });
    let frases: Vec<String> = declarado.into_iter().chain(sin_escalar).collect();
    (!frases.is_empty()).then(|| frases.join(" "))
}

/// Una fuerza con su unidad, como se escribe en una frase.
fn en_fuerza(ed: &Edificio, valor: f64) -> String {
    let fuerza = ed.s.fuerza();
    format!("{} {}", fuerza.fijo(valor, 2), fuerza.unidad)
}

/// Los casos de carga de todos los papeles, sin repetir, en el orden de la tabla.
fn casos_de_la_tabla<'a>(ed: &'a Edificio) -> Vec<&'a str> {
    let mut casos: Vec<&str> = Vec::new();
    for papel in Papel::TODOS.into_iter().filter(|p| *p != Papel::Modal) {
        for caso in ed.papeles.de(papel) {
            if !casos.contains(&caso.as_str()) {
                casos.push(caso);
            }
        }
    }
    casos
}

/// Las filas de cada papel y, tras las de un papel que se suma, su total.
fn filas_de_reacciones(ed: &Edificio) -> Vec<Vec<String>> {
    let papeles = Papel::TODOS.into_iter().filter(|p| *p != Papel::Modal);
    papeles
        .flat_map(|papel| {
            let casos = ed.papeles.de(papel).iter();
            let total = total_del_papel(ed, papel).map(|t| fila_del_total(ed, papel, t));
            casos.filter_map(move |c| fila_del_caso(ed, c)).chain(total)
        })
        .collect()
}

/// Lo leído de un caso por su factor declarado; sin filas en el reporte no hay fila.
fn fila_del_caso(ed: &Edificio, caso: &str) -> Option<Vec<String>> {
    let pasos = en_mapa(&ed.e.base, caso).filter(|p| !p.is_empty())?;
    let factor = ed.papeles.factor(caso);
    let fuerza = ed.s.fuerza();
    let valores = COMPONENTES.map(|c| fuerza.o_falta(maximo(pasos, c).map(|v| v * factor), 2));
    let nombre = [caso.to_owned(), tipo_de(ed.e, caso).to_owned()];
    Some(nombre.into_iter().chain(valores).collect())
}

fn fila_del_total(ed: &Edificio, papel: Papel, total: [f64; 3]) -> Vec<String> {
    let rotulo = [
        format!("Total {}", papel.nombre()),
        "Suma con signo".to_owned(),
    ];
    let valores = total.map(|v| ed.s.fuerza().fijo(v.abs(), 2));
    rotulo.into_iter().chain(valores).collect()
}

/// La suma con signo de los casos de un papel de gravedad con varios. `None` si alguno no tiene
/// signo: no se suma a medias.
fn total_del_papel(ed: &Edificio, papel: Papel) -> Option<[f64; 3]> {
    let casos = ed.papeles.de(papel);
    if !SUMABLES.contains(&papel) || casos.len() < 2 {
        return None;
    }
    casos.iter().try_fold([0.0; 3], |total, caso| {
        let paso = paso_con_signo(ed, caso)?;
        let factor = ed.papeles.factor(caso);
        Some([0, 1, 2].map(|i| total[i] + COMPONENTES[i](paso) * factor))
    })
}

/// La reacción de un caso estático, que es la única con signo: un espectral o una envolvente dan
/// máximos, y esos no se suman.
fn paso_con_signo<'a>(ed: &'a Edificio, caso: &str) -> Option<&'a Reaccion> {
    let [paso] = en_mapa(&ed.e.base, caso)?.as_slice() else {
        return None;
    };
    let sin_envolvente = paso.step.trim().is_empty();
    let estatico = matches!(clase_de(ed.e, caso), Clase::Estatico | Clase::SinTipo);
    (estatico && sin_envolvente).then_some(paso)
}

/// La mayor componente de la reacción de un caso, con su factor, y cuál es.
fn mayor_reaccion(ed: &Edificio, caso: &str) -> Option<(&'static str, f64)> {
    let pasos = en_mapa(&ed.e.base, caso).filter(|p| !p.is_empty())?;
    let factor = ed.papeles.factor(caso);
    let valores = COMPONENTES.map(|c| maximo(pasos, c).unwrap_or(0.0) * factor);
    let con_nombre = NOMBRES.into_iter().zip(valores);
    con_nombre.reduce(|mayor, otro| if otro.1 > mayor.1 { otro } else { mayor })
}
