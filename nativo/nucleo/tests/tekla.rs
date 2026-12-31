//! El capítulo del modelo de acero, desde una lectura de Tekla inventada: qué imprime, qué
//! calla y qué deja para revisar.

mod bloque_comun;
mod documento_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;

use bloque_comun::Carpeta;
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::Datos;
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use cdcrd_nucleo::tekla;
use documento_comun::{hay, texto};
use serde_json::{json, Value};

const ROTULO: &str = "Modelo de acero: ";

/// Una nave pequeña: 36 piezas, 3,582 kg, seis conjuntos en dos grupos y uno sin grupo.
fn lectura() -> Value {
    json!({
        "contrato": "tekla-memoria/1",
        "generado": "2026-01-15T10:30:00-04:00",
        "programa": {"nombre": "Tekla Structures", "version": "2026", "puente": "0.4.1"},
        "modelo": {"nombre": "Nave de prueba", "numeracion_al_dia": true, "fase_actual": 1},
        "proyecto": {"numero": "1", "nombre": "Trimble", "descripcion": null, "ciudad": null},
        "niveles": [], "ejes": [],
        "resumen": {"piezas": 36, "conjuntos": 6, "tornillos": 0, "soldaduras": 12, "planos": 1,
                    "peso_kg": 3582.0, "peso_neto_kg": 3595.0},
        "perfiles": [
            {"perfil": "W10X33", "material": "A992", "tipo_perfil": "I", "cantidad": 10,
             "longitud_m": 50.0, "peso_kg": 2455.0, "peso_neto_kg": 2400.0},
            {"perfil": "HSS6X6X1/4", "material": "A500", "tipo_perfil": "M", "cantidad": 4,
             "longitud_m": 20.0, "peso_kg": 530.8, "peso_neto_kg": 580.0},
            {"perfil": "PIPE6STD", "material": "A53", "tipo_perfil": "RO", "cantidad": 2,
             "longitud_m": 14.0, "peso_kg": 400.0, "peso_neto_kg": 425.0}
        ],
        "placas": [
            {"perfil": "PL10", "espesor_mm": 10.0, "material": "A36", "cantidad": 20,
             "area_m2": 2.5, "peso_kg": 196.2, "peso_neto_kg": 190.0}
        ],
        "materiales": [
            {"material": "A992", "cantidad": 10, "peso_kg": 2455.0},
            {"material": "A500", "cantidad": 4, "peso_kg": 530.8},
            {"material": "A53", "cantidad": 2, "peso_kg": 400.0},
            {"material": "A36", "cantidad": 20, "peso_kg": 196.2}
        ],
        "fases": [{"numero": 1, "nombre": "Fase 1", "comentario": null, "cantidad": 36, "peso_kg": 3582.0}],
        "tornillos": [],
        "soldaduras": [
            {"tipo": "bisel_simple", "tipo_tekla": "WELD_TYPE_BEVEL_GROOVE_SINGLE_BEVEL_BUTT", "tamano_mm": 6.0, "tipo_inferior": "ninguna",
             "tipo_inferior_tekla": "WELD_TYPE_NONE", "tamano_inferior_mm": null, "montaje": "taller",
             "cantidad": 12, "longitud_m": 3.6, "longitud_inferior_m": null}
        ],
        "conjuntos": [
            conjunto("Cercha 1", "C/1", "CERCHA", 2, 1600.0),
            conjunto("Correas", "K/1", "CORREA-A", 1, 500.0),
            conjunto("Correas", "K/2", "CORREA-B", 1, 500.0),
            conjunto("Correas", "K/3", "CORREA-C", 1, 500.0),
            {"grupo": null, "origen_del_grupo": null, "marca": "X/1", "nombre": "SUELTO", "cantidad": 1,
             "perfil_principal": "PL10", "material_principal": "A36", "fase": 1,
             "peso_unitario_kg": 482.0, "peso_total_kg": 482.0}
        ],
        "planos": [
            {"tipo": "general", "marca": "[1]", "nombre": "E-01", "titulo": "Planta de techo",
             "estado": "DrawingIsUpToDate", "al_dia": true, "emitido": false,
             "creado": "2026-01-10", "modificado": "2026-01-14"}
        ],
        "vistas": null,
        "calculo": null,
        "avisos": []
    })
}

fn conjunto(grupo: &str, marca: &str, nombre: &str, cantidad: u64, total: f64) -> Value {
    json!({
        "grupo": grupo, "origen_del_grupo": "tabla", "marca": marca, "nombre": nombre,
        "cantidad": cantidad, "perfil_principal": "W10X33", "material_principal": "A992", "fase": 1,
        "peso_unitario_kg": total / cantidad as f64, "peso_total_kg": total
    })
}

fn generar(nombre: &str, lectura: &Value) -> Result<Generada, String> {
    let c = Carpeta::nueva(nombre);
    generar_en(&c, lectura)
}

fn generar_en(c: &Carpeta, lectura: &Value) -> Result<Generada, String> {
    c.escribir("tekla.json", &lectura.to_string());
    let cfg = Memoria {
        tekla: "tekla.json".into(),
        ..Memoria::default()
    };
    memoria::generar(Entrada {
        cfg: &cfg,
        datos: &Datos::default(),
        verificaciones: &[],
        carpetas_imagenes: std::slice::from_ref(&c.0),
    })
    .map_err(|e| e.to_string())
}

fn del_modelo(g: &Generada) -> String {
    let propias = g.observaciones.iter().filter(|o| o.starts_with(ROTULO));
    propias.cloned().collect::<Vec<_>>().join("\n")
}

#[test]
fn el_capitulo_sale_de_la_lectura() {
    let g = generar("tekla-completo", &lectura()).unwrap();
    let t = texto(&g);
    hay(
        &t,
        &[
            "Modelo de acero (Tekla Structures)",
            "Modelo|Nave de prueba|",
            "Programa|Tekla Structures 2026|",
            "Piezas de acero|36|",
            "Peso de catálogo|3,582.0 kg|",
            "Cercha 1|2|1,600.0|44.7|",
            "Correas|3|1,500.0|",
            "Sin grupo|1|482.0|",
            "Total|6|3,582.0|100.0|",
            "W10X33|A992|10|50.00|2,455.0|49.1|",
            "Total||16|84.00|3,385.8||",
            "PL10|10.0|A36|20|2.50|196.2|",
            "A992|10|2,455.0|68.5|",
            "bisel simple|6|ninguna|—|taller|12|3.60|—|",
            "E-01|Planta de techo|general|Sí|No|2026-01-14|",
            "Conjuntos por marca",
            "C/1|2|1,600.0|",
        ],
    );
    // Lo de fábrica no lo escribió nadie; una sola fase no es una tabla; sin fotos no hay sección.
    for ajeno in [
        "Trimble",
        "Acero por fase",
        "Vistas del modelo",
        "Conjuntos por nombre",
    ] {
        assert!(!t.contains(ajeno), "sobra «{ajeno}» en:\n{t}");
    }
    assert_eq!(del_modelo(&g), "", "todo cuadra y todo tiene explicación");
}

#[test]
fn una_lista_vacia_no_es_una_lista_sin_leer() {
    let t = texto(&generar("tekla-vacia", &lectura()).unwrap());
    hay(&t, &["El modelo no tiene tornillos.", "Tornillos|0|"]);
    let mut sin_leer = lectura();
    sin_leer["tornillos"] = Value::Null;
    sin_leer["resumen"]["tornillos"] = Value::Null;
    sin_leer["avisos"] = json!(["No se pudieron leer los tornillos: el modelo estaba ocupado."]);
    let g = generar("tekla-sin-leer", &sin_leer).unwrap();
    let t = texto(&g);
    hay(
        &t,
        &[
            "Los tornillos del modelo no se leyeron.",
            "Tornillos|no se leyó|",
        ],
    );
    assert!(!t.contains("El modelo no tiene tornillos."), "{t}");
    hay(&del_modelo(&g), &["No se pudieron leer los tornillos"]);
}

#[test]
fn sin_numeracion_al_dia_se_agrupa_por_nombre_y_se_avisa() {
    let mut provisional = lectura();
    provisional["modelo"]["numeracion_al_dia"] = json!(false);
    let g = generar("tekla-provisional", &provisional).unwrap();
    let t = texto(&g);
    hay(
        &t,
        &[
            "Conjuntos por nombre",
            "CERCHA|2|1,600.0|",
            "las marcas son provisionales",
        ],
    );
    assert!(
        !t.contains("C/1") && !t.contains("Conjuntos por marca"),
        "{t}"
    );
    hay(&del_modelo(&g), &["la numeración no está al día"]);
}

#[test]
fn los_datos_del_proyecto_que_alguien_escribio_si_salen() {
    let mut con_proyecto = lectura();
    con_proyecto["proyecto"] =
        json!({"numero": "1", "nombre": "Nave del puerto", "ciudad": "Ciudad X"});
    let t = texto(&generar("tekla-proyecto", &con_proyecto).unwrap());
    hay(
        &t,
        &[
            "Datos del proyecto en Tekla: ",
            "numero: 1",
            "nombre: Nave del puerto",
            "ciudad: Ciudad X",
        ],
    );
}

#[test]
fn las_sumas_que_no_cierran_se_avisan() {
    let mut descuadrada = lectura();
    descuadrada["resumen"]["peso_kg"] = json!(3600.0);
    descuadrada["resumen"]["piezas"] = json!(40);
    let propias = del_modelo(&generar("tekla-descuadre", &descuadrada).unwrap());
    hay(
        &propias,
        &[
            "El peso de perfiles y placas (kg) suma 3582.000 y el resumen del modelo dice 3600.000: no cuadra",
            "La cantidad de perfiles y placas suma 36 y el resumen del modelo dice 40: no cuadra",
            "El peso por material (kg)",
            "El peso de los conjuntos (kg)",
        ],
    );
    assert!(
        !propias.contains("soldaduras") && !propias.contains("láminas"),
        "{propias}"
    );
    // Con un peso que falta no hay con qué comprobar: no se da una suma a medias.
    let mut a_medias = lectura();
    a_medias["perfiles"][0]["peso_kg"] = Value::Null;
    let g = generar("tekla-a-medias", &a_medias).unwrap();
    assert!(
        !del_modelo(&g).contains("El peso de perfiles"),
        "{}",
        del_modelo(&g)
    );
    hay(
        &texto(&g),
        &["W10X33|A992|10|50.00|—|—|", "Total||16|84.00|—||"],
    );
}

#[test]
fn el_neto_mayor_que_el_de_catalogo_se_explica_o_se_avisa() {
    // El tubo cuadrado admite 9.7 % y el redondo 7.5 %: los de la lectura caben.
    let g = generar("tekla-neto", &lectura()).unwrap();
    hay(
        &texto(&g),
        &["En 2 fila(s) el neto es mayor que el de catálogo, y no es un error"],
    );
    let mut excedida = lectura();
    excedida["perfiles"][1]["peso_neto_kg"] = json!(600.0);
    excedida["resumen"]["peso_neto_kg"] = json!(3615.0);
    let propias = del_modelo(&generar("tekla-neto-excede", &excedida).unwrap());
    hay(
        &propias,
        &["peso neto mayor que el de catálogo sin explicación en HSS6X6X1/4 (A500): el neto es 13.0 % mayor"],
    );
    assert!(
        !propias.contains("PIPE6STD") && !propias.contains("no cuadra"),
        "{propias}"
    );
}

#[test]
fn las_fotos_llevan_su_pie_y_las_que_faltan_se_dicen() {
    let c = Carpeta::nueva("tekla-fotos");
    let mut con_fotos = lectura();
    con_fotos["vistas"] = json!("vistas.json");
    let indice = json!({
        "contrato": "vistas/1", "generado": "2026-01-15T10:31:00-04:00",
        "programa": {"nombre": "Tekla Structures", "version": "2026"}, "modelo": "Nave de prueba",
        "vistas": [{"archivo": "general.png", "titulo": "Vista general", "tipo": "3d", "contenido": "modelo",
                    "grupo": "Cercha 1"}],
        "no_hechas": [{"titulo": "Planta de techo", "motivo": "la vista no está abierta"}]
    });
    c.escribir("vistas.json", &indice.to_string());
    let g = generar_en(&c, &con_fotos).unwrap();
    hay(
        &texto(&g),
        &["Vistas del modelo", "Vista general — Cercha 1"],
    );
    hay(
        &del_modelo(&g),
        &["no se pudo sacar la vista «Planta de techo»: la vista no está abierta."],
    );
    assert!(
        g.observaciones.iter().any(|o| o.contains("general.png")),
        "{:?}",
        g.observaciones
    );
}

#[test]
fn una_lectura_que_no_es_del_contrato_detiene_la_memoria() {
    let mut otra = lectura();
    otra["contrato"] = json!("tekla-memoria/9");
    let e = generar("tekla-contrato", &otra).unwrap_err();
    assert!(
        e.contains("tekla-memoria/1") && e.contains("tekla.json"),
        "{e}"
    );
    let cfg = Memoria {
        tekla: "no-existe.json".into(),
        ..Memoria::default()
    };
    let e = memoria::generar(Entrada {
        cfg: &cfg,
        datos: &Datos::default(),
        verificaciones: &[],
        carpetas_imagenes: &[],
    })
    .unwrap_err()
    .to_string();
    assert!(e.contains("no-existe.json") && e.contains("«tekla»"), "{e}");
}

#[test]
fn la_lectura_se_puede_leer_sin_la_memoria() {
    let c = Carpeta::nueva("tekla-leer");
    let ruta = c.escribir("tekla.json", &lectura().to_string());
    let t = tekla::leer(&ruta).unwrap();
    assert!(t.descuadres().is_empty(), "{:?}", t.descuadres());
    assert!(t.netos_sin_explicar().is_empty());
    assert_eq!(t.netos_mayores(), 2);
    assert_eq!(t.tornillos.as_deref().map(<[_]>::len), Some(0));
    let grupos = t.por_grupo().unwrap();
    assert_eq!(grupos.len(), 3);
    assert_eq!(
        (grupos[1].conjuntos, grupos[1].peso_kg),
        (Some(3), Some(1500.0))
    );
    assert_eq!(grupos[2].clave, None);
}

#[test]
fn una_cantidad_que_falta_sale_con_raya_y_no_como_cero() {
    let mut sin = lectura();
    for lista in ["perfiles", "materiales"] {
        let fila = sin[lista][0].as_object_mut().unwrap();
        fila.remove("cantidad");
    }
    sin["conjuntos"][0]["cantidad"] = Value::Null;
    sin["soldaduras"][0]["cantidad"] = Value::Null;
    let g = generar("tekla-sin-cantidad", &sin).unwrap();
    let t = texto(&g);
    hay(
        &t,
        &[
            "W10X33|A992|—|50.00|2,455.0|49.1|",
            "Total||—|84.00|3,385.8||",
            "A992|—|2,455.0|68.5|",
            "Cercha 1|—|1,600.0|44.7|",
            "Total|—|3,582.0|100.0|",
            "C/1|—|1,600.0|",
            "bisel simple|6|ninguna|—|taller|—|3.60|—|",
            // Las que sí traen su cantidad no cambian.
            "HSS6X6X1/4|A500|4|",
            "Correas|3|1,500.0|",
        ],
    );
    for cero in ["W10X33|A992|0|", "A992|0|", "Cercha 1|0|", "|taller|0|"] {
        assert!(!t.contains(cero), "sobra «{cero}» en:\n{t}");
    }
    let propias = del_modelo(&g);
    hay(
        &propias,
        &[
            "a 1 fila(s) de perfiles les falta la cantidad",
            "a 1 fila(s) de materiales les falta la cantidad",
            "a 1 fila(s) de conjuntos les falta la cantidad",
            "a 1 fila(s) de soldaduras les falta la cantidad",
        ],
    );
    // Sin total no hay con qué comparar: no se inventa un descuadre.
    assert!(!propias.contains("no cuadra"), "{propias}");
}

#[test]
fn una_suma_de_cantidades_que_no_cabe_no_da_un_total() {
    let mut enorme = lectura();
    enorme["perfiles"][0]["cantidad"] = json!(u64::MAX);
    let g = generar("tekla-desborde", &enorme).unwrap();
    hay(&texto(&g), &["Total||—|84.00|3,385.8||"]);
    hay(
        &del_modelo(&g),
        &["la suma de las cantidades de perfiles no cabe en un entero"],
    );
}

/// Un índice con las fotos dadas, escrito en `ruta` dentro de la carpeta.
fn indice_de_fotos(c: &Carpeta, ruta: &str, archivos: &[&str]) {
    let vistas: Vec<Value> = archivos
        .iter()
        .map(|a| json!({"archivo": a, "titulo": format!("Foto de {a}"), "tipo": "3d"}))
        .collect();
    let indice = json!({"contrato": "vistas/1", "vistas": vistas, "no_hechas": []});
    c.escribir(ruta, &indice.to_string());
}

#[test]
fn una_foto_con_carpeta_en_el_nombre_no_se_abre() {
    let c = Carpeta::nueva("tekla-fotos-fuera");
    let mut con_fotos = lectura();
    con_fotos["vistas"] = json!("vistas.json");
    let fuera = ["../../fuera.png", "C:\\fotos\\otra.png", "sub/dentro.png"];
    indice_de_fotos(&c, "vistas.json", &fuera);
    let g = generar_en(&c, &con_fotos).unwrap();
    // Cada una deja su pie, con el espacio reservado.
    hay(
        &texto(&g),
        &["Vistas del modelo", "Foto de ../../fuera.png"],
    );
    let todas = g.observaciones.join("\n");
    for archivo in fuera {
        let aviso = format!("la foto «{archivo}» del índice no es un nombre de archivo");
        hay(&todas, &[aviso.as_str()]);
        // No se llegó a buscar en el disco.
        assert!(
            !todas.contains(&format!("{archivo}» indicada en memoria.json")),
            "{todas}"
        );
    }
}

#[test]
fn un_indice_de_fotos_con_carpeta_en_el_nombre_no_se_lee() {
    let c = Carpeta::nueva("tekla-indice-fuera");
    std::fs::create_dir_all(c.0.join("sub")).unwrap();
    indice_de_fotos(&c, "sub/vistas.json", &["general.png"]);
    for nombre in ["sub/vistas.json", "../vistas.json", "C:\\vistas.json"] {
        let mut con_fotos = lectura();
        con_fotos["vistas"] = json!(nombre);
        let g = generar_en(&c, &con_fotos).unwrap();
        assert!(!texto(&g).contains("Vistas del modelo"), "{nombre}");
        let aviso = format!("el índice de fotos «{nombre}» no es un nombre de archivo");
        hay(&del_modelo(&g), &[aviso.as_str()]);
    }
}
