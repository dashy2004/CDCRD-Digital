//! Chequeos de servicio, cortante y punzonamiento de la zapata.

use super::super::numeros::{dividir, malformada, mayor, menor, num_redondeado, Res};
use super::{momento, requerido, Factores, Objeto, Zapata};
use serde_json::{json, Value};

/// ACI 318-19 Tabla 21.2.1: factor de reducción para cortante.
const PHI_CORTE: f64 = 0.75;
/// ACI 318-19 19.2.4.2: hormigón de peso normal.
const LAMBDA: f64 = 1.0;
/// ACI 318-19 Tabla 22.6.5.3: alfa_s según la posición de la columna.
const ALFA_S: [(&str, u32); 3] = [("interior", 40), ("borde", 30), ("esquina", 20)];
const ALFA_S_POR_OMISION: u32 = 40;

const CLAUSULA_NUCLEO: &str = "CDCRD T4 4.4.1.5 (c)";
const CLAUSULA_SISMO: &str = "CDCRD T4 4.3.2.7; 4.4.1.5";
const NOMBRE_SISMO: &str = "Presion de contacto, servicio con sismo";

pub(super) fn incompleto(
    nombre: &str,
    demanda: Value,
    capacidad: Value,
    unidad: &str,
    clausula: &str,
    motivo: &str,
) -> Objeto {
    let fila = json!({
        "chequeo": nombre,
        "demanda": demanda,
        "capacidad": capacidad,
        "ratio": null,
        "estado": "INCOMPLETO",
        "unidad": unidad,
        "clausula": clausula,
        "motivo": motivo,
    });
    fila.as_object().cloned().unwrap_or_default()
}

/// Renglón demanda/capacidad. Con capacidad nula o negativa el ratio no está
/// definido y el renglón queda INCOMPLETO.
pub(super) fn chk(
    nombre: &str,
    demanda: f64,
    capacidad: f64,
    unidad: &str,
    clausula: &str,
) -> Res<Objeto> {
    let demanda_salida = num_redondeado(demanda, 6)?;
    let capacidad_salida = num_redondeado(capacidad, 6)?;
    if capacidad <= 0.0 {
        let motivo = "Capacidad nula o negativa: ratio indefinido.";
        return Ok(incompleto(
            nombre,
            demanda_salida,
            capacidad_salida,
            unidad,
            clausula,
            motivo,
        ));
    }
    let ratio = dividir(demanda, capacidad)?;
    let fila = json!({
        "chequeo": nombre,
        "demanda": demanda_salida,
        "capacidad": capacidad_salida,
        "unidad": unidad,
        "ratio": num_redondeado(ratio, 6)?,
        "estado": if ratio <= 1.0 { "CUMPLE" } else { "NO CUMPLE" },
        "clausula": clausula,
    });
    Ok(fila.as_object().cloned().unwrap_or_default())
}

/// Presión máxima con flexión biaxial: P/A + |My|/Sx + |Mx|/Sy.
fn presion_maxima(z: &Zapata, p: f64, mx: f64, my: f64) -> Res<f64> {
    Ok(dividir(p, z.area)? + dividir(my.abs(), z.sx)? + dividir(mx.abs(), z.sy)?)
}

/// Excentricidad dentro del núcleo central y presión de contacto gravitatoria,
/// CDCRD T4 4.4.1.5. Devuelve el bloque `presion` de la salida.
pub(super) fn servicio(z: &Zapata, filas: &mut Vec<Objeto>, avisos: &mut Vec<&str>) -> Res<Value> {
    let p = requerido(z.cargas, "P_serv")? + z.peso_propio;
    let mx = momento(z.cargas, "Mx_serv")?;
    let my = momento(z.cargas, "My_serv")?;
    let ex = if p != 0.0 { my / p } else { 0.0 };
    let ey = if p != 0.0 { mx / p } else { 0.0 };
    filas.push(chk(
        "Excentricidad ex (nucleo central)",
        ex.abs(),
        z.b / 6.0,
        "m",
        CLAUSULA_NUCLEO,
    )?);
    filas.push(chk(
        "Excentricidad ey (nucleo central)",
        ey.abs(),
        z.l / 6.0,
        "m",
        CLAUSULA_NUCLEO,
    )?);

    let media = dividir(p, z.area)?;
    let maxima = presion_maxima(z, p, mx, my)?;
    let minima = media - dividir(my.abs(), z.sx)? - dividir(mx.abs(), z.sy)?;
    if minima < 0.0 {
        avisos.push("Presion minima negativa: hay levantamiento, redistribuir (CDCRD 4.4.1.5 c).");
    }
    filas.push(chk(
        "Presion de contacto, servicio gravitatorio",
        maxima,
        z.sigma_adm,
        "kN/m2",
        "CDCRD T4 4.4.1.5",
    )?);
    Ok(json!({
        "media": num_redondeado(media, 1)?,
        "maxima": num_redondeado(maxima, 1)?,
        "minima": num_redondeado(minima, 1)?,
        "unidad": "kN/m2",
    }))
}

/// Presión con sismo: la admisible sube por la relación de factores de
/// seguridad de 4.3.2.7, y solo si se confirma que la controla la falla por corte.
pub(super) fn sismo(
    z: &Zapata,
    factores: &Factores,
    filas: &mut Vec<Objeto>,
    avisos: &mut Vec<&str>,
) -> Res<()> {
    let declarada = z.cargas.get("P_serv_sismo").is_some_and(|v| !v.is_null());
    if !declarada {
        if z.cargas.get("sismo_aplica") == Some(&Value::Bool(false)) {
            avisos.push(
                "Sismo declarado no aplicable por el usuario; documentar fundamento de proyecto.",
            );
        } else {
            let motivo = "No se declararon cargas de servicio con sismo ni sismo_aplica=false.";
            let (nulo, unidad) = (Value::Null, "kN/m2");
            filas.push(incompleto(
                NOMBRE_SISMO,
                nulo.clone(),
                nulo,
                unidad,
                CLAUSULA_SISMO,
                motivo,
            ));
        }
        return Ok(());
    }
    let p = requerido(z.cargas, "P_serv_sismo")? + z.peso_propio;
    let mx = momento(z.cargas, "Mx_serv_sismo")?;
    let my = momento(z.cargas, "My_serv_sismo")?;
    let maxima = presion_maxima(z, p, mx, my)?;
    let (estatico, con_sismo) = (
        factores.cargas_estaticas,
        factores.solicitacion_maxima_sismo_o_viento,
    );
    let admisible = z.sigma_adm * dividir(estatico, con_sismo)?;
    let mut fila = chk(NOMBRE_SISMO, maxima, admisible, "kN/m2", CLAUSULA_SISMO)?;
    fila.insert("fs_estatico".to_owned(), json!(estatico));
    fila.insert("fs_sismo_o_viento".to_owned(), json!(con_sismo));
    if z.suelo.get("sigma_adm_control").and_then(Value::as_str) != Some("corte") {
        fila.insert("estado".to_owned(), json!("INCOMPLETO"));
        fila.insert(
            "motivo".to_owned(),
            json!(
                "No se ha confirmado que sigma_adm este controlado por falla por corte; \
                 4.4.1.5 tambien exige revisar asentamientos. Interpretacion pendiente de Emil."
            ),
        );
    }
    filas.push(fila);
    Ok(())
}

/// Cortante en una dirección a una distancia d de la cara, ACI 318-19 22.5.5.1.
pub(super) fn cortante_una_direccion(
    z: &Zapata,
    qu: f64,
    filas: &mut Vec<Objeto>,
    avisos: &mut Vec<&str>,
) -> Res<()> {
    let nombre = "Cortante en una direccion";
    let xv = (z.b - z.cx) / 2.0 - z.d;
    if xv > 0.0 {
        let vu = qu * z.l * xv;
        let phi_vc =
            PHI_CORTE * 0.17 * LAMBDA * z.raiz_fc * (z.l * 1000.0) * (z.d * 1000.0) / 1000.0;
        filas.push(chk(
            nombre,
            vu,
            phi_vc,
            "kN",
            "ACI 318-19 22.5.5.1 / phi 21.2.1",
        )?);
    } else {
        avisos.push("La seccion critica de cortante en una direccion cae dentro de la columna.");
        filas.push(incompleto(
            nombre,
            Value::Null,
            Value::Null,
            "kN",
            "ACI 318-19 22.5.5.1",
            "La seccion critica calculada cae dentro de la columna; este modelo no puede verificarla.",
        ));
    }
    Ok(())
}

/// alfa_s de la Tabla 22.6.5.3. Una posición desconocida toma el valor de
/// columna interior, igual que el motor en Python.
fn alfa_s(z: &Zapata) -> Res<u32> {
    match z.columna.get("posicion") {
        Some(Value::Array(_) | Value::Object(_)) => malformada("posicion debe ser un texto"),
        Some(Value::String(posicion)) => Ok(ALFA_S
            .iter()
            .find(|(nombre, _)| nombre == posicion)
            .map_or(ALFA_S_POR_OMISION, |(_, valor)| *valor)),
        _ => Ok(ALFA_S_POR_OMISION),
    }
}

/// Punzonamiento a d/2 de la cara de la columna, ACI 318-19 22.6.5.2.
pub(super) fn punzonamiento(z: &Zapata, pu: f64, qu: f64) -> Res<Objeto> {
    let (cx, cy, d, raiz) = (z.cx, z.cy, z.d, z.raiz_fc);
    let b0 = 2.0 * (cx + d) + 2.0 * (cy + d);
    let vu = pu - qu * (cx + d) * (cy + d);
    let beta = dividir(mayor(cx, cy), menor(cx, cy))?;
    let a_s = alfa_s(z)?;
    let vc_a = 0.33 * LAMBDA * raiz;
    let vc_b = 0.17 * (1.0 + dividir(2.0, beta)?) * LAMBDA * raiz;
    let vc_c = 0.083 * (2.0 + dividir(f64::from(a_s) * d, b0)?) * LAMBDA * raiz;
    let vc = menor(menor(vc_a, vc_b), vc_c);
    let phi_vc = PHI_CORTE * vc * (b0 * 1000.0) * (d * 1000.0) / 1000.0;
    let mut fila = chk(
        "Punzonamiento",
        vu,
        phi_vc,
        "kN",
        "ACI 318-19 22.6.5.2 Tabla / phi 21.2.1",
    )?;
    fila.insert(
        "detalle".to_owned(),
        json!({
            "b0_m": num_redondeado(b0, 3)?,
            "beta": num_redondeado(beta, 2)?,
            "alfa_s": a_s,
            "vc_MPa": num_redondeado(vc, 3)?,
            "vc_expresiones_MPa": [
                num_redondeado(vc_a, 3)?,
                num_redondeado(vc_b, 3)?,
                num_redondeado(vc_c, 3)?,
            ],
        }),
    );
    Ok(fila)
}
