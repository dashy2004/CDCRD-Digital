//! Lo que halló la quinta revisión: casos de torsión de signo contrario, el piso suave con una
//! correa que se mueve sola, la losa declarada flexible y las combinaciones que quedaban
//! escondidas. Sobre el edificio inventado, con las cuentas a mano.

use serde_json::{json, Value};

use super::edificio_pruebas::{calculado, calcular_con, calcular_con_sismica, cerca, combo};
use super::pruebas_quinta::{con_el_caso_mc, con_torsion_del_techo_aparte, dos_casos, giro};
use super::{Salida, CUMPLE, HAY_QUE_DECIDIR, INCOMPLETO, NO_CUMPLE};
use crate::etabs::{Barra, Etabs, Punto, Sismica};

#[test]
fn dos_casos_de_torsion_de_sentido_contrario_suman_igual_que_alineados() {
    // El mismo techo con su torsión en «MC», pero con «MC» definido al revés: su torsor y sus
    // desplazamientos cambian de signo. El sentido de un caso es arbitrario: el CIT de la
    // cubierta sigue en (8 + 0.8 + 0.2) / 8 = 1.125, y no baja a (8 + 0.8 − 0.2) / 8 = 1.075.
    let al_reves = |g: &mut Sismica| {
        con_torsion_del_techo_aparte(g);
        for f in g.fuerzas_de_piso.iter_mut().filter(|f| f.caso == "MC") {
            f.t = -f.t;
        }
        for u in g.movimientos.de_caso.get_mut("MC").unwrap().values_mut() {
            *u = u.map(|x| -x);
        }
    };
    let alineados =
        calcular_con_sismica(dos_casos, con_el_caso_mc, con_torsion_del_techo_aparte).unwrap();
    let s = calcular_con_sismica(dos_casos, con_el_caso_mc, al_reves).unwrap();
    let de_mc = |s: &Salida| {
        let t = s.giro_y_derivas.torsion_accidental.as_ref().unwrap();
        t.otros.iter().find(|o| o.caso == "MC").unwrap().clone()
    };
    assert_eq!((de_mc(&alineados).sentido, de_mc(&s).sentido), (1.0, -1.0));
    assert!(cerca(de_mc(&s).factor[1], 1.0, 1e-9));
    for direccion in ["X", "Y"] {
        let (a, b) = (giro(&alineados, direccion), giro(&s, direccion));
        assert!(cerca(a.cit, b.cit, 1e-12), "{} y {}", a.cit, b.cit);
        assert_eq!(a.filas.len(), b.filas.len());
        for (fa, fb) in a.filas.iter().zip(&b.filas) {
            assert!(
                cerca(fa.cit, fb.cit, 1e-12),
                "{}: {} y {}",
                fa.nivel,
                fa.cit,
                fb.cit
            );
        }
        for (fa, fb) in a.de_cubierta.iter().zip(&b.de_cubierta) {
            assert!(cerca(fa.cit, fb.cit, 1e-12));
        }
    }
    let fila = giro(&s, "Y")
        .filas
        .iter()
        .find(|f| f.nivel == "Cubierta" && f.signo == "+");
    assert!(cerca(fila.unwrap().cit, 1.125, 1e-9));
    // Y las derivas, que suman la torsión de todos los casos.
    let mayor = |s: &Salida, k: usize| s.giro_y_derivas.derivas[k].mayor.clone().unwrap();
    for k in 0..2 {
        let (a, b) = (mayor(&alineados, k), mayor(&s, k));
        assert!(cerca(a.la_que_rige(), b.la_que_rige(), 1e-12));
    }
}

#[test]
fn un_piso_en_dos_casos_de_torsion_es_un_error_de_entrada() {
    let repetido = |p: &mut Value| {
        dos_casos(p);
        p["torsion_por_niveles"][0]["pisos"] = json!(["N1", "N2", "N3", "Cubierta", "Techo"]);
    };
    let e = calcular_con_sismica(repetido, con_el_caso_mc, con_torsion_del_techo_aparte);
    let e = e.unwrap_err().to_string();
    assert!(
        e.contains("«Techo»") && e.contains("«MT»") && e.contains("«MC»"),
        "{e}"
    );
}

/// En N2, una correa entre las vigas EF y GH con un nudo en el centro de la planta, que con los
/// dos estáticos y en el modo 1 se mueve 200 mm: veinte veces lo del nivel.
fn con_correa_en_n2(g: &mut Sismica) {
    let punto = Punto {
        x: 30.0,
        y: 10.0,
        z: 8.0,
        piso: "N2".to_owned(),
    };
    g.puntos.insert("CORREA".to_owned(), punto);
    for (nombre, otro) in [("correa 1", "E8"), ("correa 2", "H8")] {
        g.vigas.push(Barra {
            nombre: nombre.to_owned(),
            piso: "N2".to_owned(),
            i: otro.to_owned(),
            j: "CORREA".to_owned(),
            seccion: "V40x60".to_owned(),
        });
    }
    for (caso, nudos) in g.movimientos.de_caso.iter_mut() {
        let suyo = if matches!(caso.as_str(), "EX" | "EY") {
            [0.2, 0.2]
        } else {
            [0.0; 2]
        };
        nudos.insert("CORREA".to_owned(), suyo);
    }
    let modales = g.movimientos.modales.get_mut("Modal").unwrap();
    modales.insert(
        "CORREA".to_owned(),
        vec![[0.0, 0.01], [0.01, 0.0], [0.0; 2]],
    );
}

#[test]
fn la_rigidez_de_un_piso_sale_de_los_bordes_de_la_losa_y_una_correa_no_cuenta() {
    // Deriva de cada piso en Y: el promedio de los dos bordes extremos de la losa, cada nudo
    // medido desde el que tiene debajo, como en el CIT. N1: 4 mm. N2: 10 − 4 = 6 mm. N3, entre
    // núcleos: 6 − 4 = 2 mm. K = 3 384.80 / 4 = 846.20, 2 877.08 / 6 = 479.5133 y
    // 1 861.64 / 2 = 930.82 kN/mm. N2 frente a N3: 479.5133 / 930.82 = 0.515152.
    let base = calculado();
    let de = |s: &Salida, piso: &str| {
        let suya = s.irregularidades.rigideces.iter();
        suya.clone()
            .find(|k| k.piso == piso && k.direccion == "Y")
            .unwrap()
            .clone()
    };
    assert!(cerca(de(&base, "N1").rigidez_kn_mm, 846.20, 1e-6));
    assert!(cerca(de(&base, "N2").deriva_mm, 6.0, 1e-9));
    assert!(cerca(de(&base, "N2").rigidez_kn_mm, 479.513_333, 1e-6));
    assert!(cerca(de(&base, "N3").rigidez_kn_mm, 930.82, 1e-6));
    let con_correa = calcular_con_sismica(|_| {}, |_| {}, con_correa_en_n2).unwrap();
    assert_eq!(
        con_correa.irregularidades.rigideces,
        base.irregularidades.rigideces
    );
    let v1 = |s: &Salida| {
        let suya = s.irregularidades.verticales.iter().find(|i| i.id == "V-1");
        suya.unwrap().medido
    };
    assert!(
        cerca(v1(&base).unwrap(), 0.515_152, 1e-6),
        "{:?}",
        v1(&base)
    );
    assert_eq!(v1(&con_correa), v1(&base));
    // La deriva entre centros de masa tampoco se va con la correa.
    for k in 0..2 {
        let de_centros = |s: &Salida| s.giro_y_derivas.derivas[k].entre_centros_de_masa.clone();
        assert_eq!(de_centros(&con_correa), de_centros(&base));
    }
}

#[test]
fn una_losa_declarada_flexible_que_la_medida_respalda_conserva_su_cit_por_decidir() {
    // N2 con el estático en Y: puntas 10 mm y núcleos 40 mm. δMD = 30 mm, ΔPD = 10 mm: 3, que
    // pasa de 2. Declararla flexible en Y se acepta, pero tiene losa: su CIT no desaparece.
    let se_comba = |g: &mut Sismica| {
        let de_y = g.movimientos.de_caso.get_mut("EY").unwrap();
        for nudo in ["E8", "F8", "G8", "H8"] {
            de_y.insert(nudo.to_owned(), [0.0, 0.040]);
        }
    };
    let declarada = |p: &mut Value| {
        p["diafragmas"] = json!([{
            "pisos": ["N2"], "clase_y": "flexible", "motivo": "así se modeló"
        }]);
    };
    let s = calcular_con_sismica(declarada, |_| {}, se_comba).unwrap();
    let y = giro(&s, "Y");
    assert!(
        !y.filas.iter().any(|f| f.nivel == "N2"),
        "no entra en el CIT de las demás"
    );
    // Puntas de N2 sobre las de N1: 6 mm; la torsión añade 1.0 − 0.4 = 0.6 mm. CIT = 1.10.
    let suya = y
        .de_losa_flexible
        .iter()
        .find(|f| f.nivel == "N2" && f.signo == "+");
    assert!(cerca(suya.expect("se mide").cit, 1.10, 1e-9));
    let que = "Irregularidad torsional de la losa «N2», declarada flexible, en Y";
    let propia = s
        .comprobaciones
        .iter()
        .find(|c| c.que == que)
        .expect("se comprueba");
    assert_eq!(propia.veredicto, HAY_QUE_DECIDIR);
    assert!(propia.detalle.contains("1.1000"), "{}", propia.detalle);
    assert!(propia.detalle.contains("Si es flexible") && propia.detalle.contains("Si no lo es"));
    assert_eq!(s.estado, INCOMPLETO);
    assert!(s
        .faltas
        .iter()
        .any(|f| f.dato == "clase del diafragma de «N2» en Y"));
    // En X nadie la declara: sigue en el giro.
    assert!(giro(&s, "X").filas.iter().any(|f| f.nivel == "N2"));
}

fn de<'a>(s: &'a Salida, que: &str) -> &'a super::Comprobacion {
    let suya = s.comprobaciones.iter().find(|c| c.que == que);
    suya.unwrap_or_else(|| panic!("falta «{que}»"))
}

#[test]
fn una_pieza_mal_armada_se_lista_aunque_otra_combinacion_la_nombre() {
    // «MALA» lleva la muerta de la 6 y las dos direcciones al 30 %. «PADRE» la nombra con 0:
    // no la usa, así que «MALA» se juzga como cualquier otra.
    let mala = [
        ("Dead", 1.344),
        ("SDL", 1.344),
        ("Live", 1.0),
        ("SX", 0.4875),
        ("SY", 0.39),
    ];
    let con_factor_0 = |e: &mut Etabs| {
        e.combos.insert("MALA".to_owned(), combo(&mala));
        e.combos
            .insert("PADRE".to_owned(), combo(&[("MALA", 0.0), ("U6 X", 1.0)]));
    };
    let s = calcular_con(|_| {}, con_factor_0).unwrap();
    let suya = de(&s, "Combinaciones sísmicas");
    assert_eq!(suya.veredicto, NO_CUMPLE);
    assert!(suya.detalle.contains("«MALA»"), "{}", suya.detalle);
    // «PADRE» la completa con lo que le falta a SX, 1.625 − 0.4875 = 1.1375: ya abierta es la
    // 6 con X al 100 %. Cumple, y «MALA» se nombra en un aviso con quien la usa.
    let completada = |e: &mut Etabs| {
        e.combos.insert("MALA".to_owned(), combo(&mala));
        e.combos
            .insert("PADRE".to_owned(), combo(&[("MALA", 1.0), ("SX", 1.1375)]));
    };
    let s = calcular_con(|_| {}, completada).unwrap();
    assert_eq!(de(&s, "Combinaciones sísmicas").veredicto, CUMPLE);
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.contains("«MALA»") && a.contains("«PADRE»"));
    assert!(aviso.is_some(), "{:?}", s.avisos);
    // Una pieza que solo junta los casos del sismo, bien armada dentro de su padre, no avisa.
    assert!(!calculado()
        .avisos
        .iter()
        .any(|a| a.contains("dentro de sí")));
}

#[test]
fn el_escalado_reconoce_las_combinaciones_de_esfuerzos_admisibles() {
    // La 8: muerta 1 + 0.7 × 0.144 = 1.1008; SX 0.7 × 1.625 = 1.1375; SY 0.7 × 0.39 = 0.273.
    let con_la_8 = |e: &mut Etabs| {
        let terminos = [
            ("Dead", 1.1008),
            ("SDL", 1.1008),
            ("SX", 1.1375),
            ("SY", 0.273),
        ];
        e.combos.insert("A8 X".to_owned(), combo(&terminos));
    };
    let s = calcular_con(|_| {}, con_la_8).unwrap();
    let base = calculado();
    for que in [
        "Escalado del cortante dinámico en X",
        "Escalado del cortante dinámico en Y",
    ] {
        assert_eq!(
            de(&s, que).veredicto,
            de(&base, que).veredicto,
            "{}",
            de(&s, que).detalle
        );
        assert_eq!(de(&s, que).veredicto, CUMPLE);
    }
    // La 11, con Ω0 = 2.5: SX 0.7 × 2.5 × 1.25 = 2.1875 y SY, sin escala, 0.7 × 0.3 × 2.5 = 0.525.
    // No se contrasta: se dice en un aviso y no es un incumplimiento.
    let con_la_11 = |e: &mut Etabs| {
        let terminos = [
            ("Dead", 1.1008),
            ("SDL", 1.1008),
            ("SX", 2.1875),
            ("SY", 0.525),
        ];
        e.combos.insert("A11 X".to_owned(), combo(&terminos));
    };
    let s = calcular_con(|_| {}, con_la_11).unwrap();
    assert_eq!(de(&s, "Combinaciones sísmicas").veredicto, CUMPLE);
    assert_eq!(
        de(&s, "Escalado del cortante dinámico en X").veredicto,
        CUMPLE
    );
    let aviso = s
        .avisos
        .iter()
        .find(|a| a.contains("«A11 X»") && a.contains("no se reconoce"));
    assert!(aviso.is_some(), "{:?}", s.avisos);
}
