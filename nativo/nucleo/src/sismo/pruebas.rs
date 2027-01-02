//! El edificio inventado de `edificio_pruebas`, con las cuentas hechas a mano a la vista.

use serde_json::json;

use super::edificio_pruebas::{calculado, calcular_con, cerca, combo, igual, masa, reaccion};
use super::{EnDireccion, COMPLETO};

fn en(salida: &super::Salida, direccion: &str) -> EnDireccion {
    let hallada = salida.direcciones.iter().find(|d| d.direccion == direccion);
    hallada.expect("hay dos direcciones").clone()
}

#[test]
fn el_edificio_inventado_sale_completo_y_dice_de_que_modelo() {
    let s = calculado();
    assert_eq!(s.estado, COMPLETO, "{:?}", s.faltas);
    assert_eq!(s.modelo.archivo, "inventado.xlsx");
    assert_eq!(s.diseno.categoria_de_diseno_sismico.as_deref(), Some("D"));
    // Tabla 3: riesgo III → Ie = 1.25. Tabla 11, M-1: R = 4.5, Ω0 = 2.5 y Cd = 4.5.
    let d = &s.diseno;
    assert_eq!((d.ie, d.r, d.omega0, d.cd), (1.25, 4.5, 2.5, 4.5));
}

#[test]
fn el_espectro_sale_de_los_valores_adoptados_y_se_informan_los_del_mapa() {
    let s = calculado();
    // SDS = 2/3 × 1.2 × 0.90 = 0.72 g; SD1 = 2/3 × 1.8 × 0.30 = 0.36 g; Ts = 0.36/0.72 = 0.5 s.
    assert!(igual(s.sitio.parametros.sds, 0.72) && igual(s.sitio.parametros.sd1, 0.36));
    assert!(igual(s.sitio.parametros.ts, 0.5));
    assert_eq!((s.sitio.fa, s.sitio.fv), (1.2, 1.8));
    let ss = s.adoptados.iter().find(|a| a.dato == "Ss").unwrap();
    assert_eq!(ss.adoptado, 0.90);
    assert_eq!(ss.medido, Some(s.sitio.ubicacion.ss_mapa));
    assert_eq!(ss.motivo, "valor redondo para la prueba");
    assert!(s.adoptados.iter().any(|a| a.dato == "S1"));
}

#[test]
fn el_peso_sismico_es_la_suma_de_las_muertas_y_coincide_con_las_masas() {
    let s = calculado();
    // W = 14 000 (Dead) + 4 500 (SDL) = 18 500 kN.
    assert!(igual(s.peso.w_kn.unwrap(), 18_500.0));
    // Masas: 4 000 + 2 000 + 6 000 + 6 000 + 500 de la base = 18 500 kN.
    let suma = s.peso.suma_de_masas_kn.unwrap();
    assert!(igual(suma[0], 18_500.0) && igual(suma[1], 18_500.0));
    assert!(igual(s.peso.peso_en_la_base_kn.unwrap(), 500.0));
    assert!(s.peso.origen_del_peso_en_la_base.contains("«Base»"));
    let niveles: Vec<(&str, f64)> = s
        .peso
        .niveles
        .iter()
        .map(|n| (n.nombre.as_str(), n.altura_m))
        .collect();
    let esperados = [("Cubierta", 16.0), ("N3", 12.0), ("N2", 8.0), ("N1", 4.0)];
    assert_eq!(niveles, esperados);
    assert!(
        !s.avisos.iter().any(|a| a.contains("no concuerda")),
        "{:?}",
        s.avisos
    );
}

#[test]
fn el_periodo_aproximado_y_su_limite_salen_de_las_tablas_15_y_16() {
    let s = calculado();
    let t = s.periodo.as_ref().unwrap();
    // hn = 4 × 4 = 16 m. Tabla 16, demás sistemas: Ct = 0.0488 y x = 0.75.
    // Ta = 0.0488 × 16^0.75 = 0.0488 × 8 = 0.3904 s.
    assert_eq!((t.hn_m, t.ct, t.x), (16.0, 0.0488, 0.75));
    assert!(igual(t.ta_s, 0.3904));
    // Tabla 15 con SD1 = 0.36 ≥ 0.3: Cu = 1.4. Cu·Ta = 1.4 × 0.3904 = 0.54656 s.
    assert_eq!(t.cu, 1.4);
    assert!(igual(t.cu_ta_s, 0.546_56));
    assert_eq!(t.pasos[0].cita.numeral, "2.10.8.1.5");
    assert_eq!(t.pasos[0].cita.pagina_pdf, 75);
}

#[test]
fn en_x_rige_el_periodo_del_modelo_y_cs_sale_de_la_meseta() {
    let x = en(&calculado(), "X");
    let t = x.periodo.unwrap();
    // El modo 2 mueve el 75 % de la masa en X, con T = 0.30 s ≤ Cu·Ta = 0.54656 s.
    assert_eq!((t.modo, t.t_modelo_s, t.t_usado_s), (2, 0.30, 0.30));
    let c = x.cortante.unwrap();
    // T0 = 0.1 s < 0.30 s < Ts = 0.5 s: Sa = SDS = 0.72 g.
    // Cs = 0.72 × 1.25 / 4.5 = 0.2. Mínimo: 0.044 × 0.72 × 1.25 = 0.0396 (ecuación 23).
    assert!(igual(c.sa_g, 0.72) && igual(c.cs_calculado, 0.2) && igual(c.cs, 0.2));
    assert!(igual(c.cs_minimo_ec_23, 0.0396));
    assert_eq!(c.cs_minimo_ec_24, None);
    // Vb = 0.2 × 18 500 = 3 700 kN; sin los 500 kN de la base serían 0.2 × 18 000 = 3 600 kN.
    assert!(igual(c.v_kn, 3_700.0));
    assert!(igual(c.v_sin_el_peso_en_la_base_kn.unwrap(), 3_600.0));
}

#[test]
fn en_y_rige_el_limite_cu_ta_y_cs_baja_por_la_rama_descendente() {
    let y = en(&calculado(), "Y");
    let t = y.periodo.unwrap();
    // El modo 1 mueve el 70 % en Y, con T = 0.80 s > Cu·Ta: se usa 0.54656 s.
    assert_eq!((t.modo, t.t_modelo_s), (1, 0.80));
    assert!(igual(t.t_usado_s, 0.546_56));
    assert!(t.rige.contains("límite"));
    let c = y.cortante.unwrap();
    // 0.54656 s > Ts = 0.5 s: Sa = SD1/T = 0.36 / 0.54656 = 0.658665 g.
    // Cs = 0.658665 × 1.25 / 4.5 = 0.182963. Vb = 0.182963 × 18 500 = 3 384.81 kN.
    assert!(cerca(c.sa_g, 0.658_665, 1e-6));
    assert!(cerca(c.cs, 0.182_963, 1e-6));
    assert!(cerca(c.v_kn, 3_384.81, 0.01));
}

#[test]
fn el_reparto_en_x_con_k_igual_a_1() {
    let r = en(&calculado(), "X").reparto.unwrap();
    assert_eq!(r.k, 1.0);
    // w·h: 4 000×16 = 64 000; 2 000×12 = 24 000; 6 000×8 = 48 000; 6 000×4 = 24 000. Σ = 160 000.
    assert!(igual(r.suma_de_peso_por_altura, 160_000.0));
    // Cvx: 0.40, 0.15, 0.30 y 0.15. Fx = Cvx × 3 700: 1 480, 555, 1 110 y 555 kN.
    // Cortante de piso, acumulando de arriba abajo: 1 480, 2 035, 3 145 y 3 700 kN.
    // Vuelco al pie de cada piso: 1 480×4 = 5 920; +2 035×4 = 14 060; +3 145×4 = 26 640;
    // +3 700×4 = 41 440 kN·m, que es Σ F·h = 1 480×16 + 555×12 + 1 110×8 + 555×4.
    let esperado = [
        ("Cubierta", 0.40, 1_480.0, 1_480.0, 5_920.0),
        ("N3", 0.15, 555.0, 2_035.0, 14_060.0),
        ("N2", 0.30, 1_110.0, 3_145.0, 26_640.0),
        ("N1", 0.15, 555.0, 3_700.0, 41_440.0),
    ];
    assert_eq!(r.niveles.len(), esperado.len());
    for (f, (nivel, cvx, fuerza, cortante, vuelco)) in r.niveles.iter().zip(esperado) {
        assert_eq!(f.nivel, nivel);
        assert!(igual(f.cvx, cvx) && igual(f.fuerza_kn, fuerza), "{f:?}");
        assert!(igual(f.cortante_de_piso_kn, cortante), "{f:?}");
        assert!(igual(f.vuelco_al_pie_knm, vuelco), "{f:?}");
    }
    assert!(igual(r.vuelco_en_la_base_knm, 41_440.0));
    // La base no recibe fuerza y Vb la incluye: lo repartido es Vb entero.
    assert!(igual(r.v_repartido_kn, 3_700.0));
    assert!(r
        .peso_en_la_base
        .contains("incluye el peso del nivel de la base"));
}

#[test]
fn el_reparto_en_y_con_k_interpolado() {
    let r = en(&calculado(), "Y").reparto.unwrap();
    // k = 1 + (0.54656 − 0.5)/(2.5 − 0.5) = 1.02328.
    assert!(igual(r.k, 1.023_28));
    // w·h^k: 4 000×16^k = 68 267.17; 2 000×12^k = 25 429.31; 6 000×8^k = 50 380.81;
    // 6 000×4^k = 24 787.18. Σ = 168 864.48.
    assert!(cerca(r.suma_de_peso_por_altura, 168_864.48, 0.01));
    // Fx = Cvx × 3 384.81: 1 368.38, 509.72, 1 009.86 y 496.85 kN. Vuelco en la base: 38 077.0.
    let fuerzas = [1_368.38, 509.72, 1_009.86, 496.85];
    for (f, fuerza) in r.niveles.iter().zip(fuerzas) {
        assert!(cerca(f.fuerza_kn, fuerza, 0.01), "{f:?}");
    }
    assert!(cerca(r.vuelco_en_la_base_knm, 38_077.0, 0.1));
    let suma: f64 = r.niveles.iter().map(|f| f.fuerza_kn).sum();
    assert!(cerca(suma, 3_384.81, 0.01));
}

#[test]
fn el_factor_de_escala_es_solo_para_fuerzas_y_nunca_baja_de_1() {
    let s = calculado();
    let (x, y) = (en(&s, "X"), en(&s, "Y"));
    // X: Vb/Vt = 3 700 / 2 960 = 1.25. Y: 3 384.81 / 3 600 = 0.94 → 1.
    let fx = x.escala.unwrap();
    assert!(igual(fx.vu_kn, 2_960.0) && igual(fx.factor, 1.25));
    assert_eq!(fx.paso.cita.numeral, "2.10.8.2.1.6");
    assert!(igual(y.escala.unwrap().factor, 1.0));
    // S1 = 0.30 g < 0.6 g: las derivas no se escalan.
    let derivas = x.escala_de_derivas.unwrap();
    assert!(!derivas.aplica && derivas.factor == 1.0 && derivas.paso.is_none());
}

#[test]
fn con_s1_de_06_o_mas_rige_la_ecuacion_24_y_las_derivas_se_escalan() {
    let s = calcular_con(
        |p| p["sitio"]["s1"]["valor"] = json!(0.70),
        |e| {
            e.base
                .insert("SX".to_owned(), reaccion("Max", 1_500.0, 0.0, 0.0));
        },
    )
    .unwrap();
    let x = en(&s, "X");
    let c = x.cortante.unwrap();
    // Ecuación 24: 0.5 × 0.70 × 1.25 / 4.5 = 0.097222. No rige: Cs = 0.2 sigue siendo mayor.
    assert!(cerca(c.cs_minimo_ec_24.unwrap(), 0.097_222, 1e-6));
    assert!(igual(c.cs, 0.2));
    // Derivas: (0.5·S1·Ie/R)·W / Vt = 0.097222 × 18 500 / 1 500 = 1.19907.
    let derivas = x.escala_de_derivas.unwrap();
    assert!(
        derivas.aplica && cerca(derivas.factor, 1.199_07, 1e-5),
        "{derivas:?}"
    );
    assert_eq!(derivas.paso.unwrap().cita.numeral, "2.10.8.2.1.7");
}

#[test]
fn el_estatico_del_modelo_se_contrasta_con_el_cortante_calculado() {
    let s = calculado();
    // EX se cargó con 3 600 kN = 0.2 × (18 500 − 500); EY, con 3 384.8 kN = Vb completo.
    let ex = en(&s, "X").estatico.unwrap();
    assert!(igual(ex.v_kn, 3_600.0));
    assert_eq!(ex.concuerda_con, "Vb sin el peso del nivel de la base");
    assert_eq!(
        en(&s, "Y").estatico.unwrap().concuerda_con,
        "Vb con todo el peso sísmico"
    );
    let otro = calcular_con(
        |_| {},
        |e| {
            e.base
                .insert("EX".to_owned(), reaccion("", 3_000.0, 0.0, 0.0));
        },
    )
    .unwrap();
    assert_eq!(
        en(&otro, "X").estatico.unwrap().concuerda_con,
        "ninguno de los dos"
    );
    assert!(otro
        .avisos
        .iter()
        .any(|a| a.contains("«EX»") && a.contains("no concuerdan")));
}

#[test]
fn las_combinaciones_llevan_ev_rho_y_el_100_mas_30() {
    let s = calculado();
    let c = &s.combinaciones;
    // Ev = 0.2 × 0.72 = 0.144·D. Muerta: 1.2 + 0.144 = 1.344 y 0.9 − 0.144 = 0.756.
    assert!(igual(c.ev_sobre_d, 0.144));
    assert!(igual(c.muerta_con_ev_que_carga, 1.344));
    assert!(igual(c.muerta_con_ev_que_descarga, 0.756));
    // Categoría D sin demostrar 2.10.5.1.2: ρ = 1.3.
    assert_eq!(c.rho, Some(1.3));
    // SX: 1.3 × 1.25 = 1.625 y 0.3 × 1.625 = 0.4875; con Ω0, 2.5 × 1.25 = 3.125 y 0.9375.
    // SY: 1.3 × 1 = 1.3 y 0.39; con Ω0, 2.5 y 0.75.
    let sx = &c.casos[0];
    assert_eq!((sx.direccion, sx.caso.as_str()), ("X", "SX"));
    assert!(igual(sx.al_100, 1.625) && igual(sx.al_30, 0.4875));
    assert!(igual(sx.con_omega_al_100, 3.125) && igual(sx.con_omega_al_30, 0.9375));
    let sy = &c.casos[1];
    assert!(igual(sy.al_100, 1.3) && igual(sy.al_30, 0.39));
    assert_eq!(c.expresiones[0], "1.344·D + L ± (1.625·SX ± 0.39·SY)");
    assert_eq!(c.expresiones[3], "0.756·D ± (0.4875·SX ± 1.3·SY)");
}

#[test]
fn las_combinaciones_del_libro_se_contrastan_con_las_calculadas() {
    let s = calculado();
    let nombres: Vec<&str> = s
        .combinaciones
        .del_libro
        .iter()
        .map(|c| c.nombre.as_str())
        .collect();
    // «U1» no lleva sismo y no se mira.
    assert_eq!(nombres, ["U6 X", "U6 Y", "U7 X", "U7 Y"]);
    assert!(s.combinaciones.del_libro.iter().all(|c| c.concuerda));
    let lecturas: Vec<&str> = s
        .combinaciones
        .del_libro
        .iter()
        .filter_map(|c| c.lectura.as_deref())
        .collect();
    let esperadas = [
        "combinación 6, X al 100 %",
        "combinación 6, Y al 100 %",
        "combinación 7, X al 100 %",
        "combinación 7, Y al 100 %",
    ];
    assert_eq!(lecturas, esperadas);
    assert!(s.combinaciones.sin_cubrir_en_el_libro.is_empty());
    // Una combinación que olvida ρ en el sismo en X: 1.25 en vez de 1.625.
    let mala = calcular_con(
        |_| {},
        |e| {
            let terminos = [
                ("Dead", 1.344),
                ("SDL", 1.344),
                ("Live", 1.0),
                ("SX", 1.25),
                ("SY", 0.39),
            ];
            e.combos.insert("U6 sin ρ".to_owned(), combo(&terminos));
        },
    )
    .unwrap();
    let ultima = mala.combinaciones.del_libro.last().unwrap();
    assert!(!ultima.concuerda);
    // Corresponden 1.625 y 0.39 con X al 100 %, o 0.4875 y 1.3 con Y al 100 %.
    let razon = &ultima.desacuerdos[0];
    assert!(
        razon.contains("1.25 de «SX»") && razon.contains("1.625 y 0.39"),
        "{razon}"
    );
    assert!(
        mala.avisos.iter().any(|a| a.contains("U6 sin ρ")),
        "{:?}",
        mala.avisos
    );
}

#[test]
fn los_verificadores_que_ya_existen_corren_con_estos_numeros() {
    let s = calculado();
    // En X el espectral da menos que Vb: pide el factor 1.25. Las masas llegan al 90 %.
    assert_eq!(
        s.verificaciones["cortante_dinamico"]["veredicto"],
        "NO CUMPLE"
    );
    assert_eq!(s.verificaciones["masa_modal"]["veredicto"], "CUMPLE");
}

#[test]
fn un_piso_sin_masa_no_es_nivel_y_se_dice() {
    let s = calcular_con(
        |_| {},
        |e| {
            e.stories.insert(0, ("Azotea".to_owned(), 2.0));
            e.mass_story.insert(0, ("Azotea".to_owned(), 0.0, 0.0));
        },
    )
    .unwrap();
    assert_eq!(s.peso.pisos_sin_masa, ["Azotea"]);
    assert_eq!(s.peso.niveles.len(), 4);
    // hn medido pasa a 18 m: el piso vacío también cuenta en la altura del modelo.
    assert_eq!(s.periodo.unwrap().hn_m, 18.0);
}

#[test]
fn si_la_masa_del_modelo_no_es_la_de_las_muertas_se_avisa() {
    let s = calcular_con(
        |_| {},
        |e| {
            e.mass_story[0] = ("Cubierta".to_owned(), masa(4_150.0), masa(4_150.0));
        },
    )
    .unwrap();
    assert!(
        s.avisos
            .iter()
            .any(|a| a.contains("Revise la fuente de masa de ETABS")),
        "{:?}",
        s.avisos
    );
}
