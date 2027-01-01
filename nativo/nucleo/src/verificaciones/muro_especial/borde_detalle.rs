//! Refuerzo transversal del elemento especial de borde (ACI 318-25 SI 18.10.6.4(e), (f) y
//! (g)) y lo que se exige cuando no hace falta elemento especial (18.10.6.5).

use super::super::numeros::{num_redondeado, Res};
use super::borde::Extremo;
use super::calculo::{
    confinamiento_requerido, esfuerzo_cortante, hx_maximo_borde_especial, longitud_borde_minima,
    minimo, no_mayor, rho_borde_limite, separacion_maxima_borde_especial, separacion_tabla_borde,
};
use super::filas::{
    clausula, con, declarado, dos_lecturas, faltan, fila, sin_valores, Geometria, CUMPLE,
};
use super::lectura::Objeto;
use super::tipos::{Elemento, Entrada, SinElemento};
use serde_json::{json, Value};

const SIN: &str = "Borde sin elemento especial: ";

/// 18.10.6.4(e): separación del refuerzo transversal.
fn separacion(v: &Entrada, ext: &Extremo, el: &Elemento) -> Res<Objeto> {
    let nombre = format!("Borde: separacion del refuerzo transversal{}", ext.sufijo);
    let clausula = clausula("18.10.6.4(e), p. 357; 18.7.5.3, p. 338; Tabla 18.10.6.5(b), p. 363");
    let (Some(s), Some(hx), Some(db_long), Some(l_be), Some(b)) =
        (el.s, el.hx, el.db_long, el.l_be, el.b)
    else {
        let lista = [
            ("s", el.s.is_none()),
            ("hx", el.hx.is_none()),
            ("db_long", el.db_long.is_none()),
            ("l_be", el.l_be.is_none()),
            ("b", el.b.is_none()),
        ];
        return Ok(faltan(&nombre, "m", &clausula, &lista).unwrap_or_default());
    };
    let mut lados = vec![l_be, b];
    lados.extend(ext.ala.map(|ala| ala.tf / 1000.0));
    let menor = minimo(&lados);
    let maxima =
        separacion_maxima_borde_especial(menor * 1000.0, db_long * 1000.0, v.fy, hx * 1000.0);
    fila(&nombre, s, maxima / 1000.0, "m", &clausula)
}

/// 18.10.6.4(f): separación entre barras soportadas.
fn barras_soportadas(ext: &Extremo, el: &Elemento) -> Res<Objeto> {
    let nombre = format!("Borde: separacion entre barras soportadas{}", ext.sufijo);
    let clausula = clausula("18.10.6.4(f), p. 357");
    let (Some(hx), Some(b)) = (el.hx, el.b) else {
        let lista = [("hx", el.hx.is_none()), ("b", el.b.is_none())];
        return Ok(faltan(&nombre, "m", &clausula, &lista).unwrap_or_default());
    };
    let maxima = hx_maximo_borde_especial(b * 1000.0) / 1000.0;
    fila(&nombre, hx, maxima, "m", &clausula)
}

/// Tabla 18.10.6.4(g): ramas que cruzan bc1 y bc2.
fn confinamiento(v: &Entrada, ext: &Extremo, el: &Elemento) -> Res<Vec<Objeto>> {
    let clausula = clausula("18.10.6.4(g), Tabla 18.10.6.4(g), p. 358");
    let nombre = "Borde: confinamiento, ramas que cruzan ";
    let las_dos = format!("{nombre}bc1 y bc2{}", ext.sufijo);
    if ext.ala.is_some() {
        return Ok(vec![sin_valores(
            &las_dos,
            "mm2",
            &clausula,
            "El elemento de borde abarca ala y alma: Ag, Ach y las ramas de cada tramo no se \
             revisan aqui.",
        )]);
    }
    let (Some(l_be), Some(b), Some(bc1), Some(bc2), Some(s), Some(ash1), Some(ash2)) =
        (el.l_be, el.b, el.bc1, el.bc2, el.s, el.ash1, el.ash2)
    else {
        let lista = [
            ("l_be", el.l_be.is_none()),
            ("b", el.b.is_none()),
            ("bc1", el.bc1.is_none()),
            ("bc2", el.bc2.is_none()),
            ("s", el.s.is_none()),
            ("Ash1_mm2", el.ash1.is_none()),
            ("Ash2_mm2", el.ash2.is_none()),
        ];
        let falta = faltan(&las_dos, "mm2", &clausula, &lista);
        return Ok(vec![falta.unwrap_or_default()]);
    };
    let cuantia = confinamiento_requerido(l_be * b, bc1 * bc2, v.fc, v.fyt);
    let detalle = json!({"Ash_sobre_s_bc": num_redondeado(cuantia, 6)?});
    let mut filas = Vec::new();
    for (provisto, dimension, lado) in [(ash1, "bc1", bc1), (ash2, "bc2", bc2)] {
        let requerido = cuantia * s * 1000.0 * lado * 1000.0;
        let nombre = format!("{nombre}{dimension}{}", ext.sufijo);
        let fila = fila(&nombre, requerido, provisto, "mm2", &clausula)?;
        filas.push(con(fila, "detalle", detalle.clone()));
    }
    Ok(filas)
}

/// 18.10.6.4(e), (f) y (g).
pub(super) fn transversal_especial(v: &Entrada, ext: &Extremo, el: &Elemento) -> Res<Vec<Objeto>> {
    let mut filas = vec![separacion(v, ext, el)?, barras_soportadas(ext, el)?];
    filas.extend(confinamiento(v, ext, el)?);
    Ok(filas)
}

/// 18.10.6.5(a): ganchos del refuerzo horizontal, que no se exigen con cortante bajo.
fn ganchos(
    v: &Entrada,
    k: &Geometria,
    sin: &SinElemento,
    ve: Option<f64>,
    (sufijo, clausula): (&str, &str),
) -> Res<Objeto> {
    let nombre = format!("{SIN}ganchos del refuerzo horizontal{sufijo}");
    let umbral = esfuerzo_cortante(0.083, v.lambda, v.fc, k.acv);
    if let Some(ve) = ve.filter(|ve| !no_mayor(umbral, *ve)) {
        let fila = json!({
            "chequeo": nombre,
            "demanda": num_redondeado(ve / 1000.0, 6)?,
            "capacidad": num_redondeado(umbral / 1000.0, 6)?,
            "unidad": "kN",
            "ratio": null,
            "estado": CUMPLE,
            "clausula": clausula,
            "nota": "Cortante menor que 0.083 lambda raiz(f'c) Acv: no se exigen ganchos.",
        });
        return Ok(match fila {
            Value::Object(fila) => fila,
            _ => Objeto::new(),
        });
    }
    let cierre = if ve.is_some() {
        "."
    } else {
        ": sin cortante de diseno se supone exigido."
    };
    Ok(declarado(
        &nombre,
        sin.ganchos_o_estribos_u,
        clausula,
        &format!("Declare borde.sin_elemento.ganchos_o_estribos_U{cierre}"),
        "El refuerzo horizontal debe terminar en gancho estandar que abrace el refuerzo de \
         borde, o el borde ir en estribos en U empalmados con el.",
    ))
}

/// 18.10.6.5(b): separación de los estribos del borde. `zona` es `Some` si ya se sabe que la
/// sección queda dentro o fuera de la zona crítica.
fn estribos(
    v: &Entrada,
    sin: &SinElemento,
    zona: Option<bool>,
    (nombre, clausula): (&str, &str),
    detalle: &Value,
) -> Res<Objeto> {
    let (Some(s_borde), Some(db_long)) = (sin.s_borde, sin.db_long) else {
        let lista = [
            ("s_borde", sin.s_borde.is_none()),
            ("db_long", sin.db_long.is_none()),
        ];
        return Ok(faltan(nombre, "m", clausula, &lista).unwrap_or_default());
    };
    // Sin declarar la zona, la lectura exigente es la de la zona crítica.
    let critica = match zona {
        None => sin.zona_critica,
        Some(zona) => Some(zona || sin.zona_critica == Some(true)),
    };
    let de = |en_zona: bool| -> Res<Objeto> {
        let limite = separacion_tabla_borde(v.fy, db_long * 1000.0, en_zona) / 1000.0;
        let fila = fila(nombre, s_borde, limite, "m", clausula)?;
        Ok(con(fila, "detalle", detalle.clone()))
    };
    Ok(dos_lecturas(
        de(critica != Some(false))?,
        &de(critica == Some(true))?,
        "Declare borde.sin_elemento.zona_critica: dentro del mayor de lw y Mu/(4 Vu) desde la \
         seccion critica la separacion maxima es menor.",
    ))
}

/// 18.10.6.5(b): barras soportadas y longitud estribada.
fn soporte_y_longitud(
    k: &Geometria,
    ext: &Extremo,
    sin: &SinElemento,
    clausula: &str,
) -> Res<Vec<Objeto>> {
    let nombre = format!("{SIN}barras soportadas{}", ext.sufijo);
    let soportadas = match sin.hx {
        Some(hx) => fila(&nombre, hx, 0.350, "m", clausula)?,
        None => faltan(&nombre, "m", clausula, &[("hx", true)]).unwrap_or_default(),
    };
    let nombre = format!("{SIN}longitud estribada{}", ext.sufijo);
    let estribada = match (ext.c, sin.longitud_estribada) {
        (Some(c), Some(longitud)) => {
            let minima = longitud_borde_minima(c, k.lw) / 1000.0;
            fila(&nombre, minima, longitud, "m", clausula)?
        }
        _ => sin_valores(
            &nombre,
            "m",
            clausula,
            "Faltan el eje neutro c o borde.sin_elemento.longitud_estribada.",
        ),
    };
    Ok(vec![soportadas, estribada])
}

/// 18.10.6.5: lo que se exige cuando no hace falta elemento especial.
pub(super) fn sin_elemento(
    v: &Entrada,
    k: &Geometria,
    ext: &Extremo,
    ve: Option<f64>,
    zona: Option<bool>,
) -> Res<Vec<Objeto>> {
    let sufijo = ext.sufijo.as_str();
    let clausula_a = clausula("18.10.6.5(a), p. 363");
    let clausula_b = clausula("18.10.6.5(b) y Tabla 18.10.6.5(b), p. 363; 18.7.5.2(e), p. 336");
    let Some(sin) = ext.sin else {
        return Ok(vec![sin_valores(
            &format!("{SIN}ganchos y estribos{sufijo}"),
            "",
            &clausula_a,
            "No hace falta elemento especial: declare borde.sin_elemento para revisar 18.10.6.5.",
        )]);
    };
    let mut filas = vec![ganchos(v, k, sin, ve, (sufijo, &clausula_a))?];
    let nombre = format!("{SIN}estribos{sufijo}");
    let limite = rho_borde_limite(v.fy);
    let detalle = json!({"rho_limite": num_redondeado(limite, 6)?});
    let Some(rho_borde) = sin.rho_borde else {
        let motivo = "Falta borde.sin_elemento.rho_borde.";
        filas.push(sin_valores(&nombre, "", &clausula_b, motivo));
        return Ok(filas);
    };
    if no_mayor(rho_borde, limite) {
        let fila = fila(&nombre, rho_borde, limite, "", &clausula_b)?;
        let nota = "Cuantia de borde no mayor que 2.8/fy: no se exigen estribos.";
        filas.push(con(con(fila, "detalle", detalle), "nota", nota));
        return Ok(filas);
    }
    filas.push(estribos(v, sin, zona, (&nombre, &clausula_b), &detalle)?);
    filas.extend(soporte_y_longitud(k, ext, sin, &clausula_b)?);
    Ok(filas)
}
