//! Contraste de cada dato con los demás: lo que se contradice no se calcula.
//!
//! `incoherencia` recibe la entrada ya leída y devuelve el primer motivo. Los topes marcados
//! como cordura no son de norma: separan un dato posible de uno que solo puede venir de otra
//! unidad o de otro muro.

use super::super::numeros::mayor;
use super::coherencia_borde::borde;
use super::formato::{f, g, g_con, s};
use super::tipos::Entrada;

/// kN/m³, cordura.
const PESO_HORMIGON: f64 = 23.5;
/// Cordura: tope del acero total si no se declaran las cuantías.
const CUANTIA_MAXIMA: f64 = 0.08;
/// Área nominal de la barra frente a pi d²/4.
const HOLGURA_BARRA: f64 = 1.05;
/// Cordura: Mu/(Vu h), con h la altura del muro sobre la sección.
const BRAZO: (f64, f64) = (0.05, 2.0);
/// CDCRD T2, tabla de sistemas: muros especiales de hormigón armado.
const OMEGA_0_MINIMO: f64 = 2.5;
/// Mpr >= Mn >= Mu/phi, con phi <= 0.90.
const OMEGA_V_MINIMO: f64 = 1.0 / 0.9;

/// Cuantías de borde declaradas: la del extremo y la de cada `sin_elemento`.
fn cuantias_locales(v: &Entrada) -> Vec<(&'static str, Option<f64>)> {
    let de_borde = v.borde.bordes().into_iter().map(|(_, d)| {
        let rho = d.sin_elemento.as_ref().and_then(|sin| sin.rho_borde);
        ("rho_borde", rho)
    });
    std::iter::once(("rho_extremo", v.refuerzo.rho_extremo))
        .chain(de_borde)
        .collect()
}

/// Mayor cuantía declarada si se declaran la del alma y la del borde; si no, el tope de
/// cordura.
fn cuantia_para_axial(v: &Entrada) -> f64 {
    let borde: Vec<f64> = cuantias_locales(v)
        .into_iter()
        .filter_map(|(_, r)| r)
        .collect();
    match v.refuerzo.rho_l {
        Some(rho_l) if !borde.is_empty() => borde.into_iter().fold(rho_l, mayor),
        _ => CUANTIA_MAXIMA,
    }
}

fn alturas(v: &Entrada) -> Option<String> {
    let alto = v.altura_del_muro();
    if let Some(hwcs) = v.hwcs.filter(|h| *h > alto) {
        return Some(format!(
            "hwcs = {} m pasa de la altura del muro entero ({} m)",
            g(hwcs),
            g(alto)
        ));
    }
    // hn llega al nivel más alto del sistema sísmico; no se exige hn >= hw.
    if let (Some(hn), Some(hwcs)) = (v.hn, v.hwcs) {
        if hn < hwcs {
            return Some(format!(
                "hn = {} m es menor que hwcs = {} m: la estructura no puede ser mas baja que el \
                 muro",
                g(hn),
                g(hwcs)
            ));
        }
    }
    let hu = v.hu.filter(|h| *h > alto)?;
    Some(format!(
        "hu = {} m pasa de la altura del muro ({} m)",
        g(hu),
        g(alto)
    ))
}

/// La cuantía declarada no puede pasar de la que dan las barras, la separación, las capas y
/// el espesor.
fn cuantia_declarada(
    nombre: &str,
    dato: Option<f64>,
    calculada: Option<f64>,
    detalle: impl FnOnce() -> String,
) -> Option<String> {
    let (dato, calculada) = (dato?, calculada?);
    if dato <= HOLGURA_BARRA * calculada {
        return None;
    }
    Some(format!(
        "{nombre} = {} no sale de {} (da {}): la cuantia rho no concuerda con la barra, la \
         separacion, las capas y el espesor",
        g(dato),
        detalle(),
        f(calculada, 5)
    ))
}

/// `"%s" % x` de un dato que puede faltar.
fn o_none(x: Option<f64>) -> String {
    x.map_or_else(|| "None".to_owned(), s)
}

fn refuerzo(v: &Entrada) -> Option<String> {
    let r = &v.refuerzo;
    let sentidos = [
        ("rho_l", r.rho_l_dato, r.rho_l_calc, r.db_l, r.s_l),
        ("rho_t", r.rho_t_dato, r.rho_t_calc, r.db_t, r.s_t),
    ];
    for (nombre, dato, calculada, db, separacion) in sentidos {
        let detalle = || {
            format!(
                "{} capas de barra de {} m cada {} m en {} m de espesor",
                r.capas.map_or_else(|| "None".to_owned(), |c| c.texto()),
                o_none(db),
                o_none(separacion),
                g(v.bw)
            )
        };
        let motivo = cuantia_declarada(nombre, dato, calculada, detalle);
        if motivo.is_some() {
            return motivo;
        }
    }
    v.alas.iter().enumerate().find_map(|(i, ala)| {
        let ala = ala.as_ref()?;
        let nombre = format!("seccion.ala_{}.rho_l", i + 1);
        cuantia_declarada(&nombre, ala.rho_l_dato, ala.rho_l_calc, || {
            format!("las barras del ala en {} m de espesor", g(ala.espesor))
        })
    })
}

/// Avisos: cuantía declarada bastante menor que la que dan las barras. No invalida: es lo
/// conservador.
pub(super) fn cuantias_holgadas(v: &Entrada) -> Vec<String> {
    let r = &v.refuerzo;
    let mut pares = vec![
        ("refuerzo.rho_l".to_owned(), r.rho_l_dato, r.rho_l_calc),
        ("refuerzo.rho_t".to_owned(), r.rho_t_dato, r.rho_t_calc),
    ];
    for (i, ala) in v.alas.iter().enumerate() {
        if let Some(a) = ala {
            pares.push((
                format!("seccion.ala_{}.rho_l", i + 1),
                a.rho_l_dato,
                a.rho_l_calc,
            ));
        }
    }
    pares
        .into_iter()
        .filter_map(|(nombre, dato, calc)| {
            let (dato, calc) = (dato?, calc?);
            (dato * HOLGURA_BARRA < calc).then(|| {
                format!(
                    "{nombre} = {} es menor que la que dan la barra, la separacion, las capas y \
                     el espesor ({}): no concuerdan; se calcula con la declarada, que es la menor.",
                    g(dato),
                    f(calc, 5)
                )
            })
        })
        .collect()
}

/// El extremo y el borde llevan al menos el refuerzo distribuido; las barras del extremo
/// caben en su cuantía.
fn cuantias_de_borde(v: &Entrada) -> Option<String> {
    let rho_l = v.refuerzo.rho_l;
    for (nombre, local) in cuantias_locales(v) {
        if let (Some(local), Some(rho_l)) = (local, rho_l) {
            if local < rho_l {
                return Some(format!(
                    "{nombre} = {} es menor que rho_l = {}: el borde lleva al menos el refuerzo \
                     distribuido",
                    g(local),
                    g(rho_l)
                ));
            }
        }
    }
    let (armado, rho_extremo) = (v.borde.armado_para_c.as_ref()?, v.refuerzo.rho_extremo?);
    // mm²: 0.15 lw por el espesor (18.10.2.4(a)).
    let zona = 0.15 * v.lw * v.bw * 1e6;
    let maximo = HOLGURA_BARRA * rho_extremo * zona;
    let minimo = (rho_extremo - rho_l.unwrap_or(0.0)) * zona / HOLGURA_BARRA;
    if minimo <= armado.as_extremo && armado.as_extremo <= maximo {
        return None;
    }
    Some(format!(
        "As_extremo_mm2 = {} no concuerda con rho_extremo: en 0.15 lw x bw deberia estar entre {} \
         y {} mm2",
        g(armado.as_extremo),
        f(minimo, 0),
        f(maximo, 0)
    ))
}

fn axial(v: &Entrada, nombre: &str, pu: f64, altura: Option<f64>) -> Option<String> {
    // kN/MPa.
    let area = v.area_bruta * 1000.0;
    let acero = cuantia_para_axial(v) * v.fy * area;
    if pu > 0.85 * v.fc * area + acero {
        return Some(format!(
            "{nombre} = {} kN supera la resistencia axial de la seccion ({} kN)",
            g(pu),
            f(0.85 * v.fc * area + acero, 0)
        ));
    }
    if pu < -acero {
        return Some(format!(
            "{nombre} = {} kN es mas traccion de la que da el acero de la seccion ({} kN)",
            g(pu),
            f(acero, 0)
        ));
    }
    let altura = altura.filter(|_| nombre.ends_with("Pu"))?;
    let medio_peso = 0.5 * PESO_HORMIGON * v.area_bruta * altura;
    (pu < medio_peso).then(|| {
        format!(
            "{nombre} = {} kN es menos que medio peso propio del muro sobre la seccion ({} kN): \
             revise las unidades",
            g(pu),
            f(medio_peso, 0)
        )
    })
}

fn brazo(nombre: &str, mu: Option<f64>, vu: Option<f64>, altura: Option<f64>) -> Option<String> {
    let (mu, vu, altura) = (mu?, vu?, altura?);
    if altura <= 0.0 {
        return Some(format!(
            "no queda muro por encima de {nombre}: sin altura no se contrastan Mu y Vu"
        ));
    }
    let brazo = mu / (vu * altura);
    if BRAZO.0 <= brazo && brazo <= BRAZO.1 {
        return None;
    }
    Some(format!(
        "Mu/(Vu h) = {} esta fuera de {} a {}: Mu y Vu de {nombre} no concuerdan con la altura \
         del muro sobre ella",
        g_con(brazo, 3),
        g(BRAZO.0),
        g(BRAZO.1)
    ))
}

/// Axial que hay que contrastar: (nombre, Pu, altura sobre la sección).
type Axial = (&'static str, Option<f64>, Option<f64>);

/// Axiales que hay que contrastar, o el motivo si una combinación baja de Pu_min.
fn axiales(v: &Entrada) -> Result<Vec<Axial>, String> {
    let mut casos = vec![
        ("Pu", v.fuerzas.pu, v.altura_sobre),
        ("Pu_min", v.fuerzas.pu_min, None),
    ];
    if let Some(critica) = &v.critica {
        casos.push(("seccion_critica.Pu", critica.pu, v.hwcs));
        casos.push(("seccion_critica.Pu_min", critica.pu_min, None));
    }
    for combinacion in v.combinaciones.iter().flatten() {
        casos.push(("combinaciones.Pu", Some(combinacion.pu), None));
        if let Some(pu_min) = v.fuerzas.pu_min.filter(|menor| combinacion.pu < *menor) {
            return Err(format!(
                "una combinacion trae Pu = {} kN, menor que Pu_min = {} kN: Pu_min es el axial \
                 menor",
                g(combinacion.pu),
                g(pu_min)
            ));
        }
    }
    Ok(casos)
}

fn fuerzas(v: &Entrada) -> Option<String> {
    let casos = match axiales(v) {
        Ok(casos) => casos,
        Err(motivo) => return Some(motivo),
    };
    let de_axial = casos
        .into_iter()
        .find_map(|(nombre, pu, altura)| axial(v, nombre, pu?, altura));
    if de_axial.is_some() {
        return de_axial;
    }
    let de_brazo = brazo(
        "la seccion revisada",
        v.fuerzas.mu,
        v.fuerzas.vu,
        v.altura_sobre,
    )
    .or_else(|| {
        let critica = v.critica.as_ref()?;
        brazo("la seccion critica", critica.mu, critica.vu, v.hwcs)
    });
    if de_brazo.is_some() {
        return de_brazo;
    }
    if let Some(omega_0) = v.cortante.omega_0.filter(|o| *o < OMEGA_0_MINIMO) {
        return Some(format!(
            "omega_0 = {} es menor que el 2.5 de la tabla de sistemas de CDCRD T2 para muros \
             especiales",
            g(omega_0)
        ));
    }
    let omega_v = v.cortante.omega_v_dato.filter(|o| *o < OMEGA_V_MINIMO)?;
    Some(format!(
        "omega_v = {} es menor que 1/0.9: Mpr no puede ser menor que Mu/phi",
        g(omega_v)
    ))
}

/// Primer dato que se contradice con los demás.
pub(super) fn incoherencia(v: &Entrada) -> Option<String> {
    alturas(v)
        .or_else(|| refuerzo(v))
        .or_else(|| cuantias_de_borde(v))
        .or_else(|| fuerzas(v))
        .or_else(|| borde(v))
}

/// Eje neutro (m) que pide el hormigón solo para equilibrar Pu: con armado simétrico y
/// c < lw/2, c >= Pu / (0.85 f'c bw beta1).
pub(super) fn c_minimo_por_axial(pu_kn: f64, bw_m: f64, fc: f64, beta: f64) -> f64 {
    mayor(0.0, pu_kn) / (0.85 * fc * bw_m * 1000.0 * beta)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn el_eje_neutro_minimo_sale_del_bloque_de_hormigon() {
        // 6000 kN / (0.85 x 28 MPa x 0.30 m x 1000 x 0.85) = 0.98863 m.
        let c = c_minimo_por_axial(6000.0, 0.30, 28.0, 0.85);
        assert!((c - 0.988_63).abs() < 1e-5, "{c}");
        assert_eq!(c_minimo_por_axial(-500.0, 0.30, 28.0, 0.85), 0.0);
    }

    #[test]
    fn sin_altura_sobre_la_seccion_no_se_divide() {
        let nombre = "la seccion revisada";
        for altura in [0.0, -1e-15] {
            let motivo = brazo(nombre, Some(1000.0), Some(100.0), Some(altura));
            assert_eq!(
                motivo.as_deref(),
                Some(
                    "no queda muro por encima de la seccion revisada: sin altura no se \
                     contrastan Mu y Vu"
                )
            );
        }
        assert!(brazo(nombre, Some(1000.0), Some(100.0), None).is_none());
        assert!(brazo(nombre, Some(1000.0), Some(100.0), Some(10.0)).is_none());
    }
}
