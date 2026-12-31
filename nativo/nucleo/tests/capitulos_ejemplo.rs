//! El ejemplo de capítulos propios del repositorio, de principio a fin.

mod capitulos_comun;

use capitulos_comun::{capitulos, del_ejemplo, ejemplo, generar, parte, texto, texto_de};
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{leer_json, Datos};
use serde_json::Value;

#[test]
fn el_ejemplo_del_repositorio_sale_completo() {
    let g = del_ejemplo();
    let t = texto(&g);
    assert_eq!(
        capitulos(&g),
        [
            "1  Descripción del proyecto",
            "2  Cortante en los muros",
            "3  Flexión en las vigas",
            "4  Observaciones para revisión",
            "Anexo A  Tablas completas"
        ]
    );
    for esperado in [
        // Secciones, ecuaciones numeradas y citas con su artículo.
        "2.1  Regla del Código",
        "3.2.1  Deformación del acero",
        "#(2.2)",
        "En la ecuación (2.2), ",
        "La Figura 2.1 muestra las medidas",
        "El ejemplo aplica la ecuación (2.2) y la ecuación (2.3) con los datos",
        "La Tabla A.1 repite la comprobación del Ejemplo 2.1 en cada muro",
        "La Tabla 3.1 repite en cada viga la comprobación del Ejemplo 3.2.",
        "Con el resultado del Ejemplo 3.1, el factor de reducción es ϕ=0.90.",
        // Figuras con rótulo y fuente; la tabla larga se anuncia y va al anexo.
        "Figura 2.1  Muro en su plano: cortante, largo, altura y área del alma",
        "Fuente: Elaboración propia.",
        "La Tabla A.1, «Cortante de los muros, piso por piso», tiene 132 filas y va completa en el Anexo A.",
        "Tabla A.1  Cortante de los muros, piso por piso",
        "Tabla 3.1  Flexión de las vigas",
        // El ejemplo: cabecera, datos, pasos con sus números y veredicto.
        "Ejemplo 2.1. cortante del muro M-1 en el piso 1   5.11.12.6.2 y 5.11.12.6.3",
        "Cortante último, Vu|1,180.0|kN|",
        "3. Resistencia nominal con la ecuación (2.2). Se divide entre 1,000 para pasar de N a kN.",
        "=1,949.6\u{a0}kN",
        // Los paréntesis que crecen no son texto: Word los dibuja.
        "=0.75×min1,949.6,\u{a0}3,492.4=1,462.2\u{a0}kN",
        "Comprobación|Cortante último contra resistencia de diseño, Vu≤ϕVn:  1,180.0 ≤ 1,462.2 kN|CUMPLE|",
        "contra el del programa de diseño: 0.807 a mano y 0.810 guardado. Diferencia, 0.37 %; tolerancia, 1.0 %|COINCIDE|",
        "Comprobación|Sección controlada por tracción, εt≥εty+0.003:  0.0176 ≥ 0.0051|CUMPLE|",
        "=217.5\u{a0}kN·m",
        "Comprobación|Acero colocado contra el mínimo, As≥As,mín:  1,136 ≥ 540 mm²|CUMPLE|",
        // Las tablas, con su veredicto por fila.
        "V-3|300|600|540|1,136|226.0|217.5|1.039|NO CUMPLE|",
        "M-6|4|3.00|0.25|0.0025|1,150.7|1,096.6|1.049|NO CUMPLE|",
        "M-1|1|4.00|0.25|0.0025|1,180.0|1,462.2|0.807|CUMPLE|",
        // Las marcas de memoria.json y la trazabilidad.
        "Muro del ejemplo|M-1, de 4.00 m de largo y 0.25 m de espesor|",
        "Cortante en los muros|Capítulo propio|muros.json|",
        "Datos «mt»|Archivo de datos|muros.csv|",
        "CAPÍTULO PROVISIONAL",
    ] {
        assert!(t.contains(esperado), "falta «{esperado}» en:\n{t}");
    }
    // Nada queda sin cambiar ni sin numerar.
    assert!(
        !t.contains("{{") && !t.contains("[[") && !t.contains('\u{E000}'),
        "{t}"
    );
    assert_eq!(
        g.observaciones,
        [
            "El capítulo «Cortante en los muros» está marcado como provisional.",
            "Capítulo «Cortante en los muros», Tabla A.1 «Cortante de los muros, piso por piso»: 2 de sus 132 filas dan NO CUMPLE.",
            "Capítulo «Flexión en las vigas», Tabla 3.1 «Flexión de las vigas»: 1 de sus 10 filas dan NO CUMPLE.",
        ]
    );
}

#[test]
fn el_ejemplo_lleva_ecuaciones_nativas_figuras_e_indices() {
    let g = del_ejemplo();
    let xml = parte(&g.docx, "word/document.xml");
    // Siete ecuaciones numeradas, cada una con su número dentro de la propia ecuación.
    assert_eq!(
        xml.matches(r#"<m:eqArr><m:eqArrPr><m:maxDist m:val="1"/>"#)
            .count(),
        7
    );
    assert!(xml.matches("<m:oMathPara ").count() > 30);
    assert!(xml.contains("<m:rad>") && xml.contains("<m:f>") && xml.contains("<m:d>"));
    assert!(
        xml.contains(r#"<w:vertAlign w:val="subscript"/>"#),
        "símbolos declarados"
    );
    // Las dos figuras están incrustadas y los índices listan lo que hay.
    let relaciones = parte(&g.docx, "word/_rels/document.xml.rels");
    assert!(relaciones.contains("media/1.png") && relaciones.contains("media/2.png"));
    let t = texto_de(&xml);
    let indices = t.split("1  Descripción del proyecto").nth(1).unwrap();
    for esperado in [
        "Índice de figuras",
        "Figura 2.1  Muro en su plano",
        "Figura 3.1  Sección de la viga",
        "Índice de tablas",
        "Tabla 1.1  Materiales del proyecto",
        "Tabla 3.1  Flexión de las vigas",
        "Tabla A.1  Cortante de los muros, piso por piso",
    ] {
        assert!(indices.contains(esperado), "falta «{esperado}»");
    }
    assert!(t.contains(
        r#" TC "Figura 2.1  Muro en su plano: cortante, largo, altura y área del alma" \f F \l 1 "#
    ));
    assert!(xml.contains(r"TOC \h \z \f F") && xml.contains(r"TOC \h \z \f T"));
    // El encabezado repetido y las filas enteras de la tabla larga.
    assert!(xml.matches("<w:tblHeader/>").count() >= 3);
    // Las mismas entradas dan los mismos bytes.
    assert_eq!(g.docx, del_ejemplo().docx);
}

#[test]
fn la_entrega_academica_cambia_la_portada_y_quita_firmas_y_hoja_de_control() {
    let g = del_ejemplo();
    let t = texto(&g);
    for esperado in [
        "Preparado por",
        "Ana Pérez Marte   2021-0001",
        "Profesor: Ing. María Santos",
        "Universidad de Ejemplo · Escuela de Ingeniería Civil · Hormigón Armado II",
        "Contenido",
    ] {
        assert!(t.contains(esperado), "falta «{esperado}»");
    }
    for ausente in [
        "Hoja de control",
        "Firmas",
        "Registro de revisiones",
        "CODIA",
    ] {
        assert!(!t.contains(ausente), "sobra «{ausente}»");
    }
    let pie = texto_de(&parte(&g.docx, "word/footer1.xml"));
    assert!(pie.starts_with("Hormigón Armado II · Grupo 1"), "{pie}");
    let encabezado = texto_de(&parte(&g.docx, "word/header1.xml"));
    assert!(encabezado
        .contains("Edificio de ejemplo   |   Memoria de cálculos estructurales   |   Rev. A"));
    assert!(parte(&g.docx, "word/header1.xml").contains("BORRADOR"));
    // Puede conservar la hoja de control, siempre sin firmas.
    let mut cfg = Memoria::leer(&ejemplo().join("memoria.json")).unwrap();
    cfg.academica.hoja_de_control = true;
    let con_hoja = texto(&generar(&cfg, &Datos::default(), &ejemplo()).unwrap());
    assert!(con_hoja.contains("Hoja de control") && con_hoja.contains("Registro de revisiones"));
    assert!(!con_hoja.contains("Firmas"));
    // Y la entrega profesional de los mismos capítulos sigue con la suya.
    cfg.tipo_entrega.clear();
    let profesional = texto(&generar(&cfg, &Datos::default(), &ejemplo()).unwrap());
    assert!(profesional.contains("Hoja de control") && profesional.contains("Firmas"));
    assert!(!profesional.contains("Ana Pérez Marte"));
}

#[test]
fn los_numeros_del_ejemplo_salen_de_las_reglas_que_cita() {
    let dato = |archivo: &str| leer_json(&ejemplo().join("datos").join(archivo)).unwrap();
    let (m, v) = (dato("muro.json"), dato("viga.json"));
    let n = |de: &Value, clave: &str| de[clave].as_f64().unwrap_or_else(|| panic!("{clave}"));
    let cerca = |a: f64, b: f64| (a - b).abs() <= 1e-6 * b.abs().max(1.0);
    // Muro: 5.11.12.6.3 con αc = 0.17 para hw/ℓw ≥ 2, tope de 5.11.12.6.2 y φ = 0.75.
    let acv = n(&m, "h_m") * n(&m, "lw_m") * 1e6;
    assert!(n(&m, "hw_m") / n(&m, "lw_m") >= 2.0 && cerca(n(&m, "alfa_c"), 0.17));
    let raiz = n(&m, "fc_MPa").sqrt();
    let vn = (0.17 * n(&m, "lambda") * raiz + n(&m, "rho_t") * n(&m, "fyt_MPa")) * acv / 1000.0;
    let tope = 0.66 * raiz * acv / 1000.0;
    assert!(
        cerca(n(&m, "Acv_mm2"), acv)
            && cerca(n(&m, "Vn_kN"), vn)
            && cerca(n(&m, "Vn_max_kN"), tope)
    );
    assert!(cerca(n(&m, "phiVn_kN"), 0.75 * vn.min(tope)) && cerca(n(&m, "phi"), 0.75));
    assert!(cerca(n(&m, "uso"), n(&m, "Vu_kN") / n(&m, "phiVn_kN")));
    // Viga: bloque rectangular, β1 = 0.85 hasta 28 MPa, εt y acero mínimo de 5.9.15.1.
    let (a_s, fy, fc) = (n(&v, "As_mm2"), n(&v, "fy_MPa"), n(&v, "fc_MPa"));
    let (b, d) = (n(&v, "b_mm"), n(&v, "d_mm"));
    let a = a_s * fy / (0.85 * fc * b);
    let c = a / 0.85;
    assert!(fc <= 28.0 && cerca(n(&v, "beta1"), 0.85));
    assert!(cerca(n(&v, "a_mm"), a) && cerca(n(&v, "c_mm"), c));
    assert!(cerca(n(&v, "et"), 0.003 * (d - c) / c));
    assert!(cerca(n(&v, "et_limite"), fy / n(&v, "Es_MPa") + 0.003));
    let mn = a_s * fy * (d - a / 2.0) / 1e6;
    assert!(cerca(n(&v, "Mn_kNm"), mn) && cerca(n(&v, "phiMn_kNm"), 0.90 * mn));
    let minimos = (0.25 * fc.sqrt() / fy * b * d, 1.4 / fy * b * d);
    assert!(cerca(n(&v, "As_min_a_mm2"), minimos.0) && cerca(n(&v, "As_min_b_mm2"), minimos.1));
    assert!(cerca(n(&v, "As_min_mm2"), minimos.0.max(minimos.1)));
}
