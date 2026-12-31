//! Cómo se reparten en las páginas los capítulos propios: lo que no debe separarse, las tablas
//! que pueden partirse, las figuras con poca resolución y de dónde se toman los archivos.

mod capitulos_comun;

use std::path::Path;

use capitulos_comun::{ejemplo, parte, Proyecto};
use cdcrd_nucleo::memoria::Generada;
use serde_json::{json, Value};

const SIGUE: &str = "<w:keepNext/>";

fn documento(g: &Generada) -> String {
    parte(&g.docx, "word/document.xml")
}

/// Genera una memoria con un solo capítulo propio, el 2.
fn con_capitulo(p: &Proyecto, capitulo: &Value) -> Generada {
    let archivo = p.escribir("c.json", capitulo);
    p.generar(json!({"capitulos": [archivo]})).unwrap()
}

/// Donde empieza el párrafo que contiene `texto`.
fn comienzo_del_parrafo(xml: &str, texto: &str) -> usize {
    let en = xml.find(texto).unwrap_or_else(|| panic!("falta «{texto}»"));
    xml[..en].rfind("<w:p>").unwrap()
}

/// El párrafo que contiene `texto`, con sus propiedades.
fn parrafo_con<'x>(xml: &'x str, texto: &str) -> &'x str {
    let desde = comienzo_del_parrafo(xml, texto);
    &xml[desde..desde + xml[desde..].find("</w:p>").unwrap()]
}

/// De la primera tabla que sigue a `texto`, si cada fila se mantiene con la siguiente.
fn filas_encadenadas(xml: &str, texto: &str) -> Vec<bool> {
    let desde = xml.find(texto).unwrap();
    let desde = desde + xml[desde..].find("<w:tbl>").unwrap();
    let tabla = &xml[desde..desde + xml[desde..].find("</w:tbl>").unwrap()];
    assert_eq!(
        tabla.matches("<w:tblHeader/>").count(),
        1,
        "un encabezado que se repite"
    );
    let filas: Vec<&str> = tabla.split("<w:tr>").skip(1).collect();
    assert!(
        filas.iter().all(|f| f.contains("<w:cantSplit/>")),
        "ninguna fila se parte"
    );
    filas.iter().map(|f| f.contains(SIGUE)).collect()
}

fn copiar_figura(p: &Proyecto) {
    std::fs::copy(ejemplo().join("img/viga.png"), p.0.join("viga.png")).unwrap();
}

#[test]
fn la_cabecera_y_los_datos_de_un_ejemplo_no_se_separan_de_su_primer_paso() {
    let p = Proyecto::nuevo("tarjeta");
    let g = con_capitulo(
        &p,
        &json!({"titulo": "Muros", "contenido": [
            "Texto que precede al ejemplo.",
            {"ejemplo": {"titulo": "muro del eje A",
                         "datos": [["Cortante", 100, "kN"], ["Largo", 4, "m"]],
                         "pasos": [{"texto": "Primer paso del ejemplo."}, {"texto": "Segundo paso."}]}}
        ]}),
    );
    let xml = documento(&g);
    let desde = comienzo_del_parrafo(&xml, "Ejemplo 2.1");
    let hasta = comienzo_del_parrafo(&xml, "Primer paso del ejemplo.");
    let parrafos: Vec<&str> = xml[desde..hasta].split("<w:p>").skip(1).collect();
    // La franja, su separación, las seis celdas de los datos y la separación que les sigue.
    assert_eq!(parrafos.len(), 9);
    for (i, parrafo) in parrafos.iter().enumerate() {
        assert!(
            parrafo.contains(SIGUE),
            "el párrafo {i} puede quedar solo: {parrafo}"
        );
    }
    // Tampoco el hueco que la separa de lo anterior: tras un título, lo dejaría solo al pie.
    let hueco = xml[..desde].rfind("<w:p>").unwrap();
    assert!(xml[hueco..desde].contains(SIGUE), "{}", &xml[hueco..desde]);
    // El texto corriente no se encadena: solo la tarjeta.
    assert!(!parrafo_con(&xml, "Texto que precede al ejemplo.").contains(SIGUE));
    assert!(!parrafo_con(&xml, "Segundo paso.").contains(SIGUE));
}

#[test]
fn los_rotulos_no_se_separan_de_lo_que_presentan() {
    let p = Proyecto::nuevo("rotulos");
    copiar_figura(&p);
    let g = con_capitulo(
        &p,
        &json!({"titulo": "Vigas", "contenido": [
            {"figura": {"ruta": "viga.png", "titulo": "Con fuente", "ancho_cm": 8, "fuente": "Elaboración propia."}},
            {"figura": {"ruta": "viga.png", "titulo": "Sin fuente", "ancho_cm": 8}},
            {"tabla": {"titulo": "Usos", "encabezados": ["Viga", "Uso"], "filas": [["V-1", 0.85]]}}
        ]}),
    );
    let xml = documento(&g);
    // La imagen va con su rótulo, y el rótulo con su fuente si la tiene.
    assert_eq!(xml.matches("<w:drawing>").count(), 2);
    for imagen in xml.split("<w:p>").filter(|p| p.contains("<w:drawing>")) {
        assert!(imagen.contains(SIGUE));
    }
    assert!(parrafo_con(&xml, "Figura 2.1").contains(SIGUE));
    assert!(!parrafo_con(&xml, "Elaboración propia.").contains(SIGUE));
    assert!(!parrafo_con(&xml, "Figura 2.2").contains(SIGUE));
    // El rótulo de la tabla va con ella.
    assert!(parrafo_con(&xml, "Tabla 2.1").contains(SIGUE));
    assert_eq!(g.observaciones, [] as [&str; 0]);
}

#[test]
fn una_tabla_larga_puede_partirse_entre_paginas_y_una_corta_va_entera() {
    let p = Proyecto::nuevo("partible");
    let filas =
        |n: usize| -> Vec<Value> { (1..=n).map(|i| json!([format!("V-{i}"), i])).collect() };
    let g = con_capitulo(
        &p,
        &json!({"titulo": "Vigas", "contenido": [
            {"tabla": {"titulo": "Larga", "encabezados": ["Viga", "Uso"], "filas": filas(12)}},
            {"tabla": {"titulo": "Corta", "encabezados": ["Viga", "Uso"], "filas": filas(6)}}
        ]}),
    );
    let xml = documento(&g);
    // De la larga solo van juntos el encabezado con sus dos primeras filas, tras el rótulo, y
    // las dos últimas: abre el capítulo sin irse entera a la página siguiente.
    let mut esperadas = vec![false; 13];
    for i in [0, 1, 11] {
        esperadas[i] = true;
    }
    assert_eq!(filas_encadenadas(&xml, "Tabla 2.1"), esperadas);
    // La corta no se parte.
    assert_eq!(
        filas_encadenadas(&xml, "Tabla 2.2"),
        [true, true, true, true, true, true, false]
    );
}

#[test]
fn una_figura_con_poca_resolucion_queda_como_observacion_y_no_detiene_la_memoria() {
    let p = Proyecto::nuevo("resolucion");
    copiar_figura(&p);
    let g = con_capitulo(
        &p,
        &json!({"titulo": "Vigas", "contenido": [
            {"figura": {"ruta": "viga.png", "titulo": "Sección ancha", "ancho_cm": 16}},
            {"figura": {"ruta": "viga.png", "titulo": "Sección justa", "ancho_cm": 11}}
        ]}),
    );
    // 891 píxeles en 16 cm son 141 por pulgada; en 11 cm, 206.
    assert_eq!(
        g.observaciones,
        ["Capítulo «Vigas»: la figura «Sección ancha» (viga.png) se imprime a 141 puntos por pulgada, con sus 891 \
          píxeles de ancho en 16.0 cm; el mínimo es 200. Use una imagen de al menos 1260 píxeles de ancho o \
          imprímala más pequeña."]
    );
    assert_eq!(documento(&g).matches("<w:drawing>").count(), 2);
}

#[test]
fn varias_figuras_con_poca_resolucion_van_en_una_sola_observacion() {
    let p = Proyecto::nuevo("resolucion-varias");
    copiar_figura(&p);
    let g = con_capitulo(
        &p,
        &json!({"titulo": "Vigas", "contenido": [
            {"figura": {"ruta": "viga.png", "titulo": "Una", "ancho_cm": 16}},
            {"figura": {"ruta": "viga.png", "titulo": "Otra", "ancho_cm": 15}}
        ]}),
    );
    assert_eq!(
        g.observaciones,
        ["2 figuras se imprimen a menos de 200 puntos por pulgada. De cada una, su resolución y el ancho de imagen \
          que le hace falta: viga.png (141; 1260 píxeles), viga.png (151; 1182 píxeles)."]
    );
}

#[test]
fn un_texto_que_dice_que_cumple_no_detiene_la_memoria_pero_queda_en_las_observaciones() {
    let p = Proyecto::nuevo("afirma");
    let g = con_capitulo(
        &p,
        &json!({"titulo": "Vigas", "contenido": [
            {"parrafo": "La viga cumple con holgura."},
            {"parrafo": "El requisito por cumplir es el de 5.6."},
            {"tabla": {"titulo": "Estados", "encabezados": ["Viga", "Estado"], "filas": [["V-1", "CUMPLE"]]}}
        ]}),
    );
    let fin = " dice que cumple y el programa no lo comprobó; revise que siga siendo cierto.";
    assert_eq!(g.observaciones.len(), 2, "{:?}", g.observaciones);
    for (observacion, escrito) in g
        .observaciones
        .iter()
        .zip(["La viga cumple con holgura.", "CUMPLE"])
    {
        assert!(
            observacion.starts_with("c.json, capítulo «Vigas», bloque "),
            "{observacion}"
        );
        assert!(
            observacion.ends_with(&format!(": el texto «{escrito}»{fin}")),
            "{observacion}"
        );
    }
}

#[test]
fn los_archivos_se_toman_del_proyecto_y_no_del_directorio_de_trabajo() {
    // Los dos existen respecto del directorio en que corren las pruebas, y no en el proyecto.
    let (imagen, capitulo) = ("../ejemplos/capitulos/img/viga.png", "Cargo.toml");
    assert!(Path::new(imagen).is_file() && Path::new(capitulo).is_file());
    let p = Proyecto::nuevo("fuera");
    let texto = p.escribir(
        "t.json",
        &json!({"titulo": "Vigas", "contenido": ["Texto."]}),
    );
    let g = p
        .generar(json!({"capitulos": [texto], "portada": {"imagen": imagen}}))
        .unwrap();
    assert_eq!(
        g.observaciones,
        [format!(
            "No se encontró la imagen «{imagen}» indicada en memoria.json."
        )]
    );
    let error = p
        .generar(json!({"capitulos": [capitulo]}))
        .unwrap_err()
        .to_string();
    assert!(
        error.contains(
            "no se encontró el capítulo «Cargo.toml»; hay uno con ese nombre en el directorio de trabajo, que no \
             es la carpeta del proyecto y no se usa"
        ),
        "{error}"
    );
    // Una figura del capítulo tampoco sale de allí.
    let figura =
        json!({"titulo": "Vigas", "contenido": [{"figura": {"ruta": imagen, "titulo": "F"}}]});
    let g = p
        .generar(json!({"capitulos": [p.escribir("c.json", &figura)]}))
        .unwrap();
    assert_eq!(
        g.observaciones,
        [format!(
            "Capítulo «Vigas»: la imagen «{imagen}» de c.json no se encontró."
        )]
    );
}

#[test]
fn la_resolucion_minima_de_las_figuras_se_puede_declarar() {
    let p = Proyecto::nuevo("resolucion-declarada");
    copiar_figura(&p);
    let capitulo = json!({"titulo": "Vigas", "contenido": [
        {"figura": {"ruta": "viga.png", "titulo": "Sección ancha", "ancho_cm": 16}}
    ]});
    let archivo = p.escribir("c.json", &capitulo);
    // 141 puntos por pulgada bastan si se piden 120, y no si se piden 300.
    let con = |ppp: Value| p.generar(json!({"capitulos": [archivo], "ppp_minimo": ppp}));
    assert!(con(json!(120)).unwrap().observaciones.is_empty());
    let exigente = con(json!(300)).unwrap().observaciones.join("\n");
    assert!(
        exigente.contains("el mínimo es 300. Use una imagen de al menos 1890 píxeles"),
        "{exigente}"
    );
    for malo in [json!(0), json!(-200)] {
        let e = con(malo.clone()).map(|_| ()).unwrap_err().to_string();
        assert!(e.contains("ppp_minimo"), "{malo}: {e}");
    }
}
