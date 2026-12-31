use super::*;

fn tabla(filas: usize) -> Tabla {
    let fila = |i: usize| {
        Fila::nueva(vec![Celda::nueva(
            Parrafo::nuevo().texto(&format!("f{i}")),
            4.0,
        )])
    };
    let mut todas = vec![fila(0).encabezado()];
    todas.extend((1..filas).map(fila));
    Tabla::nueva(todas)
}

/// Por cada fila, si se mantiene con la siguiente.
fn encadenadas(t: &Tabla) -> Vec<bool> {
    t.xml()
        .split("<w:tr>")
        .skip(1)
        .map(|f| f.contains("<w:keepNext/>"))
        .collect()
}

#[test]
fn una_tabla_corta_va_entera_y_una_larga_solo_encadena_su_comienzo() {
    assert_eq!(encadenadas(&tabla(4)), [true, true, true, false]);
    let larga = encadenadas(&tabla(20));
    assert_eq!(larga.iter().filter(|c| **c).count(), 3);
    assert!(larga[..3].iter().all(|c| *c));
    assert!(encadenadas(&tabla(20).entera())[..19].iter().all(|c| *c));
}

#[test]
fn una_tabla_partible_solo_encadena_el_comienzo_y_las_dos_ultimas_filas() {
    let filas = encadenadas(&tabla(9).partible());
    assert_eq!(
        filas,
        [true, true, false, false, false, false, false, true, false]
    );
    // Con pocas filas no hay nada que soltar, y con una sola no se encadena a lo que siga.
    assert_eq!(encadenadas(&tabla(3).partible()), [true, true, false]);
    assert_eq!(encadenadas(&tabla(1).partible()), [false]);
}

#[test]
fn ninguna_fila_se_parte_y_el_encabezado_se_repite_en_cada_pagina() {
    let xml = tabla(9).partible().xml();
    assert_eq!(xml.matches("<w:cantSplit/>").count(), 9);
    assert_eq!(xml.matches("<w:tblHeader/>").count(), 1);
    assert!(xml.find("<w:tblHeader/>") < xml.find("f1"));
}
