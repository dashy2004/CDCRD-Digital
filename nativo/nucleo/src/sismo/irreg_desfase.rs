//! Desfase de los elementos verticales del sistema: fuera de su plano (H-4, Tabla 12 y Figura
//! 13) y en su plano (V-4, Tabla 14 y Figuras 16 y 17).
//!
//! De los muros se sabe dónde está cada uno en cada piso («Pier Section Properties»). De las
//! columnas solo se sabe si bajan: el libro no dice a qué pórtico pertenecen ni cuál es su
//! plano, así que una columna que no baja en un sistema con pórticos queda sin clasificar.

use super::diafragma::ClaseDeSistema;
use super::entrada::Proyecto;
use super::irregularidades::{mayor_que, Fila, Irregularidad, HAY, SIN_COMPROBAR};
use super::muros::{self, del_piso, sobre_el_muro, Discontinuidad};
use super::pasos::{cita, n, Registro};
use super::planta::{Geometria, EN_LA_COTA, EN_LA_VERTICAL};
use crate::etabs::{Barra, Etabs, Sismica};

const H4: Fila = super::irreg_planta::fila("H-4", "desfase fuera del plano");
const V4: Fila = Fila {
    id: "V-4",
    nombre: "desfase en el plano",
    categorias: "C a F",
    cita: cita("2.10.4.2", "Tabla 14", 67),
};
const TABLAS: &str = "«Pier Section Properties» (muros) y «Column Object Connectivity» (columnas)";
/// Cuántos nombres se escriben de una lista larga.
const NOMBRADOS: usize = 6;

/// Lo que necesitan las irregularidades que salen de la geometría.
pub(super) struct Contexto<'a> {
    pub p: &'a Proyecto,
    pub e: &'a Etabs,
    pub g: &'a Sismica,
    pub geo: Option<&'a Geometria<'a>>,
    pub categoria: Option<&'a str>,
    pub sistema: ClaseDeSistema,
}

/// Las columnas cuyo pie no está en la base ni sobre otra columna ni sobre un muro.
fn columnas_que_no_bajan<'a>(c: &'a Contexto) -> Vec<&'a Barra> {
    let Some(geo) = c.geo else {
        return Vec::new();
    };
    let machones = c.g.machones.as_deref().unwrap_or(&[]);
    let sin_apoyo = |columna: &&Barra| {
        let (Some(i), Some(j)) = (geo.punto(&columna.i), geo.punto(&columna.j)) else {
            return false;
        };
        let (pie, nombre) = if i.z <= j.z {
            (i, &columna.i)
        } else {
            (j, &columna.j)
        };
        if geo.es_de_la_base(nombre) {
            return false;
        }
        let llega = |otra: &Barra| {
            let cabeza = |nudo: &String| {
                nudo == nombre
                    || geo.punto(nudo).is_some_and(|q| {
                        (q.z - pie.z).abs() <= EN_LA_COTA
                            && (q.x - pie.x).hypot(q.y - pie.y) <= EN_LA_VERTICAL
                    })
            };
            otra.nombre != columna.nombre && (cabeza(&otra.i) || cabeza(&otra.j))
        };
        let sobre_columna = c.g.columnas.iter().any(llega);
        let sobre_muro = machones.iter().any(|m| {
            (m.centro[1][2] - pie.z).abs() <= EN_LA_COTA && sobre_el_muro(m, pie.x, pie.y)
        });
        !sobre_columna && !sobre_muro
    };
    c.g.columnas.iter().filter(sin_apoyo).collect()
}

fn nombrar<'a>(nombres: impl Iterator<Item = &'a str>) -> String {
    let todos: Vec<&str> = nombres.collect();
    let dichos = todos.iter().take(NOMBRADOS).map(|x| format!("«{x}»"));
    let resto = todos.len().saturating_sub(NOMBRADOS);
    let cola = if resto > 0 {
        format!(" y {resto} más")
    } else {
        String::new()
    };
    format!("{}{cola}", dichos.collect::<Vec<_>>().join(", "))
}

/// H-4 y V-4, con los muros que no siguen igual en el piso de abajo.
pub(super) fn desfases(
    c: &Contexto,
    r: &mut Registro,
) -> (Irregularidad, Irregularidad, Vec<Discontinuidad>) {
    let mut faltan: Vec<String> = Vec::new();
    let mut revisado: Vec<String> = Vec::new();
    let mut halladas = Vec::new();
    if c.sistema.muros {
        match &c.g.machones {
            Some(machones) => {
                halladas = muros::discontinuidades(c.e, machones);
                let con_muros =
                    c.e.stories
                        .iter()
                        .filter(|(p, _)| del_piso(machones, p).next().is_some());
                revisado.push(format!(
                    "{} machones de muro en {} pisos",
                    machones.len(),
                    con_muros.count()
                ));
            }
            None => faltan.push(
                "el libro no trae dónde está cada muro en cada piso («Pier Section Properties»)"
                    .to_owned(),
            ),
        }
    }
    let sueltas = columnas_que_no_bajan(c);
    let de_las_sueltas = format!(
        "{} columnas no bajan hasta la base ni se apoyan en otra columna o en un muro: {}",
        sueltas.len(),
        nombrar(sueltas.iter().map(|b| b.nombre.as_str()))
    );
    if c.sistema.porticos {
        if c.g.columnas.is_empty() || c.geo.is_none() {
            faltan.push(
                "el libro no trae qué nudos une cada columna («Column Object Connectivity»)"
                    .to_owned(),
            );
        } else if !sueltas.is_empty() {
            faltan.push(format!(
                "{de_las_sueltas}. El libro no dice a qué pórtico pertenecen ni cuál es su plano: \
                 no se sabe si el desfase es en el plano o fuera de él"
            ));
        } else {
            revisado.push(format!("{} columnas, que bajan todas", c.g.columnas.len()));
        }
        if c.sistema.arriostrado {
            faltan.push("la continuidad de las riostras de un piso a otro no se revisa".to_owned());
        }
    }
    let nota = if !c.sistema.porticos && !sueltas.is_empty() {
        format!(
            " {de_las_sueltas}. En un sistema de muros no forman parte del sistema resistente a \
             cargas laterales y no cuentan aquí."
        )
    } else {
        String::new()
    };
    let armar = |f: &Fila, tipos: &[&str], que: &str| {
        let suyas = halladas.iter().filter(|d| tipos.contains(&d.tipo));
        let medidas = suyas.clone().map(|d| {
            let (medido, texto) = match d.desfase_m {
                Some(desfase) => (
                    desfase,
                    format!("desfase del muro «{}» fuera de su plano", d.muro),
                ),
                None => (
                    d.sin_muro_debajo_m,
                    format!(
                        "largo del muro «{}» ({} m) sin muro debajo en su plano",
                        d.muro,
                        n(d.largo_m)
                    ),
                ),
            };
            mayor_que(
                (&d.piso, ""),
                format!("{texto}, respecto de «{}»", d.piso_de_abajo),
                medido,
                0.0,
                "m",
            )
        });
        let mut resultado = f.medida(c.categoria, medidas.collect(), TABLAS);
        if let Some(m) = resultado.la_que_rige() {
            let no_bajan = suyas.clone().filter(|d| d.tipo == "no baja").count();
            let de_no_bajan = if no_bajan > 0 {
                format!(
                    " {no_bajan} de ellos no tienen ningún muro debajo: su vuelco cae sobre los \
                     elementos que los soportan."
                )
            } else {
                String::new()
            };
            resultado.detalle = format!(
                "HAY {que}: {} muros no siguen en el piso de abajo. El mayor: {} = {} m, en «{}».{de_no_bajan}{nota}",
                suyas.count(),
                m.que,
                n(m.medido),
                m.nivel
            );
        } else if faltan.is_empty() {
            resultado.detalle = format!(
                "NO HAY {que}: {} revisados; cada muro tiene debajo un muro en su mismo plano y \
                 en todo su largo.{nota}",
                revisado.join(" y ")
            );
        } else {
            resultado.estado = SIN_COMPROBAR;
            resultado.falta = Some(faltan.join("; "));
            resultado.detalle = format!("NO SE PUDO COMPROBAR el {que}.{nota}");
        }
        resultado
    };
    let h4 = armar(&H4, &["fuera del plano"], "desfase fuera del plano");
    let v4 = armar(&V4, &["en el plano", "no baja"], "desfase en el plano");
    let declarar = |i: Irregularidad, r: &mut Registro| {
        let declarada = c.p.irregularidades.get(i.id);
        let antes = i.estado;
        let mut i = i.con_lo_declarado(declarada, r);
        if let (Some(motivo), true) = (&i.declarado, antes == SIN_COMPROBAR) {
            let dicho = if i.estado == HAY { "HAY" } else { "NO HAY" };
            i.detalle = format!("{dicho} {}, según lo declarado: {motivo}.", i.nombre);
        }
        i
    };
    (declarar(h4, r), declarar(v4, r), halladas)
}
