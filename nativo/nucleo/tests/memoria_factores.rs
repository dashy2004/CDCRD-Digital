//! El factor de escala de un caso: multiplica lo leído una sola vez, solo donde el proyecto lo
//! declara, y el documento lo dice. Datos inventados.

mod bloque_comun;
mod documento_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;
mod nave_comun;

use bloque_comun::Carpeta;
use cdcrd_nucleo::bloques::{Casos, Papel};
use cdcrd_nucleo::datos::fuentes_del_manifiesto;
use cdcrd_nucleo::proyecto::Contenido;
use documento_comun::{generar, hay, texto};
use nave_comun::{asignados, datos, falla, manifiesto, nave};
use serde_json::{json, Value};

#[test]
fn el_documento_dice_que_factor_lleva_cada_caso() {
    let t = texto(&generar(&datos("factor-dicho", &nave(), &asignados())));
    hay(
        &t,
        &[
            "Factor de escala declarado en el proyecto: SX × 1.2500 y SY × 1.1000",
            "SX|Response Spectrum|100.00|7.50|0.00|",
        ],
    );
    assert!(!t.contains("sin escalar"), "{t}");
    assert!(!t.contains("ya escalados"), "{t}");
}

#[test]
fn sin_factor_el_documento_dice_sin_escalar() {
    let mut casos = asignados();
    casos["ex"] = json!("SX");
    casos["ey"] = json!(["SY"]);
    let t = texto(&generar(&datos("sin-factor", &nave(), &casos)));
    hay(
        &t,
        &[
            "sin escalar",
            "SX|Response Spectrum|80.00|6.00|0.00|",
            "N2|50.00|40.00|0.002000|0.003000|",
            "Nave|1|1,000|0.710|80.0|70.0|0.00200|0.00300|",
        ],
    );
    assert!(!t.contains("Factor de escala declarado"), "{t}");

    // Con factor en una sola dirección, la otra sigue como se leyó.
    casos["ex"] = json!({"caso": "SX", "factor": 2});
    let t = texto(&generar(&datos("un-factor", &nave(), &casos)));
    hay(
        &t,
        &[
            "SX × 2.0000",
            "sin escalar",
            "N2|100.00|40.00|0.004000|0.003000|",
        ],
    );
}

#[test]
fn el_factor_no_se_aplica_dos_veces() {
    // El mismo caso escrito dos veces, con el mismo factor, es un solo caso.
    let mut casos = asignados();
    casos["ex"] = json!([{"caso": "SX", "factor": 1.25}, {"caso": "sx", "factor": 1.25}, "SX"]);
    let t = texto(&generar(&datos("repetido", &nave(), &casos)));
    hay(
        &t,
        &[
            "SX|Response Spectrum|100.00|7.50|0.00|",
            "Vx por SX (ton)",
            "N2|62.50|44.00|0.002500|0.003300|",
        ],
    );
    // Con dos factores distintos no se sabe cuál vale.
    casos["ex"] = json!([{"caso": "SX", "factor": 1.25}, {"caso": "SX", "factor": 1.5}]);
    let e = falla("dos-factores", &nave(), &casos);
    for parte in ["«Nave»", "«SX»", "factor"] {
        assert!(e.contains(parte), "falta «{parte}»: {e}");
    }
}

#[test]
fn un_caso_estatico_solo_lleva_factor_si_se_declara() {
    let t = texto(&generar(&datos("estatico-igual", &nave(), &asignados())));
    hay(&t, &["EX|Linear Static|100.00|0.00|0.00|"]);
    let mut casos = asignados();
    casos["qx"] = json!({"caso": "EX", "factor": 2});
    casos["muerta"] = json!(["Dead", {"caso": "CM", "factor": 1.5}]);
    let t = texto(&generar(&datos("estatico-factor", &nave(), &casos)));
    hay(
        &t,
        &[
            "EX|Linear Static|200.00|0.00|0.00|",
            "EY|Linear Static|0.00|100.00|0.00|",
            "CM|Linear Static|0.00|0.00|150.00|",
            "Total carga muerta|Suma con signo|0.00|0.00|1,050.00|",
            "EX × 2.0000",
        ],
    );
}

#[test]
fn un_factor_que_no_es_un_numero_positivo_es_un_error() {
    for (nombre, factor) in [("cero", json!(0)), ("negativo", json!(-1.2))] {
        let mut casos = asignados();
        casos["ex"] = json!({"caso": "SX", "factor": factor});
        let e = falla(nombre, &nave(), &casos);
        assert!(e.contains("factor") && e.contains("SX"), "{e}");
    }
    let mut casos = asignados();
    casos["modal"] = json!({"caso": "MODAL", "factor": 1.1});
    let e = falla("modal-factor", &nave(), &casos);
    assert!(e.contains("«MODAL»") && e.contains("factor"), "{e}");
    let mut casos = asignados();
    casos["ex"] = json!({"caso": "SX", "escala": 1.1});
    let e = falla("clave-ajena", &nave(), &casos);
    assert!(e.contains("fuentes.json"), "{e}");
}

#[test]
fn el_proyecto_guarda_factores_y_papeles_nuevos() {
    let c = Carpeta::nueva("proyecto-factores");
    let fuentes = fuentes_del_manifiesto(&manifiesto(&c, &nave(), &asignados())).unwrap();
    let casos = &fuentes.bloques[0].casos;
    assert_eq!(casos.de(Papel::EspectralX), ["SX"]);
    assert_eq!(casos.de(Papel::Viento).len(), 6);
    assert_eq!(casos.ex[0].factor, Some(1.25));
    assert_eq!(casos.qx[0].factor, None);

    let ruta = c.0.join("a.cdcrd");
    let p = Contenido {
        fuentes,
        ..Contenido::default()
    };
    let p = Contenido {
        lectura: p.leer().unwrap(),
        ..p
    };
    p.guardar(&ruta).unwrap();
    assert_eq!(Contenido::abrir(&ruta).unwrap(), p);
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(v["version"], 5);
    let guardados = &v["bloques"][0]["casos"];
    assert_eq!(guardados["ex"], json!([{"caso": "SX", "factor": 1.25}]));
    assert_eq!(guardados["qx"], json!(["EX"]));
    assert_eq!(guardados["viento"][5], "W6");

    // Uno guardado antes, con los casos como texto o como lista, sigue abriendo.
    v["version"] = json!(4);
    v["bloques"][0]["casos"] = json!({"muerta": ["Dead", "CM"], "ex": "SX", "ey": ["SY"]});
    std::fs::write(&ruta, v.to_string()).unwrap();
    let viejo = Contenido::abrir(&ruta).unwrap();
    let casos: &Casos = &viejo.fuentes.bloques[0].casos;
    assert_eq!(casos.de(Papel::Muerta), ["Dead", "CM"]);
    assert_eq!(casos.de(Papel::EspectralY), ["SY"]);
    assert_eq!(casos.ex[0].factor, None);
    assert!(casos.de(Papel::TorsionAccidental).is_empty());
    viejo.guardar(&ruta).unwrap();
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(v["version"], 4);
}
