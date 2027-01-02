//! Lectura de las tablas del giro y las derivas, con un libro inventado de dos columnas.

use std::io::Write;

use flate2::write::GzEncoder;
use flate2::Compression;

use super::hoja::Tabla;
use super::movimientos::{self, Movimientos};
use super::{archivos, partes, AREAS, DESPLAZAMIENTOS, LOSAS, MASAS_DE_NUDO};
use crate::hojas::{Celda, Hoja, Libro};

fn celda(texto: &str) -> Celda {
    match texto.parse::<f64>() {
        Ok(numero) => Celda::Real(numero),
        Err(_) if texto.is_empty() => Celda::Vacia,
        Err(_) => Celda::Texto(texto.to_owned()),
    }
}

/// Una hoja con el título de la tabla, los encabezados, las unidades y las filas.
fn hoja(tabla: &str, encabezados: &str, unidades: &str, filas: &[&str]) -> (String, Hoja) {
    let partir = |fila: &str| fila.split('|').map(celda).collect::<Vec<Celda>>();
    let textos = |fila: &str| fila.split('|').map(Celda::from).collect::<Vec<Celda>>();
    let mut celdas = vec![
        vec![Celda::from(format!("TABLE:  {tabla}").as_str())],
        textos(encabezados),
        textos(unidades),
    ];
    celdas.extend(filas.iter().map(|f| partir(f)));
    (tabla.to_owned(), celdas)
}

pub(super) fn libro() -> Libro {
    [
        hoja(
            "Point Object Connectivity",
            "UniqueName|Is Auto Point|Story|PointBay|IsSpecial|X|Y|Z",
            "|||||mm|mm|mm",
            &["1|No|Base|1|No|0|0|0", "2|No|N1|1|No|0|0|3000", "n3|No|N1|2|No|5000|0|3000"],
        ),
        hoja(
            "Column Object Connectivity",
            "Unique Name|Story|ColumnBay|UniquePtI|UniquePtJ|Length",
            "|||||mm",
            &["C-1|N1|C1|1|2|3000"],
        ),
        hoja(
            "Beam Object Connectivity",
            "Unique Name|Story|BeamBay|UniquePtI|UniquePtJ|Length",
            "|||||mm",
            &["V-1|N1|B1|2|n3|5000"],
        ),
        hoja(
            "Frame Assignments - Section Properties",
            "Story|Label|UniqueName|Shape|Auto Select List|Section Property",
            "",
            &["N1|C1|C-1|Concrete Rectangular|N.A.|COL 40x40"],
        ),
        hoja(
            "Area Assignments - Section Properties",
            "Story|Label|UniqueName|Section Property|Property Type",
            "",
            &["N1|F1|L-1|LOSA 15|Slab", "N1|W1|M-1|MURO 20|Wall", "N2|W2|M-2|MURO 20|Wall"],
        ),
        hoja(
            "Load Case Definitions - Response Spectrum",
            "Name|Mass Source|Load Name|Function|Trans Accel SF|Coordinate System|Angle|Modal Case|Modal Combo Method|Eccentricity Ratio",
            "||||m/sec2||deg|||",
            &["SX|Previous|U1|F|2.7|Global|0|Modal|CQC|0.05", "||U2|F|0.8|Global|0||"],
        ),
        hoja(
            "Response Spectrum Modal Info",
            "SpecCase|ModalCase|Mode|Period|DampRatio|U1Acc|U2Acc|U3Acc|U1Amp|U2Amp|U3Amp",
            "|||sec||mm/sec2|mm/sec2|mm/sec2|mm|mm|mm",
            &["SX|Modal|1|0.5|0.05|1500|0|0|12.5|0|0"],
        ),
        hoja(
            "Story Forces",
            "Story|Output Case|Case Type|Step Type|Step Number|Location|P|VX|VY|T|MX|MY",
            "||||||kN|kN|kN|kN-m|kN-m|kN-m",
            &[
                "N1|EX|LinStatic|||Top|0|-98.0665|0|0|0|0",
                "N1|EX|LinStatic|||Bottom|0|-98.0665|0|19.6133|0|0",
                "N1|SX|LinRespSpec|Max||Bottom|0|49.03325|0|0|0|0",
                "N1|SX|LinRespSpec|Min||Bottom|0|-49.03325|0|0|0|0",
            ],
        ),
        hoja(
            "Story Max Over Avg Drifts",
            "Story|Output Case|Case Type|Step Type|Step Number|Direction|Max Drift|Avg Drift|Ratio",
            "||||||mm|mm|",
            &["N1|EX|LinStatic|||X|3|2.5|1.2"],
        ),
        hoja(
            "Joint Displacements",
            "Story|Label|Unique Name|Output Case|Case Type|Step Type|Step Number|Ux|Uy|Uz|Rx|Ry|Rz",
            "|||||||mm|mm|mm|rad|rad|rad",
            &[
                "N1|1|2|EX|LinStatic|||4|0.5|0|0|0|0",
                "N1|1|2|SX|LinRespSpec|Max||3|0|0|0|0|0",
                "N1|1|2|SX|LinRespSpec|Min||-3|0|0|0|0|0",
                "N1|1|2|Modal|LinModEigen|Mode|1|0.2|0|0|0|0|0",
                "N1|1|2|Modal|LinModEigen|Mode|2|-0.1|0.3|0|0|0|0",
                "N1|1|2|Viva|LinStatic|||9|9|0|0|0|0",
            ],
        ),
    ]
    .into_iter()
    .collect()
}

#[test]
fn las_tablas_se_leen_en_metros_y_toneladas_sea_cual_sea_la_unidad_del_libro() {
    let s = partes::leer(&libro()).unwrap();
    let p = &s.puntos["n3"];
    assert_eq!((p.x, p.y, p.z, p.piso.as_str()), (5.0, 0.0, 3.0, "N1"));
    let columna = &s.columnas[0];
    assert_eq!((columna.i.as_str(), columna.j.as_str()), ("1", "2"));
    assert_eq!(columna.seccion, "COL 40x40");
    // La viga no tiene sección asignada en el libro: queda vacía, no inventada.
    assert_eq!(
        (s.vigas[0].j.as_str(), s.vigas[0].seccion.as_str()),
        ("n3", "")
    );
    // Solo N1 tiene un objeto de área que es losa; los muros no cuentan.
    assert_eq!(s.pisos_con_losa.as_deref(), Some(&["N1".to_owned()][..]));
    assert!(s.losas.is_none());
    let sx = &s.espectrales[0];
    assert_eq!(sx.cargas, ["U1", "U2"]);
    assert_eq!(
        (sx.caso_modal.as_str(), sx.combinacion.as_str()),
        ("Modal", "CQC")
    );
    assert_eq!((sx.excentricidad, sx.angulo), (0.05, 0.0));
    // 1500 mm/s² son 1.5 m/s² y 12.5 mm, 0.0125 m.
    let modo = &s.modos[0];
    assert_eq!(
        (modo.modo, modo.periodo, modo.amortiguamiento),
        (1, 0.5, 0.05)
    );
    assert_eq!(
        (modo.aceleracion, modo.amplitud),
        ([1.5, 0.0], [0.0125, 0.0])
    );
    // De «Story Forces» queda el pie de cada piso y, de un caso espectral, su máximo.
    // 98.0665 kN son 10 tonf y 19.6133 kN·m, 2 tonf·m.
    let fuerzas: Vec<(&str, f64, f64)> = s
        .fuerzas_de_piso
        .iter()
        .map(|f| (f.caso.as_str(), f.vx, f.t))
        .collect();
    assert_eq!(fuerzas.len(), 2);
    assert!((fuerzas[0].1 + 10.0).abs() < 1e-12 && (fuerzas[0].2 - 2.0).abs() < 1e-12);
    assert!((fuerzas[1].1 - 5.0).abs() < 1e-12);
    let cociente = &s.max_sobre_promedio[0];
    assert_eq!((cociente.cociente, cociente.de_derivas), (1.2, true));
    // Lo que el libro no trae queda dicho, no supuesto.
    for tabla in [LOSAS, MASAS_DE_NUDO] {
        assert!(s.falta(tabla), "{tabla}");
    }
    assert!(!s.falta(AREAS));
}

#[test]
fn de_los_desplazamientos_solo_quedan_los_casos_que_se_piden() {
    let libro = libro();
    let tabla = Tabla::de(&libro, DESPLAZAMIENTOS).unwrap().unwrap();
    let mut m = Movimientos::default();
    let interesa = |caso: &str| caso != "Viva";
    movimientos::de_tabla(&tabla, &interesa, &mut m).unwrap();
    assert_eq!(m.de("EX", "2"), Some([0.004, 0.0005]));
    // De un caso espectral queda el máximo, no el mínimo.
    assert_eq!(m.de("SX", "2"), Some([0.003, 0.0]));
    assert_eq!(
        m.modal("Modal", "2"),
        Some(&[[0.0002, 0.0], [-0.0001, 0.0003]][..])
    );
    assert!(!m.tiene("Viva") && m.de("EX", "otro").is_none());
}

#[test]
fn un_libro_mal_formado_dice_que_tabla_y_por_que() {
    let con = |tabla: &str, encabezados: &str, unidades: &str, fila: &str| {
        let libro: Libro = [hoja(tabla, encabezados, unidades, &[fila])]
            .into_iter()
            .collect();
        partes::leer(&libro).unwrap_err().to_string()
    };
    let e = con(
        "Point Object Connectivity",
        "UniqueName|Story|X|Y|Z",
        "||m|m|m",
        "1|N1|0|0|tres",
    );
    assert!(
        e.contains("«Point Object Connectivity»") && e.contains("«tres»"),
        "{e}"
    );
    let e = con(
        "Point Object Connectivity",
        "UniqueName|Story|X|Y",
        "||m|m",
        "1|N1|0|0",
    );
    assert!(e.contains("no trae la columna «Z»"), "{e}");
    let e = con(
        "Point Object Connectivity",
        "UniqueName|Story|X|Y|Z",
        "||m|m|kN",
        "1|N1|0|0|3",
    );
    assert!(e.contains("«kN»"), "{e}");
}

/// Escribe un archivo en la carpeta temporal y devuelve su ruta.
fn archivo(nombre: &str, contenido: &[u8]) -> std::path::PathBuf {
    let ruta = std::env::temp_dir().join(format!("cdcrd-{}-{nombre}", std::process::id()));
    std::fs::write(&ruta, contenido).unwrap();
    ruta
}

const CSV: &str = "Story,Label,UniqueName,OutputCase,CaseType,StepType,StepNumber,Ux,Uy,Uz\n\
                   N1,1,2,Modal,LinModEigen,Mode,1,2E-04,0,0\n\
                   N1,1,2,Modal,LinModEigen,Mode,2,-1E-04,3E-04,0\n\
                   N1,1,\"n,3\",Modal,LinModEigen,Mode,1,1,1,0\n\
                   N1,1,\"n,3\",Modal,LinModEigen,Mode,2,1,1,0\n";

#[test]
fn los_desplazamientos_se_leen_de_un_csv_comprimido_o_sin_comprimir() {
    let mut compresor = GzEncoder::new(Vec::new(), Compression::default());
    compresor.write_all(CSV.as_bytes()).unwrap();
    let rutas = [
        archivo("modal.csv.gz", &compresor.finish().unwrap()),
        archivo("modal.csv", CSV.as_bytes()),
    ];
    for ruta in &rutas {
        let mut m = Movimientos::default();
        archivos::leer(ruta, "mm", &|_| true, &mut m).unwrap();
        // El CSV no trae unidades: son las declaradas, aquí milímetros.
        let de_2 = m.modal("Modal", "2").unwrap();
        assert!((de_2[0][0] - 2e-7).abs() < 1e-20 && (de_2[1][1] - 3e-7).abs() < 1e-20);
        assert!(m.modal("Modal", "n,3").is_some());
        std::fs::remove_file(ruta).unwrap();
    }
}

#[test]
fn un_csv_al_que_le_falta_un_modo_o_una_columna_es_un_error() {
    let sin_un_modo = CSV.replace("N1,1,\"n,3\",Modal,LinModEigen,Mode,2,1,1,0\n", "");
    let ruta = archivo("corto.csv", sin_un_modo.as_bytes());
    let e = archivos::leer(&ruta, "m", &|_| true, &mut Movimientos::default()).unwrap_err();
    assert!(e.to_string().contains("le falta algún modo"), "{e}");
    std::fs::remove_file(&ruta).unwrap();
    let sin_columna = CSV.replace(",Uy,", ",V,");
    let ruta = archivo("columna.csv", sin_columna.as_bytes());
    let e = archivos::leer(&ruta, "m", &|_| true, &mut Movimientos::default()).unwrap_err();
    assert!(e.to_string().contains("no trae la columna «Uy»"), "{e}");
    std::fs::remove_file(&ruta).unwrap();
    let e = archivos::leer(&ruta, "kN", &|_| true, &mut Movimientos::default()).unwrap_err();
    assert!(e.to_string().contains("no es de longitud"), "{e}");
}
