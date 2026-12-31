//! Los bloques de ETABS: manifiesto, datos ya leídos, respaldo y proyecto. Datos inventados.

mod bloque_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;

use std::path::Path;

use bloque_comun::{escribir_fuentes, escribir_modelo, manifiesto, Carpeta};
use cdcrd_nucleo::bloques::{comprobar, leer_bloque, Bloque};
use cdcrd_nucleo::datos::{armar, fuentes_del_manifiesto, Datos, Lectura};
use cdcrd_nucleo::proyecto::Contenido;
use serde_json::{json, Value};

fn proyecto(carpeta: &Path) -> Contenido {
    let fuentes = fuentes_del_manifiesto(&manifiesto(carpeta)).unwrap();
    let sin_leer = Contenido {
        fuentes,
        ..Contenido::default()
    };
    Contenido {
        lectura: sin_leer.leer().unwrap(),
        ..sin_leer
    }
}

#[test]
fn el_manifiesto_une_el_modelo_con_sus_hojas() {
    let c = Carpeta::nueva("manifiesto");
    escribir_fuentes(&c.0);
    let datos = armar(&manifiesto(&c.0)).unwrap();
    let b = &datos.bloques[0];
    assert_eq!(b.nombre, "Bloque A");
    assert_eq!(b.etabs.stories.len(), 2);
    assert_eq!(b.espectro["uso"], "Oficinas");
    assert_eq!(b.tabla_espectro.len(), 4);
    assert_eq!(b.cuasi["total"], 1000.0);
    assert_eq!(b.art38.len(), 2);
    assert_eq!(b.art38[0].filas[0].rx2, Some(1.02));
}

#[test]
fn los_avisos_del_lector_llegan_con_el_nombre_del_bloque() {
    let c = Carpeta::nueva("avisos");
    escribir_fuentes(&c.0);
    escribir_modelo(&c.0, &etabs_comun::modelo()); // sin las tablas de muros
    let datos = armar(&manifiesto(&c.0)).unwrap();
    let propios = &datos.bloques[0].avisos;
    for aviso in propios {
        assert!(datos
            .avisos
            .contains(&format!("Bloque A: {}.", aviso.trim_end_matches('.'))));
    }
    assert_eq!(datos.avisos.len(), propios.len());
    assert!(!propios.is_empty());
}

#[test]
fn los_datos_vuelven_iguales_y_conservan_lo_que_no_se_usa() {
    let c = Carpeta::nueva("json");
    escribir_fuentes(&c.0);
    let datos = armar(&manifiesto(&c.0)).unwrap();
    let mut v = serde_json::to_value(&datos).unwrap();
    v["bloques"][0]["paginas"] = json!({"inicio": 3});
    v["bloques"][0]["cuasi"] = Value::Null;
    let leidos: Datos = serde_json::from_value(v.clone()).unwrap();
    assert!(leidos.bloques[0].cuasi.is_empty());
    let otra = serde_json::to_value(&leidos).unwrap();
    assert_eq!(otra["bloques"][0]["paginas"], json!({"inicio": 3}));
    assert_eq!(otra["bloques"][0]["etabs"], v["bloques"][0]["etabs"]);
}

#[test]
fn un_bloque_ya_leido_se_toma_de_su_json() {
    let c = Carpeta::nueva("bloques-json");
    escribir_fuentes(&c.0);
    let previo = armar(&manifiesto(&c.0)).unwrap().bloques.remove(0);
    let sin_nombre = Bloque {
        nombre: String::new(),
        ..previo
    };
    std::fs::write(
        c.0.join("Torre norte.json"),
        serde_json::to_string(&sin_nombre).unwrap(),
    )
    .unwrap();
    let man = c.escribir(
        "dos.json",
        r#"{"bloques_json": ["Torre norte.json"],
        "bloques": [{"etabs": "torre.EDB", "etabs_xlsx": "etabs.xlsx"}]}"#,
    );
    let datos = armar(&man).unwrap();
    let nombres: Vec<&str> = datos.bloques.iter().map(|b| b.nombre.as_str()).collect();
    assert_eq!(nombres, ["Torre norte", "Bloque 1"]);
    assert_eq!(datos.bloques[0].etabs, datos.bloques[1].etabs);

    c.escribir("Torre norte.json", r#"{"niveles": []}"#);
    let e = armar(&man).unwrap_err().to_string();
    assert!(e.contains("«etabs»"), "{e}");
}

#[test]
fn pedir_el_modelo_sin_su_libro_dice_como_exportarlo() {
    let c = Carpeta::nueva("edb");
    let man = c.escribir(
        "f.json",
        r#"{"bloques": [{"nombre": "Torre", "etabs": "torre.EDB"}]}"#,
    );
    let e = armar(&man).unwrap_err().to_string();
    for parte in ["«Torre»", "torre.EDB", "Export to Excel", "etabs_xlsx"] {
        assert!(e.contains(parte), "falta «{parte}»: {e}");
    }
}

#[test]
fn rechaza_los_bloques_que_no_se_pueden_escribir() {
    let c = Carpeta::nueva("rechaza");
    escribir_fuentes(&c.0);
    let bueno = armar(&manifiesto(&c.0)).unwrap().bloques.remove(0);
    let con = |cambio: fn(&mut Bloque)| {
        let mut b = bueno.clone();
        cambio(&mut b);
        b
    };
    for (bloques, motivo) in [
        (vec![con(|b| b.nombre = " ".into())], "sin nombre"),
        (
            vec![bueno.clone(), con(|b| b.nombre = "BLOQUE a".into())],
            "dos bloques",
        ),
        (vec![con(|b| b.etabs = Default::default())], "«etabs»"),
        (vec![con(|b| b.etabs.unidad_long = "ft".into())], "«ft»"),
    ] {
        let e = comprobar(&bloques).unwrap_err().to_string();
        assert!(e.contains(motivo), "{motivo}: {e}");
    }
    assert!(comprobar(&[bueno]).is_ok());
}

#[test]
fn el_proyecto_guarda_los_bloques_y_abre_sin_los_libros() {
    let c = Carpeta::nueva("proyecto");
    let otra = Carpeta::nueva("proyecto-destino");
    escribir_fuentes(&c.0);
    let p = proyecto(&c.0);
    let ruta = c.0.join("a.cdcrd");
    p.guardar(&ruta).unwrap();
    assert_eq!(Contenido::abrir(&ruta).unwrap(), p);
    let v: Value = serde_json::from_str(&std::fs::read_to_string(&ruta).unwrap()).unwrap();
    assert_eq!(v["version"], 3);
    assert_eq!(v["bloques"][0]["etabs_xlsx"], "etabs.xlsx");

    let movido = otra.0.join("a.cdcrd");
    std::fs::copy(&ruta, &movido).unwrap();
    let solo = Contenido::abrir(&movido).unwrap();
    let datos = solo.datos().unwrap().unwrap();
    let (guardado, usado) = (&p.lectura.bloques[0], &datos.bloques[0]);
    assert_eq!(usado.etabs, guardado.etabs);
    assert_eq!(usado.cuasi, guardado.cuasi);
    assert_eq!(usado.art38, guardado.art38);
    let respaldos = datos
        .avisos
        .iter()
        .filter(|a| a.contains("última lectura guardada"));
    assert_eq!(respaldos.count(), 3); // un libro cada uno: modelo, hojas y Art. 38

    // Volver a leer desde lo guardado no acumula los avisos.
    let relectura = Contenido {
        lectura: solo.leer().unwrap(),
        ..solo
    };
    assert_eq!(relectura.datos().unwrap().unwrap(), datos);
}

#[test]
fn avisa_de_lo_que_cambio_en_un_bloque() {
    let c = Carpeta::nueva("cambios");
    escribir_fuentes(&c.0);
    let p = proyecto(&c.0);
    assert_eq!(p.leer().unwrap().cambios(&p.lectura), None);
    let mut antes: Lectura = p.lectura.clone();
    antes.bloques[0].etabs.n_col = 77;
    let cambios = p.leer().unwrap().cambios(&antes).unwrap();
    assert!(cambios.contains("Bloque A"), "{cambios}");
}

#[test]
fn un_libro_danado_nombra_el_bloque() {
    let c = Carpeta::nueva("danado");
    escribir_fuentes(&c.0);
    c.escribir("etabs.xlsx", "no es un libro");
    let fuente = fuentes_del_manifiesto(&manifiesto(&c.0))
        .unwrap()
        .bloques
        .remove(0);
    let e = leer_bloque(&fuente).unwrap_err().to_string();
    assert!(e.contains("Bloque A") && e.contains("etabs.xlsx"), "{e}");
}

#[test]
fn un_libro_de_espectro_a_medias_se_avisa() {
    let c = Carpeta::nueva("a-medias");
    escribir_fuentes(&c.0);
    let man = manifiesto(&c.0);
    let completo = armar(&man).unwrap();
    assert!(!completo.avisos.join("\n").contains("libro de espectro"));
    hojas_comun::libros::escribir_libro(
        &c.0.join("hojas.xlsx"),
        &[("Cuasiestatico", bloque_comun::cuasiestatico())],
    );
    let datos = armar(&man).unwrap();
    let avisos = datos.avisos.join("\n");
    assert!(
        avisos.contains("Bloque A: el libro de espectro no trae la hoja de parámetros sísmicos"),
        "{avisos}"
    );
    // Leído de lo guardado no se repite.
    let p = proyecto(&c.0);
    std::fs::remove_file(c.0.join("etabs.xlsx")).unwrap();
    let datos = p.datos().unwrap().unwrap();
    let veces = datos
        .avisos
        .iter()
        .filter(|a| a.contains("no trae la hoja"));
    assert_eq!(veces.count(), 1);
}
