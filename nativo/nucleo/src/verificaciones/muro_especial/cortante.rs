//! Cortante de diseño y resistencia al cortante (ACI 318-25 SI 18.10.3 y 18.10.4). Aquí
//! están los textos y los estados; los números salen de `calculo`.

use super::super::numeros::{mayor, menor, num, num_redondeado, Res};
use super::calculo::{
    alfa_c, alfa_c_traccion, cortante_diseno as amplificar, hn_en_pies, no_mayor, omega_dinamico,
    omega_v, phis_cortante, resistencia_nominal, tope_resistencia,
};
use super::cortante_mn::DeMn;
use super::cortante_mn_uso::vn_menor;
use super::filas::{
    a_incompleto, clausula, con, dos_lecturas, estado, faltan, fila, incompleto, sin_conformidad,
    sin_valores, Geometria, NO_CUMPLE,
};
use super::lectura::Objeto;
use super::tipos::{Analisis, Conjunto, Entrada};
use serde_json::{json, Value};

const MOTIVO_PHI: &str = "Con phi = 0.75 cumple y con phi = 0.60 no. ACI 318-25 21.2.4.1 (p. 435) \
    excluye del 0.60 a los muros con omega_v >= 1.5 o con omega_0; CDCRD T5 5.5.5.1 (p. 345) no \
    trae esa salvedad. Declare con su fuente que Vn no es menor que el cortante asociado a Mn, o \
    resuelva la contradiccion con la autoridad.";
const MOTIVO_PHI_SIN_DATO: &str = "Con phi = 0.75 cumple y con phi = 0.60 no: declare \
    cortante.Vn_menor_que_cortante_de_Mn (ACI 318-25 21.2.4.1, p. 435; CDCRD T5 5.5.5.1, p. 345).";
pub(super) const MOTIVO_SIN_BARRA: &str = "Falta refuerzo.db (o db_l y db_t): sin el diametro no \
    se puede contrastar la cuantia con la separacion y las capas.";
const MOTIVO_TRACCION: &str = "Falta seccion_critica.Pu_min: con traccion axial neta alfa_c baja \
    (ACI 318-25 11.5.4.4, p. 184).";
const CLAUSULA_DISENO: &str = "18.10.3.3, p. 351-353";

/// Lo que el cortante deja para los demás chequeos y para la salida. Fuerzas en N.
#[derive(Default)]
pub(super) struct DatosCortante {
    pub ve: Option<f64>,
    pub omega_v: Option<f64>,
    pub omega_dinamico: Option<f64>,
    pub hn_pies: Option<f64>,
    pub factor: Option<f64>,
    pub origen_factor: Option<String>,
    pub usa_omega_0: bool,
    /// Cortante asociado al desarrollo de Mn.
    pub de_mn: DeMn,
    pub alfa_c: Option<f64>,
    pub vn: Option<f64>,
    /// (phi exigente, phi favorable).
    pub phis: Option<(f64, f64)>,
    pub vn_menor: Option<bool>,
    pub aviso_mn: Option<String>,
    pub aviso_contraste: Option<String>,
}

/// Factor de amplificación de la Tabla 18.10.3.3.3, o el renglón que dice qué falta.
fn amplificacion(v: &Entrada, hwcs_lw: f64, datos: &mut DatosCortante) -> Option<Objeto> {
    let (nombre, clausula) = ("Cortante de diseno", clausula(CLAUSULA_DISENO));
    let c = &v.cortante;
    if c.omega_v_dato.is_some() && c.fuente_omega_v.is_none() {
        return Some(sin_valores(
            nombre,
            "kN",
            &clausula,
            "cortante.omega_v (Mpr/Mu) se acepta como dato con cortante.fuente_omega_v \
             (18.10.3.3.3, p. 352).",
        ));
    }
    if hwcs_lw >= 2.0 && v.hn.is_none() {
        return Some(sin_valores(
            nombre,
            "kN",
            &clausula,
            "Falta hn: con hwcs/lw >= 2 la amplificacion dinamica depende de la altura (Tabla \
             18.10.3.3.3, p. 352).",
        ));
    }
    let omega = c.omega_v_dato.unwrap_or_else(|| omega_v(hwcs_lw));
    let dinamico = omega_dinamico(hwcs_lw, v.hn.unwrap_or(0.0));
    datos.omega_v = Some(omega);
    datos.omega_dinamico = Some(dinamico);
    datos.factor = Some(omega * dinamico);
    datos.hn_pies = v.hn.map(hn_en_pies);
    datos.origen_factor = Some(match (&c.omega_v_dato, &c.fuente_omega_v) {
        (Some(_), Some(fuente)) => format!("omega_v = Mpr/Mu declarado: {fuente}"),
        _ => "Tabla 18.10.3.3.3, p. 352".to_owned(),
    });
    None
}

/// (datos, renglón INCOMPLETO o `None`). Ve queda en `datos.ve`, en N.
pub(super) fn cortante_diseno(v: &Entrada, k: &Geometria) -> (DatosCortante, Option<Objeto>) {
    let (nombre, clausula) = ("Cortante de diseno", clausula(CLAUSULA_DISENO));
    let mut datos = DatosCortante::default();
    let c = &v.cortante;
    let falta = |lista: &[(&str, bool)]| faltan(nombre, "kN", &clausula, lista);
    let Some(analisis) = c.analisis else {
        return (datos, falta(&[("analisis", true)]));
    };
    if analisis == Analisis::NoLineal {
        let (Some(ve), Some(_)) = (c.ve_no_lineal, &c.fuente_ve) else {
            let lista = [
                ("Ve_no_lineal", c.ve_no_lineal.is_none()),
                ("fuente_Ve", c.fuente_ve.is_none()),
            ];
            return (datos, falta(&lista));
        };
        datos.ve = Some(ve * 1000.0);
        datos.origen_factor = Some("Apendice A: sin amplificar (18.10.3.3.1, p. 352)".to_owned());
        return (datos, None);
    }
    let (Some(vu_eh), Some(vu_no_sismico), Some(hwcs_lw)) = (c.vu_eh, c.vu_no_sismico, k.hwcs_lw)
    else {
        let lista = [
            ("VuEh", c.vu_eh.is_none()),
            ("Vu_no_sismico", c.vu_no_sismico.is_none()),
            ("hwcs", v.hwcs.is_none()),
        ];
        return (datos, falta(&lista));
    };
    if let Some(omega_0) = c.omega_0 {
        datos.factor = Some(omega_0);
        datos.usa_omega_0 = true;
        datos.origen_factor = Some("omega_0 (18.10.3.3.4, p. 353)".to_owned());
    } else if let Some(pendiente) = amplificacion(v, hwcs_lw, &mut datos) {
        return (datos, Some(pendiente));
    }
    let factor = datos.factor.unwrap_or(1.0);
    datos.ve = Some(amplificar(vu_no_sismico * 1000.0, vu_eh * 1000.0, factor));
    (datos, None)
}

/// Renglón INCOMPLETO si el Vu de la sección crítica no concuerda con el cortante de diseño:
/// el Vu de la combinación, sin amplificar, no puede pasar del amplificado del mismo muro.
pub(super) fn cortante_critico(v: &Entrada, ve: Option<f64>) -> Res<Option<Objeto>> {
    let (nombre, clausula) = ("Cortante de la seccion critica", clausula(CLAUSULA_DISENO));
    let Some(ve) = ve else {
        return Ok(None);
    };
    let capacidad = num_redondeado(ve / 1000.0, 6)?;
    let Some(vu) = v.fuerzas.vu else {
        return Ok(Some(incompleto(
            nombre,
            Value::Null,
            capacidad,
            "kN",
            &clausula,
            "Falta seccion_critica.Vu, el cortante de la combinacion sin amplificar: con el se \
             contrasta el cortante de diseno.",
        )));
    };
    if no_mayor(vu * 1000.0, ve) {
        return Ok(None);
    }
    let motivo = if v.nivel.is_some() {
        "nivel.Vu no concuerda con el cortante de diseno del nivel: es mayor que el ya amplificado."
    } else {
        "seccion_critica.Vu no concuerda con el cortante de diseno: es mayor que el ya \
         amplificado. Este guion revisa el muro con el cortante de su seccion critica; para \
         revisar una seccion mas alta, declare `nivel`."
    };
    let demanda = num(vu)?;
    Ok(Some(incompleto(
        nombre, demanda, capacidad, "kN", &clausula, motivo,
    )))
}

/// alfa_c de 18.10.4.1, reducido con tracción axial neta.
pub(super) fn alfa(v: &Entrada, k: &Geometria, razon: f64) -> f64 {
    let alfa = alfa_c(razon);
    match v.fuerzas.pu_min {
        Some(pu_min) if pu_min < 0.0 => menor(alfa, alfa_c_traccion(pu_min * 1000.0, k.acv)),
        _ => alfa,
    }
}

/// El renglón con cada phi; si no dan el mismo estado, INCOMPLETO.
fn fila_phi(
    (nombre, clausula): (&str, &str),
    ve: f64,
    vn: f64,
    phis: (f64, f64),
    vn_menor: Option<bool>,
    detalle: &Value,
) -> Res<Objeto> {
    let de = |phi: f64| -> Res<Objeto> {
        let fila = fila(nombre, ve / 1000.0, phi * vn / 1000.0, "kN", clausula)?;
        Ok(con(con(fila, "phi", num(phi)?), "detalle", detalle.clone()))
    };
    let motivo = if vn_menor.is_none() {
        MOTIVO_PHI_SIN_DATO
    } else {
        MOTIVO_PHI
    };
    Ok(dos_lecturas(de(phis.0)?, &de(phis.1)?, motivo))
}

/// Renglones de resistencia al cortante del segmento y del conjunto. Completa `d` con Vn y
/// phi.
pub(super) fn resistencia(v: &Entrada, k: &Geometria, d: &mut DatosCortante) -> Res<Vec<Objeto>> {
    let nombre = "Resistencia al cortante del segmento";
    let clausula = clausula(
        "18.10.4.1, 18.10.4.2 y 18.10.4.4, p. 354; phi 21.2.4.1, p. 435 / CDCRD T5 5.5.5.1, p. 345",
    );
    let sin = |motivo: &str| Ok(vec![sin_valores(nombre, "kN", &clausula, motivo)]);
    let Some(ve) = d.ve else {
        return sin("Sin cortante de diseno no hay demanda.");
    };
    let Some(rho_t) = v.refuerzo.rho_t else {
        return sin("Falta rho_t.");
    };
    let v_de_mn = d.de_mn.v;
    if v_de_mn.is_none() && v.cortante.vn_menor == Some(false) && v.cortante.fuente_mn.is_none() {
        return sin(
            "Vn_menor_que_cortante_de_Mn = false se acepta con cortante.fuente_Mn: de donde sale \
             el cortante asociado a Mn.",
        );
    }
    let alfa = alfa(v, k, k.razon_vn);
    let ecuacion = resistencia_nominal(alfa, v.lambda, v.fc, rho_t, v.fyt, k.acv);
    // Un muro solo es su propio conjunto: 0.66. Con otros segmentos, el suyo admite 0.83.
    let coeficiente = if v.cortante.conjunto.is_none() {
        0.66
    } else {
        0.83
    };
    let tope = tope_resistencia(coeficiente, v.fc, k.acv, k.alfa_sh);
    let vn = menor(ecuacion, tope);
    let menor_que_mn = vn_menor(v, d, vn);
    let phis = phis_cortante(d.omega_v, d.usa_omega_0, menor_que_mn);
    (d.alfa_c, d.vn, d.phis, d.vn_menor) = (Some(alfa), Some(vn), Some(phis), menor_que_mn);
    let mut detalle = json!({
        "alfa_c": num_redondeado(alfa, 6)?,
        "Vn_ecuacion_kN": num_redondeado(ecuacion / 1000.0, 3)?,
        "Vn_tope_kN": num_redondeado(tope / 1000.0, 3)?,
        "hw_lw_usado": num_redondeado(k.razon_vn, 6)?,
    });
    if k.alfa_sh != 1.0 {
        detalle["alfa_sh"] = num_redondeado(k.alfa_sh, 6)?;
    }
    if let Some(v_de_mn) = v_de_mn {
        detalle["cortante_de_Mn_kN"] = num_redondeado(v_de_mn / 1000.0, 3)?;
    }
    let propia = fila_phi((nombre, &clausula), ve, vn, phis, menor_que_mn, &detalle)?;
    let pendiente = if v.fuerzas.pu_min.is_none() {
        Some(MOTIVO_TRACCION)
    } else if v.refuerzo.db.is_none() {
        Some(MOTIVO_SIN_BARRA)
    } else {
        None
    };
    let mut filas = vec![sin_conformidad(propia, pendiente)];
    if let Some(conjunto) = &v.cortante.conjunto {
        filas.push(fila_del_conjunto(
            v,
            k,
            conjunto,
            (ve, vn, phis, menor_que_mn),
        )?);
    }
    if let Some(motivo) = d.de_mn.motivo.as_deref().filter(|m| !m.is_empty()) {
        // La separación de gravedad y sismo se declaró y no sirve: con ella no se aprueba.
        let motivo =
            format!("No se establece el cortante asociado a Mn (21.2.4.1, p. 435): {motivo}.");
        let pendiente = |f: Objeto| match estado(&f) == NO_CUMPLE {
            true => f,
            false => a_incompleto(f, &motivo),
        };
        filas = filas.into_iter().map(pendiente).collect();
    }
    Ok(filas)
}

/// 18.10.4.4: la suma no pasa de 0.66 raíz(f'c) por el área de todos los segmentos.
fn fila_del_conjunto(
    v: &Entrada,
    k: &Geometria,
    conjunto: &Conjunto,
    (ve, vn_propio, phis, vn_menor): (f64, f64, (f64, f64), Option<bool>),
) -> Res<Objeto> {
    let nombre = "Resistencia al cortante del conjunto";
    let clausula = clausula("18.10.4.4, p. 354; phi 21.2.4.1, p. 435 / CDCRD T5 5.5.5.1, p. 345");
    let ve_total = conjunto.ve_total * 1000.0;
    if !no_mayor(ve, ve_total) {
        return Ok(sin_valores(
            nombre,
            "kN",
            &clausula,
            "conjunto.Ve_total es menor que el cortante de diseno de este segmento: debe ser el \
             del conjunto, ya amplificado.",
        ));
    }
    let (mut suma, mut area, mut sin_axial) = (vn_propio, k.acv, false);
    // alfa_sh = 1.0 en los demás.
    let mut tope = tope_resistencia(0.66, v.fc, k.acv, k.alfa_sh);
    for otro in &conjunto.otros {
        let acw = otro.lw * otro.bw * 1e6;
        let mut alfa = alfa_c(mayor(otro.hw / otro.lw, k.razon_muro));
        match otro.pu_min {
            None => sin_axial = true,
            Some(pu_min) if pu_min < 0.0 => {
                alfa = menor(alfa, alfa_c_traccion(pu_min * 1000.0, acw));
            }
            Some(_) => {}
        }
        suma += menor(
            resistencia_nominal(alfa, v.lambda, v.fc, otro.rho_t, v.fyt, acw),
            tope_resistencia(0.83, v.fc, acw, 1.0),
        );
        area += acw;
        tope += tope_resistencia(0.66, v.fc, acw, 1.0);
    }
    let vn = menor(suma, tope);
    let detalle = json!({
        "suma_Vn_kN": num_redondeado(suma / 1000.0, 3)?,
        "area_total_m2": num_redondeado(area / 1e6, 6)?,
    });
    let ch = fila_phi((nombre, &clausula), ve_total, vn, phis, vn_menor, &detalle)?;
    let pendiente = sin_axial.then_some(
        "Falta Pu_min en algun segmento de conjunto.otros: con traccion axial neta su alfa_c baja \
         (ACI 318-25 11.5.4.4, p. 184).",
    );
    Ok(sin_conformidad(ch, pendiente))
}
