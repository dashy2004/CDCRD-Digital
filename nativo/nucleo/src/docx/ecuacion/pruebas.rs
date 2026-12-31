use super::*;

/// El XML sin la apariencia de cada tramo, para leerlo en las pruebas.
fn xml(fuente: &str) -> String {
    let e = Ecuacion::analizar(fuente).unwrap_or_else(|e| panic!("{fuente}: {e}"));
    limpiar(&e.en_linea(11.0, "000000"))
}

fn limpiar(xml: &str) -> String {
    let mut s = xml.replace(&format!(" {ESPACIO_DE_NOMBRES}"), "");
    while let Some(i) = s.find("<w:rPr>") {
        let fin = s[i..].find("</w:rPr>").unwrap() + i + "</w:rPr>".len();
        s.replace_range(i..fin, "");
    }
    s.replace("<m:ctrlPr></m:ctrlPr>", "")
        .replace(r#" xml:space="preserve""#, "")
}

fn falla(fuente: &str) -> ErrorDeEcuacion {
    Ecuacion::analizar(fuente).expect_err(fuente)
}

#[test]
fn escribe_fracciones_y_raices() {
    assert_eq!(
        xml(r"\frac{a}{2}"),
        "<m:oMath><m:f><m:fPr></m:fPr><m:num><m:r><m:t>a</m:t></m:r></m:num>\
         <m:den><m:r><m:t>2</m:t></m:r></m:den></m:f></m:oMath>"
    );
    let raiz = xml(r"\sqrt{f'_c}");
    assert!(raiz.contains(r#"<m:radPr><m:degHide m:val="1"/></m:radPr><m:deg></m:deg>"#));
    assert!(raiz.contains("<m:sSubSup>"), "{raiz}");
    let cubica = xml(r"\sqrt[3]{x}");
    assert!(cubica.contains("<m:radPr></m:radPr><m:deg><m:r><m:t>3</m:t></m:r></m:deg>"));
}

#[test]
fn combina_subindices_superindices_y_primas() {
    let esperado = "<m:sSubSup><m:sSubSupPr></m:sSubSupPr><m:e><m:r><m:t>f</m:t></m:r></m:e>\
                    <m:sub><m:r><m:t>c</m:t></m:r></m:sub><m:sup><m:r><m:t>′</m:t></m:r></m:sup></m:sSubSup>";
    assert!(xml("f'_c").contains(esperado));
    assert!(xml("f_c'").contains(esperado));
    assert!(xml("x^2_i").contains("<m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup>"));
    assert!(xml("x_i^2").contains("<m:sub><m:r><m:t>i</m:t></m:r></m:sub><m:sup>"));
    assert!(xml("f''^2").contains("<m:sup><m:r><m:t>′′2</m:t></m:r></m:sup>"));
    assert!(xml("A_{cv}").contains("<m:sub><m:r><m:t>cv</m:t></m:r></m:sub>"));
    // El índice se pega a la última letra o al número entero, no a todo lo anterior.
    assert!(xml("0.85f_c").starts_with("<m:oMath><m:r><m:t>0.85</m:t></m:r><m:sSub>"));
    assert!(xml("10^3").contains("<m:e><m:r><m:t>10</m:t></m:r></m:e>"));
    assert!(xml("{}_a").contains("<m:sSub><m:sSubPr></m:sSubPr><m:e></m:e>"));
}

#[test]
fn los_parentesis_crecen_con_lo_que_encierran() {
    let con_orden = xml(r"\left( \frac{a}{b} \right)");
    let sin_orden = xml(r"(\frac{a}{b})");
    assert_eq!(con_orden, sin_orden);
    assert!(con_orden
        .contains(r#"<m:d><m:dPr><m:begChr m:val="("/><m:endChr m:val=")"/></m:dPr><m:e><m:f>"#));
    assert!(xml(r"\left[ x \right]").contains(r#"<m:begChr m:val="["/><m:endChr m:val="]"/>"#));
    assert!(xml(r"\left| x \right|").contains(r#"<m:begChr m:val="|"/><m:endChr m:val="|"/>"#));
    assert!(xml(r"\left. x \right|").contains(r#"<m:begChr m:val=""/>"#));
    assert!(xml(r"\left\{ x \right\}").contains(r#"<m:begChr m:val="{"/><m:endChr m:val="}"/>"#));
    // Anidados y seguidos, como en una sustitución.
    let seguidos = xml("0.53(1.0)(25)((a))");
    assert_eq!(seguidos.matches("<m:d>").count(), 4);
}

#[test]
fn un_parentesis_suelto_no_es_un_error() {
    assert_eq!(
        xml("[0, 1)"),
        "<m:oMath><m:r><m:t>[0,1)</m:t></m:r></m:oMath>"
    );
    assert_eq!(xml("a)"), "<m:oMath><m:r><m:t>a)</m:t></m:r></m:oMath>");
    assert!(xml(r"\frac{(a}{b}").contains("<m:num><m:r><m:t>(a</m:t></m:r></m:num>"));
}

#[test]
fn cambia_letras_griegas_relaciones_y_operadores() {
    assert_eq!(
        xml(r"\phi V_n \geq V_u"),
        "<m:oMath><m:r><m:t>ϕ</m:t></m:r><m:sSub><m:sSubPr></m:sSubPr><m:e><m:r><m:t>V</m:t></m:r></m:e>\
         <m:sub><m:r><m:t>n</m:t></m:r></m:sub></m:sSub><m:r><m:t>≥</m:t></m:r><m:sSub><m:sSubPr></m:sSubPr>\
         <m:e><m:r><m:t>V</m:t></m:r></m:e><m:sub><m:r><m:t>u</m:t></m:r></m:sub></m:sSub></m:oMath>"
    );
    assert_eq!(
        xml(r"\alpha\beta\lambda\rho\varepsilon\Delta \le \ge \ne \pm \cdot \times \leq \neq"),
        "<m:oMath><m:r><m:t>αβλρεΔ≤≥≠±·×≤≠</m:t></m:r></m:oMath>"
    );
    // Los caracteres escritos directamente pasan igual, y el guion es un signo menos.
    assert_eq!(
        xml("a ≤ b - φ"),
        "<m:oMath><m:r><m:t>a≤b−φ</m:t></m:r></m:oMath>"
    );
}

#[test]
fn escribe_sumatorias_con_sus_limites_y_su_termino() {
    let suma = xml(r"\sum_{i=1}^{n} A_i d_i");
    assert!(suma.starts_with(
        r#"<m:oMath><m:nary><m:naryPr><m:chr m:val="∑"/><m:limLoc m:val="undOvr"/></m:naryPr><m:sub><m:r><m:t>i=1</m:t></m:r></m:sub><m:sup><m:r><m:t>n</m:t></m:r></m:sup><m:e><m:sSub>"#
    ), "{suma}");
    // Solo el primer término queda dentro de la sumatoria.
    assert!(suma.ends_with("</m:nary><m:sSub><m:sSubPr></m:sSubPr><m:e><m:r><m:t>d</m:t></m:r></m:e><m:sub><m:r><m:t>i</m:t></m:r></m:sub></m:sSub></m:oMath>"));
    let sin_limites = xml(r"\sum F = 0");
    assert!(sin_limites.contains(r#"<m:subHide m:val="1"/><m:supHide m:val="1"/>"#));
    assert!(
        sin_limites.contains("<m:e><m:r><m:t>F</m:t></m:r></m:e></m:nary><m:r><m:t>=0</m:t></m:r>")
    );
    assert!(xml(r"\int_0^L x").contains(r#"<m:limLoc m:val="subSup"/>"#));
}

#[test]
fn escribe_funciones_derechas_y_texto_corriente() {
    let minimo = xml(r"\min(a, b)");
    assert!(minimo.starts_with(
        r#"<m:oMath><m:func><m:funcPr></m:funcPr><m:fName><m:r><m:rPr><m:sty m:val="p"/></m:rPr><m:t>min</m:t></m:r></m:fName><m:e><m:d>"#
    ), "{minimo}");
    assert!(xml(r"\max_{i} V_i").contains("<m:limLow><m:limLowPr></m:limLowPr><m:e>"));
    assert!(xml(r"\phi = \min").ends_with("<m:e></m:e></m:func></m:oMath>"));
    assert!(xml(r"\sin^2 \theta").contains("<m:fName><m:sSup>"));
    assert_eq!(
        xml(r"120 \text{ kN·m} \,\mathrm{m²}"),
        "<m:oMath><m:r><m:t>120</m:t></m:r><m:r><m:rPr><m:nor/></m:rPr><m:t> kN·m</m:t></m:r>\
         <m:r><m:t>\u{2009}</m:t></m:r><m:r><m:rPr><m:nor/></m:rPr><m:t>m²</m:t></m:r></m:oMath>"
    );
    assert!(xml(r"\text{a {b} \} c}").contains("<m:t>a {b} } c</m:t>"));
    assert!(xml(r"\bar{y}").contains(r#"<m:bar><m:barPr><m:pos m:val="top"/></m:barPr>"#));
}

#[test]
fn respeta_los_espacios_pedidos_y_omite_los_demas() {
    assert_eq!(xml("a  b"), "<m:oMath><m:r><m:t>ab</m:t></m:r></m:oMath>");
    assert_eq!(
        xml(r"a\,b\;c\quad d\!e\ f"),
        "<m:oMath><m:r><m:t>a\u{2009}b\u{2005}c\u{2003}de\u{00A0}f</m:t></m:r></m:oMath>"
    );
}

#[test]
fn los_numeros_con_separadores_van_enteros() {
    assert_eq!(
        xml("1,949.6^2"),
        "<m:oMath><m:sSup><m:sSupPr></m:sSupPr><m:e><m:r><m:t>1,949.6</m:t></m:r></m:e>\
         <m:sup><m:r><m:t>2</m:t></m:r></m:sup></m:sSup></m:oMath>"
    );
    // «1, 2» son dos números: el exponente solo toca al segundo.
    assert!(xml("1, 2^3").starts_with("<m:oMath><m:r><m:t>1,</m:t></m:r><m:sSup>"));
    assert!(xml("x.").ends_with("<m:t>x.</m:t></m:r></m:oMath>"));
}

#[test]
fn una_orden_desconocida_dice_cual_y_donde() {
    let e = falla(r"a + \foo{b}");
    assert_eq!(
        (e.posicion, e.mensaje.as_str()),
        (5, "orden desconocida «\\foo»")
    );
    assert_eq!(e.to_string(), "orden desconocida «\\foo» (posición 5)");
    assert!(falla(r"\begin{matrix} a \end{matrix}")
        .mensaje
        .contains("«\\begin»"));
    assert!(falla(r"a \\ b").mensaje.contains("«\\\\»"));
    assert!(falla("a & b").mensaje.contains("matrices"));
    assert_eq!(falla("ab\\").posicion, 3);
}

#[test]
fn las_llaves_sin_cerrar_dicen_donde_se_abrieron() {
    for (fuente, posicion, parte) in [
        (r"\frac{a}{b", 9, "no se cierra"),
        (r"x_{ab", 3, "no se cierra"),
        (r"\text{kN", 6, "no se cierra"),
        ("a}", 2, "sin haberse abierto"),
        (r"\left( a", 1, "falta su \\right"),
        (r"{\left( a}", 2, "falta su \\right"),
        (r"a \right)", 3, "no tiene su \\left"),
        (r"\sqrt[3{x}", 6, "corchete"),
    ] {
        let e = falla(fuente);
        assert_eq!(e.posicion, posicion, "{fuente}: {e}");
        assert!(e.mensaje.contains(parte), "{fuente}: {e}");
    }
}

#[test]
fn lo_que_falta_tambien_es_un_error() {
    for (fuente, parte) in [
        (r"\frac{a}", "denominador"),
        (r"\frac", "numerador"),
        ("x^", "falta el exponente"),
        ("x_}", "falta el subíndice"),
        ("x_a_b", "dos subíndices"),
        ("x^a^b", "dos exponentes"),
        (r"\sqrt", "dentro de la raíz"),
        (r"\left x \right)", "después de \\left"),
        (r"\left( x \right", "después de \\right"),
        (r"\text kN", "entre llaves"),
    ] {
        let e = falla(fuente);
        assert!(e.mensaje.contains(parte), "{fuente}: {e}");
    }
}

#[test]
fn el_numero_va_a_la_derecha_dentro_de_la_misma_ecuacion() {
    let e = Ecuacion::analizar("a = b").unwrap();
    let bloque = limpiar(&e.en_bloque(11.0, "000000", Alineacion::Centro, Some("(3.1)")));
    assert_eq!(
        bloque,
        "<m:oMathPara><m:oMathParaPr><m:jc m:val=\"center\"/></m:oMathParaPr><m:oMath><m:eqArr>\
         <m:eqArrPr><m:maxDist m:val=\"1\"/></m:eqArrPr><m:e><m:r><m:t>a=b</m:t></m:r><m:r><m:t>#</m:t></m:r>\
         <m:r><m:rPr><m:nor/></m:rPr><m:t>(3.1)</m:t></m:r></m:e></m:eqArr></m:oMath></m:oMathPara>"
    );
    let sin_numero = e.en_bloque(9.0, "1F2933", Alineacion::Izquierda, None);
    assert!(sin_numero.contains(r#"<m:jc m:val="left"/>"#) && !sin_numero.contains("eqArr"));
    assert!(sin_numero.contains(r#"<w:color w:val="1F2933"/><w:sz w:val="18"/>"#));
    assert!(sin_numero.contains(ESPACIO_DE_NOMBRES));
}

#[test]
fn arma_el_renglon_del_resultado_con_la_unidad_como_texto() {
    let sustitucion = Ecuacion::analizar(r"\phi M_n = 0.90 \times 241.7").unwrap();
    let completa = sustitucion.con_resultado("217.5", "kN·m");
    let r = limpiar(&completa.en_linea(11.0, "000000"));
    assert!(
        r.starts_with("<m:oMath><m:r><m:t>ϕ</m:t></m:r><m:sSub>"),
        "{r}"
    );
    assert!(r.ends_with(
        "<m:r><m:t>=0.90×241.7=217.5</m:t></m:r><m:r><m:rPr><m:nor/></m:rPr><m:t>\u{00A0}kN·m</m:t></m:r></m:oMath>"
    ), "{r}");
    assert_eq!(
        completa.fuente(),
        r"\phi M_n = 0.90 \times 241.7 = 217.5 kN·m"
    );
    let sin_unidad = Ecuacion::analizar("x").unwrap().con_resultado("2", "");
    assert_eq!(
        limpiar(&sin_unidad.en_linea(11.0, "000000")),
        "<m:oMath><m:r><m:t>x=2</m:t></m:r></m:oMath>"
    );
    assert_eq!(sin_unidad.fuente(), "x = 2");
    let suelto = limpiar(&Ecuacion::valor("0.25", "kN/m²").en_linea(11.0, "000000"));
    assert!(suelto.contains("<m:t>\u{00A0}kN/m²</m:t>"), "{suelto}");
}

#[test]
fn escapa_lo_que_xml_no_admite() {
    assert!(xml("a < b").contains("<m:t>a&lt;b</m:t>"));
    assert!(xml(r"\text{A&B}").contains("<m:t>A&amp;B</m:t>"));
}
