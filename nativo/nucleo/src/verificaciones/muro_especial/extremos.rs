//! Elementos de borde por extremo (ACI 318-25 SI 18.10.6).
//!
//! Un muro rectangular con armado simétrico tiene un solo eje neutro y se revisa una vez. Con
//! ala, con armado distinto en cada extremo o con `borde.extremo_1` y `borde.extremo_2`, cada
//! extremo se revisa con el eje neutro del sentido que lo comprime. Con `nivel`, la necesidad
//! de elemento especial sale de la sección crítica y de la altura del nivel sobre ella.

use super::super::numeros::{mayor, num_redondeado, Res};
use super::borde::{
    altura_confinada, deriva_o_ancho, geometria_especial, por_desplazamiento, por_esfuerzo,
    Decision, Extremo,
};
use super::borde_detalle::{sin_elemento, transversal_especial};
use super::calculo::{beta_1, no_mayor};
use super::coherencia::c_minimo_por_axial;
use super::filas::{clausula, sin_valores, Geometria};
use super::flexion::Flexion;
use super::formato::{f, g};
use super::lectura::Objeto;
use super::modelo::Modelo;
use super::necesidad::{al_borde, en_nivel};
use super::seccion::espejo_de_piezas;
use super::tipos::{Detalle, Entrada, Metodo};
use serde_json::{json, Value};

const NECESIDAD: &str = "Necesidad de elemento de borde";
const CLAUSULA_NECESIDAD: &str = "18.10.6.1 a 18.10.6.3, p. 355-357";
/// c declarado y calculado se avisan si difieren más que esto.
const DIFERENCIA_C: f64 = 0.05;
const EQUILIBRIO: &str =
    "equilibrio con Pu, bloque de 0.85 f'c y acero elastoplastico (ACI 318-25 22.2, p. 438)";
const SIN_DATO: &str =
    "sin dato: declare borde.c, o borde.armado_para_c con seccion_critica.Pu y refuerzo.rho_l";

/// Eje neutro en mm, o `None`, con su origen.
type Eje = (Option<f64>, String);

/// Lo que se usa en cada extremo.
pub(super) struct Medio<'a> {
    pub v: &'a Entrada,
    pub k: &'a Geometria,
    pub m: &'a Modelo,
    pub flex: Option<&'a Flexion>,
}

/// Eje neutro declarado (`c` en m), contrastado con el axial de la sección crítica.
fn c_declarado(v: &Entrada, c: f64) -> Eje {
    let pu = v.critica.map_or(v.fuerzas.pu, |critica| critica.pu);
    let (Some(fuente), Some(pu)) = (&v.borde.fuente_c, pu) else {
        let origen =
            "borde.c se acepta con borde.fuente_c y con seccion_critica.Pu para contrastarlo";
        return (None, origen.to_owned());
    };
    let minimo = c_minimo_por_axial(pu, v.bw, v.fc, beta_1(v.fc));
    if c < v.lw / 2.0 && !no_mayor(minimo, c) {
        let origen = format!(
            "borde.c = {} m no concuerda con Pu: con armado simetrico el hormigon solo ya pide {} \
             m (Pu / (0.85 f'c bw beta1))",
            g(c),
            f(minimo, 3)
        );
        return (None, origen);
    }
    (Some(c * 1000.0), format!("dato: {fuente}"))
}

/// Eje neutro cuando no se calcula: el declarado, o por qué no vale.
fn eje_sin_calcular(medio: &Medio, de_la_critica: bool) -> Eje {
    let (v, m) = (medio.v, medio.m);
    let Some(c) = v.borde.c else {
        let origen = if de_la_critica {
            "revisando un nivel por desplazamiento, c es el de la seccion critica: declare \
             borde.c con borde.fuente_c"
                .to_owned()
        } else if !m.con_ala {
            SIN_DATO.to_owned()
        } else {
            let motivo = m.motivo.as_deref().unwrap_or("falta seccion_critica.Pu");
            format!("sin dato: {motivo}")
        };
        return (None, origen);
    };
    if m.con_ala && !de_la_critica {
        let motivo = m.motivo.as_deref().unwrap_or("falta Pu");
        let origen =
            format!("en un muro con ala c depende del sentido: no basta borde.c; {motivo}");
        return (None, origen);
    }
    c_declarado(v, c)
}

/// Eje neutro del sentido que comprime el extremo `n`. Calculado o dado con su fuente; nunca
/// supuesto.
fn eje_neutro(medio: &Medio, n: usize, avisos: &mut Vec<String>) -> Eje {
    let v = medio.v;
    let de_la_critica = v.nivel.is_some() && v.borde.metodo == Some(Metodo::Desplazamiento);
    let Some(flex) = medio.flex.filter(|_| !de_la_critica) else {
        return eje_sin_calcular(medio, de_la_critica);
    };
    let Some(c) = flex.c[n - 1].filter(|c| *c <= medio.k.lw) else {
        let origen = "el equilibrio no tiene solucion con el eje neutro dentro de la seccion";
        return (None, origen.to_owned());
    };
    let Some(dato) = v.borde.c else {
        return (Some(c), EQUILIBRIO.to_owned());
    };
    let (declarado, origen) = c_declarado(v, dato);
    let Some(declarado) = declarado else {
        return (None, origen);
    };
    if (declarado - c).abs() > DIFERENCIA_C * mayor(declarado, c) {
        avisos.push(format!(
            "borde.c declarado ({} m) difiere del calculado al comprimir el extremo {n} ({} m): \
             se usa el mayor.",
            f(declarado / 1000.0, 3),
            f(c / 1000.0, 3)
        ));
    }
    let origen = if c >= declarado {
        EQUILIBRIO.to_owned()
    } else {
        origen
    };
    (Some(mayor(c, declarado)), origen)
}

/// Extremos que hay que revisar: uno solo si el muro es simétrico y los dos bordes se
/// declaran iguales.
fn extremos<'a>(medio: &Medio<'a>, avisos: &mut Vec<String>) -> Vec<Extremo<'a>> {
    let (v, m) = (medio.v, medio.m);
    let primero = eje_neutro(medio, 1, avisos);
    let mut descartados = Vec::new();
    let del_segundo = if m.con_ala {
        &mut *avisos
    } else {
        &mut descartados
    };
    let segundo = eje_neutro(medio, 2, del_segundo);
    let distintos = match (primero.0, segundo.0) {
        (Some(a), Some(b)) => (a - b).abs() > 1e-9 * medio.k.lw,
        _ => false,
    };
    let de = |detalle: &'a Detalle, n: Option<usize>, (c, origen): Eje| Extremo {
        n,
        c,
        origen,
        elemento: detalle.elemento.as_ref(),
        sin: detalle.sin_elemento.as_ref(),
        ala: None,
        vista: None,
        sufijo: n.map_or_else(String::new, |n| format!(" [extremo {n}]")),
        indefinido: false,
    };
    if !(m.con_ala || v.borde.extremos.is_some() || distintos) {
        return vec![de(&v.borde.comun, None, primero)];
    }
    let mut lista = Vec::new();
    for (i, eje) in [primero, segundo].into_iter().enumerate() {
        let propio = v.borde.extremos.as_ref().map_or(&v.borde.comun, |e| &e[i]);
        let vista = m
            .geometria
            .as_ref()
            .filter(|_| m.con_ala)
            .map(|piezas| match i {
                0 => piezas.clone(),
                _ => espejo_de_piezas(medio.k.lw, piezas),
            });
        lista.push(Extremo {
            ala: m.alas[i],
            vista,
            indefinido: m.con_ala && m.geometria.is_none(),
            ..de(propio, Some(i + 1), eje)
        });
    }
    lista
}

/// Resumen del borde de un extremo, sin decidir todavía.
fn datos_de(v: &Entrada, c: Option<f64>, origen: &str) -> Res<Value> {
    let c_m = match c {
        Some(c) => num_redondeado(c / 1000.0, 6)?,
        None => Value::Null,
    };
    Ok(json!({
        "metodo": v.borde.metodo.map(Metodo::nombre),
        "requiere_elemento_especial": null,
        "demanda": null,
        "limite": null,
        "c_m": c_m,
        "origen_c": origen,
    }))
}

/// Filas de un extremo que sí pide elemento especial.
fn filas_del_elemento(
    medio: &Medio,
    ext: &Extremo,
    ve: Option<f64>,
    decision: Decision,
) -> Res<Vec<Objeto>> {
    let (v, k) = (medio.v, medio.k);
    let mut filas = Vec::new();
    let por_deriva = v.borde.metodo == Some(Metodo::Desplazamiento);
    if let (true, None, Some(c)) = (por_deriva, &v.nivel, ext.c) {
        filas.push(deriva_o_ancho(v, k, ext, ve, (c, decision.demanda))?);
        filas.push(altura_confinada(v, k, medio.m, ext, ve)?);
    }
    let Some(el) = ext.elemento else {
        filas.push(sin_valores(
            &format!("Borde: elemento especial{}", ext.sufijo),
            "",
            &clausula("18.10.6.4, p. 357-358"),
            "Hace falta elemento especial de borde y no se declaro borde.elemento.",
        ));
        return Ok(filas);
    };
    filas.extend(geometria_especial(v, k, ext, el)?);
    filas.extend(transversal_especial(v, ext, el)?);
    Ok(filas)
}

/// (datos, filas) de un extremo.
fn un_extremo(
    medio: &Medio,
    ext: &Extremo,
    ve: Option<f64>,
    avisos: &mut Vec<String>,
) -> Res<(Value, Vec<Objeto>)> {
    let (v, k) = (medio.v, medio.k);
    let por_deriva = v.borde.metodo == Some(Metodo::Desplazamiento);
    let mut datos = datos_de(v, ext.c, &ext.origen)?;
    let clausula = clausula(CLAUSULA_NECESIDAD);
    let nombre = format!("{NECESIDAD}{}", ext.sufijo);
    let pendiente = |motivo: &str| vec![sin_valores(&nombre, "", &clausula, motivo)];
    if ext.indefinido {
        let motivo = "La seccion con ala no quedo definida: sin el ancho efectivo no se revisa \
                      el borde.";
        return Ok((datos, pendiente(motivo)));
    }
    let (necesidad, zona) = if v.nivel.is_some() {
        en_nivel(medio, ext)
    } else if por_deriva {
        let necesidad = por_desplazamiento(v, k, ext.c, &ext.origen);
        if let (Ok(decision), Some(c)) = (&necesidad, ext.c) {
            avisos.extend(al_borde(k, &ext.sufijo, c, *decision));
        }
        (necesidad, None)
    } else {
        (por_esfuerzo(v, k, medio.m, ext), None)
    };
    let decision = match necesidad {
        Ok(decision) => decision,
        Err(motivo) => return Ok((datos, pendiente(&motivo))),
    };
    datos["requiere_elemento_especial"] = json!(decision.requiere);
    datos["demanda"] = num_redondeado(decision.demanda, 6)?;
    datos["limite"] = num_redondeado(decision.limite, 6)?;
    datos["unidad"] = json!(match (por_deriva, v.nivel.is_some()) {
        (true, true) => "m",
        (true, false) => "",
        (false, _) => "MPa",
    });
    let filas = if decision.requiere {
        filas_del_elemento(medio, ext, ve, decision)?
    } else {
        sin_elemento(v, k, ext, ve, zona)?
    };
    Ok((datos, filas))
}

/// (datos, filas) de 18.10.6. `ve` es el cortante de diseño en N.
pub(super) fn borde(
    v: &Entrada,
    k: &Geometria,
    ve: Option<f64>,
    m: &Modelo,
    flex: Option<&Flexion>,
    avisos: &mut Vec<String>,
) -> Res<(Value, Vec<Objeto>)> {
    let medio = Medio { v, k, m, flex };
    if v.borde.metodo.is_none() {
        let lista = extremos(&medio, &mut Vec::new());
        let (c, origen) = lista
            .first()
            .map_or((None, ""), |e| (e.c, e.origen.as_str()));
        let motivo = "Declare borde.metodo: \"desplazamiento\" (18.10.6.2) o \"esfuerzo\" \
                      (18.10.6.3).";
        let fila = sin_valores(NECESIDAD, "", &clausula(CLAUSULA_NECESIDAD), motivo);
        return Ok((datos_de(v, c, origen)?, vec![fila]));
    }
    let lista = extremos(&medio, avisos);
    let mut resultados = Vec::with_capacity(lista.len());
    for ext in &lista {
        resultados.push(un_extremo(&medio, ext, ve, avisos)?);
    }
    if resultados.len() < 2 {
        let unico = resultados.pop();
        return Ok(unico.unwrap_or((Value::Null, Vec::new())));
    }
    // El resumen es el del extremo con el eje neutro mayor; el detalle de los dos va en
    // `extremos`.
    let c_de = |i: usize| lista[i].c.unwrap_or(0.0);
    let del_mayor = usize::from(c_de(1) > c_de(0));
    let mut datos = resultados[del_mayor].0.clone();
    let mut detalle = Vec::new();
    let mut filas = Vec::new();
    for (i, (propio, suyas)) in resultados.into_iter().enumerate() {
        let mut propio = propio;
        propio["extremo"] = json!(i + 1);
        detalle.push(propio);
        filas.extend(suyas);
    }
    datos["extremos"] = Value::Array(detalle);
    Ok((datos, filas))
}
