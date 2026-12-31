//! Lo que el capítulo de un edificio calcula con los números de las hojas y del modelo, en vez
//! de copiar su comentario; y lo que dice cuando un dato falta. Datos inventados.

mod bloque_comun;
mod documento_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;

use bloque_comun::{escribir_fuentes, manifiesto, Carpeta};
use cdcrd_nucleo::bloques::Bloque;
use cdcrd_nucleo::datos::{armar, Datos};
use cdcrd_nucleo::etabs::DisenoMuros;
use cdcrd_nucleo::hojas::{abrir, art38_de};
use documento_comun::{generar, hay, texto};
use hojas_comun::libros::escribir_libro;
use serde_json::{json, Value};

fn datos_de(nombre: &str) -> Datos {
    let c = Carpeta::nueva(nombre);
    escribir_fuentes(&c.0);
    armar(&manifiesto(&c.0)).unwrap()
}

/// `datos` con su único bloque cambiado.
fn con(datos: &Datos, cambio: impl Fn(&mut Bloque)) -> Datos {
    let mut otro = datos.clone();
    cambio(&mut otro.bloques[0]);
    otro
}

#[test]
fn el_veredicto_del_art_38_sale_de_los_numeros_y_no_del_comentario() {
    // La hoja comenta «Ok» en todo, y una relación llega a 1.27.
    let datos = con(&datos_de("art38-comentario"), |b| {
        b.art38[1].filas[0].ry2 = Some(1.27);
    });
    let g = generar(&datos);
    hay(&texto(&g), &["2|1.0200|1.1100|1.0200|1.2700|Reducir Rd|"]);
    hay(
        &g.observaciones.join("\n"),
        &[
            "por revisar en el nivel 2 (relación 1.2700)",
            "no coincide con sus números en el nivel 2 (relación 1.2700, «Reducir Rd»)",
        ],
    );
    let datos = con(&datos, |b| b.art38[0].filas[0].rx1 = Some(1.45));
    hay(
        &texto(&generar(&datos)),
        &["2|1.4500|1.1100|1.0200|1.2700|Rediseñar|"],
    );
}

#[test]
fn un_nivel_del_art_38_con_una_relacion_ilegible_sale_sin_veredicto() {
    let datos = con(&datos_de("art38-ilegible"), |b| {
        b.art38[0].filas[0].rx1 = None;
    });
    let g = generar(&datos);
    hay(&texto(&g), &["2|—|1.1100|1.0200|1.1100|—|"]);
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &[
            "trae en el nivel 2 una relación que no es un número",
            "sin veredicto",
        ],
    );
    assert!(!todas.contains("por revisar"), "{todas}");
}

#[test]
fn el_escalado_que_la_hoja_da_por_bueno_sin_serlo_se_avisa() {
    let g = generar(&datos_de("escalado"));
    hay(
        &g.observaciones.join("\n"),
        &[
            "en Ex (X-X), la hoja de cortante basal comenta «OK» y usa el factor 1.0000",
            "da «Escalar», con factor 1.2350",
        ],
    );
}

#[test]
fn una_relacion_pmm_en_cero_es_que_no_la_hay() {
    // Así llegan las columnas en modo de diseño desde un bloque en JSON que no cuenta ausentes.
    let datos = con(&datos_de("pmm-cero"), |b| {
        b.etabs.col["N2|C1"].pmm = 0.0;
    });
    let t = texto(&generar(&datos));
    hay(&t, &["N2|C1|2|—|—|34.0|"]);
    assert!(!t.contains("N2|C1|2|0.000|"), "{t}");
}

#[test]
fn un_grupo_con_elementos_sin_dato_lo_dice_con_su_cuenta() {
    let datos = con(&datos_de("grupo-mixto"), |b| {
        b.etabs.col["N2|C1"].sin_valor.insert("PMMRatio".into(), 1);
        b.etabs.beam["N2|V3070"]
            .sin_valor
            .insert("VRebar".into(), 1);
    });
    let g = generar(&datos);
    hay(&texto(&g), &["N2|C1|2|1.270|"]);
    hay(
        &g.observaciones.join("\n"),
        &[
            "columnas sin relación P-M-M en ETABS, por nivel y sección: N2 C1 (1 de 2)",
            "vigas sin algún acero requerido en ETABS, por nivel y sección: N2 V3070 (1 de 1)",
        ],
    );
}

#[test]
fn una_pila_con_cualquier_estacion_corta_de_cuantia_se_marca() {
    let datos = con(&datos_de("pila-corta"), |b| {
        let Some(DisenoMuros::Disenado(d)) = b.etabs.muros.as_mut().map(|m| &mut m.diseno) else {
            panic!("el modelo de prueba tiene muros diseñados");
        };
        // En la de mayor requerida sobra; en otras dos estaciones falta.
        let pila = &mut d.pilas["MH1"];
        pila.rho_req = Some(0.30);
        pila.rho_act = Some(0.50);
        pila.rho_insuficiente = 2;
    });
    let g = generar(&datos);
    hay(
        &g.observaciones.join("\n"),
        &["MH1 (2 estación(es) con la colocada por debajo; en la de mayor requerida, 0.30 % frente a 0.50 %)"],
    );
}

#[test]
fn un_error_de_formula_en_el_libro_del_art_38_no_pierde_el_nivel() {
    // En el `.xlsx`, `#DIV/0!` es una celda de tipo error, no un texto.
    let c = Carpeta::nueva("art38-div0");
    let ruta = c.0.join("art38.xlsx");
    let error = json!({"error": "#DIV/0!"});
    let hoja = json!([
        [],
        [
            "Story",
            "Point",
            null,
            null,
            "Ratio X-X",
            null,
            null,
            "Ratio Y-Y"
        ],
        [2.0, "A", null, null, error, 1.02, null, 1.10, 1.11, "Ok"],
        [1.0, "A", null, null, 1.04, 1.04, null, 1.05, 1.06, "Ok"]
    ]);
    escribir_libro(&ruta, &[("Art.38(1)", hoja)]);
    let casos = art38_de(&abrir(&ruta).unwrap()).unwrap();
    let filas = casos[0]["filas"].as_array().unwrap();
    assert_eq!(filas.len(), 2);
    assert_eq!(
        filas[0],
        json!({"story": 2, "rx1": null, "rx2": 1.02, "ry1": 1.10, "ry2": 1.11, "ok": ["Ok"]})
    );
    assert_eq!(filas[1]["rx1"], 1.04);
}

#[test]
fn un_parametro_sismico_que_la_hoja_no_da_sale_con_raya() {
    // Así llega «Fa» cuando su celda trae un error de fórmula: sin valor, no con el de «Fv».
    let datos = con(&datos_de("fa-ausente"), |b| {
        b.espectro.insert("Fa".into(), Value::Null);
    });
    let t = texto(&generar(&datos));
    hay(&t, &["Fa = — · Fv = 1.30"]);
    assert!(!t.contains("Fa = 0") && !t.contains("Fa = 1.30"), "{t}");
}

#[test]
fn con_un_solo_caso_del_art_38_no_hay_veredicto() {
    let datos = con(&datos_de("art38-un-caso"), |b| {
        b.art38.retain(|c| c.caso == "1");
    });
    let g = generar(&datos);
    hay(
        &texto(&g),
        &["2|1.0200|1.1100|—|—|—|", "1|1.0400|1.0600|—|—|—|"],
    );
    let todas = g.observaciones.join("\n");
    hay(
        &todas,
        &["al Art. 38 le falta el caso 2 (hoja «Art.38(2)») en los niveles 2, 1"],
    );
    assert!(!todas.contains("no es un número"), "{todas}");
}

#[test]
fn un_nivel_que_falta_en_un_caso_del_art_38_no_tiene_veredicto() {
    let datos = con(&datos_de("art38-nivel-ausente"), |b| {
        b.art38[0].filas.retain(|f| f.story != 1);
    });
    let g = generar(&datos);
    hay(
        &texto(&g),
        &[
            "2|1.0200|1.1100|1.0200|1.1100|Ok|",
            "1|—|—|1.0400|1.0600|—|",
        ],
    );
    hay(
        &g.observaciones.join("\n"),
        &["al Art. 38 le falta el caso 1 (hoja «Art.38(1)») en el nivel 1"],
    );
}

/// El bloque con el comentario y los números de la fila «Ex-x» cambiados.
fn con_escalado(nombre: &str, fila: Value) -> String {
    let datos = con(&datos_de(nombre), |b| {
        b.cuasi.insert("Ex".into(), fila.clone());
    });
    generar(&datos).observaciones.join("\n")
}

#[test]
fn el_comentario_del_escalado_se_compara_entero() {
    // 100 < 123.5: hay que escalar por 1.235. «No OK» no es «OK».
    let todas = con_escalado("escalado-no-ok", json!([100.0, "No OK", 1.235]));
    assert!(!todas.contains("y usa el factor"), "{todas}");
    // El mismo comentario con un cortante que sí llega es una contradicción.
    let todas = con_escalado("escalado-no-ok-cumple", json!([130.0, " No OK ", 1.0]));
    hay(
        &todas,
        &["comenta «No OK» y usa el factor 1.0000", "da «OK»"],
    );
}

#[test]
fn un_comentario_vacio_en_el_escalado_no_es_una_contradiccion() {
    // 130 ≥ 123.5 y la hoja no comenta: no dice nada que contradecir.
    let todas = con_escalado("escalado-vacio", json!([130.0, "", 1.0]));
    assert!(!todas.contains("y usa el factor"), "{todas}");
    // Sin comentario, un factor que no es el que sale de sus números sí se anota.
    let todas = con_escalado("escalado-vacio-factor", json!([100.0, "  ", 1.0]));
    hay(
        &todas,
        &[
            "la hoja de cortante basal no comenta nada y usa el factor 1.0000",
            "con factor 1.2350",
        ],
    );
}
