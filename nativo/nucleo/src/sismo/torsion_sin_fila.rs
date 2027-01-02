//! La fuerza de un nivel sin losa que «Story Forces» no trae.
//!
//! ETABS solo da el cortante al pie de los pisos que tienen diafragma. La fuerza de una
//! cubierta sin losa queda entonces dentro de la del nivel con losa de abajo, y con la
//! dimensión de esa losa. Para darle su propia dimensión se separa con la proporción del
//! reparto de fuerzas calculado (2.10.8.1.7): la fuerza medida del grupo, por la parte que el
//! reparto da a cada nivel. Es una estimación y se dice; con la fila del piso en «Story Forces»
//! no hace falta.

use super::pasos::{n, Registro};
use super::peso::normal;
use super::sin_losa::dimension_de;
use super::torsion::{Entrada, TorsionDePiso, EXCENTRICIDAD};
use super::DIRECCIONES;

pub(super) fn separar_lo_que_falta(
    en: &Entrada,
    pisos: &[&String],
    por_piso: &mut Vec<TorsionDePiso>,
    r: &mut Registro,
) {
    let con_fila =
        |piso: &str, lista: &[TorsionDePiso]| lista.iter().any(|x| normal(&x.piso) == normal(piso));
    let mut nuevos: Vec<(usize, TorsionDePiso)> = Vec::new();
    for (k, de_losa) in por_piso.iter().enumerate().filter(|(_, x)| x.con_losa) {
        let Some(suyo) = pisos
            .iter()
            .position(|p| normal(p) == normal(&de_losa.piso))
        else {
            continue;
        };
        // Los pisos de encima, hasta el siguiente que sí está en la tabla.
        let sin_fila: Vec<&String> = pisos[suyo + 1..]
            .iter()
            .take_while(|p| !con_fila(p, por_piso))
            .copied()
            .collect();
        let nivel_de = |piso: &str| {
            let suyo = |x: &&super::peso::Nivel| x.pisos.iter().any(|p| normal(p) == normal(piso));
            en.niveles.iter().find(suyo)
        };
        let Some(de_la_losa) = nivel_de(&de_losa.piso) else {
            continue;
        };
        let mut de_encima: Vec<&super::peso::Nivel> = Vec::new();
        for nivel in sin_fila.iter().filter_map(|p| nivel_de(p)) {
            if nivel.nombre != de_la_losa.nombre
                && !de_encima.iter().any(|x| x.nombre == nivel.nombre)
            {
                de_encima.push(nivel);
            }
        }
        for nivel in de_encima {
            let fuerza_de = |nombre: &str, i: usize| {
                let filas = &en.reparto[i]?.niveles;
                filas
                    .iter()
                    .find(|f| f.nivel == nombre)
                    .map(|f| f.fuerza_kn)
            };
            let partes = DIRECCIONES.map(|d| {
                let i = d.indice();
                let (suya, de_abajo) = (
                    fuerza_de(&nivel.nombre, i)?,
                    fuerza_de(&de_la_losa.nombre, i)?,
                );
                (suya + de_abajo > 0.0).then_some(suya / (suya + de_abajo))
            });
            let [Some(en_x), Some(en_y)] = partes else {
                r.avisar(format!(
                    "La tabla «Story Forces» no trae el cortante al pie de «{}» y no hay reparto \
                     de fuerzas calculado con que separar su fuerza: queda sumada a la de «{}», \
                     con la dimensión de esa losa.",
                    nivel.pisos.join("» y «"),
                    de_losa.piso
                ));
                continue;
            };
            // La dimensión del nivel: la mayor de las de sus pisos sin fila.
            let suyos = nivel
                .pisos
                .iter()
                .filter(|p| sin_fila.iter().any(|s| normal(s) == normal(p)));
            let medidas: Vec<_> = suyos
                .clone()
                .filter_map(|p| dimension_de(en.p, en.g, p))
                .collect();
            let Some(origen) = medidas.first().map(|m| m.origen.clone()) else {
                let _: Option<()> = r.falta(
                    "torsión accidental",
                    format!(
                        "el nivel «{}» no tiene losa y recibe fuerza, pero no tiene vigas ni \
                         riostras ni nudos con masa de los que sacar su dimensión en planta",
                        nivel.nombre
                    ),
                    "«diafragmas» en el proyecto, con «dimension_x_m», «dimension_y_m» y su «motivo»",
                );
                continue;
            };
            let dimension = DIRECCIONES.map(|d| {
                let de = medidas.iter().map(|m| m.perpendicular_a(d.indice()));
                de.fold(0.0, f64::max)
            });
            let parte = [en_x, en_y];
            let fuerza = [0, 1].map(|i| de_losa.fuerza_kn[i] * parte[i]);
            nuevos.push((
                k,
                TorsionDePiso {
                    piso: nivel.pisos.join(" y "),
                    caso: String::new(),
                    con_losa: false,
                    fuerza_kn: fuerza,
                    origen_de_la_fuerza: format!(
                        "«Story Forces» no trae este nivel: es la parte de la fuerza medida al \
                         pie de «{}» ({} kN en X y {} kN en Y) que el reparto calculado da al \
                         nivel «{}», el {:.2} % en X y el {:.2} % en Y (2.10.8.1.7)",
                        de_losa.piso,
                        n(de_losa.fuerza_kn[0]),
                        n(de_losa.fuerza_kn[1]),
                        nivel.nombre,
                        100.0 * en_x,
                        100.0 * en_y
                    ),
                    dimension_m: dimension,
                    origen_de_la_dimension: origen,
                    momento_knm: [0, 1].map(|i| EXCENTRICIDAD * dimension[i] * fuerza[i]),
                    se_suma: !(0..2).any(|i| suyos.clone().all(|p| (en.es_flexible)(p, i))),
                    se_suma_en: [0, 1].map(|i| !suyos.clone().all(|p| (en.es_flexible)(p, i))),
                    torsor_acumulado_pedido_knm: [0.0; 2],
                    torsor_acumulado_del_caso_knm: 0.0,
                },
            ));
        }
    }
    // Se insertan de arriba abajo para no mover los índices, y cada losa cede lo separado.
    for (k, nuevo) in nuevos.into_iter().rev() {
        let de_losa = &mut por_piso[k];
        for i in 0..2 {
            de_losa.fuerza_kn[i] -= nuevo.fuerza_kn[i];
            de_losa.momento_knm[i] = EXCENTRICIDAD * de_losa.dimension_m[i] * de_losa.fuerza_kn[i];
        }
        de_losa.origen_de_la_fuerza = format!(
            "{}, menos la parte del nivel sin losa de encima, «{}»",
            de_losa.origen_de_la_fuerza, nuevo.piso
        );
        por_piso.insert(k + 1, nuevo);
    }
}
