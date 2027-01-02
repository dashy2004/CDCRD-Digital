//! La planta de un nivel con losa, de sus paños o, sin ellos, de sus vigas.

use super::contorno::{contornos, de_abertura};
use super::partes_de_losa::grupos;
use super::pasos::Registro;
use super::peso::normal;
use super::planta::{Planta, CON_PANOS, DEDUCIDA, EN_LA_COTA};
use crate::etabs::{Losa, Punto, Sismica};

/// Tipos de objeto de área que son piso, como los escribe ETABS.
const TIPOS_DE_LOSA: [&str; 2] = ["Slab", "Deck"];
/// Tipo o sección de un objeto que se dibuja sobre la losa para abrirle un hueco. No está
/// comprobado cómo exporta ETABS una abertura: son los nombres que se esperan.
const DE_ABERTURA: [&str; 3] = ["Opening", "None", "Null"];
/// Cuántos paños ajenos se nombran en el aviso.
const NOMBRADOS: usize = 5;

/// Qué es un paño de «Floor Object Connectivity» según su sección.
enum Clase {
    Piso,
    Abertura,
    /// Ni losa ni abertura, con lo que dice su tipo.
    Ajeno(String),
}

/// La clase del paño por su fila de «Area Assignments - Section Properties». Si esa tabla no
/// nombra ningún paño del piso (`los_nombra`), todo paño se toma como piso, y se dice.
fn clase_de(g: &Sismica, losa: &Losa, los_nombra: bool) -> Clase {
    if !los_nombra || losa.nombre.is_empty() {
        return Clase::Piso;
    }
    let Some(suya) = g.areas.iter().find(|a| a.nombre == losa.nombre) else {
        return Clase::Ajeno("sin sección asignada".to_owned());
    };
    let es =
        |lista: &[&str], texto: &str| lista.iter().any(|t| t.eq_ignore_ascii_case(texto.trim()));
    if es(&TIPOS_DE_LOSA, &suya.tipo) {
        Clase::Piso
    } else if es(&DE_ABERTURA, &suya.tipo) || es(&DE_ABERTURA, &suya.seccion) {
        Clase::Abertura
    } else {
        Clase::Ajeno(suya.tipo.trim().to_owned())
    }
}

pub(super) fn planta_de(g: &Sismica, piso: &str, cota: f64, r: &mut Registro) -> Option<Planta> {
    let en_la_cota = |nudo: &&String| {
        g.puntos
            .get(nudo.as_str())
            .is_some_and(|p| (p.z - cota).abs() <= EN_LA_COTA)
    };
    let mut nudos: Vec<String> = Vec::new();
    let mut panos = Vec::new();
    let mut nudo_de_pano: Vec<String> = Vec::new();
    let mut huecos: Vec<Vec<[f64; 2]>> = Vec::new();
    let mut ajenos: Vec<String> = Vec::new();
    let mut los_nombra = false;
    // Lo que une unos nudos con otros: cada paño o, sin paños, cada viga del nivel.
    let mut uniones: Vec<Vec<&String>> = Vec::new();
    if g.losas.is_none() {
        let del_nivel = g.vigas.iter().filter(|v| normal(&v.piso) == normal(piso));
        for viga in del_nivel.filter(|v| en_la_cota(&&v.i) && en_la_cota(&&v.j)) {
            uniones.push(vec![&viga.i, &viga.j]);
        }
    }
    let origen = match &g.losas {
        Some(losas) => {
            // La tabla de asignaciones solo dice algo de los paños del piso si nombra alguno.
            let del_piso = || losas.iter().filter(|l| normal(&l.piso) == normal(piso));
            let esta =
                |l: &&Losa| !l.nombre.is_empty() && g.areas.iter().any(|a| a.nombre == l.nombre);
            los_nombra = del_piso().any(|l| esta(&l));
            for losa in losas.iter().filter(|l| normal(&l.piso) == normal(piso)) {
                let vertices: Vec<&String> = losa.puntos.iter().filter(en_la_cota).collect();
                if vertices.len() < 3 || vertices.len() != losa.puntos.len() {
                    // Una rampa o un paño inclinado no es el piso del nivel.
                    continue;
                }
                let de = |nudo: &&String| g.puntos.get(nudo.as_str()).map(|p| [p.x, p.y]);
                match clase_de(g, losa, los_nombra) {
                    Clase::Piso => {}
                    Clase::Abertura => {
                        huecos.push(vertices.iter().filter_map(de).collect());
                        continue;
                    }
                    Clase::Ajeno(tipo) => {
                        ajenos.push(format!("«{}» («{tipo}»)", losa.nombre));
                        continue;
                    }
                }
                panos.push(vertices.iter().filter_map(de).collect());
                nudo_de_pano.extend(vertices.first().map(|n| (*n).clone()));
                uniones.push(vertices.clone());
                nudos.extend(vertices.into_iter().cloned());
            }
            CON_PANOS
        }
        None => {
            let suyas = g.vigas.iter().filter(|v| normal(&v.piso) == normal(piso));
            for viga in suyas {
                if en_la_cota(&&viga.i) && en_la_cota(&&viga.j) {
                    nudos.push(viga.i.clone());
                    nudos.push(viga.j.clone());
                }
            }
            DEDUCIDA
        }
    };
    if !panos.is_empty() && !los_nombra {
        r.avisar(format!(
            "En «{piso}» no se conoce la sección de ningún paño: «Area Assignments - Section \
             Properties» no nombra ninguno. Se toman todos como losa, y una abertura dibujada \
             como objeto no se vería: H-3 queda sin comprobar."
        ));
    }
    if !ajenos.is_empty() {
        r.avisar(format!(
            "En «{piso}», {} paño(s) de «Floor Object Connectivity» no tienen sección de losa \
             reconocida y no cuentan como piso: {}{}.",
            ajenos.len(),
            ajenos
                .iter()
                .take(NOMBRADOS)
                .cloned()
                .collect::<Vec<_>>()
                .join(", "),
            if ajenos.len() > NOMBRADOS {
                " y otros"
            } else {
                ""
            }
        ));
    }
    nudos.sort();
    nudos.dedup();
    let de = |eje: fn(&Punto) -> f64| {
        let valores = nudos.iter().filter_map(|n| g.puntos.get(n)).map(eje);
        valores.fold([f64::INFINITY, f64::NEG_INFINITY], |m, v| {
            [m[0].min(v), m[1].max(v)]
        })
    };
    let (x, y) = (de(|p| p.x), de(|p| p.y));
    let unidos = grupos(&nudos, &uniones);
    let (partes, grupos_de_vigas) = if panos.is_empty() {
        (Vec::new(), unidos.len())
    } else {
        (unidos, 1)
    };
    (!nudos.is_empty()).then(|| Planta {
        piso: piso.to_owned(),
        cota_m: cota,
        x,
        y,
        nudos: nudos.len(),
        origen,
        losas_separadas: partes.len().max(1),
        partes,
        grupos_de_vigas,
        de_la_planta: nudos,
        contorno: {
            let mut lazos = contornos(&panos).unwrap_or_default();
            lazos.extend(huecos.iter().map(|h| de_abertura(h)));
            lazos
        },
        huecos,
        panos_sin_seccion: !panos.is_empty() && !los_nombra,
        nudo_de_pano,
        panos,
    })
}
