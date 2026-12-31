//! Las seis verificaciones por su interfaz pública: los autotests del motor en
//! Python, portados uno a uno. Los casos límite de cada una están junto a su
//! código, en `src/verificaciones`.

use cdcrd_nucleo::verificaciones::{redondear, titulo, veredicto, verificar, NOMBRES};
use serde_json::{json, Value};

/// Valor que, puesto en `con`, borra la clave en vez de asignarla.
const QUITAR: &str = "(quitar)";

fn correr(nombre: &str, entrada: &Value) -> Value {
    verificar(nombre, entrada).expect("la verificacion existe")
}

fn estado(nombre: &str, entrada: &Value) -> String {
    let resultado = correr(nombre, entrada);
    veredicto(&resultado).expect("hay veredicto").to_owned()
}

/// Copia de `base` con cada ruta (puntero JSON) de `cambios` puesta en su valor.
fn con(base: &Value, cambios: &Value) -> Value {
    let mut copia = base.clone();
    for (ruta, valor) in cambios.as_object().expect("cambios es un objeto") {
        let (padre, clave) = ruta.rsplit_once('/').expect("ruta con /");
        match copia.pointer_mut(padre).expect("existe el padre") {
            Value::Object(objeto) if valor == QUITAR => drop(objeto.remove(clave)),
            Value::Object(objeto) => drop(objeto.insert(clave.to_owned(), valor.clone())),
            Value::Array(lista) => lista[clave.parse::<usize>().expect("indice")] = valor.clone(),
            _ => panic!("la ruta {ruta} no lleva a un contenedor"),
        }
    }
    copia
}

/// Comprueba el veredicto de `base` con cada grupo de cambios.
fn veredictos(nombre: &str, base: &Value, casos: &[(Value, &str)]) {
    for (cambios, esperado) in casos {
        let obtenido = estado(nombre, &con(base, cambios));
        assert_eq!(obtenido, *esperado, "{nombre} con {cambios}");
    }
}

fn chequeo<'a>(resultado: &'a Value, empieza: &str) -> &'a Value {
    let filas = resultado["chequeos"].as_array().expect("chequeos");
    let nombre = |c: &Value| {
        c["chequeo"]
            .as_str()
            .is_some_and(|n| n.starts_with(empieza))
    };
    filas.iter().find(|c| nombre(c)).expect("existe el chequeo")
}

fn numero(valor: &Value) -> f64 {
    valor.as_f64().expect("es un numero")
}

#[test]
fn deriva_aplica_tabla_19_nota_a_rho_y_dos_lineas() {
    let base = json!({"id": "TEST", "tipo_estructura": "Todas las demas estructuras",
        "categoria_riesgo": "I_II", "cds": "C", "componentes_acomodan_desplazamiento": true,
        "sistema_exclusivamente_porticos_momento": false,
        "pisos": [{"piso": "N1", "direccion": "X", "caso": "Ex", "hpx_m": 3.0,
                   "deriva_diseno_m": 0.048, "dos_lineas_resistencia_2_10_11_2": false}]});
    let fila = |cambios: Value| correr("deriva", &con(&base, &cambios))["chequeos"][0].clone();
    // T2 Tabla 19: 0.016 hpx para I/II en las demás estructuras; la igualdad cumple.
    let r = correr("deriva", &base);
    assert_eq!(r["veredicto"], "CUMPLE");
    assert!((numero(&r["chequeos"][0]["ratio"]) - 1.0).abs() < 1e-9);
    assert_eq!(r["fuente_limites"], "datos/machine/derivas_limites.json");

    // T2 Tabla 19 nota (a): sin acomodación gobierna 0.005 hpx.
    let no_acomoda = fila(json!({"/componentes_acomodan_desplazamiento": false}));
    assert_eq!(no_acomoda["capacidad"], 0.015);
    assert_eq!(no_acomoda["estado"], "NO CUMPLE");
    // T2 2.10.11.1: en CDS D y solo pórticos a momento, se divide entre rho.
    let rho = json!({"/cds": "D", "/sistema_exclusivamente_porticos_momento": true, "/rho": 1.3});
    let con_rho = fila(rho);
    assert_eq!(con_rho["capacidad"], redondear(0.048 / 1.3, 6));
    assert_eq!(con_rho["estado"], "NO CUMPLE");
    // T2 2.10.11.2: dos líneas elegibles restringen a 0.010 hpx.
    let dos = json!({"/cds": "D", "/pisos/0/dos_lineas_resistencia_2_10_11_2": true});
    assert_eq!(fila(dos)["capacidad"], 0.03);
    // Un dato desconocido de 2.10.11.2 no equivale a una condición falsa.
    let falta = json!({"/cds": "D", "/pisos/0/dos_lineas_resistencia_2_10_11_2": null});
    veredictos("deriva", &base, &[(falta, "INCOMPLETO")]);
}

#[test]
fn masa_modal_exige_90_por_ciento_en_cada_direccion() {
    // T2 2.10.8.2.1.2: la igualdad con 90 % cumple; gobierna la dirección que llega última.
    let base = json!({"id": "TEST", "modos": [
        {"modo": 1, "sum_ux": 0.70, "sum_uy": 0.30},
        {"modo": 2, "sum_ux": 0.90, "sum_uy": 0.75},
        {"modo": 3, "sum_ux": 0.93, "sum_uy": 0.90}]});
    let r = correr("masa-modal", &base);
    assert_eq!(r["veredicto"], "CUMPLE");
    assert_eq!(r["modos_minimos_requeridos"], 3);
    assert_eq!(r["chequeos"][0]["primer_modo_suficiente"], 2);
    assert_eq!(r["chequeos"][1]["primer_modo_suficiente"], 3);
    let filas = r["chequeos"].as_array().expect("chequeos");
    assert!(filas
        .iter()
        .all(|c| c["clausula"] == "CDCRD T2 2.10.8.2.1.2"));

    // Cada dirección debe llegar al 90 %. Tampoco se infiere nada con una dirección
    // ausente, porcentajes, modos saltados o una serie acumulada decreciente.
    let modo = |n: u32, ux: f64, uy: f64| json!({"modo": n, "sum_ux": ux, "sum_uy": uy});
    let dos_modos = json!([base["modos"][0], base["modos"][1]]);
    let sin_y = json!([{"modo": 1, "sum_ux": 0.95}]);
    let decrece = json!([modo(1, 0.95, 0.95), modo(2, 0.90, 0.98)]);
    let casos = [
        (json!({ "/modos": dos_modos }), "NO CUMPLE"),
        (json!({ "/modos": sin_y }), "INCOMPLETO"),
        (json!({"/modos": [modo(1, 90.0, 90.0)]}), "INCOMPLETO"),
        (json!({"/modos": [modo(2, 0.95, 0.95)]}), "INCOMPLETO"),
        (json!({ "/modos": decrece }), "INCOMPLETO"),
    ];
    veredictos("masa-modal", &base, &casos);
}

#[test]
fn cortante_dinamico_exige_vu_mayor_o_igual_que_vb_con_el_periodo_correcto() {
    // T2 2.10.8.2.1.6: Vu menor que Vb exige Vb/Vu; la igualdad cumple.
    let base = json!({"id": "TEST", "direcciones": [
        {"direccion": "X", "periodo_modelo_s": 1.2, "periodo_limite_2_10_8_1_4_s": 1.0,
         "periodo_usado_vb_s": 1.0, "vb_kn": 500, "vu_kn": 400},
        {"direccion": "Y", "periodo_modelo_s": 0.8, "periodo_limite_2_10_8_1_4_s": 1.0,
         "periodo_usado_vb_s": 0.8, "vb_kn": 300, "vu_kn": 300}]});
    let r = correr("cortante-dinamico", &base);
    assert_eq!(r["veredicto"], "NO CUMPLE");
    let (x, y) = (&r["chequeos"][0], &r["chequeos"][1]);
    assert_eq!(x["factor_requerido"], 1.25);
    assert_eq!(y["factor_requerido"], 1.0);
    assert_eq!(x["estado"], "NO CUMPLE");
    assert_eq!(y["estado"], "CUMPLE");
    assert_eq!(x["clausula"], "CDCRD T2 2.10.8.2.1.6");
    assert_eq!(y["clausula"], "CDCRD T2 2.10.8.2.1.6");

    // T2 2.10.8.1.4: Vb con el período sin limitar no es evaluable. Sin una
    // dirección, con Vu cero o con un dato booleano tampoco hay factor válido.
    let otro_periodo = json!({"/direcciones/0/periodo_usado_vb_s": 1.2});
    let solo_x = json!({"/direcciones": [base["direcciones"][0]]});
    let casos = [
        (otro_periodo, "INCOMPLETO"),
        (solo_x, "INCOMPLETO"),
        (json!({"/direcciones/0/vu_kn": 0}), "INCOMPLETO"),
        (json!({"/direcciones/0/vb_kn": true}), "INCOMPLETO"),
    ];
    veredictos("cortante-dinamico", &base, &casos);
}

#[test]
fn zapata_calcula_geometria_presion_nucleo_y_punzonamiento() {
    let base = json!({"id": "TEST",
        "zapata": {"B": 2.0, "L": 2.0, "h": 0.40, "recubrimiento": 0.075, "db": 0.016},
        "columna": {"cx": 0.40, "cy": 0.40, "posicion": "interior"},
        "materiales": {"fc": 21.0, "fy": 420.0}, "suelo": {"sigma_adm": 200.0},
        "cargas": {"P_serv": 600.0, "Mx_serv": 0.0, "My_serv": 0.0, "Pu": 800.0}});
    let variante = |cambios: Value| correr("zapata", &con(&base, &cambios));
    let r = correr("zapata", &base);
    let d = numero(&r["geometria"]["d"]);
    assert!((d - 0.309).abs() < 1e-3); // promedio de las dos capas
    let punzonamiento = chequeo(&r, "Punzonamiento");
    let detalle = &punzonamiento["detalle"];
    assert!((numero(&detalle["b0_m"]) - 4.0 * (0.40 + d)).abs() < 1e-3);
    let vu = 800.0 - (800.0 / 4.0) * (0.40 + d).powi(2);
    assert!((numero(&punzonamiento["demanda"]) - vu).abs() < 0.05);
    let peso = 4.0 * 0.40 * 23.536;
    let presion = numero(&chequeo(&r, "Presion")["demanda"]);
    assert!((presion - (600.0 + peso) / 4.0).abs() < 0.05);

    // T4 4.4.1.5 (c): justo fuera de B/6 la excentricidad es inadmisible.
    let momento = (600.0 + peso) * (2.0 / 6.0 + 0.0001);
    let r_excentrica = variante(json!({"/cargas/My_serv": momento}));
    let ex = chequeo(&r_excentrica, "Excentricidad ex");
    assert!(ex["estado"] == "NO CUMPLE" && numero(&ex["ratio"]) > 1.0);

    // ACI 318-19 Tabla 22.6.5.3: alfa_s es 40 en columna interior y 20 en esquina.
    let r_esquina = variante(json!({"/columna/posicion": "esquina"}));
    let esquina = &chequeo(&r_esquina, "Punzonamiento")["detalle"];
    assert_eq!(detalle["alfa_s"], 40);
    assert_eq!(esquina["alfa_s"], 20);
    // Con dos lados en vez de cuatro la capacidad en kN baja (ACI 318-19 22.6.4.1).
    assert!(
        numero(&chequeo(&r_esquina, "Punzonamiento")["capacidad"])
            < numero(&punzonamiento["capacidad"])
    );

    // T4 4.3.2.7: sin sismo declarado no se da conformidad por omisión.
    assert_ne!(r["resumen"]["estado"], "CUMPLE");
    let sismo = chequeo(&r, "Presion de contacto, servicio con sismo");
    assert_eq!(sismo["estado"], "INCOMPLETO");
    // T4 4.3.2.7: los factores 3.0 y 2.5 salen de la capa máquina, sin valores de reserva.
    assert_eq!(r["fuente_fs"], "datos/machine/seguridad_cimentaciones.json");
    // Sin confirmar que la limita el corte no puede cumplir, pero un NO CUMPLE no se tapa.
    for (carga, estado) in [(700.0, "INCOMPLETO"), (5000.0, "NO CUMPLE")] {
        let r = variante(json!({"/cargas/P_serv_sismo": carga}));
        assert_eq!(
            chequeo(&r, "Presion de contacto, servicio con sismo")["estado"],
            estado
        );
    }
    let cambios = json!({"/cargas/P_serv_sismo": 700.0, "/suelo/sigma_adm_control": "corte"});
    let r_sismo = variante(cambios);
    let sismo = chequeo(&r_sismo, "Presion de contacto, servicio con sismo");
    assert_eq!(sismo["fs_estatico"], 3.0);
    assert_eq!(sismo["fs_sismo_o_viento"], 2.5);
    assert_eq!(sismo["capacidad"], 240.0);
    assert_eq!(sismo["estado"], "CUMPLE");
}

const TORSIONAL: &str = "irregularidad-torsional";

fn torsion_irregular() -> Value {
    json!({"id": "AUTOTEST", "cds": "D", "ecc_accidental": true,
        "derivas": [
            {"piso": "N2", "caso": "Ex", "direccion": "X", "d_max": 0.0012, "d_prom": 0.0010},
            {"piso": "N1", "caso": "Ex", "direccion": "X", "d_max": 0.0015, "d_prom": 0.0010},
            {"piso": "N1", "caso": "Ex", "direccion": "Y", "d_max": 0.0001, "d_prom": 0.00001},
            {"piso": "N1", "caso": "Ey", "direccion": "Y", "d_max": 0.0011, "d_prom": 0.0010}],
        "desplazamientos": [
            {"piso": "N1", "caso": "Ex", "direccion": "X", "d_max": 1.5, "d_prom": 1.0}]})
}

fn torsion_regular() -> Value {
    json!({"id": "REG", "cds": "D", "ecc_accidental": true, "h1_por_resistencia": false,
        "derivas": [
            {"piso": "N1", "caso": "Ex", "direccion": "X", "d_max": 0.001, "d_prom": 0.0009},
            {"piso": "N1", "caso": "Ey", "direccion": "Y", "d_max": 0.001, "d_prom": 0.0009}]})
}

/// Resultado de la estructura regular con una sola deriva, en X.
fn con_una_deriva(caso: &str, d_max: f64, d_prom: f64) -> Value {
    let fila = json!({"piso": "N1", "caso": caso, "direccion": "X", "d_max": d_max,
                      "d_prom": d_prom});
    let cambios = json!({"/derivas": [fila]});
    correr(TORSIONAL, &con(&torsion_regular(), &cambios))
}

fn tiene_hallazgo(resultado: &Value, clausula: &str) -> bool {
    let hallazgos = resultado["hallazgos"].as_array().expect("hallazgos");
    hallazgos.iter().any(|h| h["clausula"] == clausula)
}

#[test]
fn torsional_clasifica_cit_y_aplica_prohibiciones() {
    let e = torsion_irregular();
    let r = correr(TORSIONAL, &e);
    let (x, y) = (&r["CIT_por_direccion"]["X"], &r["CIT_por_direccion"]["Y"]);
    assert_eq!(x["CIT"], 1.5);
    assert_eq!(x["piso"], "N1");
    assert_eq!(y["CIT"], 1.1);
    assert_eq!(x["extrema"], true);
    assert_eq!(y["H1"], false);
    assert_eq!(r["descartados"].as_array().map(Vec::len), Some(1));
    assert_eq!(r["veredicto"], "NO CUMPLE");
    assert!(tiene_hallazgo(&r, "CDCRD T2 2.10.4.1.2.2"));
    assert!((numero(&r["Ax_por_direccion"]["X"]["Ax"]) - 1.563).abs() < 0.002);

    // 2.10.4.1.2.1: tope de 1.60.
    let r = con_una_deriva("Ex", 0.0017, 0.0010);
    assert!(tiene_hallazgo(&r, "CDCRD T2 2.10.4.1.2.1"));
    // Sin excentricidad accidental no hay veredicto limpio; diafragma flexible no aplica.
    let casos = [
        (json!({"/ecc_accidental": false}), "INCOMPLETO"),
        (json!({"/diafragma_flexible": true}), "NO APLICA"),
    ];
    veredictos(TORSIONAL, &e, &casos);
}

#[test]
fn torsional_no_da_cumple_sin_datos_completos() {
    let regular = torsion_regular();
    // T2 2.10.8.1.13 exige revisar ambas direcciones antes de declarar conformidad.
    let casos = [
        (json!({}), "CUMPLE"),
        (json!({"/derivas": [regular["derivas"][0]]}), "INCOMPLETO"),
    ];
    veredictos(TORSIONAL, &regular, &casos);

    // Ax acotado entre 1 y 3 (2.10.8.1.14 Ec. 31).
    for (d_max, esperado) in [(1.0, 1.0), (10.0, 3.0)] {
        let fila = json!({"caso": "Ex", "direccion": "X", "d_max": d_max, "d_prom": 1.0});
        let cambios = json!({"/desplazamientos": [fila]});
        let r = correr(TORSIONAL, &con(&regular, &cambios));
        assert_eq!(r["Ax_por_direccion"]["X"]["Ax"], esperado);
    }
    // T2 2.10.8.1.13: Dprom = 0 deja el CIT indefinido, nunca CUMPLE.
    let r = con_una_deriva("Ex", 0.001, 0.0);
    assert!(r["veredicto"] == "INCOMPLETO" && r["pisos"][0]["CIT"].is_null());

    // T2 2.10.7.2: sin dirección de caso inferible se exige declararla.
    let r = con_una_deriva("SISMO-01", 0.001, 0.001);
    assert_eq!(r["veredicto"], "INCOMPLETO");
    assert_eq!(r["descartados"].as_array().map(Vec::len), Some(1));
    let fila = json!({"caso": "SISMO-01", "direccion_caso": "X", "direccion": "X",
                      "d_max": 0.001, "d_prom": 0.001});
    let r = correr(TORSIONAL, &con(&regular, &json!({"/derivas": [fila]})));
    assert_eq!(r["CIT_por_direccion"]["X"]["CIT"], 1.0);

    // Tabla 12 H-1: exactamente 1.20 no excede el umbral.
    let r = con_una_deriva("Ex", 0.0012, 0.001);
    assert_eq!(r["CIT_por_direccion"]["X"]["H1"], false);
    // Tabla 13: ambos intervalos excluyen 1.40 exacto; decisión pendiente.
    let r = con_una_deriva("Ex", 0.0014, 0.001);
    assert_eq!(r["veredicto"], "INCOMPLETO");
    let clase = r["CIT_por_direccion"]["X"]["clasificacion"].as_str();
    assert!(clase.is_some_and(|c| c.starts_with("INDETERMINADA")));
    // Tablas 12 y 13: los umbrales salen de la capa máquina, sin valores de reserva.
    let fuente = "datos/machine/irregularidades_horizontales.json";
    assert_eq!(r["fuente_umbrales"], fuente);
}

const VERTICALES: &str = "irregularidades-verticales";

fn vertical_piso(nombre: &str, rigidez_x: f64) -> Value {
    json!({"piso": nombre, "rigidez_x_kn_m": rigidez_x, "rigidez_y_kn_m": 100,
        "resistencia_x_kn": 100, "resistencia_y_kn": 100, "dimension_sistema_x_m": 10,
        "dimension_sistema_y_m": 10, "desfase_en_plano": false})
}

fn vertical_base() -> Value {
    json!({"id": "TEST", "cds": "D", "orden_pisos": "superior_a_inferior",
        "pisos": [vertical_piso("P3", 100.0), vertical_piso("P2", 70.0)]})
}

/// Cambio que deja tres pisos iguales encima de uno con la rigidez dada en X.
fn cuatro_pisos(rigidez_inferior: f64) -> Value {
    json!({"/pisos": [vertical_piso("P4", 100.0), vertical_piso("P3", 100.0),
        vertical_piso("P2", 100.0), vertical_piso("P1", rigidez_inferior)]})
}

fn presentes(base: &Value, cambios: &Value) -> Value {
    correr(VERTICALES, &con(base, cambios))["irregularidades_presentes"].clone()
}

#[test]
fn verticales_aplica_tabla_14_v1_a_v6() {
    let base = vertical_base();
    let cds_e = con(&base, &json!({"/cds": "E"}));
    // Tabla 14 V-1: rigidez igual al 70 % no es menor; con tres pisos superiores
    // aplica también el 80 % del promedio, y V-1 no tiene limitaciones.
    assert_eq!(presentes(&base, &json!({})), json!([]));
    assert_eq!(presentes(&base, &cuatro_pisos(79.0)), json!(["V-1"]));
    // V-2 y 2.10.4.2.1: menos del 60 % (o del 70 % del promedio) es extrema.
    let v2 = json!({"/pisos/1/rigidez_x_kn_m": 59});
    assert_eq!(presentes(&cds_e, &v2), json!(["V-1", "V-2"]));
    // V-6: por debajo del 65 % es extrema. V-3: exactamente 130 % no la dispara.
    let v6 = json!({"/pisos/1/resistencia_y_kn": 64});
    assert_eq!(presentes(&base, &v6), json!(["V-5", "V-6"]));
    let v3_en_el_borde = json!({"/pisos/1/dimension_sistema_x_m": 13});
    assert_eq!(presentes(&base, &v3_en_el_borde), json!([]));

    let v3 = json!({"/pisos/1/dimension_sistema_x_m": 13.01});
    let v3_verificada = json!({"/pisos/1/dimension_sistema_x_m": 13.01,
        "/conexiones_diafragma_25pct_verificadas": true, "/colectores_25pct_verificados": true});
    let casos = [
        (json!({}), "CUMPLE"),
        (cuatro_pisos(79.0), "CUMPLE"),
        // V-5: resistencia menor a la del piso superior, prohibida en CDS D.
        (json!({"/pisos/1/resistencia_y_kn": 99}), "NO CUMPLE"),
        // V-3 y 2.10.4.2.4: más del 130 % exige las dos verificaciones de +25 %.
        (v3, "INCOMPLETO"),
        (v3_verificada, "CUMPLE"),
        // La capacidad lateral ausente no se reemplaza por el cortante demandado.
        (json!({"/pisos/1/resistencia_x_kn": QUITAR}), "INCOMPLETO"),
    ];
    veredictos(VERTICALES, &base, &casos);
    // V-2 se prohíbe en CDS E y F.
    let casos = [(v2, "NO CUMPLE"), (cuatro_pisos(69.0), "NO CUMPLE")];
    veredictos(VERTICALES, &cds_e, &casos);
}

#[test]
fn verticales_v4_exige_columna_y_omega0() {
    // 2.10.4.2.3.1: la excepción de V-4 requiere columna y Omega0; CDS F no la admite.
    let excepcion = json!({"/pisos/1/desfase_en_plano": true,
        "/pisos/1/elemento_discontinuo_columna": true,
        "/pisos/1/soporte_y_conexiones_omega0_verificados": true});
    let columna = con(&vertical_base(), &excepcion);
    let sin_omega = json!({"/pisos/1/soporte_y_conexiones_omega0_verificados": null});
    let casos = [
        (json!({}), "CUMPLE"),
        (json!({"/cds": "F"}), "NO CUMPLE"),
        (sin_omega, "INCOMPLETO"),
    ];
    veredictos(VERTICALES, &columna, &casos);
}

#[test]
fn nombres_titulos_y_nombre_desconocido() {
    assert_eq!(NOMBRES[..3], ["deriva", "masa-modal", "cortante-dinamico"]);
    assert_eq!(NOMBRES[3..5], ["zapata", "irregularidad-torsional"]);
    assert_eq!(NOMBRES[5], "irregularidades-verticales");
    let con_titulo = |n: &&str| titulo(n).is_some_and(|t| !t.is_empty());
    assert!(NOMBRES.iter().all(con_titulo));
    assert_eq!(titulo("masa-modal"), Some("Participación modal de masas"));
    assert!(titulo("otra").is_none() && verificar("otra", &json!({})).is_none());
    assert_eq!(redondear(2.5, 0), 2.0);
    assert_eq!(redondear(2.675, 2), 2.67);
}
