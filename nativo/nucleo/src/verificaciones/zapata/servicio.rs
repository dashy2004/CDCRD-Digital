//! Chequeos con cargas de servicio: excentricidad y presión de contacto, CDCRD T4 4.4.1.5.

use super::super::numeros::{dividir, num_redondeado, Res};
use super::contacto::Contacto;
use super::entrada::{Eje, Zapata};
use super::filas::{chk, sin_valores};
use super::ubicacion::{sin_conformidad, Ubicacion};
use super::{Factores, Objeto};
use serde_json::{json, Value};

const CLAUSULA_NUCLEO: &str = "CDCRD T4 4.4.1.5 (c)";
const CLAUSULA_SISMO: &str = "CDCRD T4 4.3.2.7; 4.4.1.5";
const NOMBRE_SISMO: &str = "Presion de contacto, servicio con sismo";
const EJES: [Eje; 2] = [Eje::X, Eje::Y];

/// Excentricidad dentro del núcleo central y presión gravitatoria. Devuelve el bloque
/// `presion` de la salida.
pub(super) fn gravedad(
    z: &Zapata,
    u: &Ubicacion,
    filas: &mut Vec<Objeto>,
    avisos: &mut Vec<String>,
) -> Res<Value> {
    let p = z.p_serv + z.peso_propio;
    let (mx, my) = (z.mx_serv, z.my_serv);
    for (eje, letra, momento, lado) in [(Eje::X, 'x', my, z.b), (Eje::Y, 'y', mx, z.l)] {
        let nombre = format!("Excentricidad e{letra} (nucleo central)");
        let excentricidad = dividir(momento, p)?.abs();
        let fila = chk(&nombre, excentricidad, lado / 6.0, "m", CLAUSULA_NUCLEO)?;
        let motivo = u.motivo_centro(z, &[eje], "");
        filas.push(sin_conformidad(fila, motivo.as_deref()));
    }

    // La máxima es la de contacto (nula si no hay equilibrio); la mínima, la lineal: negativa
    // si hay levantamiento.
    let contacto = Contacto::de(z, p, mx, my)?;
    let media = dividir(p, z.area)?;
    let minima = media - dividir(my.abs(), z.sx)? - dividir(mx.abs(), z.sy)?;
    if minima < 0.0 {
        avisos.push(
            "Presion minima negativa: hay levantamiento, redistribuir (CDCRD 4.4.1.5 c)."
                .to_owned(),
        );
    }
    let fila = contacto.fila(
        "Presion de contacto, servicio gravitatorio",
        "CDCRD T4 4.4.1.5",
        z.sigma_adm,
    )?;
    let motivo = u.motivo_centro(z, &EJES, "");
    filas.push(sin_conformidad(fila, motivo.as_deref()));
    let maxima = match contacto.maxima() {
        Some(maxima) => num_redondeado(maxima, 1)?,
        None => Value::Null,
    };
    Ok(json!({
        "media": num_redondeado(media, 1)?,
        "maxima": maxima,
        "minima": num_redondeado(minima, 1)?,
        "unidad": "kN/m2",
    }))
}

/// Presión con sismo: la admisible sube por la relación de factores de seguridad de 4.3.2.7,
/// y solo si se confirma que la controla la falla por corte.
pub(super) fn sismo(
    z: &Zapata,
    u: &Ubicacion,
    factores: &Factores,
    filas: &mut Vec<Objeto>,
    avisos: &mut Vec<String>,
) -> Res<()> {
    let sin = |motivo| sin_valores(NOMBRE_SISMO, "kN/m2", CLAUSULA_SISMO, motivo);
    let Some(p_sismo) = z.p_serv_sismo else {
        if z.cargas.get("sismo_aplica") == Some(&Value::Bool(false)) {
            avisos.push(
                "Sismo declarado no aplicable por el usuario; documentar fundamento de proyecto."
                    .to_owned(),
            );
        } else {
            filas.push(sin(
                "No se declararon cargas de servicio con sismo ni sismo_aplica=false.",
            ));
        }
        return Ok(());
    };
    let p = p_sismo + z.peso_propio;
    if p <= 0.0 {
        filas.push(sin(
            "La traccion sismica supera el peso propio de la zapata: hay levantamiento y este \
             modelo no cuenta otro peso que lo resista.",
        ));
        return Ok(());
    }
    let contacto = Contacto::de(z, p, z.mx_serv_sismo, z.my_serv_sismo)?;
    if contacto.hay_levantamiento() {
        avisos.push(
            "Presion minima negativa con sismo: hay levantamiento, redistribuir (CDCRD 4.4.1.5 c)."
                .to_owned(),
        );
    }
    let fila = fila_con_sismo(z, &contacto, factores)?;
    let motivo = u.motivo_centro(z, &EJES, "_sismo");
    filas.push(sin_conformidad(fila, motivo.as_deref()));
    Ok(())
}

/// El renglón con la admisible elevada; sin confirmar que la controla el corte no llega a
/// CUMPLE.
fn fila_con_sismo(z: &Zapata, contacto: &Contacto, factores: &Factores) -> Res<Objeto> {
    let (estatico, con_sismo) = (
        factores.cargas_estaticas,
        factores.solicitacion_maxima_sismo_o_viento,
    );
    let admisible = z.sigma_adm * dividir(estatico, con_sismo)?;
    let mut fila = contacto.fila(NOMBRE_SISMO, CLAUSULA_SISMO, admisible)?;
    fila.insert("fs_estatico".to_owned(), json!(estatico));
    fila.insert("fs_sismo_o_viento".to_owned(), json!(con_sismo));
    // Lo que falla con la admisible elevada falla también sin elevarla: ese NO CUMPLE queda.
    let por_corte = z.suelo.get("sigma_adm_control").and_then(Value::as_str) == Some("corte");
    if !por_corte && fila["estado"] == "CUMPLE" {
        fila.insert("estado".to_owned(), json!("INCOMPLETO"));
        fila.insert(
            "motivo".to_owned(),
            json!(
                "No se ha confirmado que sigma_adm este controlado por falla por corte; \
                 4.4.1.5 tambien exige revisar asentamientos. Interpretacion pendiente del ingeniero responsable."
            ),
        );
    }
    Ok(fila)
}
