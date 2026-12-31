//! Zapata aislada según CDCRD 2026-07 (T4) y ACI 318-19. Unidades: kN, m, MPa.
//!
//! Cierra lo que SAFE no entrega por la OAPI: excentricidad, presión de
//! contacto, cortante en una dirección, punzonamiento y flexión en la cara de
//! la columna, cada chequeo con su cláusula de origen.

mod contacto;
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
        // Vu = 208.33 × 1.2 × (1.85 − 0.351) = 374.75 kN. Sin acero declarado se usa el
        // requerido: Mu = 427.81 kN·m pide 3662.5 mm² (ρ = 0.0086955) con el bloque de
        // compresión, y φVc = 0.75 × 0.66 × ρ^(1/3) × √20.594 × 1200 × 351 / 1000 = 194.56 kN.
        // Con el brazo fijo 0.95 d salían 3461 mm² y 191 kN.
        assert!((largo["demanda"].as_f64().unwrap() - 374.75).abs() < 0.01);
        assert!((largo["capacidad"].as_f64().unwrap() - 194.56).abs() < 0.01);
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

    const GRAVEDAD: &str = "Presion de contacto, servicio gravitatorio";
    const SISMO: &str = "Presion de contacto, servicio con sismo";

    /// B = L = 2 m con peso propio 2 × 2 × 0.4 × 25 = 40 kN: con P_serv = 160, la carga total
    /// es 200 kN. Admisible 150 kN/m², también con sismo (125 × 3.0/2.5).
    fn excentrica(cambios: Value) -> Value {
        let comunes = json!({"/materiales/gamma_hormigon": 25.0, "/cargas/P_serv": 160.0,
            "/cargas/Pu": 220.0, "/suelo/sigma_adm": 150.0, "/suelo/sigma_adm_control": "corte",
            "/cargas/sismo_aplica": false});
        verificar(&con(&con(&base(), &comunes), &cambios))
    }

    fn con_sismo(cambios: Value) -> Value {
        let mut todos = json!({"/suelo/sigma_adm": 125.0, "/cargas/P_serv_sismo": 160.0});
        let propios = cambios.as_object().expect("cambios es un objeto").clone();
        todos.as_object_mut().expect("es un objeto").extend(propios);
        let r = excentrica(todos);
        assert_eq!(fila(&r, SISMO)["capacidad"], 150.0);
        r
    }

    fn aviso_de_levantamiento(r: &Value, parte: &str) -> bool {
        let avisos = r["avisos"].as_array().expect("avisos");
        let textos = avisos.iter().filter_map(Value::as_str);
        textos
            .filter(|a| a.contains("levantamiento"))
            .any(|a| a.contains(parte))
    }

    #[test]
    fn con_levantamiento_en_una_direccion_la_presion_es_la_de_contacto_parcial() {
        // e = 120/200 = 0.6 m > B/6. Lineal: 50 + 120/1.3333 = 140, que cumplía con 150.
        // Contacto parcial: 2 × 200 / (3 × 2 × (1 − 0.6)) = 166.67 kN/m².
        let r = excentrica(json!({"/cargas/My_serv": 120.0}));
        let gravedad = fila(&r, GRAVEDAD);
        assert_eq!(gravedad["demanda"], 166.666667);
        assert_eq!(gravedad["estado"], "NO CUMPLE");
        assert_eq!(r["presion"]["maxima"], 166.7);
        assert_eq!(r["presion"]["minima"], -40.0);
        assert!(aviso_de_levantamiento(&r, "redistribuir"));
        // El renglón del núcleo central no cambia.
        assert_eq!(fila(&r, "Excentricidad ex")["demanda"], 0.6);

        for momento in [
            json!({"/cargas/My_serv_sismo": 120.0}),
            json!({"/cargas/Mx_serv_sismo": -120.0}),
        ] {
            let r = con_sismo(momento);
            let sismo = fila(&r, SISMO);
            assert_eq!(sismo["demanda"], 166.666667);
            assert_eq!(sismo["estado"], "NO CUMPLE");
            assert!(aviso_de_levantamiento(&r, "con sismo"));
        }
        // En el borde del núcleo las dos fórmulas dan lo mismo: 2P/A = 100.
        let r = con_sismo(json!({"/cargas/My_serv_sismo": 200.0 / 3.0}));
        assert!((fila(&r, SISMO)["demanda"].as_f64().unwrap() - 100.0).abs() < 1e-6);
    }

    #[test]
    fn la_resultante_fuera_de_la_zapata_no_cumple() {
        // e = 200/200 = 1.0 m = B/2.
        let r = con_sismo(json!({"/cargas/My_serv_sismo": 200.0, "/cargas/My_serv": 200.0}));
        for nombre in [GRAVEDAD, SISMO] {
            let presion = fila(&r, nombre);
            assert_eq!(presion["estado"], "NO CUMPLE", "{nombre}");
            assert!(presion["demanda"].is_null() && presion["ratio"].is_null());
            assert!(presion["motivo"].as_str().unwrap().contains("equilibrio"));
        }
        assert!(r["presion"]["maxima"].is_null());
    }

    #[test]
    fn el_levantamiento_en_las_dos_direcciones_no_se_da_por_bueno() {
        // Mx = My = 60: lineal 50 + 45 + 45 = 140 ≤ 150 y mínima 50 − 90 = −40.
        let dos = json!({"/cargas/Mx_serv_sismo": 60.0, "/cargas/My_serv_sismo": 60.0,
                         "/cargas/Mx_serv": 60.0, "/cargas/My_serv": 60.0});
        let r = con_sismo(dos.clone());
        let sismo = fila(&r, SISMO);
        assert_eq!(sismo["estado"], "INCOMPLETO");
        assert!((sismo["demanda"].as_f64().unwrap() - 140.0).abs() < 1e-6);
        assert!(sismo["motivo"]
            .as_str()
            .unwrap()
            .contains("dos direcciones"));
        // Con gravedad la admisible es 125: la lineal ya la supera, y la real es mayor.
        let gravedad = fila(&r, GRAVEDAD);
        assert_eq!(gravedad["estado"], "NO CUMPLE");
        assert_eq!(gravedad["ratio"], 1.12);
        // Sin levantamiento nada cambia: 50 + 15 + 15 = 80.
        let r = excentrica(json!({"/cargas/Mx_serv": 20.0, "/cargas/My_serv": 20.0}));
        assert!((fila(&r, GRAVEDAD)["demanda"].as_f64().unwrap() - 80.0).abs() < 1e-6);
        assert!(!aviso_de_levantamiento(&r, ""));
    }

    /// B = L = 3 m, h = 0.50 y d = 0.50 − 0.075 − 0.010 = 0.415 m en X; f'c = 25 y fy = 420.
    fn pesada(cambios: Value) -> Value {
        let zapata = json!({"id": "F", "zapata": {"B": 3.0, "L": 3.0, "h": 0.50, "db": 0.020,
                "capa_inferior": "X", "As_provisto_X_mm2": 14000, "As_provisto_Y_mm2": 14000},
            "columna": {"cx": 0.40, "cy": 0.40}, "materiales": {"fc": 25.0, "fy": 420.0},
            "suelo": {"sigma_adm": 800.0},
            "cargas": {"P_serv": 4500.0, "Pu": 6250.0, "sismo_aplica": false}});
        verificar(&con(&zapata, &cambios))
    }

    #[test]
    fn el_acero_sale_del_bloque_de_compresion_y_no_de_un_brazo_fijo() {
        // Mu = (6250/9) × 3 × 1.3² / 2 = 1760.42 kN·m; Rn = Mu / (0.9 × 3000 × 415²) = 3.78578 MPa.
        // ρ = (21.25/420) × (1 − √(1 − 2 × 3.78578/21.25)) = 0.0100025 y As = 12453.1 mm².
        // Con el brazo fijo 0.95 d salían 11812.8 mm², 5 % menos.
        let r = pesada(json!({}));
        let x = fila(&r, "Flexion direccion X");
        assert_eq!(x["Mu_kNm"], 1760.4);
        assert_eq!(x["As_calculado_mm2"], 12453.0);
        assert_eq!(x["As_requerido_mm2"], 12453.0);
        assert_eq!(
            (&x["gobierna"], &x["estado"]),
            (&json!("flexion"), &json!("CUMPLE"))
        );
        // 12000 mm² pasaban con 0.95 d y no alcanzan; las barras se ofrecen para el nuevo.
        let r = pesada(json!({"/zapata/As_provisto_X_mm2": 12000}));
        let x = fila(&r, "Flexion direccion X");
        assert_eq!(x["estado"], "NO CUMPLE");
        for opcion in x["opciones_armado"].as_array().unwrap() {
            assert!(
                opcion["As_provisto_mm2"].as_f64().unwrap() >= 12453.0,
                "{opcion}"
            );
        }
        // Con poco momento gobierna el mínimo: 0.0018 × 3000 × 500 = 2700 > 1637 mm².
        let r = pesada(json!({"/cargas/Pu": 900.0}));
        let x = fila(&r, "Flexion direccion X");
        assert_eq!(
            (&x["As_calculado_mm2"], &x["gobierna"]),
            (&json!(1637.0), &json!("As_min"))
        );
    }

    #[test]
    fn la_seccion_que_no_alcanza_o_no_esta_controlada_por_traccion_no_cumple() {
        // Rn = 12.11 MPa > 0.85 f'c / 2 = 10.625: ningún acero equilibra Mu.
        let r = pesada(json!({"/cargas/Pu": 20000.0, "/zapata/As_provisto_X_mm2": QUITAR}));
        let x = fila(&r, "Flexion direccion X");
        assert_eq!(x["estado"], "NO CUMPLE");
        assert!(x["demanda"].is_null() && x["As_calculado_mm2"].is_null());
        assert!(x["motivo"].as_str().unwrap().contains("no alcanza"));
        assert_eq!(x["opciones_armado"], json!([]));
        assert_eq!(
            fila(&r, "Cortante en una direccion X")["estado"],
            "INCOMPLETO"
        );
        // Pu = 11200 pide 25118 mm². Con 30000, c/d = 0.560 > 0.003/(0.006 + 0.0021) = 0.370.
        let mucho = json!({"/cargas/Pu": 11200.0, "/zapata/As_provisto_X_mm2": 30000});
        let x = fila(&pesada(mucho), "Flexion direccion X").clone();
        assert_eq!(x["estado"], "INCOMPLETO");
        assert!(x["motivo"].as_str().unwrap().contains("21.2.2"));
        // Sin acero declarado, los dos motivos.
        let sin_acero = json!({"/cargas/Pu": 11200.0, "/zapata/As_provisto_X_mm2": QUITAR});
        let x = fila(&pesada(sin_acero), "Flexion direccion X").clone();
        let motivo = x["motivo"].as_str().unwrap();
        assert!(
            motivo.contains("No se declaro") && motivo.contains("21.2.2"),
            "{motivo}"
        );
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
