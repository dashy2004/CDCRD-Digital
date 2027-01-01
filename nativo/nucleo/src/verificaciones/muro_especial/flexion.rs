//! Filas de flexocompresión y de alas (ACI 318-25 SI 18.10.5, 22.2, 22.4 y 21.2.2).
//!
//! Resuelve la sección en los dos sentidos y devuelve las filas y lo que usan los demás
//! chequeos: el eje neutro c de cada sentido y el mayor Mn.

use super::super::numeros::{mayor, num_redondeado, Res};
use super::calculo::{no_mayor, TOLERANCIA};
use super::demandas::{discordancia, Demanda};
use super::filas::{
    a_incompleto, clausula, con, dos_lecturas, estado, fila, ratio, sin_conformidad, sin_valores,
    Geometria, CUMPLE, NO_CUMPLE,
};
use super::formato::{f, g};
use super::lectura::Objeto;
use super::modelo::Modelo;
use super::resolucion::{resolver as resolver_sentido, Diseno, Punto};
use super::seccion::{axial_maximo, Lectura, PHI_COMPRESION};
use super::tipos::Entrada;
use serde_json::{json, Value};

/// El dato externo de demanda/capacidad se avisa si difiere más que esto.
const DIFERENCIA_DC: f64 = 0.10;
const NOMBRE: &str = "Flexocompresion";
const NOMBRE_EXTERNO: &str = "Flexocompresion (dato externo)";
const CLAUSULA: &str = "18.10.5.1 y 18.10.5.2, p. 355; 22.2, p. 438-439; 22.4, p. 440; phi \
                        21.2.2, p. 432-433 / CDCRD T5 5.5.3 y Tabla 21, p. 343";
const MOTIVO_PHI: &str = "Con el phi de CDCRD T5, Tabla 21 (p. 343) cumple y con el de ACI 318-25 \
    no. La Tabla 21 imprime 0.75 + 0.15 (et - ety)/0.003 en la transicion con estribos, donde ACI \
    318-25, Tabla 21.2.2 (p. 432) da 0.65 + 0.25 (et - ety)/0.003, y no trae el tope de 21.2.2.3 \
    (p. 433) para 0.1 f'c Ag <= Pn <= Pn,bal.";

/// Lo resuelto en los dos sentidos. Los índices 0 y 1 son los sentidos 1 y 2.
pub(super) struct Flexion {
    /// Eje neutro nominal con el axial mayor, en mm.
    pub c: [Option<f64>; 2],
    pub puntos: [Vec<Punto>; 2],
    pub dt: [f64; 2],
    /// Mayor Mn de los calculados, en N mm.
    pub mn_max: Option<f64>,
    /// Axiales resueltos, en N y de menor a mayor.
    pub axiales: Vec<f64>,
}

impl Flexion {
    /// Punto del sentido (1 o 2) con el axial `pu`, en N.
    pub fn punto(&self, sentido: usize, pu: f64) -> Option<&Punto> {
        self.puntos
            .get(sentido.wrapping_sub(1))?
            .iter()
            .find(|p| p.pu == pu)
    }
}

/// Axiales distintos, en N y ordenados: Pu, Pu_min y los de las combinaciones.
fn axiales(v: &Entrada) -> Vec<f64> {
    let de_combinaciones = v.combinaciones.iter().flatten().map(|c| Some(c.pu));
    let declarados = [v.fuerzas.pu, v.fuerzas.pu_min]
        .into_iter()
        .chain(de_combinaciones);
    let mut distintos: Vec<f64> = Vec::new();
    for p in declarados.flatten().map(|p| p * 1000.0) {
        if !distintos.contains(&p) {
            distintos.push(p);
        }
    }
    distintos.sort_by(f64::total_cmp);
    distintos
}

/// Resuelve los dos sentidos. `None` si la sección no se puede resolver.
pub(super) fn resolver(v: &Entrada, k: &Geometria, m: &Modelo) -> Option<Flexion> {
    m.acero.as_ref()?;
    v.fuerzas.pu?;
    let axiales = axiales(v);
    let mut flex = Flexion {
        c: [None; 2],
        puntos: [Vec::new(), Vec::new()],
        dt: [0.0; 2],
        mn_max: None,
        axiales,
    };
    for sentido in [1, 2] {
        let (piezas, barras, dt) = m.vista(k.lw, sentido)?;
        let puntos = resolver_sentido(&piezas, &barras, (v.fc, v.fy), k.lw, dt, &flex.axiales);
        // c crece con el axial.
        flex.c[sentido - 1] = puntos.last().and_then(|p| p.nominal).map(|n| n.c);
        for nominal in puntos.iter().filter_map(|p| p.nominal) {
            flex.mn_max = Some(mayor(flex.mn_max.unwrap_or(0.0), nominal.mn));
        }
        flex.dt[sentido - 1] = dt;
        flex.puntos[sentido - 1] = puntos;
    }
    Some(flex)
}

/// Demanda con su axial en N y su |Mu| en el centroide en N mm.
struct Caso<'a> {
    pu: f64,
    mu: f64,
    demanda: &'a Demanda,
}

fn casos(m: &Modelo) -> Vec<Caso<'_>> {
    let lista = m.demandas.iter().map(|d| Caso {
        pu: d.pu * 1000.0,
        mu: d.mu_centroide.abs() * 1e6,
        demanda: d,
    });
    lista.collect()
}

/// (demanda/capacidad, punto de diseño) de un caso; sin capacidad, infinito.
fn razon(flex: &Flexion, caso: &Caso, lectura: Lectura) -> (f64, Option<Diseno>) {
    let punto = flex
        .punto(caso.demanda.sentido, caso.pu)
        .and_then(|p| p.de_diseno(lectura));
    let capacidad = punto.map_or(0.0, |p| p.phi_mn);
    let razon = if capacidad > 0.0 {
        caso.mu / capacidad
    } else {
        f64::INFINITY
    };
    (razon, punto)
}

/// El caso de mayor demanda/capacidad en la lectura de phi dada, con su punto.
fn peor<'a>(
    lista: &'a [Caso<'a>],
    flex: &Flexion,
    lectura: Lectura,
) -> Option<(&'a Caso<'a>, Option<Diseno>)> {
    let mut peor: Option<(f64, &Caso, Option<Diseno>)> = None;
    for caso in lista {
        let (razon, punto) = razon(flex, caso, lectura);
        if peor.as_ref().is_none_or(|p| razon > p.0) {
            peor = Some((razon, caso, punto));
        }
    }
    peor.map(|(_, caso, punto)| (caso, punto))
}

/// Cuántos sentidos no alcanzan en la lectura de phi dada.
fn sentidos_que_fallan(lista: &[Caso], flex: &Flexion, lectura: Lectura) -> usize {
    let falla = |sentido: usize| {
        let suyos = lista.iter().filter(|c| c.demanda.sentido == sentido);
        suyos
            .map(|c| razon(flex, c, lectura).0)
            .any(|r| r > 1.0 + TOLERANCIA)
    };
    usize::from(falla(1)) + usize::from(falla(2))
}

fn fila_de(m: &Modelo, lista: &[Caso], flex: &Flexion, lectura: Lectura) -> Res<Option<Objeto>> {
    let Some((caso, punto)) = peor(lista, flex, lectura) else {
        return Ok(None);
    };
    let d = caso.demanda;
    let mut detalle = json!({
        "sentido": d.sentido,
        "comprime": format!("extremo {}", d.sentido),
        "axial": d.origen,
        "Pu_kN": num_redondeado(caso.pu / 1000.0, 3)?,
        "Mu_declarado_kNm": num_redondeado(d.mu, 3)?,
        "excentricidad_m": num_redondeado(m.excentricidad, 6)?,
        "Mu_centroide_kNm": num_redondeado(d.mu_centroide, 3)?,
    });
    if let Some(p) = punto {
        detalle["phi"] = num_redondeado(p.phi, 6)?;
        detalle["c_m"] = num_redondeado(p.c / 1000.0, 6)?;
        detalle["et"] = num_redondeado(p.et, 6)?;
    }
    let capacidad = punto.map_or(0.0, |p| p.phi_mn / 1e6);
    let fila = fila(
        NOMBRE,
        caso.mu / 1e6,
        capacidad,
        "kN m",
        &clausula(CLAUSULA),
    )?;
    Ok(Some(con(fila, "detalle", detalle)))
}

/// Sin acero declarado la flexocompresión no se calcula: se acepta la relación del programa,
/// con su fuente.
fn externa(v: &Entrada) -> Res<Objeto> {
    let clausula = clausula("18.10.5.1, p. 355; 22.4");
    let (Some(dc), Some(fuente)) = (v.dc, &v.fuente_dc) else {
        return Ok(sin_valores(
            NOMBRE_EXTERNO,
            "",
            &clausula,
            "Sin el acero de la seccion no se calcula la flexocompresion: declare \
             seccion.concentrado o borde.armado_para_c, o flexocompresion.dc (demanda/capacidad) \
             con flexocompresion.fuente.",
        ));
    };
    let fila = fila(NOMBRE_EXTERNO, dc, 1.0, "", &clausula)?;
    let nota = "Dato del programa de analisis, no calculado aqui.";
    Ok(con(con(fila, "fuente", fuente.as_str()), "nota", nota))
}

/// 22.4.2.1 y Tabla 22.4.2.1: Pu <= phi 0.80 Po, con phi = 0.65.
fn fila_axial_maximo(v: &Entrada, m: &Modelo, flex: &Flexion) -> Res<Option<Objeto>> {
    let (Some(mayor), Some((piezas, barras))) = (flex.axiales.last(), &m.acero) else {
        return Ok(None);
    };
    if *mayor <= 0.0 {
        return Ok(None);
    }
    let (po, maximo) = axial_maximo(piezas, barras, v.fc, v.fy);
    let fila = fila(
        "Compresion axial maxima",
        mayor / 1000.0,
        PHI_COMPRESION * maximo / 1000.0,
        "kN",
        &clausula("18.10.5.1, p. 355; 22.4.2.1 y Tabla 22.4.2.1, p. 440; Tabla 21.2.2, p. 432"),
    )?;
    let detalle = json!({"Po_kN": num_redondeado(po / 1000.0, 3)?});
    Ok(Some(con(fila, "detalle", detalle)))
}

/// Filas del ancho efectivo y de la cuantía de cada ala.
fn filas_de_alas(m: &Modelo) -> Res<Vec<Objeto>> {
    let clausula_ala = clausula("18.10.5.2, p. 355");
    let mut salida: Vec<Objeto> = m
        .motivos_ala
        .iter()
        .map(|motivo| {
            sin_valores(
                "Ala: ancho efectivo",
                "m",
                &clausula_ala,
                &format!("{motivo}."),
            )
        })
        .collect();
    // El ala es el alma del muro de la otra dirección: lleva al menos 0.0025 (18.10.2.1).
    let clausula = clausula("18.10.2.1, p. 347");
    for (i, ala) in m.alas.iter().enumerate() {
        let Some(ala) = ala else { continue };
        let nombre = format!("Ala: cuantia longitudinal [extremo {}]", i + 1);
        salida.push(match ala.rho {
            Some(rho) => fila(&nombre, 0.0025, rho, "", &clausula)?,
            None => {
                let motivo = format!(
                    "Falta rho_l, o db_l, s_l y capas, en seccion.ala_{}.",
                    i + 1
                );
                sin_valores(&nombre, "", &clausula, &motivo)
            }
        });
    }
    Ok(salida)
}

/// La fila calculada, con lo que la deja INCOMPLETO: combinaciones que no concuerdan, un
/// solo sentido que no alcanza o Pu_min sin declarar.
fn fila_calculada(v: &Entrada, m: &Modelo, flex: &Flexion, lista: &[Caso]) -> Res<Option<Objeto>> {
    let (Some(aci), Some(codigo)) = (
        fila_de(m, lista, flex, Lectura::Aci)?,
        fila_de(m, lista, flex, Lectura::Codigo)?,
    ) else {
        return Ok(None);
    };
    let mut ch = dos_lecturas(aci, &codigo, MOTIVO_PHI);
    if let Some(motivo) = discordancia(v, &m.demandas) {
        // Vale también si no cumple: con una combinación que falta o está mal no se sabe
        // cuál es la demanda.
        let motivo = format!("La flexocompresion sale solo de las combinaciones, y {motivo}.");
        ch = a_incompleto(ch, &motivo);
    } else if v.combinaciones.is_none()
        && estado(&ch) == NO_CUMPLE
        && sentidos_que_fallan(lista, flex, Lectura::Codigo) < 2
    {
        let motivo = format!(
            "seccion_critica.Mu se aplico en los dos sentidos y solo no alcanza al comprimir el \
             extremo {}. El momento de cada sentido no es el mismo: declare \
             seccion_critica.combinaciones con Pu y Mu con signo.",
            del_detalle(&ch, "sentido")
        );
        ch = a_incompleto(ch, &motivo);
    }
    if v.fuerzas.pu_min.is_none() && v.combinaciones.is_none() {
        let motivo = "Falta seccion_critica.Pu_min: con menos axial la resistencia a momento \
                      suele bajar.";
        ch = sin_conformidad(ch, Some(motivo));
    }
    Ok(Some(ch))
}

/// Contraste de la relación calculada con `flexocompresion.dc`.
fn contrastar(v: &Entrada, ch: Objeto, avisos: &mut Vec<String>) -> Objeto {
    let Some(dc) = v.dc else { return ch };
    let Some(fuente) = &v.fuente_dc else {
        avisos.push(
            "flexocompresion.dc no trae fuente: no se contrasta con la relacion calculada."
                .to_owned(),
        );
        return ch;
    };
    let Some(calculada) = ratio(&ch) else {
        return ch;
    };
    if (dc - calculada).abs() > DIFERENCIA_DC * mayor(dc, calculada) {
        avisos.push(format!(
            "La relacion demanda/capacidad declarada ({}, {fuente}) difiere de la calculada ({}): \
             revise la seccion, el armado y la cota de las fuerzas.",
            f(dc, 3),
            f(calculada, 3)
        ));
    }
    if estado(&ch) == CUMPLE && !no_mayor(dc, 1.0) {
        let motivo = format!(
            "La relacion declarada ({}, {fuente}) no cumple y la calculada si: no concuerdan.",
            g(dc)
        );
        return a_incompleto(ch, &motivo);
    }
    ch
}

/// Filas de alas y de flexocompresión. `avisos` recibe el contraste con el dato externo.
pub(super) fn filas(
    v: &Entrada,
    m: &Modelo,
    flex: Option<&Flexion>,
    avisos: &mut Vec<String>,
) -> Res<Vec<Objeto>> {
    let mut salida = filas_de_alas(m)?;
    let calculada = clausula(CLAUSULA);
    let Some(flex) = flex else {
        if m.acero.is_none() && !m.con_ala && v.barras.is_none() {
            salida.push(externa(v)?);
            return Ok(salida);
        }
        let motivo = m.motivo.as_deref().unwrap_or("falta seccion_critica.Pu");
        let motivo = format!("La seccion no se puede resolver: {motivo}.");
        salida.push(sin_valores(NOMBRE, "kN m", &calculada, &motivo));
        return Ok(salida);
    };
    let lista = casos(m);
    let Some(ch) = fila_calculada(v, m, flex, &lista)? else {
        let motivo = "Falta seccion_critica.Mu, o seccion_critica.combinaciones con Pu y Mu.";
        salida.push(sin_valores(NOMBRE, "kN m", &calculada, motivo));
        return Ok(salida);
    };
    salida.push(contrastar(v, ch, avisos));
    salida.extend(fila_axial_maximo(v, m, flex)?);
    Ok(salida)
}

/// Valor de una clave del detalle de un renglón; nulo si no está.
pub(super) fn del_detalle<'a>(fila: &'a Objeto, clave: &str) -> &'a Value {
    fila.get("detalle")
        .and_then(|d| d.get(clave))
        .unwrap_or(&Value::Null)
}
