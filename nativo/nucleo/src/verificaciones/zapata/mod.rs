//! Zapata aislada según CDCRD 2026-07 (T4) y ACI 318-19. Unidades: kN, m, MPa.
//!
//! Cierra lo que SAFE no entrega por la OAPI: excentricidad, presión de
//! contacto, cortante en una dirección, punzonamiento y flexión en la cara de
//! la columna, cada chequeo con su cláusula de origen.

mod chequeos;
mod flexion;

use super::numeros::{
    a_flotante, dividir, es_verdadero, malformada, mayor, num, num_redondeado, Malformada, Res,
    PREFIJO_MALFORMADA,
};
use chequeos::incompleto;
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const FUENTE: &str = "datos/machine/seguridad_cimentaciones.json";
const CAPA_MAQUINA: &str =
    include_str!("../../../../../datos/machine/seguridad_cimentaciones.json");

// Valores por omisión de la entrada, los mismos del motor en Python.
const RECUBRIMIENTO_M: f64 = 0.075;
const DB_ZAPATA_M: f64 = 0.016;
const GAMMA_HORMIGON_KN_M3: f64 = 23.536;
const DB_COLUMNA_M: f64 = 0.01905;
/// Regla preliminar del SOP: espesor mínimo de 25 diámetros del arranque.
const DIAMETROS_DESARROLLO: f64 = 25.0;

#[derive(Deserialize)]
struct Archivo {
    valores: Factores,
}

/// Factores de seguridad frente a falla por corte, CDCRD T4 4.3.2.7.
#[derive(Deserialize)]
pub(super) struct Factores {
    pub cargas_estaticas: f64,
    pub solicitacion_maxima_sismo_o_viento: f64,
}

static FACTORES: LazyLock<Result<Factores, String>> = LazyLock::new(|| {
    serde_json::from_str::<Archivo>(CAPA_MAQUINA)
        .map(|a| a.valores)
        .map_err(|e| e.to_string())
});

type Objeto = Map<String, Value>;

/// Entrada ya convertida a números, más las magnitudes que comparten los chequeos.
pub(super) struct Zapata<'a> {
    pub zapata: &'a Objeto,
    pub columna: &'a Objeto,
    pub materiales: &'a Objeto,
    pub suelo: &'a Objeto,
    pub cargas: &'a Objeto,
    pub b: f64,
    pub l: f64,
    pub h: f64,
    pub cx: f64,
    pub cy: f64,
    pub fy: f64,
    pub sigma_adm: f64,
    /// Peralte efectivo: h - recubrimiento - db/2.
    pub d: f64,
    pub area: f64,
    /// Módulos de sección para My (con B) y para Mx (con L).
    pub sx: f64,
    pub sy: f64,
    pub peso_propio: f64,
    pub raiz_fc: f64,
}

pub fn verificar(entrada: &Value) -> Value {
    evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        let motivo = format!("{PREFIJO_MALFORMADA}{motivo}");
        let clausula = "CDCRD T4 4.4.1.5; ACI 318-19";
        let fila = incompleto("Entrada", Value::Null, Value::Null, "", clausula, &motivo);
        json!({
            "id": entrada.get("id").cloned().unwrap_or_else(|| json!("zapata")),
            "chequeos": [fila],
            "avisos": [],
            "fuente_fs": FUENTE,
            "resumen": {"estado": "INCOMPLETO", "cumple_todo": false, "ratio_maximo": null},
        })
    })
}

pub(super) fn requerido(objeto: &Objeto, clave: &str) -> Res<f64> {
    match objeto.get(clave).map(a_flotante) {
        Some(Some(valor)) => Ok(valor),
        Some(None) => malformada(format!("{clave} no es un numero")),
        None => malformada(format!("falta {clave}")),
    }
}

fn opcional(objeto: &Objeto, clave: &str, por_omision: f64) -> Res<f64> {
    if objeto.contains_key(clave) {
        requerido(objeto, clave)
    } else {
        Ok(por_omision)
    }
}

/// Momento de servicio: ausente, nulo o vacío cuenta como cero.
pub(super) fn momento(objeto: &Objeto, clave: &str) -> Res<f64> {
    match objeto.get(clave) {
        Some(valor) if es_verdadero(valor) => requerido(objeto, clave),
        _ => Ok(0.0),
    }
}

fn leer(entrada: &Value) -> Res<Zapata<'_>> {
    let seccion = |clave: &str| match entrada.get(clave) {
        Some(Value::Object(objeto)) => Ok(objeto),
        Some(_) => malformada(format!("{clave} debe ser un objeto JSON")),
        None => malformada(format!("falta {clave}")),
    };
    if !entrada.is_object() {
        return malformada("la entrada debe ser un objeto JSON");
    }
    let (zapata, columna, materiales) = (
        seccion("zapata")?,
        seccion("columna")?,
        seccion("materiales")?,
    );
    let (suelo, cargas) = (seccion("suelo")?, seccion("cargas")?);
    let (b, l, h) = (
        requerido(zapata, "B")?,
        requerido(zapata, "L")?,
        requerido(zapata, "h")?,
    );
    let recubrimiento = opcional(zapata, "recubrimiento", RECUBRIMIENTO_M)?;
    let db = opcional(zapata, "db", DB_ZAPATA_M)?;
    let fc = requerido(materiales, "fc")?;
    let gamma = opcional(materiales, "gamma_hormigon", GAMMA_HORMIGON_KN_M3)?;
    if fc < 0.0 {
        return malformada("fc negativo: la raiz cuadrada no esta definida");
    }
    let area = b * l;
    Ok(Zapata {
        zapata,
        columna,
        materiales,
        suelo,
        cargas,
        b,
        l,
        h,
        cx: requerido(columna, "cx")?,
        cy: requerido(columna, "cy")?,
        fy: requerido(materiales, "fy")?,
        sigma_adm: requerido(suelo, "sigma_adm")?,
        d: h - recubrimiento - db / 2.0,
        area,
        sx: l * b * b / 6.0,
        sy: b * l * l / 6.0,
        peso_propio: area * h * gamma,
        raiz_fc: fc.sqrt(),
    })
}

fn evaluar(entrada: &Value) -> Res<Value> {
    let factores = match &*FACTORES {
        Ok(factores) => factores,
        Err(e) => return malformada(format!("No se pudo leer la capa maquina: {e}")),
    };
    let z = leer(entrada)?;
    let mut filas: Vec<Objeto> = Vec::new();
    let mut avisos: Vec<&str> = Vec::new();

    let presion = chequeos::servicio(&z, &mut filas, &mut avisos)?;
    chequeos::sismo(&z, factores, &mut filas, &mut avisos)?;
    let pu = requerido(z.cargas, "Pu")?;
    let qu = dividir(pu, z.area)?;
    chequeos::cortante_una_direccion(&z, qu, &mut filas, &mut avisos)?;
    filas.push(chequeos::punzonamiento(&z, pu, qu)?);
    filas.push(flexion::chequear(&z, qu, "X", (z.b - z.cx) / 2.0, z.l)?);
    filas.push(flexion::chequear(&z, qu, "Y", (z.l - z.cy) / 2.0, z.b)?);
    filas.push(espesor_por_desarrollo(&z)?);

    let resumen = resumir(&filas)?;
    Ok(json!({
        "id": entrada.get("id").cloned().unwrap_or_else(|| json!("zapata")),
        "geometria": {
            "B": num(z.b)?,
            "L": num(z.l)?,
            "h": num(z.h)?,
            "d": num_redondeado(z.d, 4)?,
            "A": num_redondeado(z.area, 3)?,
            "peso_propio_kN": num_redondeado(z.peso_propio, 1)?,
        },
        "chequeos": filas,
        "avisos": avisos,
        "fuente_fs": FUENTE,
        "presion": presion,
        "resumen": resumen,
    }))
}

/// 25 db es una regla preliminar: el renglón queda siempre INCOMPLETO hasta
/// verificar ldh y los detalles reales según ACI 318-19 25.4.3.
fn espesor_por_desarrollo(z: &Zapata) -> Res<Objeto> {
    let db_columna = opcional(z.materiales, "db_columna", DB_COLUMNA_M)?;
    Ok(incompleto(
        "Espesor por longitud de desarrollo del arranque",
        num_redondeado(DIAMETROS_DESARROLLO * db_columna, 6)?,
        num_redondeado(z.h, 6)?,
        "m",
        "SOP firma 3.4; ACI 318-19 25.4.3",
        "25 db es una regla preliminar del SOP; falta verificar ldh y detalles reales segun ACI.",
    ))
}

fn resumir(filas: &[Objeto]) -> Res<Value> {
    let hay = |estado: &str| {
        filas
            .iter()
            .any(|f| f.get("estado").is_some_and(|e| e == estado))
    };
    let estado = if hay("NO CUMPLE") {
        "NO CUMPLE"
    } else if hay("INCOMPLETO") {
        "INCOMPLETO"
    } else {
        "CUMPLE"
    };
    let ratio_maximo = filas
        .iter()
        .filter_map(|f| f.get("ratio").and_then(Value::as_f64))
        .reduce(mayor)
        .map(num)
        .transpose()?;
    Ok(json!({
        "estado": estado,
        "cumple_todo": estado == "CUMPLE",
        "ratio_maximo": ratio_maximo,
    }))
}

#[cfg(test)]
mod pruebas {
    use super::super::apoyo_pruebas::{comprobar, con, MALFORMADA, QUITAR};
    use super::verificar;
    use serde_json::{json, Value};

    fn base() -> Value {
        json!({"id": "Z", "zapata": {"B": 2.0, "L": 2.0, "h": 0.40},
            "columna": {"cx": 0.40, "cy": 0.40}, "materiales": {"fc": 21.0, "fy": 420.0},
            "suelo": {"sigma_adm": 200.0}, "cargas": {"P_serv": 600.0, "Pu": 800.0}})
    }

    #[test]
    fn una_entrada_malformada_queda_incompleta_y_nunca_cumple() {
        let casos = [
            (json!({"/zapata": QUITAR}), MALFORMADA),
            (json!({"/cargas/Pu": QUITAR}), MALFORMADA),
            (json!({"/zapata/B": 0}), MALFORMADA),
            (json!({"/zapata/B": null}), MALFORMADA),
            (json!({"/zapata/B": true}), MALFORMADA),
            (json!({"/zapata/h": "alto"}), MALFORMADA),
            (json!({"/zapata/recubrimiento": null}), MALFORMADA),
            (json!({"/materiales/fc": -21}), MALFORMADA),
            (json!({"/materiales/fy": 0}), MALFORMADA),
            (json!({"/columna/cy": 0}), MALFORMADA),
            (json!({"/columna/posicion": ["borde"]}), MALFORMADA),
            (json!({"/suelo/sigma_adm": "inf"}), MALFORMADA),
            (json!({"/zapata/As_provisto_X_mm2": []}), MALFORMADA),
            (json!({"/cargas/Mx_serv": "mucho"}), MALFORMADA),
            (json!({"/cargas": [1]}), MALFORMADA),
            // Nunca hay CUMPLE global: el espesor por desarrollo queda pendiente.
            (json!({}), ("INCOMPLETO", false)),
            (json!({"/suelo/sigma_adm": 0}), ("INCOMPLETO", false)),
        ];
        comprobar(verificar, &base(), &casos);
        let r = verificar(&json!("zapata"));
        assert_eq!(r["id"], "zapata");
        assert_eq!(r["resumen"]["cumple_todo"], false);
    }

    #[test]
    fn acero_insuficiente_no_cumple_y_el_sismo_no_aplicable_va_a_los_avisos() {
        let cambios = json!({"/zapata/As_provisto_X_mm2": 100, "/cargas/sismo_aplica": false,
                             "/zapata/As_provisto_Y_mm2": "2580"});
        let r = verificar(&con(&base(), &cambios));
        let fila = |i: usize| r["chequeos"][i].clone();
        assert_eq!(
            fila(5)["chequeo"],
            "Flexion direccion X (As requerido vs provisto)"
        );
        assert_eq!(fila(5)["estado"], "NO CUMPLE");
        assert_eq!(fila(5)["gobierna"], "As_min");
        assert_eq!(fila(6)["estado"], "CUMPLE");
        assert_eq!(fila(6)["opciones_armado"][0]["barra"], "#4 (1/2\")");
        assert_eq!(r["resumen"]["estado"], "NO CUMPLE");
        let aviso = r["avisos"][0].as_str().expect("hay aviso");
        assert!(aviso.starts_with("Sismo declarado no aplicable"));
    }

    #[test]
    fn el_sismo_sin_control_por_corte_queda_incompleto_pero_conserva_el_ratio() {
        let r = verificar(&con(&base(), &json!({"/cargas/P_serv_sismo": 700.0})));
        let sismo = &r["chequeos"][3];
        assert_eq!(sismo["estado"], "INCOMPLETO");
        assert_eq!(sismo["capacidad"], 240.0);
        assert!(sismo["ratio"].is_number() && sismo["motivo"].is_string());
        let claves: Vec<&String> = sismo.as_object().expect("objeto").keys().collect();
        assert_eq!(
            claves[claves.len() - 3..],
            ["fs_estatico", "fs_sismo_o_viento", "motivo"]
        );
    }
}
