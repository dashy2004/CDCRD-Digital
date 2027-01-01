//! La entrada ya leída, en sus unidades (kN, m, MPa y mm²). Un dato opcional ausente es `None`
//! y el chequeo que lo necesita responde INCOMPLETO.

use super::lectura::Capas;
use serde_json::Value;

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Analisis {
    Lineal,
    NoLineal,
}

#[derive(Clone, Copy, PartialEq)]
pub(super) enum Metodo {
    Desplazamiento,
    Esfuerzo,
}

impl Metodo {
    pub fn nombre(self) -> &'static str {
        match self {
            Self::Desplazamiento => "desplazamiento",
            Self::Esfuerzo => "esfuerzo",
        }
    }
}

/// `alcance`: lo que se declara con true, false o null.
pub(super) struct Alcance {
    pub vaciado_en_sitio: Option<bool>,
    pub seccion_rectangular: Option<bool>,
    pub vigas_de_acople: Option<bool>,
    pub continuo_base_a_tope: Option<bool>,
    pub seccion_critica_unica: Option<bool>,
}

/// Refuerzo distribuido del alma: cuantías declaradas y calculadas con las barras.
pub(super) struct Refuerzo {
    pub rho_l_dato: Option<f64>,
    pub rho_t_dato: Option<f64>,
    pub rho_extremo: Option<f64>,
    pub s_l: Option<f64>,
    pub s_t: Option<f64>,
    pub capas: Option<Capas>,
    pub db_l: Option<f64>,
    pub db_t: Option<f64>,
    pub rho_l_calc: Option<f64>,
    pub rho_t_calc: Option<f64>,
    pub rho_l: Option<f64>,
    pub rho_t: Option<f64>,
    /// La barra distribuida mayor, si se declararon las dos.
    pub db: Option<f64>,
}

/// Otro segmento vertical que comparte la fuerza lateral (18.10.4.4).
pub(super) struct Otro {
    pub lw: f64,
    pub bw: f64,
    pub hw: f64,
    pub rho_t: f64,
    pub pu_min: Option<f64>,
}

pub(super) struct Conjunto {
    pub ve_total: f64,
    pub otros: Vec<Otro>,
}

/// `cortante`: cómo se obtuvo el cortante de diseño.
pub(super) struct Cortante {
    pub analisis: Option<Analisis>,
    pub vu_eh: Option<f64>,
    pub vu_no_sismico: Option<f64>,
    pub ve_no_lineal: Option<f64>,
    pub omega_v_dato: Option<f64>,
    pub omega_0: Option<f64>,
    pub fuente_omega_v: Option<String>,
    pub fuente_mn: Option<String>,
    pub fuente_ve: Option<String>,
    pub vn_menor: Option<bool>,
    pub conjunto: Option<Conjunto>,
}

/// Fuerzas de una sección: la crítica o la de un nivel.
#[derive(Clone, Copy)]
pub(super) struct Fuerzas {
    pub mu: Option<f64>,
    pub vu: Option<f64>,
    pub pu: Option<f64>,
    pub pu_min: Option<f64>,
}

/// Elemento especial de borde (18.10.6.4).
pub(super) struct Elemento {
    pub l_be: Option<f64>,
    pub b: Option<f64>,
    pub bc1: Option<f64>,
    pub bc2: Option<f64>,
    pub s: Option<f64>,
    pub hx: Option<f64>,
    pub db_long: Option<f64>,
    pub ancho_en_ala: Option<f64>,
    pub ash1: Option<f64>,
    pub ash2: Option<f64>,
    pub extension_vertical: Option<f64>,
}

/// Borde sin elemento especial (18.10.6.5).
pub(super) struct SinElemento {
    pub ganchos_o_estribos_u: Option<bool>,
    pub zona_critica: Option<bool>,
    pub rho_borde: Option<f64>,
    pub longitud_estribada: Option<f64>,
    pub s_borde: Option<f64>,
    pub hx: Option<f64>,
    pub db_long: Option<f64>,
}

/// Lo declarado para un extremo, o para los dos si son iguales.
#[derive(Default)]
pub(super) struct Detalle {
    pub elemento: Option<Elemento>,
    pub sin_elemento: Option<SinElemento>,
}

pub(super) struct Armado {
    pub as_extremo: f64,
    pub d_extremo: f64,
}

/// `borde`: método, eje neutro declarado y detallado.
pub(super) struct Borde {
    pub metodo: Option<Metodo>,
    pub delta_u: Option<f64>,
    pub c: Option<f64>,
    pub fuente_c: Option<String>,
    pub armado_para_c: Option<Armado>,
    /// Los dos extremos iguales.
    pub comun: Detalle,
    /// `extremo_1` y `extremo_2`, si se declaran por separado.
    pub extremos: Option<[Detalle; 2]>,
}

impl Borde {
    /// (número de extremo o `None`, su detalle): un par si los dos extremos se declaran iguales.
    pub fn bordes(&self) -> Vec<(Option<usize>, &Detalle)> {
        match &self.extremos {
            None => vec![(None, &self.comun)],
            Some(extremos) => extremos
                .iter()
                .enumerate()
                .map(|(i, d)| (Some(i + 1), d))
                .collect(),
        }
    }
}

/// Ala declarada en un extremo, con los vuelos que existen.
pub(super) struct Ala {
    pub espesor: f64,
    /// Vuelos a y b desde cada cara del alma.
    pub vuelo: [f64; 2],
    pub alma_vecina: [Option<f64>; 2],
    pub sin_alma_vecina: [Option<bool>; 2],
    pub rho_l_dato: Option<f64>,
    pub rho_l_calc: Option<f64>,
    pub rho_l: Option<f64>,
}

/// Combinación con signo: Mu positivo comprime el extremo 1.
pub(super) struct Combinacion {
    /// Cualquier valor JSON; nulo si no se declaró.
    pub id: Value,
    pub pu: f64,
    pub mu: f64,
    /// Parte sísmica y cortante total: van los cuatro o ninguno.
    pub mu_eh: Option<f64>,
    pub pu_eh: Option<f64>,
    pub vu: Option<f64>,
    pub vu_eh: Option<f64>,
}

/// Sección por encima de la crítica que se revisa.
pub(super) struct Nivel {
    pub cota: f64,
    /// Altura sobre el arranque del muro.
    pub altura: f64,
    pub especial_abajo: Option<bool>,
    pub fuente: Option<String>,
}

/// Toda la entrada. Con `nivel`, `fuerzas` son las del nivel y `critica` las de la sección
/// crítica.
pub(super) struct Entrada {
    pub alcance: Alcance,
    pub lw: f64,
    pub bw: f64,
    pub hw: f64,
    pub hw_muro: Option<f64>,
    pub lw_muro: Option<f64>,
    pub hwcs: Option<f64>,
    pub hn: Option<f64>,
    pub hu: Option<f64>,
    pub fc: f64,
    pub fy: f64,
    pub fyt: f64,
    pub lambda: f64,
    pub refuerzo: Refuerzo,
    pub cortante: Cortante,
    pub fuerzas: Fuerzas,
    pub borde: Borde,
    /// Ala del extremo 1 (x = 0) y del extremo 2 (x = lw).
    pub alas: [Option<Ala>; 2],
    pub area_bruta: f64,
    /// Acero concentrado (x, As en mm²); `None` si no se declaró.
    pub barras: Option<Vec<(f64, f64)>>,
    pub cota_arranque: Option<f64>,
    pub cota_critica: Option<f64>,
    pub combinaciones: Option<Vec<Combinacion>>,
    pub x_referencia: Option<f64>,
    pub critica: Option<Fuerzas>,
    pub nivel: Option<Nivel>,
    /// Altura del muro sobre la sección revisada.
    pub altura_sobre: Option<f64>,
    pub dc: Option<f64>,
    pub fuente_dc: Option<String>,
}

impl Entrada {
    pub fn con_ala(&self) -> bool {
        self.alas.iter().any(Option::is_some)
    }

    /// Altura del muro entero si se declaró; si no, la del segmento.
    pub fn altura_del_muro(&self) -> f64 {
        self.hw_muro.unwrap_or(self.hw)
    }
}
