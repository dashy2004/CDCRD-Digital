//! El cálculo sísmico de punta a punta: un libro de ETABS inventado, escrito en disco, y su
//! `proyecto.json`. El edificio es el de `src/sismo/edificio_pruebas.rs`: cuatro niveles de 4 m
//! que pesan 4 000, 2 000, 6 000 y 6 000 kN, más 500 kN en la base; W = 18 500 kN.

#[path = "hojas_comun/libros.rs"]
#[allow(dead_code)]
mod libros;

use std::path::PathBuf;

use cdcrd_nucleo::sismo::{calcular_archivo, Salida, INCOMPLETO};
use serde_json::{json, Value};

const G: f64 = 9.806_65;

/// Unidad y factor desde kN, m y kN·s²/m con que se escribe el libro.
struct Unidades {
    fuerza: (&'static str, f64),
    largo: (&'static str, f64),
    masa: (&'static str, f64),
}

const KN_Y_M: Unidades = Unidades {
    fuerza: ("kN", 1.0),
    largo: ("m", 1.0),
    masa: ("kN-s²/m", 1.0),
};
/// Un kgf son 9.80665 N, y un kN·s²/m son 1 000 kg.
const KGF_Y_MM: Unidades = Unidades {
    fuerza: ("kgf", 1000.0 / G),
    largo: ("mm", 1000.0),
    masa: ("kg", 1000.0),
};

type Tablas = Vec<(&'static str, Value)>;

fn tablas(u: &Unidades) -> Tablas {
    let (f, l, m) = (u.fuerza.1, u.largo.1, u.masa.1);
    let masa = |kn: f64| kn / G * m;
    vec![
        (
            "Story Definitions",
            json!([
                ["Tower", "Name", "Height"],
                [null, null, u.largo.0],
                ["T1", "Cubierta", 4.0 * l],
                ["T1", "N3", 4.0 * l],
                ["T1", "N2", 4.0 * l],
                ["T1", "N1", 4.0 * l]
            ]),
        ),
        (
            "Mass Summary by Story",
            json!([
                ["Story", "UX", "UY"],
                [null, u.masa.0, u.masa.0],
                ["Cubierta", masa(4000.0), masa(4000.0)],
                ["N3", masa(2000.0), masa(2000.0)],
                ["N2", masa(6000.0), masa(6000.0)],
                ["N1", masa(6000.0), masa(6000.0)],
                ["Base", masa(500.0), masa(500.0)]
            ]),
        ),
        (
            "Base Reactions",
            json!([
                ["Output Case", "Step Type", "FX", "FY", "FZ"],
                [null, null, u.fuerza.0, u.fuerza.0, u.fuerza.0],
                ["Dead", null, 0.0, 0.0, 14_000.0 * f],
                ["SDL", null, 0.0, 0.0, 4_500.0 * f],
                ["SX", "Max", 2_960.0 * f, 80.0 * f, 0.0],
                ["SY", "Max", 60.0 * f, 3_600.0 * f, 0.0],
                ["EX", null, -3_600.0 * f, 0.0, 0.0],
                ["EY", null, 0.0, -3_384.8 * f, 0.0],
                ["MT", null, 0.0, 0.0, 0.0]
            ]),
        ),
        (
            "Story Drifts",
            json!([
                ["Story", "Output Case", "Direction", "Drift"],
                [],
                ["N1", "SX", "X", 0.001]
            ]),
        ),
        (
            "Story Forces",
            json!([
                ["Story", "Output Case", "Location", "VX", "VY"],
                [null, null, null, u.fuerza.0, u.fuerza.0],
                ["N1", "SX", "Bottom", 2_960.0 * f, 80.0 * f]
            ]),
        ),
        (
            "Modal Participating Mass Ratios",
            json!([
                [
                    "Case", "Mode", "Period", "UX", "UY", "UZ", "SumUX", "SumUY", "SumUZ", "RX",
                    "RY", "RZ"
                ],
                [null, null, "sec"],
                ["Modal", 1, 0.80, 0.02, 0.70, 0, 0.02, 0.70, 0, 0, 0, 0],
                ["Modal", 2, 0.30, 0.75, 0.01, 0, 0.77, 0.71, 0, 0, 0, 0],
                ["Modal", 3, 0.10, 0.18, 0.22, 0, 0.95, 0.93, 0, 0, 0, 0]
            ]),
        ),
        (
            "Load Case Definitions - Summary",
            json!([
                ["Name", "Type"],
                [],
                ["Dead", "Linear Static"],
                ["SDL", "Linear Static"],
                ["Modal", "Modal - Eigen"],
                ["SX", "Response Spectrum"],
                ["SY", "Response Spectrum"],
                ["EX", "Linear Static"],
                ["EY", "Linear Static"],
                ["MT", "Linear Static"]
            ]),
        ),
        (
            "Mass Source Definition",
            json!([
                ["Name", "Load Pattern", "Multiplier"],
                [],
                ["MsSrc1", "SDL", 1]
            ]),
        ),
        (
            "Load Combination Definitions",
            json!([
                ["Name", "Type", "Load Name", "SF"],
                [],
                ["SISMO X", "Linear Add", "SX", 1.625],
                [null, null, "SY", 0.39],
                ["U6 anidada", "Linear Add", "Dead", 1.344],
                [null, null, "SDL", 1.344],
                [null, null, "SISMO X", 1.0],
                ["U7 Y", "Linear Add", "Dead", 0.756],
                [null, null, "SDL", 0.756],
                [null, null, "SX", 0.4875],
                [null, null, "SY", 1.3]
            ]),
        ),
    ]
}

fn proyecto() -> Value {
    json!({
        "nombre": "Edificio inventado",
        "etabs_xlsx": "edificio.xlsx",
        "sitio": {
            "lat": 18.47,
            "lon": -69.90,
            "clase": "D",
            "ss": {"valor": 0.90, "motivo": "valor redondo para la prueba"},
            "s1": {"valor": 0.30, "motivo": "valor redondo para la prueba"}
        },
        "categoria_de_riesgo": "III",
        "sistema": "M-1",
        "casos": {
            "muerta": ["Dead", "SDL"],
            "ex": "SX",
            "ey": "SY",
            "qx": "EX",
            "qy": "EY",
            "torsion_accidental": "MT",
            "modal": "Modal"
        }
    })
}

/// Una carpeta temporal con el proyecto y su libro, que se borra sola.
struct Carpeta(PathBuf);

impl Carpeta {
    fn nueva(nombre: &str, proyecto: &Value, tablas: Option<&Tablas>) -> Self {
        let carpeta =
            std::env::temp_dir().join(format!("cdcrd-sismo-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(&carpeta).unwrap();
        std::fs::write(carpeta.join("proyecto.json"), proyecto.to_string()).unwrap();
        if let Some(tablas) = tablas {
            let nombres: Vec<String> = (1..=tablas.len()).map(|i| format!("Hoja {i}")).collect();
            let con_titulo = |(nombre, filas): &(&str, Value)| {
                let mut todas = vec![json!([format!("TABLE:  {nombre}")])];
                todas.extend(filas.as_array().unwrap().iter().cloned());
                Value::from(todas)
            };
            let paginas: Vec<(&str, Value)> = nombres
                .iter()
                .map(String::as_str)
                .zip(tablas.iter().map(con_titulo))
                .collect();
            libros::escribir_libro(&carpeta.join("edificio.xlsx"), &paginas);
        }
        Self(carpeta)
    }

    fn calcular(&self) -> cdcrd_nucleo::Resultado<Salida> {
        calcular_archivo(&self.0.join("proyecto.json"))
    }
}

impl Drop for Carpeta {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn igual(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * b.abs()
}

/// El libro de estas pruebas no trae las tablas del giro y de las derivas: lo único que falta
/// es la planta de los niveles, de la que dependen los dos, y las irregularidades, que sin
/// ella y sin lo declarado no se pueden comprobar. Todo lo demás está completo.
fn solo_falta_el_giro_y_las_derivas(s: &Salida) -> bool {
    let de_la_planta = |f: &cdcrd_nucleo::sismo::Falta| {
        f.dato.starts_with("planta") || f.dato.starts_with("H-") || f.dato.starts_with("V-")
    };
    s.estado == INCOMPLETO && !s.faltas.is_empty() && s.faltas.iter().all(de_la_planta)
}

#[test]
fn el_proyecto_y_su_libro_en_disco_dan_el_calculo_de_lo_que_el_libro_trae() {
    let s = Carpeta::nueva("completo", &proyecto(), Some(&tablas(&KN_Y_M)))
        .calcular()
        .unwrap();
    assert!(solo_falta_el_giro_y_las_derivas(&s), "{:?}", s.faltas);
    assert!(s.faltas[0].lo_daria.contains("Point Object Connectivity"));
    assert_eq!(s.modelo.archivo, "edificio.xlsx");
    assert_eq!(s.edicion_del_codigo, "julio de 2026 (versión 2026-07)");
    // W = 14 000 + 4 500 = 18 500 kN. En X: Cs = 0.72 × 1.25 / 4.5 = 0.2 y Vb = 3 700 kN.
    assert!(igual(s.peso.w_kn.unwrap(), 18_500.0));
    let x = &s.direcciones[0];
    assert!(igual(x.cortante.as_ref().unwrap().v_kn, 3_700.0));
    // Vb/Vt = 3 700 / 2 960 = 1.25. Fuerza en la cubierta: 0.40 × 3 700 = 1 480 kN.
    assert!(igual(x.escala.as_ref().unwrap().factor, 1.25));
    assert!(igual(
        x.reparto.as_ref().unwrap().niveles[0].fuerza_kn,
        1_480.0
    ));
}

#[test]
fn un_libro_en_kgf_mm_y_kg_da_lo_mismo_que_en_kn_y_m() {
    let s = Carpeta::nueva("unidades", &proyecto(), Some(&tablas(&KGF_Y_MM)))
        .calcular()
        .unwrap();
    assert!(solo_falta_el_giro_y_las_derivas(&s), "{:?}", s.faltas);
    assert!(igual(s.peso.w_kn.unwrap(), 18_500.0), "{:?}", s.peso.w_kn);
    assert!(igual(s.peso.peso_en_la_base_kn.unwrap(), 500.0));
    assert!(igual(s.periodo.as_ref().unwrap().hn_m, 16.0));
    let x = &s.direcciones[0];
    assert!(igual(x.cortante.as_ref().unwrap().v_kn, 3_700.0));
    assert!(igual(x.escala.as_ref().unwrap().vu_kn, 2_960.0));
    assert!(igual(
        x.reparto.as_ref().unwrap().vuelco_en_la_base_knm,
        41_440.0
    ));
}

#[test]
fn una_combinacion_que_trae_el_sismo_dentro_de_otra_se_sigue_y_se_dice() {
    let s = Carpeta::nueva("anidada", &proyecto(), Some(&tablas(&KN_Y_M)))
        .calcular()
        .unwrap();
    let anidada = s
        .combinaciones
        .del_libro
        .iter()
        .find(|c| c.nombre == "U6 anidada")
        .unwrap();
    // Dead 1.344, SDL 1.344 y, por «SISMO X» × 1.0, SX 1.625 y SY 0.39.
    assert!(anidada.anidada && anidada.concuerda, "{anidada:?}");
    let casos: Vec<&str> = anidada.terminos.iter().map(|t| t.0.as_str()).collect();
    assert_eq!(casos, ["Dead", "SDL", "SX", "SY"]);
    let directa = s
        .combinaciones
        .del_libro
        .iter()
        .find(|c| c.nombre == "U7 Y")
        .unwrap();
    assert!(!directa.anidada && directa.concuerda);
}

#[test]
fn sin_la_tabla_de_masas_por_piso_no_hay_reparto_y_se_dice_que_tabla_falta() {
    let mut sin_masas = tablas(&KN_Y_M);
    sin_masas.retain(|(nombre, _)| *nombre != "Mass Summary by Story");
    let s = Carpeta::nueva("sin-masas", &proyecto(), Some(&sin_masas))
        .calcular()
        .unwrap();
    assert_eq!(s.estado, INCOMPLETO);
    assert!(
        s.faltas
            .iter()
            .any(|f| f.lo_daria.contains("Mass Summary by Story")),
        "{:?}",
        s.faltas
    );
    let x = &s.direcciones[0];
    // El cortante en la base no depende de las masas por piso; el reparto, sí.
    assert!(x.cortante.is_some() && x.reparto.is_none());
}

#[test]
fn sin_libro_declarado_o_sin_el_archivo_es_un_error() {
    let mut sin_clave = proyecto();
    sin_clave.as_object_mut().unwrap().remove("etabs_xlsx");
    let e = Carpeta::nueva("sin-clave", &sin_clave, None)
        .calcular()
        .unwrap_err()
        .to_string();
    assert!(e.contains("etabs_xlsx"), "{e}");
    let e = Carpeta::nueva("sin-libro", &proyecto(), None)
        .calcular()
        .unwrap_err()
        .to_string();
    assert!(e.contains("edificio.xlsx"), "{e}");
}
