//! Datos de los mapas y tablas sísmicas, incluidos en el programa: no se lee nada del disco.

use std::sync::OnceLock;

use serde::Deserialize;

use super::geometria::Vertice;

/// Malla regular de un parámetro del mapa. Filas de sur a norte; en cada fila, de oeste a este.
#[derive(Deserialize)]
pub struct Malla {
    pub lon0: f64,
    pub lat0: f64,
    pub paso: f64,
    pub nx: usize,
    pub ny: usize,
    pub escala: f64,
    pub valores: Vec<i32>,
}

#[derive(Deserialize)]
pub struct Curva {
    pub nivel: f64,
    pub gruesa: bool,
    pub puntos: Vec<Vertice>,
}

#[derive(Deserialize)]
pub struct MapaDeCurvas {
    pub malla: Malla,
    pub curvas: Vec<Curva>,
}

#[derive(Deserialize)]
pub struct CampoCercano {
    pub distancia_km: f64,
    pub fallas: Vec<Vec<Vertice>>,
    pub areas: Vec<Vec<Vertice>>,
}

#[derive(Deserialize)]
pub struct Zonas {
    pub umbral_ss_g: f64,
    pub frontera: Vec<Vertice>,
    pub contorno: Vec<Vertice>,
    pub islas: Vec<Vec<Vertice>>,
    pub provincias: Vec<Vec<Vertice>>,
}

#[derive(Deserialize)]
pub struct Cabecera {
    pub provincia: String,
    #[serde(alias = "localidad")]
    pub cabecera: String,
    pub lat: f64,
    pub lon: f64,
    #[cfg(test)]
    pub zona_art10: String,
}

#[derive(Deserialize)]
pub struct Cabeceras {
    pub valores: Vec<Cabecera>,
    pub otras_localidades_art10: Vec<Cabecera>,
}

/// Todo lo que sale de las figuras: se interpreta una sola vez.
pub struct Mapas {
    pub ss: MapaDeCurvas,
    pub s1: MapaDeCurvas,
    pub campo: CampoCercano,
    pub zonas: Zonas,
    pub cabeceras: Cabeceras,
}

const SS: &str = include_str!("../../../../datos/machine/mapas_sismicos/ss.json");
const S1: &str = include_str!("../../../../datos/machine/mapas_sismicos/s1.json");
const CAMPO: &str = include_str!("../../../../datos/machine/mapas_sismicos/campo_cercano.json");
const ZONAS: &str = include_str!("../../../../datos/machine/mapas_sismicos/zonas.json");
const CABECERAS: &str = include_str!("../../../../datos/machine/mapas_sismicos/cabeceras.json");
pub const TABLAS_CDCRD: &str = include_str!("../../../../datos/machine/factores_sitio.json");
pub const TABLAS_R001: &str =
    include_str!("../../../../datos/machine/mapas_sismicos/r001_espectro.json");
pub const ESPECTRO_CDCRD: &str = include_str!("../../../../datos/machine/espectro_diseno.json");

/// Los datos van dentro del programa y se comprueban en las pruebas: si no se leen, es un
/// defecto de compilación y no un error de quien lo usa.
pub fn leer<'a, T: Deserialize<'a>>(texto: &'a str, nombre: &str) -> T {
    serde_json::from_str(texto).unwrap_or_else(|e| panic!("datos incluidos de {nombre}: {e}"))
}

pub fn mapas() -> &'static Mapas {
    static MAPAS: OnceLock<Mapas> = OnceLock::new();
    MAPAS.get_or_init(|| Mapas {
        ss: leer(SS, "ss"),
        s1: leer(S1, "s1"),
        campo: leer(CAMPO, "campo cercano"),
        zonas: leer(ZONAS, "zonas"),
        cabeceras: leer(CABECERAS, "cabeceras"),
    })
}

impl Malla {
    /// Valor en g por interpolación bilineal; `None` fuera de la malla.
    pub fn valor(&self, lon: f64, lat: f64) -> Option<f64> {
        let (u, v) = ((lon - self.lon0) / self.paso, (lat - self.lat0) / self.paso);
        let dentro = u >= 0.0 && v >= 0.0 && u <= (self.nx - 1) as f64 && v <= (self.ny - 1) as f64;
        if !dentro {
            return None;
        }
        // En el borde este o norte se usa la última celda con fracción 1.
        let (i, j) = ((u as usize).min(self.nx - 2), (v as usize).min(self.ny - 2));
        let (s, t) = (u - i as f64, v - j as f64);
        let nodo = |i: usize, j: usize| f64::from(self.valores[j * self.nx + i]) / self.escala;
        Some(
            (1.0 - s) * (1.0 - t) * nodo(i, j)
                + s * (1.0 - t) * nodo(i + 1, j)
                + (1.0 - s) * t * nodo(i, j + 1)
                + s * t * nodo(i + 1, j + 1),
        )
    }
}

impl MapaDeCurvas {
    /// Curva más cercana al punto: `(distancia en km, nivel en g)`.
    pub fn curva_mas_cercana(&self, p: Vertice) -> Option<(f64, f64)> {
        let distancias = self
            .curvas
            .iter()
            .filter_map(|c| super::geometria::a_polilinea(p, &c.puntos).map(|(d, _)| (d, c.nivel)));
        distancias.min_by(|a, b| a.0.total_cmp(&b.0))
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn malla() -> Malla {
        Malla {
            lon0: -70.0,
            lat0: 18.0,
            paso: 0.5,
            nx: 3,
            ny: 2,
            escala: 100.0,
            valores: vec![10, 20, 30, 50, 60, 70],
        }
    }

    #[test]
    fn interpola_entre_los_cuatro_nodos_de_la_celda() {
        let m = malla();
        assert_eq!(m.valor(-70.0, 18.0), Some(0.10));
        assert_eq!(m.valor(-69.0, 18.5), Some(0.70));
        let centro = m.valor(-69.75, 18.25).unwrap();
        assert!((centro - 0.35).abs() < 1e-12, "{centro}");
    }

    #[test]
    fn fuera_de_la_malla_no_hay_valor() {
        let m = malla();
        assert_eq!(m.valor(-70.01, 18.2), None);
        assert_eq!(m.valor(-69.5, 18.51), None);
    }

    #[test]
    fn los_datos_incluidos_se_leen_y_son_coherentes() {
        let m = mapas();
        for mapa in [&m.ss, &m.s1] {
            assert_eq!(mapa.malla.valores.len(), mapa.malla.nx * mapa.malla.ny);
            assert!(mapa
                .curvas
                .iter()
                .all(|c| c.puntos.len() > 1 && c.nivel > 0.0));
        }
        assert!(m.campo.fallas.len() > 100 && m.campo.areas.len() == 8);
        assert!(m.zonas.frontera.len() > 30 && m.zonas.contorno.len() > 1000);
        assert_eq!(m.cabeceras.valores.len(), 32);
        assert!((m.campo.distancia_km - 5.0).abs() < 1e-12);
    }
}
