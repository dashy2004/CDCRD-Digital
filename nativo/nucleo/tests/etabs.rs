//! Lectura del libro de tablas que exporta ETABS y su paso al contrato de la memoria.

#[allow(dead_code)] // cada prueba usa una parte
mod etabs_comun;

use cdcrd_nucleo::etabs::{DisenoMuros, Etabs, Tablas};
use etabs_comun::{con_muros, falla, leer, libro, modelo, tabla, CORTANTE};
use serde_json::{json, Value};

fn casi(a: f64, b: f64) {
    assert!((a - b).abs() <= 1e-12 * b.abs().max(1.0), "{a} != {b}");
}

#[test]
fn definicion_en_toneladas_y_metros() {
    let (e, avisos) = leer(&modelo()).unwrap();
    assert_eq!(e.modelo, "Modelo de prueba");
    assert_eq!(e.archivo, "torre.xlsx");
    assert_eq!(e.version, "ETABS v23.3.0");
    assert_eq!(e.codigo_concreto, "ACI 318-19");
    assert_eq!(e.origen_diseno, "exportado de ETABS");
    assert_eq!(e.unidad_long, "m");
    assert_eq!(e.stories, [("N2".into(), 3.25), ("N1".into(), 3.7)]);
    assert_eq!(e.concretos, ["C280"]);
    casi(e.fc["C280"], 2800.0);
    let c1 = &e.frame["C1"];
    casi(c1.area, 0.16);
    casi(c1.i33, 0.002133);
    assert_eq!(
        (c1.m_j, c1.m_i33, c1.m_i22),
        (Some(1.0), Some(0.8), Some(0.8))
    );
    assert_eq!(e.frame["V3070"].m_i22, None); // celda vacía: sin dato, no cero
    assert_eq!((e.area[0].elem.as_str(), e.area[0].t), ("Shell-Thin", 0.15));
    assert_eq!(
        e.frame_en_uso,
        Some(vec!["C1".to_owned(), "V3070".to_owned()])
    );
    assert_eq!(e.patterns[0].sw, "1");
    assert_eq!(e.patterns[1].autoload, "User Coefficient");
    assert_eq!(e.tiene_viento, Some(false));
    assert_eq!(e.loadsets[1].0, "Comun"); // fila de continuación
    casi(e.loadsets[1].2, 0.4);
    assert_eq!(e.mass_source, [("Dead".into(), 1.0), ("Live".into(), 0.15)]);
    assert_eq!(e.combos["DConS1"].nota, "Muerta");
    assert_eq!(
        e.combos["DConS2"].terms,
        [("Dead".into(), 1.2), ("Live".into(), 1.6)]
    );
    assert!(
        avisos.iter().any(|a| a.contains("Pier Label Definitions")),
        "{avisos:?}"
    );
}

#[test]
fn resultados_en_toneladas() {
    let (e, _) = leer(&modelo()).unwrap();
    casi(e.mass_story[0].1, 100.0); // 980 665 kg son 100 tonf·s²/m
    let q = &e.auto_seis["Qx"];
    casi(q.c.unwrap(), 0.1);
    casi(q.w.unwrap(), 1000.0);
    casi(q.v.unwrap(), 100.0);
    casi(e.base["Dead"][0].fz, 1000.0);
    assert_eq!(
        (
            e.base["Dead"][0].step.as_str(),
            e.base["Ex"][0].step.as_str()
        ),
        ("", "Max")
    );
    assert_eq!(e.drift["N2|Ex|X"], 0.0034); // el máximo, en valor absoluto
    casi(e.shear["N2|Ex"][0], 200.0); // solo «Bottom»
    casi(e.shear["N2|Ex"][1], 10.0);
    let modos = serde_json::to_value(&e.modal).unwrap();
    assert_eq!(
        modos,
        json!([[1, 0.644, 0.65, 0.0, 0.0, 0.65, 0.0, 0.0, 0.0, 0.41, 0.001]])
    );
}

#[test]
fn diseno_agrupado_por_nivel_y_seccion() {
    let (e, _) = leer(&modelo()).unwrap();
    let c = &e.col["N2|C1"];
    assert_eq!(
        (c.n, c.pmm, c.combo.as_str(), c.warn),
        (2, 1.27, "DConS2", 1)
    );
    casi(c.area_acero, 0.0034);
    casi(c.acero_minimo, 0.0016);
    let v = &e.beam["N2|V3070"];
    assert_eq!((v.n, v.err), (1, 0));
    casi(v.superior, 0.0015);
    casi(v.inferior, 0.0006);
    casi(v.cortante, 0.0009);
    assert_eq!((e.n_col, e.n_beam, e.n_joint), (2, 1, 3));
}

#[test]
fn nudo_que_excede_sin_valor() {
    let (e, _) = leer(&modelo()).unwrap();
    let j = &e.joint["N2"];
    assert_eq!(
        (j.n, j.bc_gt1, j.bc_sin_valor, j.sin_bc, j.err),
        (3, 1, 1, 1, 1)
    );
    assert_eq!((j.bc, j.js, j.js_gt1), (0.92, 1.05, 1));
    // El mensaje pegado dos veces cuenta una.
    let msgs: Vec<_> = e.msgs.iter().map(|(k, n)| (k.as_str(), *n)).collect();
    assert_eq!(
        msgs,
        [
            ("col: Capacity ratio exceeds limit", 1),
            ("nudo: Beam/Column capacity ratio exceeds limit", 1)
        ]
    );
}

#[test]
fn muros_por_pila() {
    let (e, avisos) = leer(&con_muros()).unwrap();
    let m = e.muros.unwrap();
    assert_eq!(m.pilas_definidas, ["MH1", "MH2", "MH3", "P1"]);
    assert_eq!(m.sin_pila, 1); // el área 42 lleva «None»
    let DisenoMuros::Disenado(d) = m.diseno else {
        panic!("sin diseño")
    };
    assert_eq!(d.codigo, "ACI 318-19");
    assert_eq!(d.combinaciones, ["DWal1"]);
    assert_eq!(d.preferencias["RebarMat"], "A615"); // las del código del resumen
    assert_eq!(
        (d.preferencias["R"].as_str(), d.preferencias["Cd"].as_str()),
        ("5", "4.75")
    );
    assert_eq!(
        (d.sin_diseno, d.sin_asignar),
        (vec!["MH3".into()], vec!["P1".into()])
    );
    let p = &d.pilas["MH1"];
    assert_eq!(
        (p.dc, p.dc_nivel.as_str(), p.tramos, p.niveles, p.estaciones),
        (Some(0.407), "N1", 2, 2, 2)
    );
    assert_eq!((p.cortante, p.zona_borde), (1, 1));
    assert_eq!(p.mensajes["Delta_ns exceeds limit"], 1);
    assert!(!p.mensajes.contains_key(CORTANTE));
    casi(p.av, 0.0022);
    let u = &d.pilas["MH2"];
    assert_eq!(
        (u.dc, u.rho_req, u.rho_act, u.tipos.len()),
        (None, Some(0.4), Some(0.35), 1)
    );
    // Solo el del nudo que ETABS no verificó.
    assert!(
        avisos.len() == 1 && avisos[0].contains("nudos"),
        "{avisos:?}"
    );
}

#[test]
fn sin_tabla_de_muros_queda_el_motivo() {
    let mut hojas = con_muros();
    hojas.retain(|(n, _)| !n.starts_with("Shear Wall Pier"));
    let m = leer(&hojas).unwrap().0.muros.unwrap();
    let DisenoMuros::SinDiseno { motivo } = &m.diseno else {
        panic!("con diseño")
    };
    assert!(
        motivo.contains("Shear Wall Pier Design Summary"),
        "{motivo}"
    );
    let v = serde_json::to_value(&m).unwrap();
    assert_eq!(v["estado"], "sin diseño");
    assert_eq!(v["sin_pila"], 1);
}

#[test]
fn muros_compuestos_no_se_toman_por_concreto() {
    let mut hojas = con_muros();
    for (nombre, _) in &mut hojas {
        if nombre.starts_with("Shear Wall Pier") {
            *nombre = "Shear Wall Pier Design Summary - AISC 360-22 Composite";
        }
    }
    let (e, avisos) = leer(&hojas).unwrap();
    assert!(matches!(
        e.muros.unwrap().diseno,
        DisenoMuros::SinDiseno { .. }
    ));
    assert!(avisos.iter().any(|a| a.contains("Composite")), "{avisos:?}");
}

#[test]
fn modelo_sin_pilas_no_trae_muros() {
    let (e, _) = leer(&modelo()).unwrap();
    assert!(e.muros.is_none());
    assert_eq!(serde_json::to_value(&e).unwrap()["muros"], Value::Null);
}

#[test]
fn preferencias_con_el_codigo_escrito_de_otra_forma() {
    // Para algunos códigos CSI no lo escribe igual en las dos tablas.
    let mut hojas = con_muros();
    for (nombre, _) in &mut hojas {
        match *nombre {
            "Shear Wall Pier Design Summary - ACI 318-19" => {
                *nombre = "Shear Wall Pier Design Summary - CSA A23-3-19";
            }
            "Shear Wall Design Preferences - ACI 318-19" => {
                *nombre = "Shear Wall Design Preferences - CSA A233-19";
            }
            _ => {}
        }
    }
    let m = leer(&hojas).unwrap().0.muros.unwrap();
    let DisenoMuros::Disenado(d) = m.diseno else {
        panic!("sin diseño")
    };
    assert_eq!(d.preferencias["RebarMat"], "A615");
    // En ese código «Ductility Type» es otro campo.
    assert!(!d.preferencias.contains_key("Ductility"));
}

#[test]
fn cabeceras_con_la_clave_de_la_api() {
    let mut hojas = con_muros();
    for (nombre, claves) in [
        ("Story Definitions", json!(["Tower", "Story", "Height"])),
        (
            "Story Drifts",
            json!(["Story", "OutputCase", "Direction", "Drift"]),
        ),
        (
            "Load Pattern Definitions - Auto Seismic - User Coefficient",
            json!(["Name", "C", "WeightUsed", "BaseShear"]),
        ),
        (
            "Area Assignments - Pier Labels",
            json!(["Story", "UniqueName", "PierName"]),
        ),
    ] {
        tabla(&mut hojas, nombre)[0] = claves;
    }
    assert_eq!(leer(&hojas).unwrap().0, leer(&con_muros()).unwrap().0);
}

#[test]
fn otra_hoja_y_otro_programa() {
    let mut hojas = modelo();
    tabla(&mut hojas, "Program Control")[2][0] = json!("SAFE");
    assert!(falla(&hojas).contains("SAFE"));

    let mut con_notas = libro(&modelo());
    con_notas.insertar("Notas".into(), vec![vec!["apuntes".into()]]);
    let tablas = Tablas::de_libro(&con_notas, "x.xlsx").unwrap();
    assert!(tablas.avisos().iter().any(|a| a.contains("Notas")));
    let vacio = Tablas::de_libro(&Default::default(), "x.xlsx").unwrap_err();
    assert!(vacio.to_string().contains("TABLE:"));
}

#[test]
fn sin_nombre_de_modelo_vale_el_del_archivo() {
    let mut hojas = modelo();
    hojas.retain(|(n, _)| *n != "Project Information" && *n != "Program Control");
    let (e, _) = leer(&hojas).unwrap();
    assert_eq!((e.modelo.as_str(), e.version.as_str()), ("torre", "ETABS"));
}

#[test]
fn faltan_tablas_opcionales() {
    let mut hojas = con_muros();
    hojas.retain(|(n, _)| {
        !n.starts_with("Concrete")
            && !n.contains("Assignments")
            && !n.starts_with("Shear Wall Design")
    });
    let (e, avisos) = leer(&hojas).unwrap();
    assert_eq!((e.n_col, e.n_beam, e.n_joint, e.msgs.len()), (0, 0, 0, 0));
    assert_eq!((e.frame_en_uso, e.area_en_uso), (None, None));
    let todos = avisos.join("\n");
    for t in [
        "Concrete Beam Design Summary",
        "Frame Assignments - Section Properties",
        "Area Assignments - Pier Labels",
        "Shear Wall Design Preferences",
    ] {
        assert!(todos.contains(t), "falta «{t}» en: {todos}");
    }
}

#[test]
fn ida_y_vuelta_por_json() {
    let (e, _) = leer(&con_muros()).unwrap();
    let texto = serde_json::to_string(&e).unwrap();
    assert_eq!(serde_json::from_str::<Etabs>(&texto).unwrap(), e);
    // Un data.json antiguo no trae todas las claves; la ausencia no es un «no».
    let viejo: Etabs = serde_json::from_value(json!({
        "modelo": "m", "unidad_long": "mm", "otra": 1,
        "frame": {"C1": {"mat": "C", "shape": "Concrete Rectangular", "A": 1, "I33": 2, "I22": 2}},
        "joint": {"N1": {"n": 1, "bc": 0.0, "js": 0.0, "bc_gt1": 0, "js_gt1": 0, "err": 0}},
        "muros": {"estado": "sin diseño", "motivo": "x", "pilas_definidas": ["P1"], "sin_pila": 0}
    }))
    .unwrap();
    assert_eq!((viejo.tiene_viento, viejo.frame_en_uso), (None, None));
    assert_eq!(
        (viejo.frame["C1"].m_j, viejo.joint["N1"].bc_sin_valor),
        (None, 0)
    );
}
