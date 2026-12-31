//! Diseño de columnas, vigas y nudos: primero la envolvente de cada elemento y después la de
//! cada grupo de la memoria.

use super::campos::{COLUMNAS, NUDOS, VIGAS};
use super::contrato::{Columnas, EstadoDiseno, Etabs, Mapa, Nudos, Vigas};
use super::mensajes::mensajes_de;
use super::tablas::{Fila, Tablas};

const LARGO_MENSAJE: usize = 110;
/// El modo en que ETABS dimensiona el acero de una columna en vez de comprobar el que tiene.
const MODO_DISENO: &str = "Design";
/// Mensaje de un nudo cuya relación viga/columna excede el límite.
pub(crate) const EXCEDE: &str = "Beam/Column capacity ratio exceeds limit";

/// Una tabla de diseño: cómo se llaman sus elementos en los mensajes y los datos cuya
/// ausencia se anota.
struct Origen {
    tabla: &'static str,
    etiqueta: &'static str,
    datos: &'static [&'static str],
}

const DE_COLUMNAS: Origen = Origen {
    tabla: COLUMNAS,
    etiqueta: "col",
    datos: &["PMMRatio", "As"],
};
const DE_VIGAS: Origen = Origen {
    tabla: VIGAS,
    etiqueta: "viga",
    datos: &["AsTop", "AsBot", "VRebar"],
};
/// La memoria ya toma por ausente una relación en cero.
const DE_NUDOS: Origen = Origen {
    tabla: NUDOS,
    etiqueta: "nudo",
    datos: &[],
};

struct Elemento<T> {
    nivel: String,
    seccion: String,
    con_mensaje: bool,
    con_error: bool,
    /// Su `Status` dice que ETABS no lo revisó.
    sin_revisar: bool,
    /// Cuántos datos se anotan de su tabla.
    datos_esperados: usize,
    /// Claves que ninguna de sus filas trae.
    sin_valor: Vec<&'static str>,
    envolvente: T,
}

impl<T> Elemento<T> {
    fn nivel_y_seccion(&self) -> String {
        format!("{}|{}", self.nivel, self.seccion)
    }

    fn contar_ausentes(&self, cuenta: &mut Mapa<usize>) {
        for clave in &self.sin_valor {
            *cuenta.entry((*clave).to_owned()).or_default() += 1;
        }
    }
}

#[derive(Default)]
struct Columna {
    pmm: f64,
    combo: String,
    acero: f64,
    minimo: f64,
    /// En modo «Design» y no en «Check».
    en_modo_diseno: bool,
}

#[derive(Default)]
struct Viga {
    superior: f64,
    inferior: f64,
    cortante: f64,
}

#[derive(Default)]
struct Nudo {
    bc: Option<f64>,
    js: Option<f64>,
    bc_excede: bool,
}

pub(super) fn completar(e: Etabs, t: &Tablas) -> Etabs {
    let mut msgs = Mapa::new();
    let columnas = por_elemento(t, &DE_COLUMNAS, &mut msgs, sumar_columna);
    let vigas = por_elemento(t, &DE_VIGAS, &mut msgs, sumar_viga);
    let nudos = por_elemento(t, &DE_NUDOS, &mut msgs, sumar_nudo);
    let sin_dato_de_nudo =
        |n: &Elemento<Nudo>| n.envolvente.bc.is_none() && n.envolvente.js.is_none();
    let en_diseno = columnas.values().filter(|c| c.envolvente.en_modo_diseno);
    let estados = [
        (
            "col",
            EstadoDiseno {
                en_modo_diseno: en_diseno.count(),
                ..estado_de(&columnas, sin_todos_los_datos)
            },
        ),
        ("viga", estado_de(&vigas, sin_todos_los_datos)),
        ("nudo", estado_de(&nudos, sin_dato_de_nudo)),
    ];
    let con_algo = estados
        .into_iter()
        .filter_map(|(clave, estado)| Some((clave.to_owned(), estado.si_dice_algo()?)));
    Etabs {
        estado_diseno: con_algo.collect(),
        col: agrupar_columnas(&columnas),
        beam: agrupar_vigas(&vigas),
        joint: agrupar_nudos(&nudos),
        msgs,
        n_col: columnas.len(),
        n_beam: vigas.len(),
        n_joint: nudos.len(),
        ..e
    }
}

/// Si no trae ninguno de los datos de su tabla que se anotan.
fn sin_todos_los_datos<T>(e: &Elemento<T>) -> bool {
    !e.sin_valor.is_empty() && e.sin_valor.len() == e.datos_esperados
}

fn estado_de<T>(
    elementos: &Mapa<Elemento<T>>,
    sin_dato: impl Fn(&Elemento<T>) -> bool,
) -> EstadoDiseno {
    let cuenta =
        |cual: &dyn Fn(&Elemento<T>) -> bool| elementos.values().filter(|e| cual(e)).count();
    EstadoDiseno {
        n: elementos.len(),
        con_error: cuenta(&|e| e.con_error),
        sin_revisar: cuenta(&|e| e.sin_revisar),
        sin_dato: cuenta(&sin_dato),
        en_modo_diseno: 0,
    }
}

/// Lo que el `Status` de una fila dice de su elemento: si hay error («See Errors», «Error: See
/// Message») y si no se revisó («Joint check not done.»). Los mensajes sueltos se cuentan aparte.
fn estado_de_la_fila(f: &Fila) -> (bool, bool) {
    let estado = f.texto("Status").to_lowercase();
    (estado.contains("error"), estado.contains("not done"))
}

/// Reúne las estaciones de cada elemento y cuenta sus mensajes.
fn por_elemento<T: Default>(
    t: &Tablas,
    origen: &Origen,
    msgs: &mut Mapa<usize>,
    sumar: fn(&mut T, &Fila),
) -> Mapa<Elemento<T>> {
    let mut elementos: Mapa<Elemento<T>> = Mapa::new();
    for (nombre, f) in t.arrastrando(origen.tabla, "UniqueName") {
        let e = elementos
            .entry(nombre.to_owned())
            .or_insert_with(|| Elemento {
                nivel: f.texto("Story").to_owned(),
                seccion: f.texto("DesignSect").to_owned(),
                con_mensaje: false,
                con_error: false,
                sin_revisar: false,
                datos_esperados: origen.datos.len(),
                sin_valor: origen.datos.to_vec(),
                envolvente: T::default(),
            });
        for m in mensajes_de(&f) {
            let corto: String = m.chars().take(LARGO_MENSAJE).collect();
            *msgs
                .entry(format!("{}: {corto}", origen.etiqueta))
                .or_default() += 1;
            e.con_mensaje = true;
        }
        let (con_error, sin_revisar) = estado_de_la_fila(&f);
        e.con_error |= con_error;
        e.sin_revisar |= sin_revisar;
        e.sin_valor.retain(|clave| f.numero(clave).is_none());
        sumar(&mut e.envolvente, &f);
    }
    elementos
}

fn sumar_columna(c: &mut Columna, f: &Fila) {
    let pmm = f.o_cero("PMMRatio");
    if pmm >= c.pmm {
        c.pmm = pmm;
        c.combo = f.texto("PMMCombo").to_owned();
    }
    c.acero = c.acero.max(f.o_cero("As"));
    c.minimo = c.minimo.max(f.o_cero("AsMin"));
    c.en_modo_diseno |= f.texto("DesignOpt") == MODO_DISENO;
}

fn sumar_viga(v: &mut Viga, f: &Fila) {
    v.superior = v.superior.max(f.o_cero("AsTop"));
    v.inferior = v.inferior.max(f.o_cero("AsBot"));
    v.cortante = v.cortante.max(f.o_cero("VRebar"));
}

fn sumar_nudo(n: &mut Nudo, f: &Fila) {
    let maximo = |valores: [Option<f64>; 3]| valores.into_iter().flatten().reduce(f64::max);
    let [mayor, menor] = ["BCMajRatio", "BCMinRatio"].map(|c| f.numero(c));
    n.bc = maximo([n.bc, mayor, menor]);
    n.js = maximo([n.js, f.numero("JSMajRatio"), f.numero("JSMinRatio")]);
    // Cuando la relación excede el límite, ETABS 23 deja el valor vacío y solo emite el mensaje.
    let falta_un_valor = mayor.is_none() || menor.is_none();
    n.bc_excede |= falta_un_valor && mensajes_de(f).any(|m| m.contains(EXCEDE));
}

fn agrupar_columnas(columnas: &Mapa<Elemento<Columna>>) -> Mapa<Columnas> {
    let mut grupos: Mapa<Columnas> = Mapa::new();
    for e in columnas.values() {
        let g = grupos.entry(e.nivel_y_seccion()).or_default();
        let c = &e.envolvente;
        g.n += 1;
        if c.pmm >= g.pmm {
            g.pmm = c.pmm;
            g.combo.clone_from(&c.combo);
        }
        g.area_acero = g.area_acero.max(c.acero);
        g.acero_minimo = g.acero_minimo.max(c.minimo);
        g.warn += usize::from(e.con_mensaje);
        e.contar_ausentes(&mut g.sin_valor);
    }
    grupos
}

fn agrupar_vigas(vigas: &Mapa<Elemento<Viga>>) -> Mapa<Vigas> {
    let mut grupos: Mapa<Vigas> = Mapa::new();
    for e in vigas.values() {
        let g = grupos.entry(e.nivel_y_seccion()).or_default();
        g.n += 1;
        g.superior = g.superior.max(e.envolvente.superior);
        g.inferior = g.inferior.max(e.envolvente.inferior);
        g.cortante = g.cortante.max(e.envolvente.cortante);
        g.err += usize::from(e.con_mensaje);
        e.contar_ausentes(&mut g.sin_valor);
    }
    grupos
}

fn agrupar_nudos(nudos: &Mapa<Elemento<Nudo>>) -> Mapa<Nudos> {
    let mut grupos: Mapa<Nudos> = Mapa::new();
    for e in nudos.values() {
        let g = grupos.entry(e.nivel.clone()).or_default();
        let nudo = &e.envolvente;
        g.n += 1;
        g.bc = g.bc.max(nudo.bc.unwrap_or(0.0));
        if nudo.bc_excede {
            g.bc_gt1 += 1;
            g.bc_sin_valor += 1;
        } else {
            g.sin_bc += usize::from(nudo.bc.is_none());
            g.bc_gt1 += usize::from(nudo.bc.is_some_and(|r| r > 1.0));
        }
        g.js = g.js.max(nudo.js.unwrap_or(0.0));
        g.js_gt1 += usize::from(nudo.js.is_some_and(|r| r > 1.0));
        g.err += usize::from(e.con_mensaje);
    }
    grupos
}
