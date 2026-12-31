//! Geometría sobre el mapa: distancias en km y polígonos, con puntos en longitud y latitud.

/// Radio medio de la Tierra, en km.
const RADIO_KM: f64 = 6371.0088;

/// `(longitud, latitud)` en grados decimales.
pub type Vertice = (f64, f64);

/// Pasa a km sobre un plano tangente en `origen`. Vale para distancias de decenas de km.
fn plano(origen: Vertice, p: Vertice) -> (f64, f64) {
    let grado = RADIO_KM.to_radians();
    (
        (p.0 - origen.0) * grado * origen.1.to_radians().cos(),
        (p.1 - origen.1) * grado,
    )
}

/// Punto del segmento más cercano al origen del plano, y su distancia.
fn al_segmento(a: (f64, f64), b: (f64, f64)) -> f64 {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    let largo2 = dx * dx + dy * dy;
    let t = if largo2 > 0.0 {
        (-(a.0 * dx + a.1 * dy) / largo2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (a.0 + t * dx).hypot(a.1 + t * dy)
}

/// Distancia en km del punto a una polilínea, y el índice de su tramo más cercano.
pub fn a_polilinea(p: Vertice, linea: &[Vertice]) -> Option<(f64, usize)> {
    let cerca =
        |(i, par): (usize, &[Vertice])| (al_segmento(plano(p, par[0]), plano(p, par[1])), i);
    let tramos = linea.windows(2).enumerate().map(cerca);
    let mejor = tramos.min_by(|a, b| a.0.total_cmp(&b.0));
    mejor.or_else(|| {
        linea
            .first()
            .map(|v| (al_segmento(plano(p, *v), plano(p, *v)), 0))
    })
}

/// Distancia en km del punto a la más cercana de varias polilíneas.
pub fn a_la_mas_cercana<'a>(
    p: Vertice,
    lineas: impl IntoIterator<Item = &'a [Vertice]>,
) -> Option<f64> {
    let distancias = lineas.into_iter().filter_map(|l| a_polilinea(p, l));
    distancias.map(|d| d.0).min_by(f64::total_cmp)
}

/// Si el punto cae dentro del polígono. El último vértice puede repetir el primero o no.
pub fn dentro(p: Vertice, poligono: &[Vertice]) -> bool {
    let n = poligono.len();
    let mut dentro = false;
    for i in 0..n {
        let (a, b) = (poligono[i], poligono[(i + 1) % n]);
        let cruza = (a.1 > p.1) != (b.1 > p.1);
        if cruza && p.0 < a.0 + (p.1 - a.1) * (b.0 - a.0) / (b.1 - a.1) {
            dentro = !dentro;
        }
    }
    dentro
}

/// Si el punto queda a la izquierda de la polilínea, mirando en su sentido de avance. Se decide
/// con el tramo más cercano.
pub fn a_la_izquierda(p: Vertice, linea: &[Vertice]) -> Option<bool> {
    let (_, i) = a_polilinea(p, linea)?;
    let (a, b) = (plano(p, linea[i]), plano(p, *linea.get(i + 1)?));
    // Producto vectorial del tramo por el vector que va de su inicio al punto (el origen).
    Some((b.0 - a.0) * (-a.1) - (b.1 - a.1) * (-a.0) > 0.0)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    const CUADRADO: [Vertice; 4] = [(-70.0, 18.0), (-69.0, 18.0), (-69.0, 19.0), (-70.0, 19.0)];

    #[test]
    fn un_grado_de_latitud_mide_unos_111_km() {
        let (d, _) = a_polilinea((-70.0, 18.0), &[(-71.0, 19.0), (-69.0, 19.0)]).unwrap();
        assert!((d - 111.19).abs() < 0.05, "{d}");
    }

    #[test]
    fn un_grado_de_longitud_se_acorta_con_la_latitud() {
        let (d, _) = a_polilinea((-70.0, 19.0), &[(-69.0, 18.0), (-69.0, 20.0)]).unwrap();
        assert!(
            (d - 111.19 * 19.0_f64.to_radians().cos()).abs() < 0.05,
            "{d}"
        );
    }

    #[test]
    fn la_distancia_se_mide_al_tramo_y_no_solo_a_sus_vertices() {
        let linea = [(-70.0, 18.0), (-69.0, 18.0), (-69.0, 19.0)];
        let (d, tramo) = a_polilinea((-69.5, 18.1), &linea).unwrap();
        assert!((d - 11.12).abs() < 0.05, "{d}");
        assert_eq!(tramo, 0);
        let (fuera, _) = a_polilinea((-68.9, 19.1), &linea).unwrap();
        assert!((fuera - 11.12_f64.hypot(10.51)).abs() < 0.1, "{fuera}");
    }

    #[test]
    fn distingue_dentro_y_fuera_de_un_poligono() {
        assert!(dentro((-69.5, 18.5), &CUADRADO));
        assert!(!dentro((-68.5, 18.5), &CUADRADO));
        assert!(!dentro((-69.5, 19.5), &CUADRADO));
        let cerrado: Vec<Vertice> = CUADRADO.iter().chain(&CUADRADO[..1]).copied().collect();
        assert!(dentro((-69.5, 18.5), &cerrado));
    }

    #[test]
    fn el_norte_de_una_linea_que_va_al_este_queda_a_su_izquierda() {
        let linea = [(-71.0, 19.0), (-70.0, 19.0), (-70.0, 18.0)];
        assert_eq!(a_la_izquierda((-70.5, 19.2), &linea), Some(true));
        assert_eq!(a_la_izquierda((-70.5, 18.8), &linea), Some(false));
        // Donde la línea baja hacia el sur, su izquierda es el este.
        assert_eq!(a_la_izquierda((-69.8, 18.5), &linea), Some(true));
        assert_eq!(a_la_izquierda((-70.5, 19.2), &[]), None);
    }

    #[test]
    fn sin_lineas_no_hay_distancia() {
        assert_eq!(a_la_mas_cercana((-70.0, 18.0), std::iter::empty()), None);
    }
}
