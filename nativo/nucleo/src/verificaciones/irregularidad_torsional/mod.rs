//! Coeficiente de irregularidad torsional (CIT) y su clasificación, CDCRD T2.
//!
//! CIT = Dmax/Dprom por piso y dirección (2.10.8.1.13 Ec. 30); gobierna el
//! mayor de cada dirección. H-1 existe con CIT > 1.20 (Tabla 12); entre 1.20 y
//! 1.40 es moderada y por encima de 1.40 extrema (Tabla 13); 1.40 exacto no
//! tiene clase en el texto. El CIT no puede exceder 1.60 (2.10.4.1.2.1) y la
//! extrema está prohibida en CDS D, E y F salvo vivienda unifamiliar de hasta
//! dos niveles (2.10.4.1.2.2).
//!
//! El CIT solo vale con la excentricidad accidental del 5 % en ambos signos
//! (2.10.8.1.10): sin `ecc_accidental = true` el resultado es INCOMPLETO.

mod hallazgos;
mod lectura;
mod umbrales;

use super::cadenas::{a_texto, a_texto_mayusculas};
use super::numeros::{
    copia, dividir, es_cercano, malformada, num, num_redondeado, Malformada, Res,
    PREFIJO_MALFORMADA,
};
use hallazgos::Situacion;
use lectura::FilaPiso;
use serde_json::{json, Map, Value};
use std::cmp::Ordering;
use umbrales::{Umbrales, FUENTE, UMBRALES};

const CODIGO: &str = "CDCRD 2026-07 Tomo 1 Titulo 2";
/// Margen con que un CIT se considera exactamente igual al límite de la Tabla 13.
const TOLERANCIA_LIMITE_EXTREMA: f64 = 1e-12;

/// Mayor CIT de una dirección de análisis y su clasificación.
pub(super) struct Maximo {
    pub direccion: String,
    pub cit: f64,
    pub piso: Value,
    pub caso: Value,
    pub clasificacion: &'static str,
    pub clausula: &'static str,
    pub h1: bool,
    pub extrema: bool,
    pub excede_tope: bool,
}

pub fn verificar(entrada: &Value) -> Value {
    evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        let motivo = format!("{PREFIJO_MALFORMADA}{motivo}");
        json!({
            "id": copia(entrada.get("id")),
            "cds": null,
            "ecc_accidental_incluida": false,
            "diafragma_flexible": false,
            "veredicto": "INCOMPLETO",
            "nota": motivo,
            "CIT_por_direccion": {},
            "Ax_por_direccion": {},
            "chequeos": [{
                "chequeo": "Entrada",
                "demanda": null,
                "capacidad": null,
                "ratio": null,
                "estado": "INCOMPLETO",
                "clausula": "CDCRD T2 2.10.8.1.13",
                "motivo": motivo,
            }],
            "fuente_umbrales": FUENTE,
            "hallazgos": [],
            "pisos": [],
            "descartados": [],
            "codigo": CODIGO,
        })
    })
}

/// Declaración de sí o no. Ausente o nula vale como no; cualquier otro tipo
/// es una entrada malformada (Python lo tomaría por su veracidad y un texto
/// como "no" contaría como sí).
fn bandera(entrada: &Map<String, Value>, clave: &str) -> Res<bool> {
    match entrada.get(clave) {
        None | Some(Value::Null) => Ok(false),
        Some(Value::Bool(valor)) => Ok(*valor),
        Some(_) => malformada(format!("{clave} debe ser true o false")),
    }
}

fn evaluar(entrada: &Value) -> Res<Value> {
    let limites = match &*UMBRALES {
        Ok(limites) => limites,
        Err(e) => return malformada(format!("No se pudo leer la capa maquina: {e}")),
    };
    let Some(e) = entrada.as_object() else {
        return malformada("la entrada debe ser un objeto JSON");
    };
    let cds = e.get("cds").map_or(Ok(String::new()), a_texto_mayusculas)?;
    let ecc_accidental = e.get("ecc_accidental") == Some(&Value::Bool(true));
    let diafragma_flexible = bandera(e, "diafragma_flexible")?;
    let unifamiliar = bandera(e, "vivienda_unifamiliar_2_niveles")?;

    let derivas = lectura::leer_derivas(e)?;
    let maximos = maximos_por_direccion(&derivas.pisos, limites);
    let ax = lectura::leer_ax(e, limites)?;
    let hallazgos = hallazgos::listar(&maximos, &cds, unifamiliar);
    let (veredicto, nota) = hallazgos::veredicto(&Situacion {
        cds: &cds,
        ecc_accidental,
        diafragma_flexible,
        maximos: &maximos,
        hallazgos: &hallazgos,
        hay_cit_indefinido: derivas.pisos.iter().any(|f| f.cit.is_none()),
        hay_descartados: !derivas.descartados.is_empty(),
        h1_por_resistencia_descartada: e.get("h1_por_resistencia") == Some(&Value::Bool(false)),
    });
    Ok(json!({
        "id": copia(e.get("id")),
        "cds": cds,
        "ecc_accidental_incluida": ecc_accidental,
        "diafragma_flexible": diafragma_flexible,
        "veredicto": veredicto,
        "nota": nota,
        "CIT_por_direccion": cit_por_direccion(&maximos)?,
        "Ax_por_direccion": ax,
        "chequeos": chequeos(&maximos, &derivas.pisos, limites)?,
        "fuente_umbrales": FUENTE,
        "hallazgos": hallazgos,
        "pisos": pisos_ordenados(&derivas.pisos)?,
        "descartados": derivas.descartados,
        "codigo": CODIGO,
    }))
}

fn clasificar(cit: f64, limites: &Umbrales) -> (&'static str, &'static str) {
    if cit <= limites.h1 {
        return ("SIN IRREGULARIDAD TORSIONAL", "CDCRD T2 Tabla 12, H-1");
    }
    // La Tabla 13 usa desigualdades estrictas en ambos intervalos: 1.40 no tiene clase.
    let clase = if es_cercano(cit, limites.extrema, 0.0, TOLERANCIA_LIMITE_EXTREMA) {
        "INDETERMINADA: CIT exactamente 1.40"
    } else if cit < limites.extrema {
        "IRREGULARIDAD TORSIONAL MODERADA"
    } else {
        "IRREGULARIDAD TORSIONAL EXTREMA"
    };
    (clase, "CDCRD T2 Tabla 13")
}

/// El CIT de la estructura en una dirección es el mayor de sus pisos. Las
/// direcciones quedan en el orden en que aparecen en la entrada.
fn maximos_por_direccion(pisos: &[FilaPiso], limites: &Umbrales) -> Vec<Maximo> {
    let mut mayores: Vec<(&FilaPiso, f64)> = Vec::new();
    for fila in pisos {
        let Some(cit) = fila.cit else { continue };
        match mayores
            .iter_mut()
            .find(|(previa, _)| previa.direccion == fila.direccion)
        {
            Some(previa) if cit > previa.1 => *previa = (fila, cit),
            Some(_) => {}
            None => mayores.push((fila, cit)),
        }
    }
    mayores
        .into_iter()
        .map(|(fila, cit)| {
            let (clasificacion, clausula) = clasificar(cit, limites);
            Maximo {
                direccion: fila.direccion.clone(),
                cit,
                piso: fila.piso.clone(),
                caso: fila.caso.clone(),
                clasificacion,
                clausula,
                h1: cit > limites.h1,
                extrema: cit > limites.extrema,
                excede_tope: cit > limites.tope,
            }
        })
        .collect()
}

fn cit_por_direccion(maximos: &[Maximo]) -> Res<Map<String, Value>> {
    let mut salida = Map::new();
    for m in maximos {
        salida.insert(
            m.direccion.clone(),
            json!({
                "CIT": num(m.cit)?,
                "piso": m.piso,
                "caso": m.caso,
                "clasificacion": m.clasificacion,
                "clausula": m.clausula,
                "H1": m.h1,
                "extrema": m.extrema,
                "excede_tope_1.60": m.excede_tope,
            }),
        );
    }
    Ok(salida)
}

/// Tope de 2.10.4.1.2.1 por dirección, y un renglón INCOMPLETO por cada piso
/// cuyo CIT no se pudo calcular.
fn chequeos(maximos: &[Maximo], pisos: &[FilaPiso], limites: &Umbrales) -> Res<Vec<Value>> {
    let mut ordenados: Vec<&Maximo> = maximos.iter().collect();
    ordenados.sort_by(|a, b| a.direccion.cmp(&b.direccion));
    let mut filas = Vec::new();
    for m in ordenados {
        filas.push(json!({
            "chequeo": format!("Tope CIT {}", m.direccion),
            "demanda": num_redondeado(m.cit, 6)?,
            "capacidad": num(limites.tope)?,
            "ratio": num_redondeado(dividir(m.cit, limites.tope)?, 6)?,
            "estado": if m.excede_tope { "NO CUMPLE" } else { "CUMPLE" },
            "clausula": "CDCRD T2 2.10.4.1.2.1",
        }));
    }
    for fila in pisos.iter().filter(|f| f.cit.is_none()) {
        filas.push(json!({
            "chequeo": format!("CIT {}", a_texto(&fila.piso)?),
            "demanda": fila.d_max,
            "capacidad": fila.d_prom,
            "ratio": null,
            "estado": "INCOMPLETO",
            "clausula": "CDCRD T2 2.10.8.1.13",
            "motivo": fila.motivo,
        }));
    }
    Ok(filas)
}

/// Pisos por dirección y, dentro de cada una, de mayor a menor CIT.
fn pisos_ordenados(pisos: &[FilaPiso]) -> Res<Vec<Value>> {
    let mut ordenados: Vec<&FilaPiso> = pisos.iter().collect();
    ordenados.sort_by(|a, b| {
        let (cit_a, cit_b) = (a.cit.unwrap_or(0.0), b.cit.unwrap_or(0.0));
        a.direccion
            .cmp(&b.direccion)
            .then(cit_b.partial_cmp(&cit_a).unwrap_or(Ordering::Equal))
    });
    ordenados.into_iter().map(FilaPiso::a_json).collect()
}

#[cfg(test)]
mod pruebas {
    use super::super::apoyo_pruebas::{comprobar, con, INCOMPLETO, MALFORMADA};
    use super::verificar;
    use serde_json::{json, Value};

    fn fila(piso: &str, direccion: &str, d_max: f64) -> Value {
        let caso = format!("E{}", direccion.to_lowercase());
        json!({"piso": piso, "caso": caso, "direccion": direccion, "d_max": d_max, "d_prom": 1.0})
    }

    fn regular() -> Value {
        json!({"id": "T", "cds": "D", "ecc_accidental": true, "h1_por_resistencia": false,
               "derivas": [fila("N1", "X", 1.1), fila("N1", "Y", 1.1)]})
    }

    #[test]
    fn con_h1_y_sin_requisitos_no_dice_que_el_cit_es_menor() {
        let r = verificar(&con(
            &regular(),
            &json!({"/cds": "B", "/derivas/0/d_max": 1.3}),
        ));
        assert_eq!(r["veredicto"], "CUMPLE");
        assert!(r["nota"].as_str().unwrap().starts_with("H-1 esta presente"));
    }

    #[test]
    fn un_dato_que_falta_o_de_otro_tipo_no_da_cumple() {
        let sin_d_prom = json!([{"caso": "Ex", "direccion": "X", "d_max": 1.0}]);
        let casos = [
            (json!({}), ("CUMPLE", false)),
            (json!({"/h1_por_resistencia": null}), INCOMPLETO),
            (json!({"/cds": "Z"}), INCOMPLETO),
            (json!({"/cds": null}), INCOMPLETO),
            (json!({"/ecc_accidental": "true"}), INCOMPLETO),
            (json!({"/derivas/0/d_max": true}), INCOMPLETO),
            (json!({"/derivas/0/d_prom": 0}), INCOMPLETO),
            (json!({"/derivas/0/caso": ["Ex"]}), MALFORMADA),
            (json!({"/diafragma_flexible": "no"}), MALFORMADA),
            (json!({"/vivienda_unifamiliar_2_niveles": 1}), MALFORMADA),
            (json!({"/derivas": null}), MALFORMADA),
            (json!({"/derivas/0": "fila"}), MALFORMADA),
            (json!({"/cds": ["D"]}), MALFORMADA),
            (json!({"/desplazamientos": sin_d_prom}), MALFORMADA),
            (
                json!({"/desplazamientos": [fila("N1", "X", 1e200)]}),
                MALFORMADA,
            ),
        ];
        comprobar(verificar, &regular(), &casos);
    }

    #[test]
    fn la_extrema_se_prohibe_en_cds_d_salvo_vivienda_unifamiliar() {
        let extrema = con(&regular(), &json!({"/derivas/0/d_max": 1.5}));
        let casos = [
            (json!({}), ("NO CUMPLE", false)),
            (
                json!({"/vivienda_unifamiliar_2_niveles": true}),
                ("CUMPLE CON REQUISITOS ADICIONALES", false),
            ),
            (
                json!({"/cds": "B"}),
                ("CUMPLE CON REQUISITOS ADICIONALES", false),
            ),
            (
                json!({"/derivas/0/d_max": 1.7, "/cds": "A"}),
                ("NO CUMPLE", false),
            ),
        ];
        comprobar(verificar, &extrema, &casos);
        let r = verificar(&con(&extrema, &json!({"/derivas/1/d_max": 1.41})));
        let ultimo = r["hallazgos"]
            .as_array()
            .and_then(|h| h.last())
            .expect("hay hallazgos");
        assert_eq!(ultimo["clausula"], "CDCRD T2 2.10.4.1.2.3");
        let prohibido = r["hallazgos"][2]["texto"].as_str().expect("texto");
        assert!(prohibido.starts_with("Irregularidad torsional extrema en X, Y con CDS D."));
    }

    #[test]
    fn una_deriva_maxima_menor_que_la_promedio_no_da_cumple() {
        // Con los valores intercambiados salía CIT = 0.9/1.0 = 0.9 y CUMPLE.
        let r = verificar(&con(&regular(), &json!({"/derivas/0/d_max": 0.9})));
        assert_eq!(r["veredicto"], "INCOMPLETO");
        assert!(r["CIT_por_direccion"].get("X").is_none());
        let piso = &r["pisos"][0];
        assert!(piso["CIT"].is_null());
        let motivo = piso["motivo"].as_str().expect("motivo");
        assert!(motivo.contains("intercambiados"), "{motivo}");
        let chequeo = r["chequeos"]
            .as_array()
            .and_then(|c| c.iter().find(|c| c["chequeo"] == "CIT N1"))
            .expect("el renglón del piso");
        assert_eq!(chequeo["estado"], "INCOMPLETO");
        assert_eq!(chequeo["motivo"], motivo);
        // Iguales sí valen: CIT = 1.
        let r = verificar(&con(&regular(), &json!({"/derivas/0/d_max": 1.0})));
        assert_eq!(r["veredicto"], "CUMPLE");
        assert_eq!(r["CIT_por_direccion"]["X"]["CIT"], 1.0);
    }

    #[test]
    fn el_piso_sin_cit_sale_con_el_texto_que_daria_python() {
        let cambios = json!({"/derivas/0/d_prom": 0, "/derivas/0/piso": 2.0,
                             "/derivas/1/d_prom": null, "/derivas/1/piso": null});
        let r = verificar(&con(&regular(), &cambios));
        assert_eq!(r["chequeos"][0]["chequeo"], "CIT 2.0");
        assert_eq!(r["chequeos"][1]["chequeo"], "CIT None");
        assert_eq!(r["chequeos"][1]["capacidad"], Value::Null);
        assert_eq!(r["veredicto"], "INCOMPLETO");
    }
}
