//! Ajuste de fuerzas por cortante modal, CDCRD T2 2.10.8.2.1.6.
//!
//! NO CUMPLE significa que el resultado modal sin ajustar requiere multiplicar
//! todas sus fuerzas por `factor_requerido`. El período límite es el de
//! 2.10.8.1.4 (Cu·Ta); el productor del JSON responde por Vb y por Vu.

use super::numeros::{
    copia, dividir, es_cercano, mayor, num, num_redondeado, positivo, Malformada, Res,
    PREFIJO_MALFORMADA,
};
use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const FUENTE: &str = "datos/machine/escalado_cortante_dinamico.json";
const CAPA_MAQUINA: &str =
    include_str!("../../../../datos/machine/escalado_cortante_dinamico.json");
const CLAUSULA: &str = "CDCRD T2 2.10.8.2.1.6";
const DIRECCIONES: [&str; 2] = ["X", "Y"];
const CLAVES: [&str; 5] = [
    "periodo_modelo_s",
    "periodo_limite_2_10_8_1_4_s",
    "periodo_usado_vb_s",
    "vb_kn",
    "vu_kn",
];
/// Tolerancias con las que se acepta que Vb usó el período requerido.
const TOLERANCIA_RELATIVA_PERIODO: f64 = 1e-6;
const TOLERANCIA_ABSOLUTA_PERIODO: f64 = 1e-9;

#[derive(Deserialize)]
struct Regla {
    fraccion_minima_vb: f64,
    direcciones_horizontales: Vec<String>,
}

static REGLA: LazyLock<Result<f64, String>> = LazyLock::new(|| {
    let regla: Regla = serde_json::from_str(CAPA_MAQUINA).map_err(|e| e.to_string())?;
    // 2.10.8.2.1.6 exige Vu >= Vb: la fracción mínima de la capa máquina debe ser 1.
    if regla.fraccion_minima_vb != 1.0 || regla.direcciones_horizontales != DIRECCIONES {
        return Err("limite o direcciones invalidos en capa maquina".to_owned());
    }
    Ok(regla.fraccion_minima_vb)
});

#[derive(Default)]
struct Fila {
    demanda: Value,
    capacidad: Value,
    ratio: Value,
    estado: Option<&'static str>,
    motivo: Option<String>,
    factor_requerido: Value,
    periodo_requerido_s: Value,
}

impl Fila {
    fn con_motivo(motivo: impl Into<String>) -> Self {
        Fila {
            motivo: Some(motivo.into()),
            ..Fila::default()
        }
    }

    fn a_json(&self, direccion: Option<&str>) -> Value {
        let mut fila = json!({
            "direccion": direccion,
            "demanda": self.demanda,
            "capacidad": self.capacidad,
            "ratio": self.ratio,
            "estado": self.estado.unwrap_or("INCOMPLETO"),
            "clausula": CLAUSULA,
            "unidad": "kN",
            "factor_requerido": self.factor_requerido,
            "periodo_requerido_s": self.periodo_requerido_s,
        });
        if let Some(motivo) = &self.motivo {
            fila["motivo"] = json!(motivo);
        }
        fila
    }
}

pub fn verificar(entrada: &Value) -> Value {
    let chequeos = evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        vec![Fila::con_motivo(format!("{PREFIJO_MALFORMADA}{motivo}")).a_json(None)]
    });
    let hay = |estado: &str| chequeos.iter().any(|c| c["estado"] == estado);
    let veredicto = if hay("INCOMPLETO") {
        "INCOMPLETO"
    } else if hay("NO CUMPLE") {
        "NO CUMPLE"
    } else {
        "CUMPLE"
    };
    json!({
        "id": copia(entrada.get("id")),
        "chequeos": chequeos,
        "fuente_limites": FUENTE,
        "veredicto": veredicto,
    })
}

fn evaluar(entrada: &Value) -> Res<Vec<Value>> {
    let minimo = match &*REGLA {
        Ok(minimo) => *minimo,
        Err(e) => {
            let motivo = format!("No se pudo leer la capa maquina: {e}");
            return Ok(vec![Fila::con_motivo(motivo).a_json(None)]);
        }
    };
    let Some(filas) = entrada.get("direcciones").and_then(Value::as_array) else {
        return Ok(vec![
            Fila::con_motivo("Falta la lista de direcciones X/Y.").a_json(None)
        ]);
    };
    DIRECCIONES
        .iter()
        .map(|direccion| Ok(evaluar_direccion(filas, direccion, minimo)?.a_json(Some(direccion))))
        .collect()
}

/// La fila de la dirección, si hay exactamente una.
fn fila_unica<'a>(filas: &'a [Value], direccion: &str) -> Option<&'a Map<String, Value>> {
    let mut candidatas = filas
        .iter()
        .filter_map(Value::as_object)
        .filter(|f| f.get("direccion").and_then(Value::as_str) == Some(direccion));
    candidatas.next().filter(|_| candidatas.next().is_none())
}

fn evaluar_direccion(filas: &[Value], direccion: &str, minimo: f64) -> Res<Fila> {
    let Some(fila) = fila_unica(filas, direccion) else {
        let motivo = format!("Se requiere exactamente una fila para la direccion {direccion}.");
        return Ok(Fila::con_motivo(motivo));
    };
    let Some([modelo, limite, usado, vb, vu]) = leer_positivos(fila) else {
        let invalidas: Vec<&str> = CLAVES
            .iter()
            .copied()
            .filter(|k| positivo(fila.get(*k)).is_none())
            .collect();
        let motivo = format!(
            "Faltan valores positivos y finitos: {}",
            invalidas.join(", ")
        );
        return Ok(Fila::con_motivo(motivo));
    };
    // 2.10.8.1.4: Vb se calcula con el menor entre el período del modelo y el límite.
    // Se devuelve el dato tal como llegó (entero o decimal), como hace `min` en Python.
    let (requerido, clave_requerido) = if limite < modelo {
        (limite, "periodo_limite_2_10_8_1_4_s")
    } else {
        (modelo, "periodo_modelo_s")
    };
    let periodo_requerido_s = copia(fila.get(clave_requerido));
    if !es_cercano(
        usado,
        requerido,
        TOLERANCIA_RELATIVA_PERIODO,
        TOLERANCIA_ABSOLUTA_PERIODO,
    ) {
        return Ok(Fila {
            demanda: copia(fila.get("vb_kn")),
            capacidad: copia(fila.get("vu_kn")),
            periodo_requerido_s,
            ..Fila::con_motivo(
                "Vb no usa min(periodo_modelo_s, periodo_limite_2_10_8_1_4_s); \
                 recalcular Vb (T2 2.10.8.1.4).",
            )
        });
    }
    let ratio = dividir(minimo * vb, vu)?;
    Ok(Fila {
        demanda: num_redondeado(minimo * vb, 6)?,
        capacidad: copia(fila.get("vu_kn")),
        ratio: num(ratio)?,
        estado: Some(if vu >= minimo * vb {
            "CUMPLE"
        } else {
            "NO CUMPLE"
        }),
        motivo: None,
        factor_requerido: num(mayor(1.0, ratio))?,
        periodo_requerido_s,
    })
}

fn leer_positivos(fila: &Map<String, Value>) -> Option<[f64; 5]> {
    let mut valores = [0.0; 5];
    for (destino, clave) in valores.iter_mut().zip(CLAVES) {
        *destino = positivo(fila.get(clave))?;
    }
    Some(valores)
}

#[cfg(test)]
mod pruebas {
    use super::super::apoyo_pruebas::{comprobar, con, INCOMPLETO, MALFORMADA};
    use super::verificar;
    use serde_json::{json, Value};

    fn base() -> Value {
        json!({"direcciones": [
            {"direccion": "X", "periodo_modelo_s": 1.2, "periodo_limite_2_10_8_1_4_s": 1,
             "periodo_usado_vb_s": 1.0, "vb_kn": 500, "vu_kn": 400},
            {"direccion": "Y", "periodo_modelo_s": 0.8, "periodo_limite_2_10_8_1_4_s": 1.0,
             "periodo_usado_vb_s": 0.8, "vb_kn": 300, "vu_kn": 300}]})
    }

    #[test]
    fn direcciones_repetidas_ausentes_o_de_otro_tipo_dan_incompleto() {
        let casos = [
            (json!({"/direcciones/0/vu_kn": 500}), ("CUMPLE", false)),
            (json!({"/direcciones/1/direccion": "X"}), INCOMPLETO),
            (json!({"/direcciones/1/direccion": "y"}), INCOMPLETO),
            (json!({"/direcciones/0/vb_kn": "500"}), INCOMPLETO),
            (json!({"/direcciones/0/periodo_modelo_s": null}), INCOMPLETO),
            (json!({"/direcciones": {"X": 1}}), INCOMPLETO),
            // Vb/Vu desbordaría: Python escribiría Infinity.
            (
                json!({"/direcciones/0/vb_kn": 1e308, "/direcciones/0/vu_kn": 1e-9}),
                MALFORMADA,
            ),
        ];
        comprobar(verificar, &base(), &casos);
        assert_eq!(verificar(&json!(null))["veredicto"], "INCOMPLETO");
    }

    #[test]
    fn los_datos_de_entrada_vuelven_como_llegaron() {
        let r = verificar(&base());
        let texto = serde_json::to_string(&r["chequeos"][0]).expect("serializa");
        // 400 y 1 llegaron como enteros y así salen; la demanda es un cálculo.
        assert!(
            texto.contains(r#""demanda":500.0,"capacidad":400,"ratio":1.25"#),
            "{texto}"
        );
        assert!(texto.contains(r#""periodo_requerido_s":1}"#), "{texto}");
        let mal_periodo = con(&base(), &json!({"/direcciones/0/periodo_usado_vb_s": 1.2}));
        let fila = verificar(&mal_periodo)["chequeos"][0].clone();
        assert_eq!(fila["periodo_requerido_s"], 1);
        assert_eq!(fila["demanda"], 500);
        assert!(fila["factor_requerido"].is_null());
    }
}
