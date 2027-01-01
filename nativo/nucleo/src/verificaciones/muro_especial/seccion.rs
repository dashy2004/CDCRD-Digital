//! Flexocompresión por franjas de un muro hecho de rectángulos: alma y alas (ACI 318-25 SI
//! 22.2, 22.4 y 18.10.5). Solo números. Unidades: N, mm y MPa. Compresión positiva.
//!
//! La sección se describe a lo largo de lw, con x = 0 en el extremo 1. El sentido 1 comprime
//! el extremo 1; el sentido 2 se resuelve sobre la sección espejada. Cada pieza se corta en
//! franjas: la fuerza del hormigón y la del acero repartido se integran exactas y el brazo
//! del acero es el centro de la franja. El momento se toma respecto al centroide de la
//! sección bruta con los anchos efectivos.

use super::super::numeros::{mayor, menor};
use super::calculo::{acero, beta_1, minimo, potencia, suma, BLOQUE, EPSILON_CU, ES_MPA};

/// Franjas en lw; las alas llevan las que les tocan por su espesor.
pub(super) const FRANJAS: f64 = 240.0;
/// Tabla 21.2.2 (e) y (f).
pub(super) const PHI_TRACCION: f64 = 0.90;
/// Tabla 21.2.2 (b): refuerzo transversal que no es espiral.
pub(super) const PHI_COMPRESION: f64 = 0.65;
/// 22.4.2.1.
const FY_MAX_PO: f64 = 550.0;
/// Tabla 22.4.2.1 (a).
const FRACCION_PN_MAX: f64 = 0.80;

/// Rectángulo de la sección entre x0 y x1, con su ancho y su cuantía vertical repartida.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Pieza {
    pub x0: f64,
    pub x1: f64,
    pub ancho: f64,
    pub rho: f64,
}

/// Acero concentrado: (x, As).
pub(super) type Barra = (f64, f64);

/// Ala para armar la sección: espesor, vuelo efectivo total y cuantía.
pub(super) type AlaDePieza = (f64, f64, f64);

// --- 18.10.5.2 y 18.10.4.4: alas ---

/// 18.10.5.2: desde la cara del alma, el menor de media distancia al alma vecina y 25 % de
/// la altura del muro sobre la sección; nunca más que el vuelo que existe.
pub(super) fn vuelo_efectivo(
    vuelo: f64,
    media_distancia_al_alma_vecina: Option<f64>,
    altura_sobre_la_seccion: f64,
) -> f64 {
    let limite = menor(vuelo, 0.25 * altura_sobre_la_seccion);
    mayor(
        0.0,
        media_distancia_al_alma_vecina.map_or(limite, |media| menor(limite, media)),
    )
}

/// Ec. 18.10.4.4: 0.7 (1 + (bw + bcf) tcf / Acx)², entre 1.0 y 1.2.
pub(super) fn alfa_sh(bw: f64, bcf: f64, tcf: f64, acx: f64) -> f64 {
    mayor(
        1.0,
        menor(1.2, 0.7 * potencia(1.0 + (bw + bcf) * tcf / acx, 2.0)),
    )
}

// --- Geometría ---

/// Piezas de la sección: el alma de 0 a lw y el vuelo efectivo de cada ala en su espesor.
pub(super) fn piezas(
    lw: f64,
    bw: f64,
    rho_alma: f64,
    ala_1: Option<AlaDePieza>,
    ala_2: Option<AlaDePieza>,
) -> Vec<Pieza> {
    let mut lista = vec![Pieza {
        x0: 0.0,
        x1: lw,
        ancho: bw,
        rho: rho_alma,
    }];
    if let Some((tf, vuelo, rho)) = ala_1.filter(|a| a.0 > 0.0 && a.1 > 0.0) {
        lista.push(Pieza {
            x0: 0.0,
            x1: tf,
            ancho: vuelo,
            rho,
        });
    }
    if let Some((tf, vuelo, rho)) = ala_2.filter(|a| a.0 > 0.0 && a.1 > 0.0) {
        lista.push(Pieza {
            x0: lw - tf,
            x1: lw,
            ancho: vuelo,
            rho,
        });
    }
    lista
}

/// Las mismas piezas vistas desde el extremo 2.
pub(super) fn espejo_de_piezas(lw: f64, lista: &[Pieza]) -> Vec<Pieza> {
    let espejada = |p: &Pieza| Pieza {
        x0: lw - p.x1,
        x1: lw - p.x0,
        ..*p
    };
    lista.iter().map(espejada).collect()
}

/// Las mismas barras vistas desde el extremo 2.
pub(super) fn espejo_de_barras(lw: f64, barras: &[Barra]) -> Vec<Barra> {
    barras.iter().map(|(x, area)| (lw - x, *area)).collect()
}

/// (área, centroide desde x = 0, inercia centroidal) de la sección bruta.
pub(super) fn propiedades(lista: &[Pieza]) -> (f64, f64, f64) {
    let area = suma(lista.iter().map(|p| (p.x1 - p.x0) * p.ancho));
    let estatico = suma(
        lista
            .iter()
            .map(|p| (p.x1 - p.x0) * p.ancho * (p.x0 + p.x1) / 2.0),
    );
    let xg = estatico / area;
    let inercia = suma(lista.iter().map(|p| {
        p.ancho * potencia(p.x1 - p.x0, 3.0) / 12.0
            + (p.x1 - p.x0) * p.ancho * potencia((p.x0 + p.x1) / 2.0 - xg, 2.0)
    }));
    (area, xg, inercia)
}

fn acero_total(lista: &[Pieza], barras: &[Barra]) -> f64 {
    suma(lista.iter().map(|p| (p.x1 - p.x0) * p.ancho * p.rho))
        + suma(barras.iter().map(|(_, area)| *area))
}

/// Ancho medio de la sección entre x = 0 y `profundidad`: el b representativo de R18.10.6.2.
pub(super) fn ancho_medio(lista: &[Pieza], profundidad: f64) -> f64 {
    let area = suma(
        lista
            .iter()
            .map(|p| mayor(0.0, menor(p.x1, profundidad) - p.x0) * p.ancho),
    );
    area / profundidad
}

/// Menor ancho total de la sección entre x = 0 y `profundidad`.
pub(super) fn ancho_minimo(lista: &[Pieza], profundidad: f64) -> f64 {
    let mut cortes = vec![0.0, profundidad];
    for x in lista.iter().flat_map(|p| [p.x0, p.x1]) {
        if 0.0 < x && x < profundidad && !cortes.contains(&x) {
            cortes.push(x);
        }
    }
    cortes.dedup();
    cortes.sort_by(f64::total_cmp);
    let anchos: Vec<f64> = cortes
        .windows(2)
        .map(|par| {
            let medio = (par[0] + par[1]) / 2.0;
            suma(
                lista
                    .iter()
                    .filter(|p| p.x0 <= medio && medio < p.x1)
                    .map(|p| p.ancho),
            )
        })
        .collect();
    minimo(&anchos)
}

/// 18.10.6.3: (extremo 1, extremo 2) con la sección bruta de anchos efectivos y respuesta
/// lineal. `mu` comprime el extremo 1 si es positivo. `pu` en N, `mu` en N mm.
pub(super) fn esfuerzos_extremos(pu: f64, mu: f64, lista: &[Pieza], lw: f64) -> (f64, f64) {
    let (area, xg, inercia) = propiedades(lista);
    (
        pu / area + mu * xg / inercia,
        pu / area - mu * (lw - xg) / inercia,
    )
}

/// Franjas de todas las piezas, de ancho lw/FRANJAS o menos.
pub(super) fn cortar(lista: &[Pieza], lw: f64) -> Vec<Pieza> {
    let paso = lw / FRANJAS;
    let mut franjas = Vec::new();
    for p in lista {
        let n = mayor(1.0, ((p.x1 - p.x0) / paso - 1e-9).ceil());
        let dx = (p.x1 - p.x0) / n;
        let mut i = 0.0;
        while i < n {
            franjas.push(Pieza {
                x0: p.x0 + i * dx,
                x1: p.x0 + (i + 1.0) * dx,
                ..*p
            });
            i += 1.0;
        }
    }
    franjas
}

// --- 22.2: fuerzas de la sección para un eje neutro dado ---

/// Integral de la tensión del acero repartido (compresión +) desde el punto en que deja de
/// fluir en compresión.
fn primitiva_acero(x: f64, c: f64, fy: f64) -> f64 {
    let k = ES_MPA * EPSILON_CU / c;
    let (xa, xb) = (c - fy / k, c + fy / k);
    if x <= xa {
        fy * (x - xa)
    } else if x <= xb {
        k * (c * (x - xa) - (x * x - xa * xa) / 2.0)
    } else {
        -fy * (x - xb)
    }
}

/// Un sentido listo para resolver: la fibra comprimida es x = 0 y `dt` la distancia al acero
/// extremo en tracción.
pub(super) struct Sentido {
    pub franjas: Vec<Pieza>,
    pub barras: Vec<Barra>,
    pub fc: f64,
    pub fy: f64,
    pub lw: f64,
    pub dt: f64,
    pub ag: f64,
    pub xg: f64,
    pub pn_bal: f64,
}

impl Sentido {
    /// `lista` y `barras` vistas desde el extremo que se comprime.
    pub fn de(lista: &[Pieza], barras: &[Barra], (fc, fy): (f64, f64), lw: f64, dt: f64) -> Self {
        let (ag, xg, _) = propiedades(lista);
        let mut sentido = Self {
            franjas: cortar(lista, lw),
            barras: barras.to_vec(),
            fc,
            fy,
            lw,
            dt,
            ag,
            xg,
            pn_bal: 0.0,
        };
        let c_bal = EPSILON_CU * dt / (EPSILON_CU + fy / ES_MPA);
        sentido.pn_bal = sentido.evaluar(c_bal).0;
        sentido
    }

    /// (axial, momento respecto al centroide) con la fibra x = 0 a 0.003 y el eje neutro en
    /// `c`. N y N mm.
    pub fn evaluar(&self, c: f64) -> (f64, f64) {
        let (fc, fy, xg) = (self.fc, self.fy, self.xg);
        let a = menor(beta_1(fc) * c, self.lw);
        let (mut axial, mut momento) = (0.0, 0.0);
        for p in &self.franjas {
            let cubierto = menor(p.x1, a) - p.x0;
            if cubierto > 0.0 {
                // Sin el hormigón que desplaza el acero.
                let hormigon = BLOQUE * fc * p.ancho * (1.0 - p.rho) * cubierto;
                axial += hormigon;
                momento += hormigon * (xg - p.x0 - cubierto / 2.0);
            }
            if p.rho > 0.0 {
                let repartido =
                    p.rho * p.ancho * (primitiva_acero(p.x1, c, fy) - primitiva_acero(p.x0, c, fy));
                axial += repartido;
                momento += repartido * (xg - (p.x0 + p.x1) / 2.0);
            }
        }
        for (x, area) in &self.barras {
            let barra = area * acero(*x, c, fy, a, fc);
            axial += barra;
            momento += barra * (xg - x);
        }
        (axial, momento)
    }

    /// Deformación neta del acero extremo en tracción (Fig. R21.2.2a).
    pub fn deformacion_traccion(&self, c: f64) -> f64 {
        EPSILON_CU * (self.dt - c) / c
    }
}

// --- 21.2.2: phi ---

/// Lectura de phi: ACI 318-25 (Tabla 21.2.2 y 21.2.2.3) o CDCRD T5 (Tabla 21).
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Lectura {
    Aci,
    Codigo,
}

/// Tabla 21.2.2, refuerzo transversal que no es espiral: 0.65 + 0.25 (et - ety)/0.003.
pub(super) fn phi_aci(et: f64, ety: f64) -> f64 {
    mayor(
        PHI_COMPRESION,
        menor(PHI_TRACCION, PHI_COMPRESION + 0.25 * (et - ety) / 0.003),
    )
}

/// CDCRD T5, Tabla 21, tal como está impresa: en la transición 0.75 + 0.15 (et - ety)/0.003.
pub(super) fn phi_codigo(et: f64, ety: f64) -> f64 {
    if et <= ety {
        return PHI_COMPRESION;
    }
    menor(PHI_TRACCION, 0.75 + 0.15 * (et - ety) / 0.003)
}

/// 21.2.2.3: entre 0.1 f'c Ag y Pn,bal, phi no pasa de la recta de 0.90 a 0.65.
pub(super) fn tope_phi_por_axial(pn: f64, pn_bal: f64, fc: f64, ag: f64) -> f64 {
    let inicio = 0.1 * fc * ag;
    if pn_bal <= inicio || !(inicio <= pn && pn <= pn_bal) {
        return PHI_TRACCION;
    }
    PHI_TRACCION - (PHI_TRACCION - PHI_COMPRESION) * (pn - inicio) / (pn_bal - inicio)
}

/// phi de la lectura dada para el eje neutro `c` y el axial nominal `pn`.
pub(super) fn phi_en(c: f64, pn: f64, sentido: &Sentido, lectura: Lectura) -> f64 {
    let et = sentido.deformacion_traccion(c);
    // 21.2.2.1.
    let ety = sentido.fy / ES_MPA;
    match lectura {
        Lectura::Codigo => phi_codigo(et, ety),
        Lectura::Aci => menor(
            phi_aci(et, ety),
            tope_phi_por_axial(pn, sentido.pn_bal, sentido.fc, sentido.ag),
        ),
    }
}

/// (Po, Pn,max) de 22.4.2.1 y Ec. 22.4.2.2, con estribos: 0.80 Po y fy hasta 550 MPa.
pub(super) fn axial_maximo(lista: &[Pieza], barras: &[Barra], fc: f64, fy: f64) -> (f64, f64) {
    let (ag, ast) = (propiedades(lista).0, acero_total(lista, barras));
    let po = BLOQUE * fc * (ag - ast) + menor(fy, FY_MAX_PO) * ast;
    (po, FRACCION_PN_MAX * po)
}

/// Bisección: `residuo` es negativo por debajo de la raíz.
pub(super) fn biseccion(
    residuo: impl Fn(f64) -> f64,
    mut bajo: f64,
    mut alto: f64,
    pasos: usize,
) -> f64 {
    for _ in 0..pasos {
        let medio = (bajo + alto) / 2.0;
        if residuo(medio) < 0.0 {
            bajo = medio;
        } else {
            alto = medio;
        }
    }
    (bajo + alto) / 2.0
}
