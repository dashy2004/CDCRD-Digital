//! Momentos de demanda llevados al centroide de la sección, y su concordancia.
//!
//! Los momentos de la entrada vienen dados respecto al eje
//! `seccion_critica.x_referencia_momentos`; sin ese dato se suponen en el centroide. Cada
//! momento se traslada con su axial: M_centroide = M_referencia + Pu (x_centroide -
//! x_referencia), con Mu positivo si comprime el extremo 1. Unidades: kN, kN m y m.

use super::super::cadenas::a_texto;
use super::super::numeros::Res;
use super::calculo::{maximo, minimo};
use super::formato::{f, g};
use super::modelo::Modelo;
use super::tipos::{Combinacion, Entrada};

/// Holgura relativa entre `seccion_critica` y la envolvente de las combinaciones.
pub(super) const CONCORDANCIA: f64 = 0.01;
/// Cordura: el mayor momento de cada sentido no baja de esta fracción del mayor de todos.
const SENTIDO_MINIMO: f64 = 0.5;

/// Caso que la sección debe resistir.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Demanda {
    pub origen: String,
    pub pu: f64,
    /// Momento declarado, con signo.
    pub mu: f64,
    pub mu_centroide: f64,
    /// 1 o 2: el extremo que comprime.
    pub sentido: usize,
}

/// Momento respecto al centroide. `excentricidad` = x_centroide - x_referencia.
pub(super) fn trasladar(mu: f64, pu: f64, excentricidad: f64) -> f64 {
    mu + pu * excentricidad
}

/// `str(id)` de Python. La lectura ya rechazó las listas y los objetos.
fn etiqueta(combinacion: &Combinacion, i: usize) -> Res<String> {
    if combinacion.id.is_null() {
        return Ok(format!("combinacion {}", i + 1));
    }
    a_texto(&combinacion.id)
}

/// Con combinaciones, solo ellas. Sin combinaciones, `seccion_critica.Mu` en los dos sentidos
/// con Pu y Pu_min.
pub(super) fn demandas(v: &Entrada, excentricidad: f64) -> Res<Vec<Demanda>> {
    let mut casos: Vec<(String, f64, f64)> = Vec::new();
    if let Some(combinaciones) = &v.combinaciones {
        for (i, c) in combinaciones.iter().enumerate() {
            casos.push((etiqueta(c, i)?, c.pu, c.mu));
        }
    } else if let Some(mu) = v.fuerzas.mu {
        for (nombre, pu) in [("Pu", v.fuerzas.pu), ("Pu_min", v.fuerzas.pu_min)] {
            let Some(pu) = pu else { continue };
            for signo in [1.0, -1.0] {
                casos.push((nombre.to_owned(), pu, signo * mu));
            }
        }
    }
    let de = |(origen, pu, mu): (String, f64, f64)| {
        let mu_centroide = trasladar(mu, pu, excentricidad);
        Demanda {
            origen,
            pu,
            mu,
            mu_centroide,
            sentido: if mu_centroide >= 0.0 { 1 } else { 2 },
        }
    };
    Ok(casos.into_iter().map(de).collect())
}

/// Las combinaciones cubren los dos sentidos y ninguno queda muy por debajo del otro, todo
/// en el centroide, que no depende del eje declarado.
fn sentidos_discordantes(lista: &[Demanda]) -> Option<String> {
    let de = |sentido: usize| -> Vec<f64> {
        let suyas = lista.iter().filter(|d| d.sentido == sentido);
        suyas.map(|d| d.mu_centroide.abs()).collect()
    };
    let por_sentido = [(1, de(1)), (2, de(2))];
    for (sentido, momentos) in &por_sentido {
        if momentos.is_empty() {
            return Some(format!(
                "seccion_critica.combinaciones no trae ninguna que comprima el extremo {sentido}: \
                 el sismo se invierte y hacen falta los dos sentidos"
            ));
        }
    }
    let todos = [por_sentido[0].1.as_slice(), por_sentido[1].1.as_slice()].concat();
    let mayor = maximo(&todos);
    for (sentido, momentos) in &por_sentido {
        if maximo(momentos) < SENTIDO_MINIMO * mayor {
            return Some(format!(
                "el mayor momento de las combinaciones que comprimen el extremo {sentido} ({} kN \
                 m en el centroide) no llega a {} del mayor de todas ({} kN m): revise esa \
                 combinacion",
                f(maximo(momentos), 1),
                g(SENTIDO_MINIMO),
                f(mayor, 1)
            ));
        }
    }
    None
}

/// Motivo por el que las combinaciones no concuerdan con `seccion_critica`. Sustituyen a
/// `seccion_critica.Mu` en la flexocompresión: tienen que cubrir los dos sentidos y envolver
/// el momento y los axiales; si no, alguna falta o está mal. `lista` son sus demandas.
pub(super) fn discordancia(v: &Entrada, lista: &[Demanda]) -> Option<String> {
    let combinaciones = v.combinaciones.as_ref()?;
    if let Some(motivo) = sentidos_discordantes(lista) {
        return Some(motivo);
    }
    if let Some(mu) = v.fuerzas.mu {
        let momentos: Vec<f64> = combinaciones.iter().map(|c| c.mu.abs()).collect();
        let declarado = maximo(&momentos);
        if declarado < mu * (1.0 - CONCORDANCIA) {
            return Some(format!(
                "el mayor |Mu| de las combinaciones ({} kN m) queda por debajo de \
                 seccion_critica.Mu ({} kN m): no concuerdan",
                g(declarado),
                g(mu)
            ));
        }
    }
    let axiales: Vec<f64> = combinaciones.iter().map(|c| c.pu).collect();
    let (mayor, menor) = (maximo(&axiales), minimo(&axiales));
    if let Some(pu) = v
        .fuerzas
        .pu
        .filter(|pu| mayor < pu - CONCORDANCIA * pu.abs())
    {
        return Some(format!(
            "el mayor Pu de las combinaciones ({} kN) queda por debajo de seccion_critica.Pu ({} \
             kN): no concuerdan",
            g(mayor),
            g(pu)
        ));
    }
    let pu_min = v.fuerzas.pu_min;
    let pu_min = pu_min.filter(|pu| menor > pu + CONCORDANCIA * pu.abs())?;
    Some(format!(
        "el menor Pu de las combinaciones ({} kN) queda por encima de seccion_critica.Pu_min ({} \
         kN): no concuerdan",
        g(menor),
        g(pu_min)
    ))
}

/// Mayor |Mu| en el centroide con Mu, sin signo, en los dos sentidos y cada axial. Con
/// excentricidad cero, `mu`.
pub(super) fn mayor_momento(
    mu: Option<f64>,
    axiales: [Option<f64>; 2],
    excentricidad: f64,
) -> Option<f64> {
    let mu = mu?;
    let trasladados: Vec<f64> = axiales
        .into_iter()
        .flatten()
        .flat_map(|pu| [1.0, -1.0].map(|signo| trasladar(signo * mu, pu, excentricidad).abs()))
        .collect();
    if excentricidad == 0.0 || trasladados.is_empty() {
        return Some(mu);
    }
    Some(maximo(&trasladados))
}

/// Con qué eje y sentido se usan los momentos.
pub(super) fn avisos(v: &Entrada, m: &Modelo) -> Vec<String> {
    let Some(xg) = m.xg else {
        return Vec::new();
    };
    if v.fuerzas.mu.is_none() && v.combinaciones.is_none() {
        return Vec::new();
    }
    if m.supuesto_centroide {
        return vec![format!(
            "No se declaro seccion_critica.x_referencia_momentos: los momentos se suponen dados \
             en el centroide de la seccion con anchos efectivos, a {} m del extremo 1. Si el \
             programa los da en otro eje (el centro de lw es {} m), declarelo.",
            f(xg, 3),
            f(v.lw / 2.0, 3)
        )];
    }
    let Some(referencia) = v.x_referencia.filter(|_| m.excentricidad != 0.0) else {
        return Vec::new();
    };
    let mut texto = format!(
        "Los momentos se trasladan del eje x = {} m al centroide, x = {} m: M = M_ref + Pu x ({} \
         m), con Mu positivo si comprime el extremo 1.",
        f(referencia, 3),
        f(xg, 3),
        f(m.excentricidad, 3)
    );
    if let Some(mayor) = m.mu_mayor.filter(|_| v.fuerzas.mu.is_some()) {
        let de_donde = if v.combinaciones.is_some() {
            "el mayor de las combinaciones en el centroide"
        } else {
            "seccion_critica.Mu trasladado en los dos sentidos: sin combinaciones con signo \
             depende del eje declarado"
        };
        texto.push_str(&format!(
            " La altura confinada usa {} kN m, {de_donde}.",
            f(mayor, 1)
        ));
    }
    vec![texto]
}
