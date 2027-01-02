//! Irregularidades verticales de la Tabla 14 (2.10.4.2, p. 67 del PDF) que salen de comparar un
//! piso con los de encima: piso suave (V-1 y V-2), geométrica (V-3) y piso débil (V-5 y V-6).
//! El desfase en el plano (V-4) está en `irreg_desfase`.
//!
//! Un piso es el tramo que acaba en un nivel con losa. Un nivel sin losa (una cubierta de
//! correas) no es un piso y no entra en ninguna comparación: la Tabla 14 no trae excepción
//! para cubiertas, y meter ahí un tramo sin diafragma daría un piso suave o un retranqueo que
//! no lo son. Los umbrales salen de la misma capa máquina que el verificador
//! `irregularidades-verticales`. La Tabla 14 no trae irregularidad de masa.

use super::irreg_desfase::Contexto;
use super::irregularidades::{mayor_que, menor_que, Fila, Irregularidad, Medida};
use super::muros::envolvente;
use super::pasos::{cita, n, Registro};
use super::peso::{normal, Nivel};
use super::rigidez::RigidezDePiso;
use crate::verificaciones::UmbralesVerticales;

pub const NO_LA_DEFINE: &str = "no la define el CDCRD";
const fn fila(id: &'static str, nombre: &'static str, categorias: &'static str) -> Fila {
    Fila {
        id,
        nombre,
        categorias,
        cita: cita("2.10.4.2", "Tabla 14", 67),
    }
}
const SUAVE: [Fila; 2] = [
    fila("V-1", "piso suave", "D a F"),
    fila("V-2", "piso suave extremo", "D a F"),
];
const V3: Fila = fila("V-3", "irregularidad geométrica vertical", "C a F");
const DEBIL: [Fila; 2] = [
    fila("V-5", "piso débil", "D a F"),
    fila("V-6", "piso débil extremo", "D a F"),
];
const TABLAS_DE_RIGIDEZ: &str = "«Story Forces» y «Joint Displacements» de los casos estáticos";
const TABLAS_DE_MUROS: &str =
    "«Pier Section Properties» (muros) y «Column Object Connectivity» (columnas)";

/// Da el resultado con su texto, que empieza por lo que pasa.
fn con_detalle(
    f: &Fila,
    c: &Contexto,
    medidas: Vec<Medida>,
    tablas: &str,
    nota: &str,
) -> Irregularidad {
    let mut resultado = f.medida(c.categoria, medidas, tablas);
    resultado.detalle = match resultado.la_que_rige() {
        Some(m) if m.pasa => format!(
            "HAY {}: en «{}»{}, {} = {:.4}, y el límite es {}.{nota}",
            f.nombre,
            m.nivel,
            if m.direccion.is_empty() {
                String::new()
            } else {
                format!(", {}", m.direccion)
            },
            m.que,
            m.medido,
            n(m.limite)
        ),
        Some(m) => format!(
            "NO HAY {}. Lo más cercano: en «{}»{}, {} = {:.4}, y el límite es {}.{nota}",
            f.nombre,
            m.nivel,
            if m.direccion.is_empty() {
                String::new()
            } else {
                format!(", {}", m.direccion)
            },
            m.que,
            m.medido,
            n(m.limite)
        ),
        None => format!("NO HAY {}: no hay dos pisos que comparar.{nota}", f.nombre),
    };
    resultado
}

/// V-1 y V-2, con la rigidez de cada piso; el error dice qué falta para medirla.
pub(super) fn piso_suave(
    c: &Contexto,
    u: &UmbralesVerticales,
    rigideces: &Result<Vec<RigidezDePiso>, String>,
    r: &mut Registro,
) -> [Irregularidad; 2] {
    [0, 1].map(|grado| {
        let f = &SUAVE[grado];
        let filas = match rigideces {
            Ok(filas) => filas,
            Err(falta) => {
                let sin = f.sin_comprobar(c.categoria, falta.clone(), TABLAS_DE_RIGIDEZ);
                return sin.con_lo_declarado(c.p.irregularidades.get(f.id), r);
            }
        };
        let [de_uno, de_tres] = u.piso_suave[grado];
        let mut medidas = Vec::new();
        for direccion in ["X", "Y"] {
            // De abajo arriba.
            let suyas: Vec<&RigidezDePiso> =
                filas.iter().filter(|x| x.direccion == direccion).collect();
            for (k, piso) in suyas.iter().enumerate() {
                let encima = &suyas[k + 1..];
                if let Some(superior) = encima.first() {
                    let que = format!(
                        "K / K del piso superior = {} / {} kN/mm",
                        n(piso.rigidez_kn_mm),
                        n(superior.rigidez_kn_mm)
                    );
                    let razon = piso.rigidez_kn_mm / superior.rigidez_kn_mm;
                    medidas.push(menor_que((&piso.piso, direccion), que, razon, de_uno));
                }
                if let Some(tres) = encima.get(..3) {
                    let media = tres.iter().map(|x| x.rigidez_kn_mm).sum::<f64>() / 3.0;
                    let que = format!(
                        "K / K media de los tres pisos superiores = {} / {} kN/mm",
                        n(piso.rigidez_kn_mm),
                        n(media)
                    );
                    medidas.push(menor_que(
                        (&piso.piso, direccion),
                        que,
                        piso.rigidez_kn_mm / media,
                        de_tres,
                    ));
                }
            }
        }
        let nota = " K = V / Δ de cada piso entre losas, con el caso estático; los niveles sin \
                    losa no son pisos y no entran.";
        let resultado = con_detalle(f, c, medidas, TABLAS_DE_RIGIDEZ, nota);
        resultado.avisar_de_lo_cercano(r);
        resultado.con_lo_declarado(c.p.irregularidades.get(f.id), r)
    })
}

/// Lo que mide el sistema resistente de un piso a lo largo de X y de Y.
fn dimension_del_sistema(c: &Contexto, piso: &str) -> Option<[f64; 2]> {
    let de_muros = match (&c.g.machones, c.sistema.muros) {
        (Some(machones), true) => envolvente(machones, piso),
        _ => None,
    };
    let de_columnas = c.sistema.porticos.then(|| {
        let suyas =
            c.g.columnas
                .iter()
                .filter(|k| normal(&k.piso) == normal(piso));
        let puntos = suyas
            .flat_map(|k| [&k.i, &k.j])
            .filter_map(|nudo| c.g.puntos.get(nudo.as_str()));
        puntos.fold(None, |m: Option<[f64; 4]>, p| {
            let m = m.unwrap_or([p.x, p.x, p.y, p.y]);
            Some([m[0].min(p.x), m[1].max(p.x), m[2].min(p.y), m[3].max(p.y)])
        })
    });
    let de_columnas = de_columnas.flatten().map(|m| [m[1] - m[0], m[3] - m[2]]);
    match (de_muros, de_columnas) {
        (Some(a), Some(b)) => Some([a[0].max(b[0]), a[1].max(b[1])]),
        (a, b) => a.or(b),
    }
}

/// V-3: la dimensión en planta del sistema en un piso pasa del 130 % de la del adyacente.
pub(super) fn geometrica(c: &Contexto, u: &UmbralesVerticales, r: &mut Registro) -> Irregularidad {
    let declarada = c.p.irregularidades.get("V-3");
    let (Some(geo), false) = (c.geo, c.sistema.muros && c.g.machones.is_none()) else {
        let falta = "el libro no trae dónde está cada muro en cada piso, o no se conoce la planta";
        return V3
            .sin_comprobar(c.categoria, falta, TABLAS_DE_MUROS)
            .con_lo_declarado(declarada, r);
    };
    let pisos: Vec<(&str, [f64; 2])> = geo
        .plantas
        .iter()
        .filter_map(|p| Some((p.piso.as_str(), dimension_del_sistema(c, &p.piso)?)))
        .collect();
    if pisos.len() < geo.plantas.len() {
        let falta = "algún piso no tiene muros ni columnas del sistema en las tablas: no se puede \
                     medir su dimensión en planta";
        return V3
            .sin_comprobar(c.categoria, falta, TABLAS_DE_MUROS)
            .con_lo_declarado(declarada, r);
    }
    let mut medidas = Vec::new();
    for par in pisos.windows(2) {
        for (eje, direccion) in ["X", "Y"].into_iter().enumerate() {
            let (abajo, arriba) = (par[0].1[eje], par[1].1[eje]);
            let (mayor, menor) = (abajo.max(arriba), abajo.min(arriba));
            if menor <= 0.0 {
                continue;
            }
            let que = format!(
                "dimensión del sistema a lo largo de {direccion}, {} m, entre la del piso \
                 adyacente «{}», {} m",
                n(mayor),
                if abajo >= arriba { par[1].0 } else { par[0].0 },
                n(menor)
            );
            let nivel = if abajo >= arriba { par[0].0 } else { par[1].0 };
            medidas.push(mayor_que(
                (nivel, direccion),
                que,
                mayor / menor,
                u.dimension,
                "",
            ));
        }
    }
    let nota = " Es la envolvente en planta de los muros y las columnas del sistema en cada piso \
                entre losas; los tramos sobre la última losa no son pisos y no entran.";
    let resultado = con_detalle(&V3, c, medidas, TABLAS_DE_MUROS, nota);
    resultado.avisar_de_lo_cercano(r);
    resultado.con_lo_declarado(declarada, r)
}

/// V-5 y V-6, con la resistencia de cada piso que declara el proyecto: no sale del análisis.
pub(super) fn piso_debil(
    c: &Contexto,
    u: &UmbralesVerticales,
    r: &mut Registro,
) -> [Irregularidad; 2] {
    [0, 1].map(|grado| {
        let f = &DEBIL[grado];
        let declarada = c.p.irregularidades.get(f.id);
        let plantas = c.geo.map_or(&[][..], |geo| geo.plantas.as_slice());
        let Some(resistencias) = &c.p.resistencia_de_piso else {
            let falta =
                "la resistencia a cargas laterales de cada piso no sale del análisis: la da \
                         quien diseñó. No se usa el cortante demandado en su lugar";
            let sin = f.sin_comprobar(c.categoria, falta, "«resistencia_de_piso» en el proyecto");
            return sin.con_lo_declarado(declarada, r);
        };
        let de = |piso: &str| {
            resistencias
                .pisos
                .iter()
                .find(|x| normal(&x.piso) == normal(piso))
        };
        let suyas: Vec<_> = plantas
            .iter()
            .filter_map(|p| Some((p.piso.as_str(), de(&p.piso)?)))
            .collect();
        if suyas.len() < plantas.len() || plantas.len() < 2 {
            let falta = "«resistencia_de_piso» no trae la resistencia de todos los pisos con losa";
            let sin = f.sin_comprobar(c.categoria, falta, "«resistencia_de_piso» en el proyecto");
            return sin.con_lo_declarado(declarada, r);
        }
        let mut medidas = Vec::new();
        for par in suyas.windows(2) {
            for (direccion, abajo, arriba) in [
                ("X", par[0].1.x_kn, par[1].1.x_kn),
                ("Y", par[0].1.y_kn, par[1].1.y_kn),
            ] {
                let que = format!(
                    "resistencia / la del piso superior = {} / {} kN",
                    n(abajo),
                    n(arriba)
                );
                medidas.push(menor_que(
                    (par[0].0, direccion),
                    que,
                    abajo / arriba,
                    u.piso_debil[grado],
                ));
            }
        }
        let nota = format!(" Resistencias declaradas: {}.", resistencias.motivo.trim());
        let mut resultado =
            con_detalle(f, c, medidas, "«resistencia_de_piso» en el proyecto", &nota);
        resultado.declarado = Some(resistencias.motivo.trim().to_owned());
        resultado.avisar_de_lo_cercano(r);
        resultado
    })
}

/// La irregularidad de masa, que la Tabla 14 no trae: se da la relación de pesos, sin efecto.
pub(super) fn de_masa(c: &Contexto, niveles: &[Nivel]) -> Irregularidad {
    let f = fila("masa", "irregularidad de masa", "ninguna");
    let es_piso = |nivel: &&Nivel| {
        let plantas = c.geo.map_or(&[][..], |geo| geo.plantas.as_slice());
        nivel
            .pisos
            .iter()
            .any(|p| plantas.iter().any(|x| normal(&x.piso) == normal(p)))
    };
    let pisos: Vec<&Nivel> = niveles.iter().filter(es_piso).collect();
    let razones = pisos.windows(2).map(|par| {
        let (a, b) = (par[0].peso_kn[0], par[1].peso_kn[0]);
        (
            a.max(b) / a.min(b),
            par[0].nombre.as_str(),
            par[1].nombre.as_str(),
        )
    });
    let mayor = razones.max_by(|a, b| a.0.total_cmp(&b.0));
    let mut resultado = f.medida(c.categoria, Vec::new(), "«Mass Summary by Story»");
    resultado.estado = NO_LA_DEFINE;
    resultado.aplica = false;
    resultado.detalle = format!(
        "NO APLICA: la Tabla 14 del CDCRD no trae irregularidad de masa. Para información, {}",
        mayor.map_or(
            "no hay dos pisos con losa que comparar.".to_owned(),
            |(razon, a, b)| format!(
            "la mayor relación de pesos entre pisos adyacentes con losa es {razon:.4}, entre «{a}» \
             y «{b}»; los niveles sin losa no entran."
        )
        )
    );
    resultado
}
