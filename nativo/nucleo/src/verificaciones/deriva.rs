//! Derivas de piso de diseño contra CDCRD T2 2.10.11, Tabla 19.
//!
//! Recibe la deriva de diseño ya calculada por piso y dirección; el productor
//! del JSON responde por la conversión desde la deriva elástica.

use super::numeros::{
    a_flotante, copia, dividir, flotante_de, malformada, menor, num, num_redondeado, Malformada,
    Res, PREFIJO_MALFORMADA,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const FUENTE: &str = "datos/machine/derivas_limites.json";
const CAPA_MAQUINA: &str = include_str!("../../../../datos/machine/derivas_limites.json");
const CLAUSULA_GENERAL: &str = "CDCRD T2 2.10.11; Tabla 19";

#[derive(Deserialize)]
struct Tabla {
    valores: Vec<FilaTabla>,
    limites_adicionales: Adicionales,
}

#[derive(Deserialize)]
struct FilaTabla {
    tipo: String,
    #[serde(rename = "I_II")]
    i_ii: f64,
    #[serde(rename = "III")]
    iii: f64,
    #[serde(rename = "IV")]
    iv: f64,
}

#[derive(Deserialize)]
struct Adicionales {
    componentes_no_acomodan: NoAcomodan,
    dos_lineas_resistencia_cds_def: DosLineas,
}

#[derive(Deserialize)]
struct NoAcomodan {
    factor_hpx: f64,
    aplica_fila: String,
}

#[derive(Deserialize)]
struct DosLineas {
    factor_hpx_maximo: f64,
}

static TABLA: LazyLock<Result<Tabla, String>> = LazyLock::new(|| {
    let tabla: Tabla = serde_json::from_str(CAPA_MAQUINA).map_err(|e| e.to_string())?;
    if tabla.valores.is_empty() {
        return Err("la Tabla 19 no tiene filas".to_owned());
    }
    Ok(tabla)
});

/// Datos comunes a todos los pisos, leídos una sola vez.
struct Contexto<'a> {
    entrada: &'a Map<String, Value>,
    tabla: &'a Tabla,
    tipo: Option<&'a str>,
    /// Límite de Tabla 19 como fracción de hpx; `None` si falta tipo o categoría.
    limite: Option<f64>,
    tipo_en_tabla: bool,
    categoria_valida: bool,
    cds: String,
}

pub fn verificar(entrada: &Value) -> Value {
    let chequeos = evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        vec![fila_incompleta(
            None,
            Value::Null,
            &format!("{PREFIJO_MALFORMADA}{motivo}"),
            CLAUSULA_GENERAL,
        )]
    });
    let veredicto = veredicto(&chequeos);
    json!({
        "id": copia(entrada.get("id")),
        "chequeos": chequeos,
        "fuente_limites": FUENTE,
        "veredicto": veredicto,
    })
}

fn veredicto(chequeos: &[Value]) -> &'static str {
    let hay = |estado: &str| chequeos.iter().any(|c| c["estado"] == estado);
    if hay("NO CUMPLE") {
        "NO CUMPLE"
    } else if hay("INCOMPLETO") {
        "INCOMPLETO"
    } else {
        "CUMPLE"
    }
}

fn evaluar(entrada: &Value) -> Res<Vec<Value>> {
    let Some(entrada) = entrada.as_object() else {
        return malformada("la entrada debe ser un objeto JSON");
    };
    let general = |motivo: &str| vec![fila_incompleta(None, Value::Null, motivo, CLAUSULA_GENERAL)];
    let tabla = match &*TABLA {
        Ok(tabla) => tabla,
        Err(e) => return Ok(general(&format!("No se pudo leer la capa maquina: {e}"))),
    };
    let pisos = match entrada.get("pisos").and_then(Value::as_array) {
        Some(pisos) if !pisos.is_empty() => pisos,
        _ => return Ok(general("Faltan pisos con deriva de diseno.")),
    };
    let contexto = leer_contexto(entrada, tabla)?;
    pisos
        .iter()
        .map(|piso| chequear_piso(&contexto, piso))
        .collect()
}

fn leer_contexto<'a>(entrada: &'a Map<String, Value>, tabla: &'a Tabla) -> Res<Contexto<'a>> {
    let tipo = entrada.get("tipo_estructura");
    if matches!(tipo, Some(Value::Array(_) | Value::Object(_))) {
        return malformada("tipo_estructura debe ser un texto");
    }
    let tipo = tipo.and_then(Value::as_str);
    let fila = tipo.and_then(|t| tabla.valores.iter().find(|f| f.tipo == t));
    let categoria = entrada.get("categoria_riesgo").and_then(Value::as_str);
    let por_categoria = |f: &FilaTabla| match categoria {
        Some("I_II") => Some(f.i_ii),
        Some("III") => Some(f.iii),
        Some("IV") => Some(f.iv),
        _ => None,
    };
    Ok(Contexto {
        entrada,
        tabla,
        tipo,
        limite: fila.and_then(por_categoria),
        tipo_en_tabla: fila.is_some(),
        categoria_valida: matches!(categoria, Some("I_II" | "III" | "IV")),
        cds: entrada
            .get("cds")
            .and_then(Value::as_str)
            .unwrap_or("")
            .to_uppercase(),
    })
}

fn fila_incompleta(
    piso: Option<&Map<String, Value>>,
    demanda: Value,
    motivo: &str,
    clausula: &str,
) -> Value {
    let campo = |clave: &str| copia(piso.and_then(|p| p.get(clave)));
    json!({
        "piso": campo("piso"),
        "direccion": campo("direccion"),
        "caso": campo("caso"),
        "demanda": demanda,
        "capacidad": null,
        "ratio": null,
        "estado": "INCOMPLETO",
        "clausula": clausula,
        "unidad": "m",
        "motivo": motivo,
    })
}

/// Lee hpx y la deriva; el error es el texto del dato faltante.
fn leer_medidas(piso: &Map<String, Value>) -> Result<(f64, f64), &'static str> {
    let (Some(hpx), Some(d)) = (
        flotante_de(piso.get("hpx_m")),
        flotante_de(piso.get("deriva_diseno_m")),
    ) else {
        return Err("hpx_m o deriva_diseno_m ausente/no numerica");
    };
    if !hpx.is_finite() || !d.is_finite() || hpx <= 0.0 || d < 0.0 {
        return Err("hpx_m debe ser finito y positivo; deriva_diseno_m finita y no negativa");
    }
    Ok((hpx, d))
}

/// hpx, deriva y límite de Tabla 19 del piso, o la lista de lo que falta.
fn datos_del_piso(
    c: &Contexto,
    piso: &Map<String, Value>,
) -> Result<(f64, f64, f64), Vec<&'static str>> {
    let mut faltantes = Vec::new();
    if !c.tipo_en_tabla {
        faltantes.push("tipo_estructura no coincide con una fila de Tabla 19");
    }
    if !c.categoria_valida {
        faltantes.push("categoria_riesgo invalida o ausente");
    }
    if !matches!(c.cds.as_str(), "A" | "B" | "C" | "D" | "E" | "F") {
        faltantes.push("cds invalida o ausente");
    }
    let medidas = leer_medidas(piso);
    if let Err(motivo) = medidas {
        faltantes.push(motivo);
    }
    match (medidas, c.limite) {
        (Ok((hpx, d)), Some(limite)) if faltantes.is_empty() => Ok((hpx, d, limite)),
        _ => Err(faltantes),
    }
}

fn chequear_piso(c: &Contexto, piso: &Value) -> Res<Value> {
    let Some(piso) = piso.as_object() else {
        return malformada("cada piso debe ser un objeto JSON");
    };
    let (hpx, d, limite) = match datos_del_piso(c, piso) {
        Ok(datos) => datos,
        Err(faltantes) => {
            let (demanda, motivo) = (copia(piso.get("deriva_diseno_m")), faltantes.join("; "));
            return Ok(fila_incompleta(
                Some(piso),
                demanda,
                &motivo,
                CLAUSULA_GENERAL,
            ));
        }
    };
    let mut limites = Limites {
        capacidad: limite * hpx,
        clausulas: vec!["CDCRD T2 2.10.11 Tabla 19"],
        pendientes: Vec::new(),
    };
    aplicar_componentes(c, hpx, &mut limites);
    if matches!(c.cds.as_str(), "D" | "E" | "F") {
        aplicar_cds_def(c, piso, hpx, &mut limites);
    }
    let clausula = limites.clausulas.join("; ");
    if !limites.pendientes.is_empty() {
        let demanda = num(d)?;
        return Ok(fila_incompleta(
            Some(piso),
            demanda,
            &limites.pendientes.join("; "),
            &clausula,
        ));
    }
    let ratio = dividir(d, limites.capacidad)?;
    Ok(json!({
        "piso": copia(piso.get("piso")),
        "direccion": copia(piso.get("direccion")),
        "caso": copia(piso.get("caso")),
        "demanda": num_redondeado(d, 6)?,
        "capacidad": num_redondeado(limites.capacidad, 6)?,
        "ratio": num_redondeado(ratio, 6)?,
        "estado": if ratio <= 1.0 { "CUMPLE" } else { "NO CUMPLE" },
        "clausula": clausula,
        "unidad": "m",
    }))
}

struct Limites {
    capacidad: f64,
    clausulas: Vec<&'static str>,
    pendientes: Vec<&'static str>,
}

/// Tabla 19: la primera fila exige que los componentes acomoden los
/// desplazamientos; en "las demás" la nota (a) baja el límite si no lo hacen.
fn aplicar_componentes(c: &Contexto, hpx: f64, limites: &mut Limites) {
    let componentes = c
        .entrada
        .get("componentes_acomodan_desplazamiento")
        .and_then(Value::as_bool);
    let nota_a = &c.tabla.limites_adicionales.componentes_no_acomodan;
    if c.tipo == c.tabla.valores.first().map(|f| f.tipo.as_str()) {
        if componentes != Some(true) {
            limites
                .pendientes
                .push("Primera fila de Tabla 19 requiere confirmar que componentes acomoden desplazamientos");
        }
    } else if c.tipo == Some(nota_a.aplica_fila.as_str()) {
        match componentes {
            Some(false) => {
                limites.capacidad = menor(limites.capacidad, nota_a.factor_hpx * hpx);
                limites.clausulas.push("CDCRD T2 Tabla 19 nota (a)");
            }
            Some(true) => {}
            None => limites
                .pendientes
                .push("Falta condicion de componentes no estructurales, Tabla 19 nota (a)"),
        }
    }
}

/// 2.10.11.1 divide el límite entre rho en pórticos a momento exclusivos;
/// 2.10.11.2 lo limita a 0.010 hpx con dos líneas de resistencia.
fn aplicar_cds_def(c: &Contexto, piso: &Map<String, Value>, hpx: f64, limites: &mut Limites) {
    let bandera = |v: Option<&Value>| v.and_then(Value::as_bool);
    match bandera(c.entrada.get("sistema_exclusivamente_porticos_momento")) {
        Some(true) => {
            let rho = c.entrada.get("rho").and_then(a_flotante);
            match rho.filter(|r| r.is_finite() && *r > 0.0) {
                Some(rho) => {
                    limites.capacidad /= rho;
                    limites.clausulas.push("CDCRD T2 2.10.11.1");
                }
                None => limites.pendientes.push("Falta rho valido para 2.10.11.1"),
            }
        }
        Some(false) => {}
        None => limites
            .pendientes
            .push("Falta declarar si el sistema es exclusivamente de porticos a momento"),
    }
    match bandera(piso.get("dos_lineas_resistencia_2_10_11_2")) {
        Some(true) => {
            let maximo = c
                .tabla
                .limites_adicionales
                .dos_lineas_resistencia_cds_def
                .factor_hpx_maximo;
            limites.capacidad = menor(limites.capacidad, maximo * hpx);
            limites.clausulas.push("CDCRD T2 2.10.11.2");
        }
        Some(false) => {}
        None => limites
            .pendientes
            .push("Falta declarar dos lineas elegibles por direccion, 2.10.11.2"),
    }
}

#[cfg(test)]
mod pruebas {
    use super::super::apoyo_pruebas::{comprobar, con, INCOMPLETO, MALFORMADA};
    use super::verificar;
    use serde_json::{json, Value};

    fn base() -> Value {
        json!({"id": "D", "tipo_estructura": "Todas las demas estructuras",
            "categoria_riesgo": "I_II", "cds": "C", "componentes_acomodan_desplazamiento": true,
            "sistema_exclusivamente_porticos_momento": false,
            "pisos": [{"piso": "N1", "direccion": "X", "caso": "Ex", "hpx_m": 3.0,
                       "deriva_diseno_m": 0.048, "dos_lineas_resistencia_2_10_11_2": false}]})
    }

    #[test]
    fn un_dato_ausente_o_de_otro_tipo_no_da_cumple() {
        let casos = [
            (json!({"/pisos/0/deriva_diseno_m": false}), INCOMPLETO),
            (json!({"/pisos/0/deriva_diseno_m": null}), INCOMPLETO),
            (json!({"/pisos/0/deriva_diseno_m": -0.001}), INCOMPLETO),
            (json!({"/pisos/0/hpx_m": true}), INCOMPLETO),
            (json!({"/pisos/0/hpx_m": 0}), INCOMPLETO),
            (json!({"/categoria_riesgo": "V"}), INCOMPLETO),
            (json!({"/cds": 4}), INCOMPLETO),
            (json!({"/cds": ["C"]}), INCOMPLETO),
            (json!({"/tipo_estructura": "Otra"}), INCOMPLETO),
            (
                json!({"/componentes_acomodan_desplazamiento": "si"}),
                INCOMPLETO,
            ),
            (json!({"/pisos": []}), INCOMPLETO),
            (json!({"/pisos": "N1"}), INCOMPLETO),
            // Un texto numérico se lee como en Python.
            (json!({"/pisos/0/hpx_m": " 3.0 "}), ("CUMPLE", false)),
            (json!({"/cds": "c"}), ("CUMPLE", false)),
        ];
        comprobar(verificar, &base(), &casos);
    }

    #[test]
    fn donde_python_lanzaria_una_excepcion_queda_incompleto_con_motivo() {
        let rho_infimo = json!({"/cds": "D", "/rho": 1e-320,
                                "/sistema_exclusivamente_porticos_momento": true});
        let casos = [
            (json!({"/pisos/0": 7}), MALFORMADA),
            (json!({"/tipo_estructura": ["a"]}), MALFORMADA),
            // La capacidad se haría infinita y el piso pasaría con ratio 0.
            (rho_infimo, MALFORMADA),
        ];
        comprobar(verificar, &base(), &casos);
        assert_eq!(verificar(&json!([1]))["veredicto"], "INCOMPLETO");
    }

    #[test]
    fn rho_ausente_deja_pendiente_2_10_11_1_y_conserva_la_demanda() {
        let cambios = json!({"/cds": "E", "/sistema_exclusivamente_porticos_momento": true});
        let r = verificar(&con(&base(), &cambios));
        assert_eq!(
            r["chequeos"][0]["motivo"],
            "Falta rho valido para 2.10.11.1"
        );
        assert_eq!(r["chequeos"][0]["demanda"], 0.048);
        assert_eq!(r["chequeos"][0]["clausula"], "CDCRD T2 2.10.11 Tabla 19");
        assert_eq!(r["veredicto"], "INCOMPLETO");
    }
}
