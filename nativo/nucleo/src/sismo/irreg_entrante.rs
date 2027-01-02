//! Esquina reentrante (H-2) de la Tabla 12 (2.10.4.1, p. 62 del PDF, y Figura 11).
//!
//! Cada planta trae dos medidas (`entrantes`). Si la firme pasa del límite en las dos
//! direcciones, hay. Si ni la envolvente pasa, no hay. Entre las dos queda por decidir, con
//! las dos medidas y la posición, y entra en las faltas: nunca un «no hay» callado. Lo resuelve
//! quien proyecta declarando «irregularidades.H-2» con su motivo.

use super::huella::{self, Entrante, Salida};
use super::irreg_desfase::Contexto;
use super::irreg_planta::{limite_de_proyeccion, H2, TABLAS_DE_PLANTA};
use super::irregularidades::{mayor_que, Irregularidad, HAY, SIN_COMPROBAR};
use super::pasos::{n, Registro};

/// H-2: las dos proyecciones más allá de la esquina pasan del 20 % de la dimensión.
pub(super) fn h2(c: &Contexto, r: &mut Registro) -> (Irregularidad, Vec<(String, Entrante)>) {
    let (Some(geo), Ok(limite)) = (c.geo, limite_de_proyeccion(c)) else {
        let falta = "no se conoce la planta de ningún nivel con losa";
        return (
            H2.sin_comprobar(c.categoria, falta, TABLAS_DE_PLANTA),
            Vec::new(),
        );
    };
    let entrantes: Vec<(String, Entrante)> = geo
        .plantas
        .iter()
        .filter_map(|p| Some((p.piso.clone(), huella::entrante(p, c.g, limite)?)))
        .collect();
    for (piso, x) in entrantes.iter().filter(|(_, x)| x.rendijas > 0) {
        r.avisar(format!(
            "En «{piso}», {} rendija(s) de menos de 5 cm entre paños se rellenaron antes de medir \
             la esquina reentrante: son juntas, no entrantes.",
            x.rendijas
        ));
    }
    let firme = |x: &Entrante| {
        format!(
            "menor de Xp/Dx = {}/{} = {:.4} e Yp/Dy = {}/{} = {:.4}, en la esquina de {}{}",
            n(x.proyeccion_x_m),
            n(x.dimension_x_m),
            x.parte_x,
            n(x.proyeccion_y_m),
            n(x.dimension_y_m),
            x.parte_y,
            x.esquina,
            if x.losa.is_empty() {
                String::new()
            } else {
                format!(", en {}, con sus dimensiones", x.losa)
            }
        )
    };
    let envolvente = |x: &Entrante| {
        if x.envolvente_donde.is_empty() {
            return String::new();
        }
        let girada = if x.giro_grados == 0.0 {
            String::new()
        } else {
            format!(
                ", medido en los ejes de la planta, girados {:.1}°",
                x.giro_grados
            )
        };
        format!(
            " La envolvente del entrante que más entra, {}, es {}/{} = {:.4} en X y {}/{} = \
             {:.4} en Y{girada}.",
            x.envolvente_donde,
            n(x.envolvente_x_m),
            n(x.dimension_x_m),
            x.envolvente_parte_x,
            n(x.envolvente_y_m),
            n(x.dimension_y_m),
            x.envolvente_parte_y
        )
    };
    let medidas = entrantes
        .iter()
        .map(|(piso, x)| mayor_que((piso, ""), firme(x), x.menor_parte(), limite, ""));
    let mut resultado = H2.medida(c.categoria, medidas.collect(), TABLAS_DE_PLANTA);
    let deducida = geo.plantas.iter().any(|p| p.origen.starts_with("deducida"));
    let origen = if deducida {
        " La planta se dedujo de los nudos con viga, no de los paños: un voladizo de losa sin \
         vigas no se ve."
    } else {
        ""
    };
    let de_la = |salida: Salida| {
        let suyos = entrantes.iter().filter(|(_, x)| x.salida(limite) == salida);
        suyos.max_by(|a, b| {
            let (a, b) = (a.1.menor_envolvente(), b.1.menor_envolvente());
            a.total_cmp(&b)
        })
    };
    let por_decidir = de_la(Salida::PorDecidir).filter(|_| de_la(Salida::Hay).is_none());
    resultado.detalle = match (resultado.la_que_rige(), por_decidir) {
        (Some(m), _) if m.pasa => format!(
            "HAY esquina reentrante en «{}»: {}; las dos proyecciones pasan del {:.0} % de la \
             dimensión de la planta.{origen}",
            m.nivel,
            m.que,
            100.0 * m.limite
        ),
        (_, Some((piso, x))) => {
            // Ni «hay» ni «no hay»: no se da un «no hay» callado.
            let (dicho, razon) = match &x.conjunto {
                // Losa a losa no hay, y con la junta rellena sí: las dos lecturas a la vista.
                Some(conjunto) => (
                    format!(
                        "en «{piso}» las losas están separadas por una junta de menos de 5 cm. \
                         Losa a losa no hay ({}).{} Con la junta rellena, el nivel entero da \
                         {}.{} Si la junta separa de verdad los dos cuerpos, no hay; si es un \
                         corte del dibujo o del modelo, hay.",
                        firme(x),
                        envolvente(x),
                        firme(conjunto),
                        envolvente(conjunto)
                    ),
                    "",
                ),
                None => (
                    format!(
                        "en «{piso}» la medida firme no pasa del {:.0} % en las dos direcciones \
                         ({}) y la envolvente sí.{}",
                        100.0 * limite,
                        firme(x),
                        envolvente(x)
                    ),
                    " Un entrante escalonado, con alas estrechas o en medio de un lado no se \
                     resuelve con una sola medida",
                ),
            };
            resultado.estado = SIN_COMPROBAR;
            // La falta se escribe seguida de un punto: aquí va sin el suyo.
            let sin_punto = format!("{dicho}{razon}");
            resultado.falta = Some(format!(
                "hay que decidir si hay esquina reentrante: {}",
                sin_punto.trim_end_matches('.')
            ));
            format!("HAY QUE DECIDIR si hay esquina reentrante: {dicho}{origen}")
        }
        (Some(m), None) => {
            let suyo = entrantes.iter().find(|(piso, _)| *piso == m.nivel);
            format!(
                "NO HAY esquina reentrante. La que más entra está en «{}»: {}; no pasan las dos \
                 del {:.0} %.{}{origen}",
                m.nivel,
                m.que,
                100.0 * m.limite,
                suyo.map_or(String::new(), |(_, x)| envolvente(x))
            )
        }
        (None, None) => "NO HAY esquina reentrante: ninguna planta tiene entrante.".to_owned(),
    };
    let decidida = por_decidir.is_some().then(|| resultado.detalle.clone());
    resultado.avisar_de_lo_cercano(r);
    let mut resultado = resultado.con_lo_declarado(c.p.irregularidades.get("H-2"), r);
    // Lo declarado decide lo que quedó por decidir, y las dos medidas siguen a la vista.
    if let (Some(medido), Some(motivo), true) = (
        decidida,
        &resultado.declarado,
        resultado.estado != SIN_COMPROBAR,
    ) {
        resultado.detalle = format!(
            "{} esquina reentrante, por lo declarado en lo que quedó por decidir: {motivo}. {}",
            if resultado.estado == HAY {
                "HAY"
            } else {
                "NO HAY"
            },
            medido.trim_start_matches("HAY QUE DECIDIR si hay esquina reentrante: ")
        );
    }
    (resultado, entrantes)
}
