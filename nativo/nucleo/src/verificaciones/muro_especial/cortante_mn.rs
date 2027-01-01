//! Cortante asociado al desarrollo de Mn (ACI 318-25 SI 21.2.4.1; CDCRD T5 5.5.5.1).
//!
//! Cada combinación con sismo que trae separadas su parte sísmica (Mu_Eh, Pu_Eh, Vu_Eh) y su
//! cortante total (Vu) da un caso. Gravedad y sismo se llevan al centroide cada uno con su
//! axial. Método de la norma: Mn con el axial total de la combinación, fijo. Contraste, que
//! no es de norma: el axial también crece con el sismo. En los dos, V = |V_g| + lambda |V_E|.
//! Sin la separación no se calcula nada. Unidades de la entrada: kN, kN m y m.

use super::super::numeros::{mayor, Res};
use super::calculo::{maximo, minimo};
use super::demandas::{Demanda, CONCORDANCIA};
use super::filas::Geometria;
use super::flexion::Flexion;
use super::formato::{f, g};
use super::modelo::Modelo;
use super::resolucion::{lambda_axial_creciente, Nominal, Recta};
use super::seccion::Sentido;
use super::tipos::{Combinacion, Entrada};

/// M_E menor que esta fracción de Mn: lambda no dice nada.
const SISMO_CASI_NULO: f64 = 0.01;
/// Cordura: |M_E| de un caso no pasa de tantas veces el mayor |M| de todos.
const SISMO_MAXIMO: f64 = 10.0;
/// Parte sísmica y cortante total de una combinación.
#[derive(Clone, Copy)]
struct Separacion {
    pu: f64,
    mu_eh: f64,
    pu_eh: f64,
    vu: f64,
    vu_eh: f64,
}

impl Separacion {
    fn de(c: &Combinacion) -> Option<Self> {
        Some(Self {
            pu: c.pu,
            mu_eh: c.mu_eh?,
            pu_eh: c.pu_eh?,
            vu: c.vu?,
            vu_eh: c.vu_eh?,
        })
    }

    /// Momento sísmico en el centroide.
    fn m_e(&self, e: f64) -> f64 {
        self.mu_eh + self.pu_eh * e
    }
}

/// Una combinación con sus partes de gravedad y de sismo en el centroide, en kN y kN m.
pub(super) struct Caso {
    pub origen: String,
    pub sentido: usize,
    pub pu: f64,
    pub p_e: f64,
    pub m_g: f64,
    pub m_e: f64,
    pub v_g: f64,
    pub v_e: f64,
    pub mn: Option<f64>,
    pub lambda: Option<f64>,
    pub v: Option<f64>,
    pub lambda_contraste: Option<f64>,
    pub v_contraste: Option<f64>,
    pub gobierna: bool,
    pub motivo: Option<String>,
}

/// Cortante asociado a Mn: `v` y `v_contraste` en N.
#[derive(Default)]
pub(super) struct DeMn {
    pub v: Option<f64>,
    pub v_contraste: Option<f64>,
    /// La separación se contradice: no se aprueba con ella.
    pub motivo: Option<String>,
    /// Datos correctos con los que algún caso no se puede calcular: phi = 0.60.
    pub no_concluyente: Option<String>,
    pub contraste_fallido: bool,
    pub casos: Vec<Caso>,
}

fn vacio(motivo: String) -> DeMn {
    DeMn {
        motivo: Some(motivo),
        ..DeMn::default()
    }
}

/// El cortante sísmico del muro está entero en alguna combinación de cada sentido del momento
/// sísmico que tenga casos, y el total, en alguna de todas.
fn cortantes_discordantes(v: &Entrada, partes: &[Separacion], e: f64) -> Option<String> {
    let de_sentido = |primero: bool| -> Vec<f64> {
        let suyas = partes.iter().filter(|s| (s.m_e(e) >= 0.0) == primero);
        suyas.map(|s| s.vu_eh.abs()).collect()
    };
    let totales: Vec<f64> = partes.iter().map(|s| s.vu.abs()).collect();
    let mut contrastes = Vec::new();
    for lista in [de_sentido(true), de_sentido(false)] {
        if !lista.is_empty() {
            let (nombre, clave) = ("cortante.VuEh", "Vu_Eh con su signo");
            contrastes.push((nombre, clave, v.cortante.vu_eh, maximo(&lista)));
        }
    }
    contrastes.push(("seccion_critica.Vu", "Vu", v.fuerzas.vu, maximo(&totales)));
    contrastes
        .into_iter()
        .find_map(|(nombre, clave, dato, el_mayor)| {
            let dato = dato?;
            ((el_mayor - dato).abs() > CONCORDANCIA * mayor(el_mayor, dato)).then(|| {
                format!(
                    "el mayor |{clave}| de las combinaciones ({} kN) no concuerda con {nombre} \
                     ({} kN)",
                    g(el_mayor),
                    g(dato)
                )
            })
        })
}

/// Contraste de la separación con los demás datos, todos independientes del eje.
fn global(v: &Entrada, partes: &[Separacion], lista: &[Demanda], e: f64) -> Option<String> {
    let momentos: Vec<f64> = lista.iter().map(|d| d.mu_centroide.abs()).collect();
    let el_mayor = maximo(&momentos);
    for (s, demanda) in partes.iter().zip(lista) {
        let m_e = s.m_e(e);
        if m_e.abs() > SISMO_MAXIMO * el_mayor {
            return Some(format!(
                "en {} el momento sismico en el centroide ({} kN m) pasa de {} veces el mayor \
                 momento de las combinaciones ({} kN m): revise las unidades",
                demanda.origen,
                f(m_e, 1),
                g(SISMO_MAXIMO),
                f(el_mayor, 1)
            ));
        }
    }
    if let Some(motivo) = cortantes_discordantes(v, partes, e) {
        return Some(motivo);
    }
    let axiales: Vec<f64> = partes.iter().map(|s| s.pu).collect();
    let rango = maximo(&axiales) - minimo(&axiales);
    let pasa = |s: &&Separacion| s.pu_eh.abs() > rango * (1.0 + CONCORDANCIA);
    partes.iter().find(pasa).map(|s| {
        format!(
            "Pu_Eh = {} kN pasa de la diferencia entre el mayor y el menor Pu de las \
             combinaciones ({} kN): con el sismo en los dos sentidos no puede",
            g(s.pu_eh),
            g(rango)
        )
    })
}

/// Partes de gravedad y de sismo en el centroide, o el motivo por el que el caso se
/// contradice.
fn caso(s: &Separacion, demanda: &Demanda, e: f64) -> Result<Caso, String> {
    let m_e = s.m_e(e);
    if s.vu_eh * m_e < 0.0 {
        return Err(format!(
            "en {} Vu_Eh no lleva el signo de su momento sismico (positivo con Mu positivo)",
            demanda.origen
        ));
    }
    Ok(Caso {
        origen: demanda.origen.clone(),
        sentido: if m_e >= 0.0 { 1 } else { 2 },
        pu: s.pu,
        p_e: s.pu_eh,
        m_g: demanda.mu_centroide - m_e,
        m_e,
        v_g: s.vu - s.vu_eh,
        v_e: s.vu_eh,
        mn: None,
        lambda: None,
        v: None,
        lambda_contraste: None,
        v_contraste: None,
        gobierna: false,
        motivo: None,
    })
}

/// Lo que hace falta para resolver un caso.
struct Medio<'a> {
    v: &'a Entrada,
    k: &'a Geometria,
    m: &'a Modelo,
    flex: &'a Flexion,
}

/// Lambda del contraste: con el axial creciendo con el sismo.
fn contraste(caso: &Caso, medio: &Medio, nominal: Nominal, (m_g, m_e): (f64, f64)) -> Option<f64> {
    if caso.p_e == 0.0 {
        return caso.lambda;
    }
    let (v, lw) = (medio.v, medio.k.lw);
    let (piezas, barras, dt) = medio.m.vista(lw, caso.sentido)?;
    let sentido = Sentido::de(&piezas, &barras, (v.fc, v.fy), lw, dt);
    let recta = Recta {
        p_g: (caso.pu - caso.p_e) * 1000.0,
        p_e: caso.p_e * 1000.0,
        m_g,
        m_e,
    };
    lambda_axial_creciente(&sentido, nominal.c, recta)
}

/// Por qué no hay lambda con sentido: el momento sísmico es casi nulo frente a |Mn|, o Mn no
/// es positivo en el sentido del sismo. `mn` y `m_e` en N mm, con `m_e` sin signo; `m_e_kn` es
/// el momento sísmico con su signo, en kN m. Si devuelve `None`, `m_e` es mayor que cero.
fn sin_lambda(mn: f64, m_e: f64, m_e_kn: f64) -> Option<String> {
    if m_e <= SISMO_CASI_NULO * mn.abs() {
        return Some(format!(
            "el momento sismico en el centroide ({} kN m) es casi nulo frente a Mn",
            f(m_e_kn, 1)
        ));
    }
    (mn <= 0.0).then(|| {
        format!(
            "Mn no es positivo en el sentido del sismo ({} kN m)",
            f(mn / 1e6, 1)
        )
    })
}

/// Completa el caso con Mn, las dos lambda y los dos cortantes. Devuelve el motivo si con
/// datos correctos no se puede calcular con sentido, que no es un error de la entrada.
fn resolver(caso: &mut Caso, medio: &Medio) -> Res<Option<String>> {
    let signo = if caso.sentido == 1 { 1.0 } else { -1.0 };
    let punto = medio.flex.punto(caso.sentido, caso.pu * 1000.0);
    let Some(nominal) = punto.and_then(|p| p.nominal) else {
        return Ok(Some("el axial no cabe en la curva nominal".to_owned()));
    };
    let (m_g, m_e) = (signo * caso.m_g * 1e6, caso.m_e.abs() * 1e6);
    caso.mn = Some(nominal.mn / 1e6);
    if let Some(motivo) = sin_lambda(nominal.mn, m_e, caso.m_e) {
        return Ok(Some(motivo));
    }
    // Con el axial de la combinación fijo: la lectura de 21.2.4.1. m_e es positivo.
    let lambda = (nominal.mn - m_g) / m_e;
    caso.lambda = Some(lambda);
    if lambda < 1.0 {
        return Ok(Some(format!(
            "la combinacion ya supera Mn (lambda = {} < 1)",
            f(lambda, 3)
        )));
    }
    caso.v = Some(caso.v_g.abs() + lambda * caso.v_e.abs());
    caso.lambda_contraste = contraste(caso, medio, nominal, (m_g, m_e));
    let (v_g, v_e) = (caso.v_g.abs(), caso.v_e.abs());
    caso.v_contraste = caso.lambda_contraste.map(|lambda| v_g + lambda * v_e);
    Ok(None)
}

/// Resuelve cada caso y deja el mayor cortante, el del contraste y cuál gobierna.
fn cerrar(mut r: DeMn, medio: &Medio) -> Res<DeMn> {
    let mut pendientes = Vec::new();
    for caso in &mut r.casos {
        match resolver(caso, medio)? {
            None if caso.v_e == 0.0 => {
                return Ok(vacio(format!(
                    "en {} Vu_Eh es cero y su momento sismico no ({} kN m en el centroide)",
                    caso.origen,
                    f(caso.m_e, 1)
                )));
            }
            None => {}
            Some(motivo) => {
                pendientes.push(format!("en {}, {motivo}", caso.origen));
                caso.motivo = Some(motivo);
            }
        }
    }
    if !pendientes.is_empty() {
        r.no_concluyente = Some(pendientes.join("; "));
    }
    let resueltos: Vec<f64> = r.casos.iter().filter_map(|c| c.v).collect();
    if resueltos.is_empty() {
        return Ok(r);
    }
    let v = maximo(&resueltos) * 1000.0;
    r.v = Some(v);
    let con_cortante = r.casos.iter().filter(|c| c.v.is_some());
    let contrastes: Vec<f64> = con_cortante.filter_map(|c| c.v_contraste).collect();
    r.contraste_fallido = contrastes.len() < resueltos.len();
    if !r.contraste_fallido {
        r.v_contraste = Some(maximo(&contrastes) * 1000.0);
    }
    for caso in &mut r.casos {
        caso.gobierna = caso.v.is_some_and(|propio| propio * 1000.0 == v);
    }
    Ok(r)
}

/// Cortante asociado a Mn, caso por caso.
pub(super) fn calcular(
    v: &Entrada,
    k: &Geometria,
    m: &Modelo,
    flex: Option<&Flexion>,
) -> Res<DeMn> {
    let (Some(flex), None, Some(combinaciones)) = (flex, &v.nivel, &v.combinaciones) else {
        return Ok(DeMn::default());
    };
    let partes: Vec<Separacion> = combinaciones.iter().filter_map(Separacion::de).collect();
    if partes.is_empty() {
        return Ok(DeMn::default());
    }
    if partes.len() < combinaciones.len() {
        return Ok(vacio(
            "unas combinaciones traen Mu_Eh, Pu_Eh, Vu y Vu_Eh y otras no: van en todas o en \
             ninguna"
                .to_owned(),
        ));
    }
    let e = m.excentricidad;
    let casos: Vec<Result<Caso, String>> = partes
        .iter()
        .zip(&m.demandas)
        .map(|(s, demanda)| caso(s, demanda, e))
        .collect();
    if let Some(motivo) = global(v, &partes, &m.demandas, e) {
        return Ok(vacio(motivo));
    }
    let mut r = DeMn::default();
    for caso in casos {
        match caso {
            Ok(caso) => r.casos.push(caso),
            Err(motivo) => return Ok(vacio(motivo)),
        }
    }
    cerrar(r, &Medio { v, k, m, flex })
}

#[cfg(test)]
mod pruebas {
    use super::sin_lambda;

    #[test]
    fn sin_momento_sismico_o_sin_mn_positivo_no_hay_lambda() {
        // Antes, con M_E = 0 y Mn < 0 la guarda no saltaba y se dividía entre cero.
        let casi_nulo = |mn: f64, m_e: f64| {
            sin_lambda(mn, m_e, m_e / 1e6).is_some_and(|m| m.contains("casi nulo"))
        };
        assert!(casi_nulo(-5e9, 0.0) && casi_nulo(-5e9, 40e6) && casi_nulo(0.0, 0.0));
        for mn in [0.0, -5e9] {
            let motivo = sin_lambda(mn, 4000e6, 4000.0).expect("no hay lambda");
            assert!(motivo.starts_with("Mn no es positivo en el sentido del sismo ("));
        }
        assert_eq!(
            sin_lambda(-5e9, 4000e6, 4000.0).as_deref(),
            Some("Mn no es positivo en el sentido del sismo (-5000.0 kN m)")
        );
        assert!(sin_lambda(7e9, 4000e6, 4000.0).is_none());
    }
}
