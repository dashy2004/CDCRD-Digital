//! Lectura de las figuras sísmicas en un punto: Ss, S1, zona y campo cercano.

use serde::Serialize;

use super::datos::{mapas, MapaDeCurvas};
use super::geometria::{a_la_izquierda, a_la_mas_cercana, a_polilinea, dentro, Vertice};
use super::Punto;
use crate::verificaciones::redondear;
use crate::{ErrorNucleo, Resultado};

/// Holgura para un punto en la orilla: el contorno digitalizado se separa de la costa de la
/// figura hasta 1.3 km.
const HOLGURA_DE_COSTA_KM: f64 = 2.0;
/// Media separación típica entre curvas: por debajo, la zona depende del trazo.
const CERCA_DEL_LIMITE_KM: f64 = 2.0;
/// Una curva del mapa de Ss, en g: margen alrededor del umbral de zonas.
const CERCA_DEL_UMBRAL_G: f64 = 0.03;
/// Ancho del trazo de una falla en la figura, más el error de georreferencia.
const MARGEN_DE_FALLA_KM: f64 = 1.0;
/// Más lejos que esto de toda curva, el valor es el de la última curva y no una interpolación.
const LEJOS_DE_CURVAS_KM: f64 = 12.0;
/// Tramos, en g, donde los rótulos no avanzan al ritmo de las curvas. El segundo de Ss empieza en
/// 1.15 y no en la maestra de 1.10: la curva que le sigue a esa lleva su propio rótulo.
const TRAMOS_DE_SS: [(f64, f64); 2] = [(0.70, 0.90), (1.15, 1.30)];
const TRAMOS_DE_S1: [(f64, f64); 1] = [(0.30, 0.50)];
/// Lo que la malla se separa del nivel de una curva, en g: dentro de la de 1.15 llega a 1.151.
const HOLGURA_DE_MALLA_G: f64 = 0.002;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum Zona {
    I,
    II,
}

/// Lo que dicen las Figuras 3 a 6 del CDCRD (Mapas 1, 6, 7 y 11 del R-001) en un punto.
#[derive(Clone, Debug, Serialize)]
pub struct Ubicacion {
    pub lat: f64,
    pub lon: f64,
    /// Aceleraciones de referencia leídas del mapa, en g.
    pub ss_mapa: f64,
    pub s1_mapa: f64,
    /// Zona según el límite dibujado en la Figura 3.
    pub zona: Zona,
    /// Zona según el umbral de 0.95 g aplicado al Ss leído.
    pub zona_por_ss: Zona,
    pub distancia_al_limite_de_zonas_km: f64,
    /// A 5 km o menos de una traza de falla, o dentro del área rayada de la Figura 6.
    pub campo_cercano: bool,
    pub en_area_rayada: bool,
    pub distancia_a_falla_km: f64,
    pub avisos: Vec<String>,
}

fn validar(p: Punto) -> Resultado<Vertice> {
    let malo = |motivo: &str| {
        Err(ErrorNucleo::Entrada(format!(
            "{motivo}: latitud {}, longitud {}",
            p.lat, p.lon
        )))
    };
    if !p.lat.is_finite() || !p.lon.is_finite() {
        return malo("la latitud y la longitud deben ser números");
    }
    if p.lon > 0.0 && p.lat < 0.0 {
        return malo("la latitud va primero y es positiva; la longitud es negativa (oeste). ¿Están invertidas?");
    }
    if p.lon > 0.0 {
        return malo("al oeste de Greenwich la longitud es negativa");
    }
    Ok((p.lon, p.lat))
}

/// Comprueba que el punto está en tierra firme del país; da la distancia a la costa si se
/// admite por holgura.
fn en_el_pais(v: Vertice) -> Resultado<Option<f64>> {
    let z = &mapas().zonas;
    if dentro(v, &z.contorno) {
        return Ok(None);
    }
    if z.islas.iter().any(|isla| dentro(v, isla)) {
        return Err(ErrorNucleo::Entrada(
            "el punto cae en una isla adyacente: las curvas de las Figuras 4 y 5 no la cubren"
                .to_owned(),
        ));
    }
    match a_polilinea(v, &z.contorno) {
        Some((d, _)) if d <= HOLGURA_DE_COSTA_KM => Ok(Some(d)),
        Some((d, _)) => Err(ErrorNucleo::Entrada(format!(
            "el punto (latitud {}, longitud {}) queda fuera de la República Dominicana, a {d:.0} km de su \
             contorno en la Figura 3: los mapas no dan valores ahí",
            v.1, v.0
        ))),
        None => Err(ErrorNucleo::Entrada("falta el contorno del país".to_owned())),
    }
}

fn leer(
    mapa: &MapaDeCurvas,
    v: Vertice,
    nombre: &str,
    tramos: &[(f64, f64)],
    avisos: &mut Vec<String>,
) -> Resultado<f64> {
    let valor = mapa.malla.valor(v.0, v.1).ok_or_else(|| {
        ErrorNucleo::Entrada(format!("el punto queda fuera de las curvas de {nombre}"))
    })?;
    if let Some((d, nivel)) = mapa.curva_mas_cercana(v) {
        if d > LEJOS_DE_CURVAS_KM {
            avisos.push(format!(
                "{nombre}: la curva más cercana ({nivel:.2} g) está a {d:.0} km; más allá de la última curva el \
                 mapa no da más detalle y se toma {valor:.2} g."
            ));
        }
    }
    let en_medio =
        |(a, b): &&(f64, f64)| valor > a + HOLGURA_DE_MALLA_G && valor < b - HOLGURA_DE_MALLA_G;
    if let Some((a, b)) = tramos.iter().find(en_medio) {
        avisos.push(format!(
            "{nombre} = {valor:.2} g cae en el tramo de {a:.2} a {b:.2} g, donde los rótulos de las curvas no \
             avanzan parejo: el valor es menos firme que en el resto del mapa."
        ));
    }
    Ok(redondear(valor, 3))
}

/// Lee las figuras en el punto. Un punto fuera del país o de las curvas es un error.
pub fn ubicar(p: Punto) -> Resultado<Ubicacion> {
    let v = validar(p)?;
    let m = mapas();
    let mut avisos = Vec::new();
    if let Some(d) = en_el_pais(v)? {
        avisos.push(format!(
            "El punto queda {d:.1} km fuera del contorno digitalizado; se toma como punto de costa."
        ));
    }
    let ss = leer(&m.ss, v, "Ss", &TRAMOS_DE_SS, &mut avisos)?;
    let s1 = leer(&m.s1, v, "S1", &TRAMOS_DE_S1, &mut avisos)?;

    let zona = match a_la_izquierda(v, &m.zonas.frontera) {
        Some(false) => Zona::II,
        _ => Zona::I,
    };
    let zona_por_ss = if ss > m.zonas.umbral_ss_g {
        Zona::I
    } else {
        Zona::II
    };
    let al_limite = a_polilinea(v, &m.zonas.frontera).map_or(f64::INFINITY, |d| d.0);
    if zona != zona_por_ss {
        avisos.push(format!(
            "La Figura 3 deja el punto en Zona {zona:?}, pero con Ss = {ss:.2} g el umbral de {:.2} g (2.9.4.1) da \
             Zona {zona_por_ss:?}: el límite dibujado sigue la curva de 1.00 g, no la de 0.95 g.",
            m.zonas.umbral_ss_g
        ));
    } else if al_limite <= CERCA_DEL_LIMITE_KM
        || (ss - m.zonas.umbral_ss_g).abs() <= CERCA_DEL_UMBRAL_G
    {
        avisos.push(format!(
            "El punto está a {al_limite:.1} km del límite entre zonas y Ss = {ss:.2} g roza el umbral de {:.2} g: \
             la zona puede cambiar con un error pequeño de ubicación.",
            m.zonas.umbral_ss_g
        ));
    }

    let a_falla =
        a_la_mas_cercana(v, m.campo.fallas.iter().map(Vec::as_slice)).unwrap_or(f64::INFINITY);
    let en_area = m.campo.areas.iter().any(|a| dentro(v, a));
    let limite = m.campo.distancia_km;
    let por_distancia = a_falla <= limite;
    if por_distancia != en_area {
        avisos.push(if en_area {
            format!(
                "El punto está dentro del área rayada de la Figura 6, aunque a {a_falla:.1} km de la traza más \
                 cercana: se toma como campo cercano."
            )
        } else {
            format!(
                "El punto está a {a_falla:.1} km de una traza de falla de la Figura 6 que no lleva área rayada: \
                 por la regla de los {limite:.0} km (2.9.4.3) se toma como campo cercano."
            )
        });
    } else if (a_falla - limite).abs() <= MARGEN_DE_FALLA_KM {
        avisos.push(format!(
            "El punto está a {a_falla:.1} km de la falla más cercana, a menos de {MARGEN_DE_FALLA_KM:.0} km del \
             límite de {limite:.0} km: la figura no alcanza para decidir el campo cercano; hace falta ubicar la traza."
        ));
    }

    Ok(Ubicacion {
        lat: p.lat,
        lon: p.lon,
        ss_mapa: ss,
        s1_mapa: s1,
        zona,
        zona_por_ss,
        distancia_al_limite_de_zonas_km: redondear(al_limite, 1),
        campo_cercano: por_distancia || en_area,
        en_area_rayada: en_area,
        distancia_a_falla_km: redondear(a_falla, 1),
        avisos,
    })
}
