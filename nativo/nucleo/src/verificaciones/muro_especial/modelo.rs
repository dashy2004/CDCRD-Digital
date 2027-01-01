//! Sección del muro: alas efectivas, geometría y, si el acero está declarado, lo que hace
//! falta para resolverla. El extremo 1 está en x = 0 y el sentido n comprime el extremo n.

use super::super::numeros::Res;
use super::calculo::maximo;
use super::demandas::{demandas, mayor_momento, Demanda};
use super::filas::Geometria;
use super::seccion::{
    espejo_de_barras, espejo_de_piezas, piezas, propiedades, vuelo_efectivo, AlaDePieza, Barra,
    Pieza,
};
use super::tipos::{Ala, Entrada};

/// mm: distancia supuesta de la cara al acero extremo si no hay barras concentradas.
const D_ACERO_EXTREMO: f64 = 75.0;
const LADOS: [&str; 2] = ["a", "b"];

/// Ala con su ancho efectivo de 18.10.5.2, en mm.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct AlaEfectiva {
    pub tf: f64,
    /// Vuelo efectivo total: la suma de los dos lados.
    pub vuelo: f64,
    pub rho: Option<f64>,
    pub vuelo_a: f64,
    pub vuelo_b: f64,
}

pub(super) struct Modelo {
    pub alas: [Option<AlaEfectiva>; 2],
    /// Por qué no quedó definido el ancho efectivo de algún ala.
    pub motivos_ala: Vec<String>,
    /// Sección bruta con los anchos efectivos, sin acero.
    pub geometria: Option<Vec<Pieza>>,
    /// Piezas con su cuantía y barras en mm: lo que se resuelve. Van las dos o ninguna.
    pub acero: Option<(Vec<Pieza>, Vec<Barra>)>,
    /// Por qué la sección no se puede resolver.
    pub motivo: Option<String>,
    pub con_ala: bool,
    /// Centroide desde el extremo 1, en m.
    pub xg: Option<f64>,
    /// x_centroide - x_referencia, en m.
    pub excentricidad: f64,
    pub supuesto_centroide: bool,
    pub demandas: Vec<Demanda>,
    /// Momento de 18.10.6.2(b)(i), en kN m.
    pub mu_mayor: Option<f64>,
}

/// Vuelos efectivos (a, b) de un ala, o el motivo por el que no quedan definidos.
fn vuelos(ala: &Ala, nombre: &str, altura_sobre: f64) -> Result<[f64; 2], String> {
    let mut efectivos = [0.0; 2];
    for (i, lado) in LADOS.into_iter().enumerate() {
        let (vuelo, vecina) = (ala.vuelo[i], ala.alma_vecina[i]);
        if vuelo > 0.0 && vecina.is_none() && ala.sin_alma_vecina[i] != Some(true) {
            return Err(format!(
                "declare {nombre}.alma_vecina_{lado} (distancia al alma del muro vecino) o \
                 {nombre}.sin_alma_vecina_{lado} = true"
            ));
        }
        let media = vecina.map(|distancia| distancia * 500.0);
        efectivos[i] = vuelo_efectivo(vuelo * 1000.0, media, altura_sobre * 1000.0);
    }
    Ok(efectivos)
}

/// Alas efectivas y motivos. Con algún motivo la sección no queda definida y nada que
/// dependa de ella se calcula.
fn alas_efectivas(v: &Entrada) -> ([Option<AlaEfectiva>; 2], Vec<String>) {
    let (mut alas, mut motivos) = ([None; 2], Vec::new());
    for (i, ala) in v.alas.iter().enumerate() {
        let Some(ala) = ala else { continue };
        let nombre = format!("seccion.ala_{}", i + 1);
        let Some(altura_sobre) = v.altura_sobre else {
            motivos.push(format!(
                "falta muro.hwcs: el vuelo efectivo de {nombre} no pasa del 25 % de la altura del \
                 muro sobre la seccion"
            ));
            continue;
        };
        match vuelos(ala, &nombre, altura_sobre) {
            Err(motivo) => motivos.push(motivo),
            Ok([a, b]) => {
                alas[i] = Some(AlaEfectiva {
                    tf: ala.espesor * 1000.0,
                    vuelo: a + b,
                    rho: ala.rho_l,
                    vuelo_a: a,
                    vuelo_b: b,
                });
            }
        }
    }
    (alas, motivos)
}

fn armar(k: &Geometria, alas: &[Option<AlaEfectiva>; 2], rho_alma: f64) -> Vec<Pieza> {
    let de = |ala: &Option<AlaEfectiva>| -> Option<AlaDePieza> {
        ala.map(|a| (a.tf, a.vuelo, a.rho.unwrap_or(0.0)))
    };
    piezas(k.lw, k.bw, rho_alma, de(&alas[0]), de(&alas[1]))
}

/// Por qué no se puede resolver una sección cuya geometría sí quedó definida.
fn motivo_sin_acero(v: &Entrada, alas: &[Option<AlaEfectiva>; 2]) -> Option<&'static str> {
    if v.barras.is_none() {
        Some(
            "no se declaro el acero concentrado: seccion.concentrado (lista de {x, As_mm2}, \
             vacia si no lo hay) o borde.armado_para_c",
        )
    } else if v.refuerzo.rho_l.is_none() {
        Some("falta la cuantia vertical del alma: refuerzo.rho_l, o db_l, s_l y capas")
    } else if alas.iter().flatten().any(|a| a.rho.is_none()) {
        Some(
            "falta la cuantia vertical del ala: rho_l, o db_l, s_l y capas en seccion.ala_1 o \
             ala_2",
        )
    } else {
        None
    }
}

impl Modelo {
    pub fn de(v: &Entrada, k: &Geometria) -> Res<Self> {
        let (alas, motivos_ala) = alas_efectivas(v);
        let mut m = Self {
            alas,
            motivos_ala,
            geometria: None,
            acero: None,
            motivo: None,
            con_ala: v.con_ala(),
            xg: None,
            excentricidad: 0.0,
            supuesto_centroide: false,
            demandas: Vec::new(),
            mu_mayor: None,
        };
        if m.motivos_ala.is_empty() {
            m.geometria = Some(armar(k, &m.alas, 0.0));
            m.motivo = motivo_sin_acero(v, &m.alas).map(str::to_owned);
            if let (None, Some(barras), Some(rho_l)) = (&m.motivo, &v.barras, v.refuerzo.rho_l) {
                let en_mm = barras.iter().map(|(x, area)| (x * 1000.0, *area));
                m.acero = Some((armar(k, &m.alas, rho_l), en_mm.collect()));
            }
        } else {
            m.motivo = Some(m.motivos_ala.join("; "));
        }
        m.preparar(v)?;
        Ok(m)
    }

    /// Centroide, excentricidad del eje de referencia y demandas.
    fn preparar(&mut self, v: &Entrada) -> Res<()> {
        if let Some(geometria) = &self.geometria {
            let xg = propiedades(geometria).1 / 1000.0;
            let asimetrica = (xg - v.lw / 2.0).abs() > 1e-9 * v.lw;
            if let Some(referencia) = v.x_referencia {
                let excentricidad = xg - referencia;
                if excentricidad.abs() > 1e-9 * v.lw {
                    self.excentricidad = excentricidad;
                }
            }
            self.xg = Some(xg);
            self.supuesto_centroide = v.x_referencia.is_none() && asimetrica;
        }
        self.demandas = demandas(v, self.excentricidad)?;
        // Momento de 18.10.6.2(b)(i): con combinaciones, el mayor de ellas en el centroide,
        // que no depende del eje.
        self.mu_mayor = if v.combinaciones.is_some() && v.fuerzas.mu.is_some() {
            let momentos: Vec<f64> = self.demandas.iter().map(|d| d.mu_centroide.abs()).collect();
            Some(maximo(&momentos))
        } else {
            let axiales = [v.fuerzas.pu, v.fuerzas.pu_min];
            mayor_momento(v.fuerzas.mu, axiales, self.excentricidad)
        };
        Ok(())
    }

    /// (piezas, barras, dt) vistos desde el extremo que se comprime; `None` si la sección no
    /// se puede resolver.
    pub fn vista(&self, lw: f64, sentido: usize) -> Option<(Vec<Pieza>, Vec<Barra>, f64)> {
        let (piezas, barras) = self.acero.as_ref()?;
        let (piezas, barras) = if sentido == 1 {
            (piezas.clone(), barras.clone())
        } else {
            (espejo_de_piezas(lw, piezas), espejo_de_barras(lw, barras))
        };
        let lejanas: Vec<f64> = barras
            .iter()
            .filter(|(x, area)| *x > lw / 2.0 && *area > 0.0)
            .map(|(x, _)| *x)
            .collect();
        let dt = if lejanas.is_empty() {
            lw - D_ACERO_EXTREMO
        } else {
            maximo(&lejanas)
        };
        Some((piezas, barras, dt))
    }
}
