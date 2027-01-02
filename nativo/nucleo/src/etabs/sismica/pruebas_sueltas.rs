//! Tablas sueltas en CSV junto al libro inventado de dos columnas.

use std::path::PathBuf;

use super::pruebas::libro;
use super::sueltas::{anadir, del_mismo_modelo, tabla_suelta_de, TablasSueltas};
use super::{partes, LOSAS, PUNTOS};

/// Escribe el archivo en una carpeta temporal propia de la prueba, con su nombre exacto.
fn archivo(prueba: &str, nombre: &str, contenido: &str) -> PathBuf {
    let carpeta = std::env::temp_dir().join(format!("cdcrd-{}-{prueba}", std::process::id()));
    std::fs::create_dir_all(&carpeta).unwrap();
    let ruta = carpeta.join(nombre);
    std::fs::write(&ruta, contenido).unwrap();
    ruta
}

fn sueltas(rutas: Vec<PathBuf>) -> TablasSueltas<'static> {
    TablasSueltas {
        rutas,
        unidad_de_longitud: "mm",
    }
}

const PANOS: &str = "UniqueName,Story,FloorBay,UniquePt1,UniquePt2,UniquePt3,Perimeter,GUID\n\
                     L-1,N1,F1,2,n3,1,12.5,abc\n";

#[test]
fn el_nombre_del_archivo_dice_que_tabla_es() {
    let de = |nombre: &str| tabla_suelta_de(&PathBuf::from(nombre));
    assert_eq!(de("Floor Object Connectivity.csv"), Some(LOSAS));
    assert_eq!(de("floor object connectivity.CSV.gz"), Some(LOSAS));
    assert_eq!(de("Point Object Connectivity; modelo 2.csv"), Some(PUNTOS));
    // Una tabla con fuerzas no puede venir suelta: su unidad no se declara.
    assert_eq!(de("Story Forces.csv"), None);
    assert_eq!(de("notas.txt"), None);
}

#[test]
fn una_tabla_suelta_que_el_libro_no_trae_se_lee_como_si_estuviera_en_el() {
    let mut libro = libro();
    assert!(partes::leer(&libro).unwrap().losas.is_none());
    let ruta = archivo("nueva", "Floor Object Connectivity.csv", PANOS);
    let puestas = anadir(&mut libro, &sueltas(vec![ruta])).unwrap();
    assert_eq!(puestas, [LOSAS]);
    let s = partes::leer(&libro).unwrap();
    let losas = s.losas.as_ref().expect("se leen los paños");
    assert_eq!(
        (losas[0].piso.as_str(), losas[0].puntos.as_slice()),
        ("N1", &["2", "n3", "1"].map(str::to_owned)[..])
    );
    del_mismo_modelo(&s, &puestas).unwrap();
}

#[test]
fn una_tabla_en_los_dos_sitios_tiene_que_decir_lo_mismo() {
    // Los nudos del libro, en otro orden, con los números escritos de otra manera y con una
    // columna de más: es la misma tabla.
    let igual = "UniqueName,IsAuto,Story,PointBay,IsSpecial,X,Y,Z,GUID\n\
                 n3,No,N1,2,No,5000.0,0,3E3,c\n1,No,Base,1,No,0,0,0,a\n2,No,N1,1,No,0,0,3000,b\n";
    let mut con_igual = libro();
    let ruta = archivo("igual", "Point Object Connectivity.csv", igual);
    assert_eq!(
        anadir(&mut con_igual, &sueltas(vec![ruta])).unwrap(),
        [PUNTOS]
    );
    assert_eq!(partes::leer(&con_igual).unwrap().puntos.len(), 3);
    // Con el nudo n3 en otro sitio, no.
    let distinta = igual.replace("5000.0", "5200");
    let ruta = archivo("distinta", "Point Object Connectivity.csv", &distinta);
    let e = anadir(&mut libro(), &sueltas(vec![ruta]))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("«Point Object Connectivity»") && e.contains("no coincide"),
        "{e}"
    );
    assert!(e.contains("n3"), "{e}");
    // Ni en otra unidad: no se comparan metros con milímetros.
    let ruta = archivo("unidad", "Point Object Connectivity.csv", igual);
    let en_metros = TablasSueltas {
        rutas: vec![ruta],
        unidad_de_longitud: "m",
    };
    let e = anadir(&mut libro(), &en_metros).unwrap_err().to_string();
    assert!(e.contains("«mm»") && e.contains("«m»"), "{e}");
}

#[test]
fn una_tabla_suelta_de_otro_modelo_es_un_error() {
    // El paño nombra el nudo 927, que el libro no tiene.
    let mut libro = libro();
    let de_otro = PANOS.replace(",2,n3,1,", ",2,n3,927,");
    let ruta = archivo("otro", "Floor Object Connectivity.csv", &de_otro);
    let puestas = anadir(&mut libro, &sueltas(vec![ruta])).unwrap();
    let s = partes::leer(&libro).unwrap();
    let e = del_mismo_modelo(&s, &puestas).unwrap_err().to_string();
    assert!(
        e.contains("«Floor Object Connectivity»") && e.contains("«927»"),
        "{e}"
    );
    assert!(e.contains("mismo modelo"), "{e}");
}

#[test]
fn un_archivo_que_no_es_una_tabla_admitida_o_que_se_repite_es_un_error() {
    let fuerzas = archivo("fuerzas", "Story Forces.csv", "Story,VX\nN1,1\n");
    let e = anadir(&mut libro(), &sueltas(vec![fuerzas]))
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("Story Forces.csv") && e.contains("geometría"),
        "{e}"
    );
    let a = archivo("dos-a", "Floor Object Connectivity.csv", PANOS);
    let b = archivo("dos-b", "Floor Object Connectivity.csv", PANOS);
    let e = anadir(&mut libro(), &sueltas(vec![a, b]))
        .unwrap_err()
        .to_string();
    assert!(e.contains("dos veces"), "{e}");
    let vacio = archivo("vacio", "Floor Object Connectivity.csv", "");
    assert!(anadir(&mut libro(), &sueltas(vec![vacio])).is_err());
}
