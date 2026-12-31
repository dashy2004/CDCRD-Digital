use super::*;

fn sin_declarar(texto: &str) -> Result<Valor, String> {
    leer(texto, Declarado::default())
}

fn numero_de(v: &Valor, fila: &str, columna: &str) -> f64 {
    match v.buscar(&[fila, columna]) {
        Ok(Valor::Numero(x, _)) => *x,
        otro => panic!("{fila}.{columna}: {otro:?}"),
    }
}

#[test]
fn lee_punto_y_coma_con_coma_decimal() {
    let v = sin_declarar("\u{FEFF}viga;Mu (kN·m);b\r\nV-1;185,25;300\r\nV-2;-92,5;250\r\n\r\n")
        .unwrap();
    assert_eq!(numero_de(&v, "V-1", "Mu (kN·m)"), 185.25);
    assert_eq!(numero_de(&v, "V-2", "Mu (kN·m)"), -92.5);
    assert_eq!(numero_de(&v, "#2", "b"), 250.0);
    assert_eq!(
        v.buscar(&["V-1", "Mu (kN·m)"]),
        Ok(&Valor::Numero(185.25, "185.25".into()))
    );
}

#[test]
fn lee_comas_con_punto_decimal_y_comillas() {
    let v = sin_declarar(
        "muro,Vu,nota,vacia\nM-1,1180.5,\"dos, \"\"capas\"\"\",\n\"M-2\",9.5e2,\"línea uno\nlínea dos\",\n",
    )
    .unwrap();
    assert_eq!(numero_de(&v, "M-1", "Vu"), 1180.5);
    assert_eq!(numero_de(&v, "M-2", "Vu"), 950.0);
    assert_eq!(
        v.buscar(&["M-1", "nota"]),
        Ok(&Valor::Texto("dos, \"capas\"".into()))
    );
    assert_eq!(
        v.buscar(&["M-2", "nota"]),
        Ok(&Valor::Texto("línea uno\nlínea dos".into()))
    );
    assert_eq!(v.buscar(&["M-1", "vacia"]), Ok(&Valor::Vacio));
}

#[test]
fn lo_que_no_es_un_numero_queda_como_texto() {
    let v = sin_declarar("id;a;b;c;d;e\nx;12.05.2026;ø3/8;1e;NaN;inf\n").unwrap();
    for columna in ["a", "b", "c", "d", "e"] {
        assert!(
            matches!(v.buscar(&["x", columna]), Ok(Valor::Texto(_))),
            "{columna}"
        );
    }
}

#[test]
fn un_numero_que_se_lee_de_dos_maneras_es_un_error() {
    // Solo cifras con tres decimales: 1,250 puede ser mil doscientos cincuenta.
    let e = sin_declarar("id;x\na;1,250\nb;3,500\n").unwrap_err();
    assert!(e.contains("«1,250» (línea 2, columna «x»)"), "{e}");
    assert!(
        e.contains("puede ser 1250 o 1.250") && e.contains("datos_capitulos"),
        "{e}"
    );
    // Otra celda del mismo archivo deshace la duda.
    let v = sin_declarar("id;x\na;1,250\nb;0,125\nc;12,5\n").unwrap();
    assert_eq!(numero_de(&v, "a", "x"), 1.25);
    let v = sin_declarar("id,x\na,1.250\nb,0.5\n").unwrap();
    assert_eq!(numero_de(&v, "a", "x"), 1.25);
}

#[test]
fn los_miles_y_las_mezclas_piden_declarar_el_formato() {
    let miles = sin_declarar("id;x\na;1,234.5\n").unwrap_err();
    assert!(
        miles.contains("«1,234.5»") && miles.contains("separador de miles"),
        "{miles}"
    );
    assert!(sin_declarar("id;x\na;1.234.567\n")
        .unwrap_err()
        .contains("separador de miles"));
    let mezcla = sin_declarar("id;x;y\na;12,5;3.75\n").unwrap_err();
    assert!(
        mezcla.contains("mezcla la coma y el punto decimal"),
        "{mezcla}"
    );
    assert!(
        mezcla.contains("«12,5»") && mezcla.contains("«3.75»"),
        "{mezcla}"
    );
    let cruzado = sin_declarar("id;x;y\na;12,5;1.250\n").unwrap_err();
    assert!(
        cruzado.contains("«1.250»") && cruzado.contains("puede ser"),
        "{cruzado}"
    );
    let cruzado = sin_declarar("id;x;y\na;12.5;1,250\n").unwrap_err();
    assert!(cruzado.contains("«1,250»"), "{cruzado}");
}

#[test]
fn con_el_formato_declarado_ya_no_hay_duda() {
    let ingles = Declarado::de(".", ",").unwrap();
    let v = leer("id;x;y\na;1,234.5;1,250\nb;1,234,567;0.5\n", ingles).unwrap();
    assert_eq!(numero_de(&v, "a", "x"), 1234.5);
    assert_eq!(numero_de(&v, "a", "y"), 1250.0);
    assert_eq!(numero_de(&v, "b", "x"), 1_234_567.0);
    let espanol = Declarado::de(",", ".").unwrap();
    let v = leer("id;x;y\na;1.234,5;1,250\n", espanol).unwrap();
    assert_eq!(numero_de(&v, "a", "x"), 1234.5);
    assert_eq!(numero_de(&v, "a", "y"), 1.25);
    // Sin separador de miles declarado, un número agrupado no es un número.
    let solo_decimal = Declarado::de(",", "").unwrap();
    let v = leer("id;x;y\na;1.250;12,5\nb;12,34,5;1\n", solo_decimal).unwrap();
    assert_eq!(v.buscar(&["a", "x"]), Ok(&Valor::Texto("1.250".into())));
    assert_eq!(v.buscar(&["b", "x"]), Ok(&Valor::Texto("12,34,5".into())));
    // Un grupo de miles mal formado tampoco.
    let v = leer("id;x\na;12,34.5\n", ingles).unwrap();
    assert!(matches!(v.buscar(&["a", "x"]), Ok(Valor::Texto(_))));
}

#[test]
fn rechaza_una_declaracion_imposible() {
    assert!(Declarado::de(";", "").unwrap_err().contains("«;»"));
    assert!(Declarado::de("", ",")
        .unwrap_err()
        .contains("declare también el decimal"));
    assert!(Declarado::de(",", ",").unwrap_err().contains("los dos"));
    assert_eq!(Declarado::de("", "").unwrap(), Declarado::default());
}

#[test]
fn dice_que_falla_en_la_forma_del_archivo() {
    assert_eq!(sin_declarar(" \n\n").unwrap_err(), "está vacío");
    assert!(sin_declarar("a;;c\n1;2;3\n")
        .unwrap_err()
        .contains("la columna 2 no tiene nombre"));
    assert!(sin_declarar("a;b;a\n1;2;3\n")
        .unwrap_err()
        .contains("«a» está repetida"));
    let e = sin_declarar("a;b\n1;2\n\n3\n").unwrap_err();
    assert_eq!(e, "la línea 4 tiene 1 campos y el encabezado, 2");
    assert!(sin_declarar("a;b\n1;\"2\n")
        .unwrap_err()
        .contains("línea 2 no se cierran"));
    // Un encabezado sin separador y una fila con coma decimal: los campos no cuadran.
    assert!(sin_declarar("x\n1,5\n").unwrap_err().contains("2 campos"));
    // Solo el encabezado: una tabla sin filas.
    assert_eq!(sin_declarar("a;b\n").unwrap(), Valor::Lista(Vec::new()));
}
