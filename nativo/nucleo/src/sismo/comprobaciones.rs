//! Lo que el cálculo comprueba contra el Código, con su veredicto. Un NO CUMPLE es un resultado
//! propio: no queda entre los avisos.

use serde::Serialize;
use serde_json::{json, Value};

use super::direccion::EnDireccion;
use super::parametros::Diseno;
use super::pasos::{cita, n, Cita, Registro};
use super::periodo::Periodo;
use super::tablas::{LimiteDeAltura, Sistema};
use crate::bloques::{modos_de, Papel, Papeles};
use crate::etabs::Etabs;
use crate::verificaciones;

pub const CUMPLE: &str = "CUMPLE";
pub const NO_CUMPLE: &str = "NO CUMPLE";

const ALTURA: Cita = cita("2.10.2", "Tabla 11, pp. 53 a 58", 53);
const CU: Cita = cita("2.10.8.1.4", "Tabla 15", 74);
const MODOS: Cita = cita("2.10.8.2.1.2", "", 79);
const RHO_CON_GIRO_EXTREMO: Cita = cita("2.10.4.1.2.3", "", 66);

/// Una comprobación contra el Código.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Comprobacion {
    pub que: String,
    /// CUMPLE, NO CUMPLE o HAY QUE APLICAR (un factor que el libro no deja ver si se aplicó).
    pub veredicto: &'static str,
    pub detalle: String,
    pub cita: Cita,
}

pub(super) fn comprobacion(
    que: &str,
    veredicto: &'static str,
    detalle: String,
    cita: Cita,
) -> Comprobacion {
    Comprobacion {
        que: que.to_owned(),
        veredicto,
        detalle,
        cita,
    }
}

/// Si la Tabla 11 permite el sistema, y esa altura, en la categoría del proyecto.
pub(super) fn altura(
    sistema: &Sistema,
    categoria: Option<&str>,
    hn: f64,
    r: &mut Registro,
) -> Option<Comprobacion> {
    let categoria = categoria?;
    let que = "Altura sísmica permitida al sistema";
    let (veredicto, detalle) = match sistema.limite_de_altura(categoria) {
        LimiteDeAltura::NoPermitido => (
            NO_CUMPLE,
            format!(
                "La Tabla 11 no permite el sistema {} en la categoría de diseño sísmico {categoria}.",
                sistema.id
            ),
        ),
        LimiteDeAltura::Metros(limite) if hn > limite => (
            NO_CUMPLE,
            format!(
                "hn = {} m pasa del límite de {} m que la Tabla 11 da al sistema {} en la \
                 categoría de diseño sísmico {categoria}.",
                n(hn),
                n(limite),
                sistema.id
            ),
        ),
        LimiteDeAltura::Metros(limite) => (
            CUMPLE,
            format!(
                "hn = {} m no pasa del límite de {} m del sistema {} en la categoría {categoria}.",
                n(hn),
                n(limite),
                sistema.id
            ),
        ),
        LimiteDeAltura::SinLimite => (
            CUMPLE,
            format!(
                "La Tabla 11 no limita la altura del sistema {} en la categoría {categoria}.",
                sistema.id
            ),
        ),
        // La Tabla 11 solo da límites para las categorías C a F: en A y B no hay límite que
        // comprobar, y no es un dato que falte.
        LimiteDeAltura::NoConsta if matches!(categoria, "A" | "B") => (
            CUMPLE,
            format!(
                "NO APLICA: la Tabla 11 no limita la altura en la categoría de diseño sísmico \
                 {categoria}; sus límites son para las categorías C a F."
            ),
        ),
        LimiteDeAltura::NoConsta => {
            return r.falta(
                "límite de altura del sistema",
                format!(
                    "la Tabla 11 de datos/machine no trae el límite del sistema {} para la \
                     categoría de diseño sísmico {categoria}",
                    sistema.id
                ),
                "CDCRD 2.10.2, Tabla 11",
            )
        }
    };
    Some(comprobacion(que, veredicto, detalle, ALTURA))
}

/// Un Cu adoptado mayor que el de la Tabla 15 alarga el período límite y baja el cortante: el
/// Código lo fija, y no se puede pasar de él.
pub(super) fn cu_adoptado(adoptado: Option<f64>, sd1: f64) -> Option<Comprobacion> {
    let adoptado = adoptado?;
    let de_tabla = match super::tablas::cu(sd1).ok()? {
        super::tablas::Cu::DeFila(x) | super::tablas::Cu::Interpolado(x) => x,
        super::tablas::Cu::NoConsta { .. } => return None,
    };
    (adoptado > de_tabla + 1e-9).then(|| {
        comprobacion(
            "Coeficiente Cu del período límite",
            NO_CUMPLE,
            format!(
                "El proyecto adopta Cu = {} y la Tabla 15 da {} para SD1 = {} g: un Cu mayor \
                 alarga el período límite Cu·Ta y baja el cortante en la base.",
                n(adoptado),
                n(de_tabla),
                n(sd1)
            ),
            CU,
        )
    })
}

/// Lo que dicen los verificadores de masa modal y de cortante dinámico.
pub(super) fn de_los_verificadores(verificaciones: &Value, r: &mut Registro) -> Vec<Comprobacion> {
    // El de cortante dinámico dice NO CUMPLE cuando hace falta el factor de escala, que aquí se
    // calcula y se aplica: no es un incumplimiento y no entra.
    let partes = [(
        "masa_modal",
        "Masa modal participante de al menos el 90 %",
        MODOS,
    )];
    let mut comprobaciones = Vec::new();
    for (clave, que, cita) in partes {
        let resultado = &verificaciones[clave];
        let veredicto = match resultado["veredicto"].as_str() {
            Some("CUMPLE") => CUMPLE,
            Some("NO CUMPLE") => NO_CUMPLE,
            _ => {
                let _: Option<()> = r.falta(
                    "masa modal participante",
                    "los modos del libro no dejan sumar la masa que participa en cada dirección",
                    "tabla «Modal Participating Mass Ratios» de ETABS, con SumUX y SumUY",
                );
                continue;
            }
        };
        let chequeos = resultado["chequeos"]
            .as_array()
            .map_or(&[][..], Vec::as_slice);
        let dichos: Vec<String> = chequeos
            .iter()
            .map(|c| {
                format!(
                    "en {}, {} (mínimo {})",
                    c["direccion"].as_str().unwrap_or("?"),
                    c["capacidad"].as_f64().map_or("—".to_owned(), n),
                    c["demanda"].as_f64().map_or("—".to_owned(), n)
                )
            })
            .collect();
        let detalle = format!("Masa acumulada: {}.", dichos.join("; "));
        if veredicto == NO_CUMPLE {
            r.avisar(format!(
                "{que}: NO CUMPLE. {detalle} Con menos modos de los que hacen falta, el cortante \
                 espectral, el factor de escala y las derivas salen de una respuesta incompleta."
            ));
        }
        comprobaciones.push(comprobacion(que, veredicto, detalle, cita));
    }
    comprobaciones
}

/// 2.10.4.1.2.3: con irregularidad torsional extrema en las dos direcciones, ρ = 1.3.
/// `extrema` dice, por dirección, si el giro calculado lo es; `None` si no se calculó.
pub(super) fn redundancia_con_giro(
    ds: &Diseno,
    extrema: [Option<bool>; 2],
    r: &mut Registro,
) -> Option<Comprobacion> {
    let rho = ds.rho?;
    if rho >= 1.3 {
        return None;
    }
    let que = "Factor de redundancia con irregularidad torsional extrema";
    match extrema {
        [Some(true), Some(true)] => Some(comprobacion(
            que,
            NO_CUMPLE,
            format!(
                "El giro es irregularidad torsional extrema en las dos direcciones y ρ = {}: \
                 2.10.4.1.2.3 pide ρ = 1.3.",
                n(rho)
            ),
            RHO_CON_GIRO_EXTREMO,
        )),
        [Some(_), Some(_)] => Some(comprobacion(
            que,
            CUMPLE,
            format!(
                "ρ = {} y el giro calculado no es irregularidad torsional extrema en las dos \
                 direcciones: 2.10.4.1.2.3 no pide 1.3.",
                n(rho)
            ),
            RHO_CON_GIRO_EXTREMO,
        )),
        _ => {
            r.avisar(format!(
                "ρ = {}: si la estructura tiene irregularidad torsional extrema en las dos \
                 direcciones, 2.10.4.1.2.3 (p. 66 del PDF) pide ρ = 1.3. El giro no se pudo \
                 calcular en las dos direcciones, así que esto queda sin comprobar.",
                n(rho)
            ));
            None
        }
    }
}

/// Corre los verificadores que ya existen con los números de este cálculo.
pub(super) fn verificar(
    e: &Etabs,
    papeles: &Papeles,
    periodo: Option<&Periodo>,
    direcciones: &[EnDireccion],
) -> Value {
    let fila = |d: &EnDireccion| {
        let (t, c, f) = (
            d.periodo.as_ref()?,
            d.cortante.as_ref()?,
            d.escala.as_ref()?,
        );
        Some(json!({
            "direccion": d.direccion,
            "periodo_modelo_s": t.t_modelo_s,
            "periodo_limite_2_10_8_1_4_s": periodo?.cu_ta_s,
            "periodo_usado_vb_s": t.t_usado_s,
            "vb_kn": c.v_kn,
            "vu_kn": f.vu_kn,
        }))
    };
    let filas: Vec<Value> = direcciones.iter().filter_map(fila).collect();
    let modos = modos_de(e, papeles.de(Papel::Modal).first());
    let acumulados: Vec<Value> = modos
        .iter()
        .map(|m| json!({"modo": m.modo, "sum_ux": m.suma_ux, "sum_uy": m.suma_uy}))
        .collect();
    json!({
        "cortante_dinamico": verificaciones::verificar(
            "cortante-dinamico", &json!({"direcciones": filas})),
        "masa_modal": verificaciones::verificar("masa-modal", &json!({"modos": acumulados})),
    })
}
