//! Salidas del espectro: el texto que importa ETABS y las capas para dibujar el mapa.

use super::datos::mapas;
use super::geometria::Vertice;
use super::Espectro;

/// Texto de dos columnas, período en s y aceleración en g, sin encabezado.
///
/// Es lo que lee ETABS en «Define > Functions > Response Spectrum > From File», con la opción
/// «Period vs Value» y cero líneas de encabezado. Los valores van en g: el factor de escala del
/// caso de carga lleva la gravedad en las unidades del modelo y los factores del proyecto.
pub fn texto_para_etabs(e: &Espectro) -> String {
    e.curva
        .iter()
        .map(|(t, sa)| format!("{t:.4} {sa:.5}\n"))
        .collect()
}

/// Lo que dibuja el panel de mapa, todo en longitud y latitud. No necesita internet.
pub struct CapasDelMapa {
    pub contorno: &'static [Vertice],
    pub islas: Vec<&'static [Vertice]>,
    pub provincias: Vec<&'static [Vertice]>,
    /// Límite entre la Zona I (al norte) y la Zona II.
    pub limite_de_zonas: &'static [Vertice],
    /// `(nivel en g, si es curva maestra, puntos)`.
    pub curvas_ss: Vec<(f64, bool, &'static [Vertice])>,
    pub curvas_s1: Vec<(f64, bool, &'static [Vertice])>,
    pub fallas: Vec<&'static [Vertice]>,
    pub areas_de_campo_cercano: Vec<&'static [Vertice]>,
    /// `(oeste, sur, este, norte)` de lo que hay que encuadrar.
    pub encuadre: (f64, f64, f64, f64),
}

pub fn capas_del_mapa() -> CapasDelMapa {
    let m = mapas();
    let lineas = |l: &'static [Vec<Vertice>]| l.iter().map(Vec::as_slice).collect::<Vec<_>>();
    let curvas = |c: &'static [super::datos::Curva]| {
        c.iter()
            .map(|c| (c.nivel, c.gruesa, c.puntos.as_slice()))
            .collect::<Vec<_>>()
    };
    let (mut oeste, mut sur, mut este, mut norte) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
    for (lon, lat) in &m.zonas.contorno {
        (oeste, este) = (oeste.min(*lon), este.max(*lon));
        (sur, norte) = (sur.min(*lat), norte.max(*lat));
    }
    CapasDelMapa {
        contorno: &m.zonas.contorno,
        islas: lineas(&m.zonas.islas),
        provincias: lineas(&m.zonas.provincias),
        limite_de_zonas: &m.zonas.frontera,
        curvas_ss: curvas(&m.ss.curvas),
        curvas_s1: curvas(&m.s1.curvas),
        fallas: lineas(&m.campo.fallas),
        areas_de_campo_cercano: lineas(&m.campo.areas),
        encuadre: (oeste, sur, este, norte),
    }
}
