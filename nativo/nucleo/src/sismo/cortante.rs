//! Cortante en la base por el método de las fuerzas laterales equivalentes (2.10.8.1.1 a
//! 2.10.8.1.3) y su reparto por niveles (2.10.8.1.7 y 2.10.8.1.8).

use serde::Serialize;

use super::parametros::{Diseno, Sitio};
use super::pasos::{acotado, cita, n, paso, Cita, Paso};
use super::peso::{Nivel, Peso};
use super::Direccion;
use crate::sitio::alcanza;

const CORTANTE: Cita = cita("2.10.8.1.1", "ecuación 21", 73);
const COEFICIENTE: Cita = cita("2.10.8.1.2", "ecuación 22", 74);
const MINIMO: Cita = cita("2.10.8.1.3", "ecuación 23", 74);
const MINIMO_CON_S1: Cita = cita("2.10.8.1.3", "ecuación 24", 74);
const REPARTO: Cita = cita("2.10.8.1.7", "ecuaciones 28 y 29", 76);

/// Coeficientes de la ecuación 23: Cs,mín = 0.044·SDS·Ie ≥ 0.01.
const FRACCION_DE_SDS: f64 = 0.044;
const PISO_DE_CS: f64 = 0.01;
/// S1, en g, desde el que rige además la ecuación 24: Cs,mín = 0.5·S1·Ie/R.
pub(super) const S1_DE_LA_ECUACION_24: f64 = 0.6;
pub(super) const FRACCION_DE_S1: f64 = 0.5;
/// Períodos, en s, entre los que el exponente k pasa de 1 a 2.
const T_DE_K_UNO: f64 = 0.5;
const T_DE_K_DOS: f64 = 2.5;

#[derive(Debug, Clone, Serialize)]
pub struct Cortante {
    /// Aceleración espectral de diseño en el período usado, en g.
    pub sa_g: f64,
    pub origen_de_sa: String,
    /// Lo que da el espectro de 2.9.4.5 en el período usado, en g. Difiere de `sa_g` cuando se
    /// toma la meseta en vez de la rama ascendente.
    pub sa_de_la_ecuacion_g: f64,
    /// Por qué `sa_g` no es el valor de la ecuación y cuánto cambia; `None` si lo es.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub nota_de_sa: Option<String>,
    /// Cs de la ecuación 22, antes de los mínimos.
    pub cs_calculado: f64,
    pub cs_minimo_ec_23: f64,
    /// Solo con S1 ≥ 0.6 g.
    pub cs_minimo_ec_24: Option<f64>,
    pub cs: f64,
    pub rige: &'static str,
    pub w_kn: f64,
    /// Cortante en la base con todo el peso sísmico, en kN. Es el que se usa.
    pub v_kn: f64,
    /// Lo que daría sin el peso que el modelo concentra en el nivel de la base.
    pub v_sin_el_peso_en_la_base_kn: Option<f64>,
    pub pasos: Vec<Paso>,
}

/// Con qué ordenada del espectro se calcula Cs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum LecturaDeSa {
    /// Sa = SDS para cualquier período, que 2.10.8.1.2 permite («sa_igual_a_sds»).
    Meseta,
    /// El espectro en el período usado; por debajo de T0, la meseta en vez de la rama ascendente.
    /// Es una decisión de este programa hacia el lado seguro, no una exigencia del Código.
    SinRampa,
    /// El espectro tal cual, con su rama ascendente («usar_la_rampa», con motivo).
    ConRampa,
}

/// La ordenada que se usa, de dónde sale y, si no es la de la ecuación, la nota que lo dice.
pub(super) fn ordenada(s: &Sitio, t_s: f64, lectura: LecturaDeSa) -> (f64, String, Option<String>) {
    let (sds, literal) = (s.parametros.sds, s.parametros.sa(t_s));
    let en_la_rampa = s.parametros.t0.is_some_and(|t0| t_s < t0);
    match lectura {
        LecturaDeSa::Meseta => (sds, "Sa = SDS, como permite 2.10.8.1.2".to_owned(), None),
        LecturaDeSa::SinRampa if en_la_rampa => {
            let t0 = s.parametros.t0.unwrap_or(0.0);
            let nota = format!(
                "T = {} s es menor que T0 = {} s: la ecuación 11 del espectro (2.9.4.5) da Sa = {} g \
                 y el cortante se calcula con la meseta, Sa = SDS = {} g, un {} % más. Es una \
                 decisión de este programa hacia el lado seguro, que 2.10.8.1.2 permite; no es una \
                 exigencia del Código. Para usar la rama ascendente declare «usar_la_rampa» con su \
                 motivo.",
                n(t_s),
                n(t0),
                n(literal),
                n(sds),
                n(100.0 * (sds / literal - 1.0))
            );
            let origen = format!(
                "Sa = SDS: T = {} s queda por debajo de T0 = {} s y no se usa la rama ascendente",
                n(t_s),
                n(t0)
            );
            (sds, origen, Some(nota))
        }
        LecturaDeSa::SinRampa | LecturaDeSa::ConRampa => (
            literal,
            format!("espectro de diseño de 2.9.4.5 en T = {} s", n(t_s)),
            None,
        ),
    }
}

pub(super) fn cortante(
    s: &Sitio,
    ds: &Diseno,
    t_s: f64,
    lectura: LecturaDeSa,
    peso: &Peso,
    w_kn: f64,
) -> Cortante {
    let (sa_g, origen_de_sa, nota_de_sa) = ordenada(s, t_s, lectura);
    let cs_calculado = sa_g * ds.ie / ds.r;
    let cs_minimo_ec_23 = (FRACCION_DE_SDS * s.parametros.sds * ds.ie).max(PISO_DE_CS);
    let cs_minimo_ec_24 =
        alcanza(s.s1, S1_DE_LA_ECUACION_24).then_some(FRACCION_DE_S1 * s.s1 * ds.ie / ds.r);
    let minimo = cs_minimo_ec_23.max(cs_minimo_ec_24.unwrap_or(0.0));
    let (cs, rige) = if cs_calculado >= minimo {
        (cs_calculado, "la ecuación 22")
    } else if minimo == cs_minimo_ec_23 {
        (minimo, "el mínimo de la ecuación 23")
    } else {
        (minimo, "el mínimo de la ecuación 24")
    };
    let v_kn = cs * w_kn;
    let sin_pasos = Cortante {
        sa_g,
        origen_de_sa,
        sa_de_la_ecuacion_g: s.parametros.sa(t_s),
        nota_de_sa,
        cs_calculado,
        cs_minimo_ec_23,
        cs_minimo_ec_24,
        cs,
        rige,
        w_kn,
        v_kn,
        v_sin_el_peso_en_la_base_kn: peso.peso_en_la_base_kn.map(|base| cs * (w_kn - base)),
        pasos: Vec::new(),
    };
    Cortante {
        pasos: pasos_del_cortante(&sin_pasos, s, ds),
        ..sin_pasos
    }
}

fn pasos_del_cortante(c: &Cortante, s: &Sitio, ds: &Diseno) -> Vec<Paso> {
    let mut pasos = vec![
        paso(
            "Coeficiente de respuesta sísmica",
            "Cs = Sa·Ie/R",
            format!(
                "{} × {} / {}; {}",
                n(c.sa_g),
                n(ds.ie),
                n(ds.r),
                c.origen_de_sa
            ),
            c.cs_calculado,
            "",
            COEFICIENTE,
        ),
        paso(
            "Mínimo de Cs",
            "Cs,mín = 0.044·SDS·Ie ≥ 0.01",
            acotado(
                format!("0.044 × {} × {}", n(s.parametros.sds), n(ds.ie)),
                0.044 * s.parametros.sds * ds.ie,
                c.cs_minimo_ec_23,
            ),
            c.cs_minimo_ec_23,
            "",
            MINIMO,
        ),
    ];
    if let Some(minimo_24) = c.cs_minimo_ec_24 {
        pasos.push(paso(
            "Mínimo de Cs con S1 ≥ 0.6 g",
            "Cs,mín = 0.5·S1·Ie/R",
            format!("0.5 × {} × {} / {}", n(s.s1), n(ds.ie), n(ds.r)),
            minimo_24,
            "",
            MINIMO_CON_S1,
        ));
    }
    pasos.push(paso(
        "Cortante en la base",
        "Vb = Cs·W",
        format!("{} × {}; rige {}", n(c.cs), n(c.w_kn), c.rige),
        c.v_kn,
        "kN",
        CORTANTE,
    ));
    pasos
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct FilaDeReparto {
    pub nivel: String,
    pub altura_m: f64,
    pub peso_kn: f64,
    /// w·h^k, en kN·m^k.
    pub peso_por_altura: f64,
    pub cvx: f64,
    pub fuerza_kn: f64,
    /// Suma de las fuerzas de este nivel y de los de arriba.
    pub cortante_de_piso_kn: f64,
    /// Momento de vuelco al pie del piso que cuelga de este nivel: en el nivel de abajo o, en el
    /// más bajo, en la base.
    pub vuelco_al_pie_knm: f64,
}

#[derive(Debug, Clone, Serialize)]
pub struct Reparto {
    pub k: f64,
    pub suma_de_peso_por_altura: f64,
    /// De arriba abajo.
    pub niveles: Vec<FilaDeReparto>,
    pub vuelco_en_la_base_knm: f64,
    /// Cortante repartido, en kN: el de la base completo.
    pub v_repartido_kn: f64,
    /// Qué se hizo con el peso que cae en el nivel de la base.
    pub peso_en_la_base: String,
    pub pasos: Vec<Paso>,
}

/// Exponente de la ecuación 29: 1 hasta 0.5 s, 2 desde 2.5 s y lineal entre los dos.
pub(super) fn exponente_k(t_s: f64) -> f64 {
    1.0 + ((t_s - T_DE_K_UNO) / (T_DE_K_DOS - T_DE_K_UNO)).clamp(0.0, 1.0)
}

/// `None` si los niveles no tienen peso ni altura con que repartir.
pub(super) fn reparto(peso: &Peso, d: Direccion, t_s: f64, c: &Cortante) -> Option<Reparto> {
    let k = exponente_k(t_s);
    let producto = |nivel: &Nivel| nivel.peso_kn[d.indice()] * nivel.altura_m.powf(k);
    let suma: f64 = peso.niveles.iter().map(producto).sum();
    if !suma.is_finite() || suma <= 0.0 {
        return None;
    }
    let mut niveles = Vec::with_capacity(peso.niveles.len());
    let (mut cortante, mut vuelco) = (0.0, 0.0);
    for (i, nivel) in peso.niveles.iter().enumerate() {
        let cvx = producto(nivel) / suma;
        cortante += cvx * c.v_kn;
        let abajo = peso.niveles.get(i + 1).map_or(0.0, |x| x.altura_m);
        vuelco += cortante * (nivel.altura_m - abajo);
        niveles.push(FilaDeReparto {
            nivel: nivel.nombre.clone(),
            altura_m: nivel.altura_m,
            peso_kn: nivel.peso_kn[d.indice()],
            peso_por_altura: producto(nivel),
            cvx,
            fuerza_kn: cvx * c.v_kn,
            cortante_de_piso_kn: cortante,
            vuelco_al_pie_knm: vuelco,
        });
    }
    Some(Reparto {
        k,
        suma_de_peso_por_altura: suma,
        pasos: pasos_del_reparto(k, t_s, suma, c, niveles.first()),
        niveles,
        vuelco_en_la_base_knm: vuelco,
        v_repartido_kn: c.v_kn,
        peso_en_la_base: nota_de_la_base(peso, d, c),
    })
}

fn pasos_del_reparto(
    k: f64,
    t_s: f64,
    suma: f64,
    c: &Cortante,
    mas_alto: Option<&FilaDeReparto>,
) -> Vec<Paso> {
    let mut pasos = vec![paso(
        "Exponente de la distribución",
        "k = 1 + (T − 0.5) / 2, entre 1 (T ≤ 0.5 s) y 2 (T ≥ 2.5 s)",
        acotado(
            format!("1 + ({} − 0.5) / 2", n(t_s)),
            1.0 + (t_s - 0.5) / 2.0,
            k,
        ),
        k,
        "",
        REPARTO,
    )];
    if let Some(f) = mas_alto {
        pasos.push(paso(
            &format!("Factor de distribución del nivel «{}»", f.nivel),
            "Cvx = wx·hx^k / Σ wi·hi^k",
            format!(
                "{} × {}^{} / {}",
                n(f.peso_kn),
                n(f.altura_m),
                n(k),
                n(suma)
            ),
            f.cvx,
            "",
            REPARTO,
        ));
        pasos.push(paso(
            &format!("Fuerza del nivel «{}»", f.nivel),
            "Fx = Cvx·Vb",
            format!("{} × {}", n(f.cvx), n(c.v_kn)),
            f.fuerza_kn,
            "kN",
            REPARTO,
        ));
    }
    pasos
}

fn nota_de_la_base(peso: &Peso, d: Direccion, c: &Cortante) -> String {
    let de_los_niveles = peso.de_los_niveles(d);
    match peso.peso_en_la_base_kn {
        Some(base) => format!(
            "Vb incluye el peso del nivel de la base: W = {} kN, de los que {} kN están en la base \
             y {} kN en los niveles. La base no recibe fuerza: Vb entero se reparte entre los \
             niveles. Sin ese peso, Vb sería {} kN.",
            n(c.w_kn),
            n(base),
            n(de_los_niveles),
            n(c.cs * (c.w_kn - base))
        ),
        None => format!(
            "No se sabe qué peso cae en el nivel de la base. Vb se calcula con W = {} kN y se \
             reparte entero entre los niveles, que pesan {} kN.",
            n(c.w_kn),
            n(de_los_niveles)
        ),
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_exponente_k_vale_1_hasta_medio_segundo_2_desde_dos_y_medio_y_es_lineal_en_medio() {
        // 2.10.8.1.7, página 76 del PDF.
        assert_eq!(exponente_k(0.2), 1.0);
        assert_eq!(exponente_k(0.5), 1.0);
        assert_eq!(exponente_k(2.5), 2.0);
        assert_eq!(exponente_k(4.0), 2.0);
        // A 1.5 s, mitad del tramo: 1 + (1.5 − 0.5)/(2.5 − 0.5) = 1.5.
        assert!((exponente_k(1.5) - 1.5).abs() < 1e-12);
    }
}
