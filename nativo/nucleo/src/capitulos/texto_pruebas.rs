use super::*;
use crate::capitulos::fuentes::Fuentes;
use crate::capitulos::numeros::Formato;
use crate::capitulos::pruebas::en_linea;

fn leer(plantilla: &str) -> (Vec<Tramo>, Vec<String>) {
    let f = Fuentes::de_ejemplo();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("aquí");
    let tramos = l.tramos(plantilla);
    (tramos, l.errores)
}

fn resumen(plantilla: &str) -> String {
    let (tramos, errores) = leer(plantilla);
    assert_eq!(errores, [] as [&str; 0], "{plantilla}");
    en_linea(&tramos)
}

#[test]
fn separa_negrita_cursiva_formulas_y_citas() {
    assert_eq!(
        resumen("Texto con **negrita**, *cursiva* y **las *dos* juntas**."),
        "[Texto con ][n:negrita][, ][c:cursiva][ y ][n:las ][nc:dos][n: juntas][.]"
    );
    assert_eq!(
        resumen(r"Donde $\alpha_c$ vale 0.17 según [[ec-vn]] y [[ fig:m3 ]]."),
        r"[Donde ][$\alpha_c$][ vale 0.17 según ][→ec-vn][ y ][→fig:m3][.]"
    );
    assert_eq!(resumen(""), "");
    assert_eq!(resumen("solo texto"), "[solo texto]");
}

#[test]
fn las_marcas_de_datos_entran_en_el_texto_y_en_las_formulas() {
    assert_eq!(
        resumen("El muro **{{m.M3.nombre}}** resiste ${{m.M3.phiVn|1}}\\ \\text{kN}$."),
        r"[El muro ][n:Muro norte][ resiste ][$1,462.2\ \text{kN}$][.]"
    );
    assert_eq!(resumen(r"$\sqrt{{{m.M3.fc}}}$"), r"[$\sqrt{28}$]");
}

#[test]
fn lo_que_viene_de_los_datos_no_se_toma_por_formato() {
    let f = Fuentes::de_prueba(&[(
        "d",
        serde_json::json!({"a": "2*3*4", "b": "**x**", "c": "$y$", "d": "[[z]]"}),
    )]);
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    let tramos = l.tramos("{{d.a}} {{d.b}} {{d.c}} {{d.d}}");
    assert_eq!(l.errores, [] as [&str; 0]);
    assert_eq!(tramos, [Tramo::texto("2*3*4 **x** $y$ [[z]]")]);
}

#[test]
fn un_asterisco_o_un_dolar_sueltos_son_texto() {
    for texto in [
        "1.2*D + 1.6*L",
        "a * b * c",
        "nota (*) al pie",
        "2**3",
        "cuesta RD$ 100 y US$ 200",
        "de $100 a $200",
        "un corchete [[ sin cerrar",
        "termina en *",
        "**sin cerrar",
        "ρ* y φ*",
    ] {
        assert_eq!(resumen(texto), format!("[{texto}]"));
    }
}

#[test]
fn la_barra_invertida_quita_el_formato() {
    assert_eq!(
        resumen(r"\*literal\* y \$5\$ y \[\[x]]"),
        "[*literal* y $5$ y [[x]]]"
    );
    assert_eq!(resumen(r"ruta C:\datos"), r"[ruta C:\datos]");
}

#[test]
fn baja_el_subindice_de_los_simbolos_que_declara_el_proyecto() {
    let f = Fuentes::de_ejemplo();
    let mut errores = Vec::new();
    let lista = ["S_DS".to_owned(), "V_n".to_owned()];
    let simbolos = crate::capitulos::simbolos::declarados(&lista, &mut errores);
    let mut l = Lector::nuevo(&f, Formato::default(), simbolos);
    assert_eq!(
        en_linea(&l.tramos("Con **SDS** de 0.54 g, φVn = {{m.M3.phiVn|0}} kN.")),
        "[Con ][n:S][n_:DS][ de 0.54 g, φV][_:n][ = 1,462 kN.]"
    );
    assert_eq!(en_linea(&l.texto_llano("SDS (g)")), "[S][_:DS][ (g)]");
    // Dentro de una fórmula manda la fórmula.
    assert_eq!(en_linea(&l.tramos("$SDS$")), "[$SDS$]");
    assert_eq!(l.errores, [] as [&str; 0]);
    // Sin símbolos declarados no se adivina ninguno.
    assert_eq!(resumen("SDS y Vn"), "[SDS y Vn]");
}

#[test]
fn una_formula_mal_escrita_dice_cual_y_donde() {
    let (tramos, errores) = leer(r"Sea $a + \foo$ y sigue.");
    assert_eq!(
        errores,
        [r"aquí: la fórmula «a + \foo» no se entiende: orden desconocida «\foo» (posición 5)"]
    );
    assert_eq!(tramos.len(), 2);
    let f = Fuentes::de_ejemplo();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("aquí");
    assert!(l.formula(r"\frac{a}{").is_none());
    assert!(l.formula("{{m.M9.x}}").is_none());
    assert!(l.formula(r"\phi V_n = {{m.M3.phiVn|1}}").is_some());
    assert_eq!(l.errores.len(), 2, "{:?}", l.errores);
    assert!(l.errores[0]
        .contains(r"la fórmula «\frac{a}{» no se entiende: esta llave no se cierra (posición 9)"));
}

#[test]
fn las_citas_quedan_registradas_para_comprobarlas() {
    let f = Fuentes::de_ejemplo();
    let mut l = Lector::nuevo(&f, Formato::default(), Vec::new());
    l.en("aquí");
    l.tramos("ver [[no-existe]]");
    l.comprobar_citas();
    assert_eq!(
        l.errores,
        ["aquí: [[no-existe]]: ningún bloque tiene esa clave"]
    );
}
