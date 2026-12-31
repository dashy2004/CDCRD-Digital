//! Lectura del sistema de demostración de 27 losas y de listados dañados a propósito.

use std::path::{Path, PathBuf};

use cdcrd_nucleo::datos::{armar, Datos, FuenteNivel, Fuentes, Lectura};
use cdcrd_nucleo::losas::{completar, interpretar_dl, interpretar_txt, nivel};

fn ejemplo(archivo: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../calculo/memoria-diseno/ejemplo")
        .join(archivo)
}

const LISTADO: &str = "\
SISTEMA DE LOSAS : PRUEBA
CÁLCULO DE MOMENTOS
1 60 1.550 25.0 4.000 7.800 1.603 0.422 1.933 1.343
2 52 1.470 25.0 7.200 7.800 2.539 2.274 3.885 4.413
ARMADURAS SEGÚN \"X\"
1 21.75 1.603 4.500 ø3/8\" @ 15 cm 4.733
2 21.75 2.539 4.500 4.733
ARMADURAS SEGÚN \"Y\"
1 21.75 0.422 4.500 ø3/8\" @ 15 cm 4.733
2 21.75 2.274 4.500 ø3/8\" @ 15 cm 4.733
ARMADURAS SEGÚN \"X\" SOBRE LOS APOYOS
1- 2 1.933 3.885 2.909 21.75 4.500 2.367 2.367 0.000 ø3/8\" @ 30 cm
ARMADURAS SEGÚN \"Y\" SOBRE LOS APOYOS
";

#[test]
fn lee_completo_el_sistema_de_demostracion() {
    let nv = nivel(
        "Demo",
        &ejemplo("sistema_demo_27_losas.TXT"),
        Some(&ejemplo("sistema_demo_27_losas.DL")),
    )
    .unwrap();
    assert_eq!(nv.mom.len(), 27);
    assert_eq!((nv.ax.len(), nv.ay.len(), nv.esp.len()), (27, 27, 27));
    assert!(!nv.apx.is_empty() && !nv.apy.is_empty());
    assert_eq!(nv.sin_leer, Vec::<String>::new());
    assert_eq!(nv.avisos, Vec::<String>::new());
    assert_eq!(nv.mom[&2].msy, "4.413");
    assert_eq!(nv.meta.version.as_deref(), Some("5.20"));
    assert_eq!(nv.meta.fc.as_deref(), Some("210"));
}

#[test]
fn lee_cada_seccion() {
    let nv = interpretar_txt("N1", "a.TXT", LISTADO);
    assert_eq!(nv.mom.len(), 2);
    assert_eq!(nv.ax[&1].barra, "ø3/8\" @ 15 cm");
    assert_eq!(nv.ax[&2].barra, "—");
    assert_eq!((nv.apx[0].i, nv.apx[0].j), (1, 2));
    assert_eq!(nv.apx[0].acero_adicional, "0.000");
    assert!(nv.avisos.is_empty() && nv.sin_leer.is_empty());
}

#[test]
fn una_fila_ilegible_se_reporta() {
    let nv = interpretar_txt(
        "N1",
        "a.TXT",
        &LISTADO.replace("2 52 1.470 25.0", "2 52 1.470 ****"),
    );
    assert_eq!(nv.mom.len(), 1);
    assert_eq!(nv.sin_leer.len(), 1);
    assert!(nv.sin_leer[0].starts_with("2 52"));
}

#[test]
fn una_losa_repetida_no_pisa_a_la_primera() {
    let repetida = LISTADO.replace(
        "ARMADURAS SEGÚN \"X\"\n1",
        "1 60 9.999 25.0 4.000 7.800 1.603 0.422 1.933 1.343\nARMADURAS SEGÚN \"X\"\n1",
    );
    let nv = interpretar_txt("N1", "a.TXT", &repetida);
    assert_eq!(nv.mom[&1].q, "1.550");
    assert!(nv.sin_leer[0].starts_with("losa 1 repetida en mom"));
}

#[test]
fn avisa_de_losas_sin_armadura_y_de_listados_vacios() {
    let nv = interpretar_txt(
        "N1",
        "a.TXT",
        &LISTADO.replace("2 21.75 2.274", "x 21.75 2.274"),
    );
    assert_eq!(
        nv.avisos,
        ["losas con momentos pero sin fila de armaduras según \"Y\": 2"]
    );
    let vacio = interpretar_txt("N1", "a.TXT", "nada");
    assert_eq!(vacio.avisos.len(), 1);
}

#[test]
fn cruza_el_listado_con_el_archivo_de_datos() {
    let dl = interpretar_dl(
        "$ comentario\nPRUEBA\n3 0.210 4.200 0\n1 60 1.550 0.250 4.000 7.800 0.020\n9 60 1.550 0.250 4.000 7.800 0.020\n2\n1 9 S\n0\nesto no se lee\n",
    );
    let nv = completar(interpretar_txt("N1", "a.TXT", LISTADO), &dl, "a.DL");
    let avisos = nv.avisos.join("\n");
    assert!(avisos.contains("a.DL declara 3 losas y trae 2 filas"));
    assert!(avisos.contains("sin resultado en el listado: 9"));
    assert!(avisos.contains("no están en el archivo de datos: 2"));
    assert!(avisos.contains("a.DL declara 2 bordes entre losas en la dirección X y trae 1"));
    assert!(avisos
        .contains("bordes que no coinciden entre el listado y a.DL en la dirección X: 1-2, 1-9"));
    assert!(avisos.contains("1 fila(s) de a.DL no se pudieron leer"));
    assert_eq!(nv.meta.fc.as_deref(), Some("210"));
    assert_eq!(nv.meta.fy.as_deref(), Some("4.2"));
}

#[test]
fn arma_desde_el_manifiesto_del_ejemplo() {
    let datos = armar(&ejemplo("fuentes.json")).unwrap();
    assert_eq!(datos.niveles.len(), 1);
    assert!(datos.avisos.is_empty());
}

#[test]
fn rechaza_lo_que_falta_o_no_sabe_leer() {
    let falta = FuenteNivel {
        nombre: "N1".into(),
        txt: Some("no-existe.TXT".into()),
        ..FuenteNivel::default()
    };
    let fuentes = Fuentes {
        niveles: vec![falta],
        ..Fuentes::default()
    };
    let e = Lectura::nueva(&fuentes, &Lectura::default());
    let e = e.unwrap_err().to_string();
    assert!(e.contains("no existe el listado"), "{e}");

    let carpeta = std::env::temp_dir().join(format!("cdcrd-man-{}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let man = carpeta.join("fuentes.json");
    std::fs::write(&man, r#"{"niveles": [], "bloques": [{"etabs": "a.EDB"}]}"#).unwrap();
    let e = armar(&man).unwrap_err().to_string();
    std::fs::remove_dir_all(&carpeta).unwrap();
    assert!(
        e.contains("Export to Excel") && e.contains("etabs_xlsx"),
        "{e}"
    );
}

const DATOS: &str = "PRUEBA\n2 0.210 4.200 0\n1 60 1.550 0.250 4.000 7.800 0.020\n2 52 1.470 0.250 7.200 7.800 0.020\n1\n1 2 S\n0\n";

fn avisos_con(listado: &str, datos: &str) -> String {
    completar(
        interpretar_txt("N1", "a.TXT", listado),
        &interpretar_dl(datos),
        "a.DL",
    )
    .avisos
    .join("\n")
}

#[test]
fn unos_datos_cambiados_sin_volver_a_exportar_se_avisan() {
    assert_eq!(avisos_con(LISTADO, DATOS), "");
    let carga = avisos_con(LISTADO, &DATOS.replace("1 60 1.550", "1 60 2.000"));
    assert!(carga.contains("losa 1, carga 1.550 y 2"), "{carga}");
    let espesor = avisos_con(LISTADO, &DATOS.replace("1.470 0.250", "1.470 0.150"));
    assert!(espesor.contains("losa 2, H en cm 25.0 y 15"), "{espesor}");
    let tipo = avisos_con(LISTADO, &DATOS.replace("1 60 1", "1 51 1"));
    assert!(tipo.contains("losa 1, tipo 60 y 51"), "{tipo}");
    let con_materiales = format!("f'c : 210 kg/cm² fy : 4.2 ton/cm²\n{LISTADO}");
    assert_eq!(avisos_con(&con_materiales, DATOS), "");
    let fc = avisos_con(&con_materiales, &DATOS.replace("0.210", "0.280"));
    assert!(
        fc.contains("f'c (kg/cm²): el listado dice 210 y a.DL, 280"),
        "{fc}"
    );
}

#[test]
fn los_bordes_de_una_direccion_no_pasan_a_la_otra() {
    let con_y = format!("{LISTADO}1- 2 1.0 1.0 1.0 21.75 4.500 0.000 0.000 4.500 ø3/8\" @ 15 cm\n");
    for (encabezado, en_y) in [
        ("\"Y\" SOBRE LOS APOYO", 1),
        ("\"Y\" SOBRE LOS APOYOS (cont.)", 1),
        ("\"Y\" ???", 0),
    ] {
        let nv = interpretar_txt(
            "N1",
            "a.TXT",
            &con_y.replace("\"Y\" SOBRE LOS APOYOS", encabezado),
        );
        assert_eq!((nv.apx.len(), nv.apy.len()), (1, en_y), "{encabezado}");
        assert_eq!(nv.sin_leer.is_empty(), en_y == 1, "{encabezado}");
    }
    let desplazado = interpretar_txt(
        "N1",
        "a.TXT",
        &con_y.replace(
            "ARMADURAS SEGÚN \"Y\" SOBRE",
            "** ARMADURAS SEGÚN \"Y\" SOBRE",
        ),
    );
    assert_eq!(desplazado.apy.len(), 1);
    let sin_encabezado = con_y.replace("ARMADURAS SEGÚN \"Y\" SOBRE LOS APOYOS\n", "");
    let avisos = avisos_con(&sin_encabezado, DATOS);
    assert!(
        avisos.contains("bordes repetidos en la dirección X: 1-2"),
        "{avisos}"
    );
    assert!(
        avisos.contains("no trae la armadura sobre los apoyos en la dirección Y"),
        "{avisos}"
    );
}

#[test]
fn una_losa_sin_momentos_legibles_no_desaparece() {
    let nv = interpretar_txt("N1", "a.TXT", &LISTADO.replace("2 52 1.470", "** 52 1.470"));
    assert_eq!(nv.sin_leer.len(), 1);
    assert!(nv
        .avisos
        .join("\n")
        .contains("según \"X\" pero sin fila de momentos legible: 2"));
}

#[test]
fn dos_niveles_no_pueden_llamarse_igual() {
    let n = |nombre: &str| interpretar_txt(nombre, "a.TXT", LISTADO);
    assert!(Datos::de_niveles(vec![n("Techo"), n("Entrepiso")]).is_ok());
    let e = Datos::de_niveles(vec![n("Techo"), n("techo")]).unwrap_err();
    assert!(e.to_string().contains("dos niveles"));
}
