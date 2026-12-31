//! Zapata aislada según CDCRD 2026-07 (T4) y ACI 318-19. Unidades: kN, m, MPa.
//!
//! Cierra lo que SAFE no entrega por la OAPI: excentricidad, presión de
//! contacto, cortante en una dirección, punzonamiento y flexión en la cara de
//! la columna, cada chequeo con su cláusula de origen.

mod entrada;
mod filas;
mod flexion;
mod resistencia;
mod servicio;
mod ubicacion;

use super::numeros::{malformada, mayor, num, num_redondeado, Malformada, Res, PREFIJO_MALFORMADA};
use entrada::{Eje, Zapata};
use filas::sin_valores;
use ubicacion::Ubicacion;

use serde::Deserialize;
use serde_json::{json, Map, Value};
use std::sync::LazyLock;

const FUENTE: &str = "datos/machine/seguridad_cimentaciones.json";
const CAPA_MAQUINA: &str =
    include_str!("../../../../../datos/machine/seguridad_cimentaciones.json");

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

pub fn verificar(entrada: &Value) -> Value {
    evaluar(entrada).unwrap_or_else(|Malformada(motivo)| {
        let motivo = format!("{PREFIJO_MALFORMADA}{motivo}");
        let clausula = "CDCRD T4 4.4.1.5; ACI 318-19";
        let fila = sin_valores("Entrada", "", clausula, &motivo);
        json!({
            "id": entrada.get("id").cloned().unwrap_or_else(|| json!("zapata")),
            "chequeos": [fila],
            "avisos": [],
            "fuente_fs": FUENTE,
            "resumen": {"estado": "INCOMPLETO", "cumple_todo": false, "ratio_maximo": null},
        })
    })
}

fn evaluar(entrada: &Value) -> Res<Value> {
    let factores = match &*FACTORES {
        Ok(factores) => factores,
        Err(e) => return malformada(format!("No se pudo leer la capa maquina: {e}")),
    };
    let z = entrada::leer(entrada)?;
    let u = Ubicacion::de(&z);
    let mut filas: Vec<Objeto> = Vec::new();
    let mut avisos: Vec<String> = Vec::new();

    let presion = servicio::gravedad(&z, &u, &mut filas, &mut avisos)?;
    servicio::sismo(&z, &u, factores, &mut filas, &mut avisos)?;
    avisos.extend(avisos_del_modelo(&z, &u));
    filas.append(&mut resistencia::chequear(&z, &u)?);
    filas.push(resistencia::espesor_por_desarrollo(&z)?);

    let resumen = resumir(&filas)?;
    Ok(json!({
        "id": entrada.get("id").cloned().unwrap_or_else(|| json!("zapata")),
        "geometria": {
            "B": num(z.b)?,
            "L": num(z.l)?,
            "h": num(z.h)?,
            "d": num_redondeado(z.d, 4)?,
            "d_X": num_redondeado(z.d_x, 4)?,
            "d_Y": num_redondeado(z.d_y, 4)?,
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

/// Supuestos que quien lee el resultado debe conocer.
fn avisos_del_modelo(z: &Zapata, u: &Ubicacion) -> Vec<String> {
    let mut avisos = Vec::new();
    for (eje, momento) in [(Eje::X, "My_serv"), (Eje::Y, "Mx_serv")] {
        if u.sin_ubicar.is_none() && u.choca(eje) {
            let (lado, c, ..) = z.direccion(eje);
            avisos.push(format!(
                "La columna esta a {:.2} m en {} del centro de la zapata: confirme que {momento} \
                 incluye esa excentricidad.",
                (lado - c) / 2.0,
                eje.nombre()
            ));
        }
    }
    if z.capa_inferior.is_none() {
        avisos.push(
            "No se declaro zapata.capa_inferior: cortante y flexion usan en las dos direcciones \
             el peralte de la capa de arriba, el menor."
                .to_owned(),
        );
    }
    if z.mux != 0.0 || z.muy != 0.0 {
        avisos.push(
            "Mux y Muy no se usan: cortante, punzonamiento y flexion se revisan solo con Pu \
             centrada."
                .to_owned(),
        );
    }
    avisos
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
    use super::super::apoyo_pruebas::{comprobar, con, INCOMPLETO, MALFORMADA, QUITAR};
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
            (json!({"/columna/posicion": ["borde"]}), INCOMPLETO),
            (json!({"/columna/borde_perpendicular_a": "Z"}), MALFORMADA),
            (json!({"/columna/cx": 2.5}), MALFORMADA),
            (json!({"/zapata/capa_inferior": "x"}), MALFORMADA),
            // Datos en otra unidad: mm y kg/cm².
            (json!({"/zapata/h": 450}), MALFORMADA),
            (json!({"/materiales/fc": 210}), MALFORMADA),
            (json!({"/zapata/h": 0.09}), MALFORMADA),
            (json!({"/cargas/Pu": -800}), MALFORMADA),
            (json!({"/zapata/As_provisto_X_mm2": -5}), MALFORMADA),
            (json!({"/suelo/sigma_adm": "inf"}), MALFORMADA),
            (json!({"/zapata/As_provisto_X_mm2": []}), MALFORMADA),
            (json!({"/cargas/Mx_serv": "mucho"}), MALFORMADA),
            (json!({"/cargas": [1]}), MALFORMADA),
            // Nunca hay CUMPLE global: el espesor por desarrollo queda pendiente.
            // El acero mínimo no da para el cortante de la base.
            (json!({}), ("NO CUMPLE", false)),
            (json!({"/suelo/sigma_adm": 0}), MALFORMADA),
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
        let (x, y) = (
            fila(&r, "Flexion direccion X"),
            fila(&r, "Flexion direccion Y"),
        );
        assert_eq!(x["estado"], "NO CUMPLE");
        assert_eq!(x["gobierna"], "As_min");
        assert_eq!(y["estado"], "CUMPLE");
        assert_eq!(y["opciones_armado"][0]["barra"], "#4 (1/2\")");
        assert_eq!(r["resumen"]["estado"], "NO CUMPLE");
        let aviso = r["avisos"][0].as_str().expect("hay aviso");
        assert!(aviso.starts_with("Sismo declarado no aplicable"));
    }

    fn fila<'a>(r: &'a Value, nombre: &str) -> &'a Value {
        let filas = r["chequeos"].as_array().expect("chequeos");
        let es = |c: &&Value| c["chequeo"].as_str().is_some_and(|n| n.starts_with(nombre));
        filas.iter().find(es).expect("existe el chequeo")
    }

    /// Zapata alargada con acero en las dos direcciones; el sentido largo está en Y.
    fn alargada() -> Value {
        con(
            &base(),
            &json!({"/zapata/B": 1.2, "/zapata/L": 4.0, "/zapata/h": 0.45, "/cargas/Pu": 1000.0,
                "/columna/cx": 0.3, "/columna/cy": 0.3, "/materiales/fc": 20.594,
                "/materiales/fy": 411.9}),
        )
    }

    #[test]
    fn el_cortante_revisa_las_dos_direcciones() {
        let r = verificar(&alargada());
        let largo = fila(&r, "Cortante en una direccion Y");
        assert_eq!(largo["estado"], "NO CUMPLE");
        // Cifras de la revisión independiente del motor en Python: 375 contra 191 kN.
        assert!((largo["demanda"].as_f64().unwrap() - 375.0).abs() < 0.5);
        assert!((largo["capacidad"].as_f64().unwrap() - 191.0).abs() < 0.5);
        assert!(largo["supuesto_acero"].is_string());
    }

    #[test]
    fn girar_la_zapata_90_grados_no_cambia_los_resultados() {
        let girada = con(&alargada(), &json!({"/zapata/B": 4.0, "/zapata/L": 1.2}));
        let (a, b) = (verificar(&alargada()), verificar(&girada));
        for (en_a, en_b) in [("X", "Y"), ("Y", "X")] {
            for nombre in ["Cortante en una direccion ", "Flexion direccion "] {
                let (x, y) = (
                    fila(&a, &format!("{nombre}{en_a}")),
                    fila(&b, &format!("{nombre}{en_b}")),
                );
                assert_eq!(x["demanda"], y["demanda"], "{nombre}{en_a}");
                assert_eq!(x["capacidad"], y["capacidad"], "{nombre}{en_a}");
            }
        }
        assert_eq!(
            fila(&a, "Punzonamiento")["capacidad"],
            fila(&b, "Punzonamiento")["capacidad"]
        );
    }

    #[test]
    fn cada_capa_usa_su_peralte() {
        let r = verificar(&con(&base(), &json!({"/zapata/capa_inferior": "Y"})));
        assert_eq!(r["geometria"]["d_Y"], 0.317);
        assert_eq!(r["geometria"]["d_X"], 0.301);
        assert_eq!(r["geometria"]["d"], 0.309);
        let sin_declarar = verificar(&base());
        assert_eq!(sin_declarar["geometria"]["d_Y"], 0.301);
        assert!(sin_declarar["avisos"][0]
            .as_str()
            .unwrap()
            .contains("capa_inferior"));
    }

    #[test]
    fn lo_que_el_modelo_no_alcanza_nunca_cumple() {
        // Con sismo descartado y acero holgado, centrada: todo cumple menos el arranque.
        let holgada = con(
            &base(),
            &json!({"/cargas/sismo_aplica": false, "/zapata/As_provisto_X_mm2": 6000,
                    "/zapata/As_provisto_Y_mm2": 6000}),
        );
        let que_cumplen = |cambios: Value| -> Vec<String> {
            let r = verificar(&con(&holgada, &cambios));
            let filas = r["chequeos"].as_array().unwrap().clone();
            let cumple = |c: &&Value| c["estado"] == "CUMPLE";
            let nombre = |c: &Value| c["chequeo"].as_str().unwrap().to_owned();
            filas.iter().filter(cumple).map(nombre).collect()
        };
        assert_eq!(que_cumplen(json!({})).len(), 8);
        for posicion in [
            json!("esquina"),
            json!("Borde"),
            json!(null),
            json!("borde"),
        ] {
            let quedan = que_cumplen(json!({"/columna/posicion": posicion}));
            assert!(quedan.is_empty(), "{posicion}: {quedan:?}");
        }
        // En borde, el sentido paralelo sí se calcula; el centro se declara con My_serv.
        let borde = json!({"/columna/posicion": "borde", "/cargas/My_serv": 0,
                           "/columna/borde_perpendicular_a": "X"});
        let quedan = que_cumplen(borde);
        assert!(quedan.iter().any(|n| n == "Cortante en una direccion Y"));
        assert!(!quedan
            .iter()
            .any(|n| n == "Punzonamiento" || n == "Cortante en una direccion X"));
        // Con momento último solo quedan los chequeos de servicio.
        let quedan = que_cumplen(json!({"/cargas/Mux": 5.0}));
        assert_eq!(quedan.len(), 3, "{quedan:?}");
        // Servicio con momento y sin su último: tampoco se da por buena la resistencia.
        assert_eq!(que_cumplen(json!({"/cargas/Mx_serv": 5.0})).len(), 3);
    }

    #[test]
    fn la_traccion_sismica_mayor_que_el_peso_queda_incompleta() {
        let r = verificar(&con(&base(), &json!({"/cargas/P_serv_sismo": -100.0})));
        let sismo = fila(&r, "Presion de contacto, servicio con sismo");
        assert_eq!(sismo["estado"], "INCOMPLETO");
        assert!(sismo["motivo"].as_str().unwrap().contains("levantamiento"));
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
