//! El archivo de proyecto: ida y vuelta, traslado de carpeta y archivos que no debe aceptar.

use std::path::{Path, PathBuf};

use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{FuenteNivel, Fuentes, Lectura};
use cdcrd_nucleo::proyecto::Contenido;
use cdcrd_nucleo::verificaciones::{ejemplo, Verificacion};

struct Temporal(PathBuf);

impl Temporal {
    fn nueva(nombre: &str) -> Self {
        let c = std::env::temp_dir().join(format!("cdcrd-p-{nombre}-{}", std::process::id()));
        std::fs::create_dir_all(c.join("losas")).unwrap();
        Self(c)
    }
}

impl Drop for Temporal {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Proyecto con un nivel copiado a `carpeta/losas`, ya leído.
fn proyecto(carpeta: &Path) -> Contenido {
    let origen = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../calculo/memoria-diseno/ejemplo/sistema_demo_27_losas.TXT");
    let txt = carpeta.join("losas").join("N1.TXT");
    std::fs::copy(origen, &txt).unwrap();
    let mut memoria = Memoria::default();
    memoria.portada.titulo = "Edificio".into();
    let sin_leer = Contenido {
        fuentes: Fuentes {
            niveles: vec![FuenteNivel {
                nombre: "Entrepiso".into(),
                txt: Some(txt),
                ..FuenteNivel::default()
            }],
            ..Fuentes::default()
        },
        memoria,
        verificaciones: vec![Verificacion {
            tipo: "zapata".into(),
            nombre: "Z-1".into(),
            en_memoria: true,
            entrada: ejemplo("zapata").unwrap(),
        }],
        ..Contenido::default()
    };
    let lectura = sin_leer.leer().unwrap();
    Contenido {
        lectura,
        ..sin_leer
    }
}

#[test]
fn lo_guardado_vuelve_igual() {
    let t = Temporal::nueva("vuelta");
    let ruta = t.0.join("edificio.cdcrd");
    let p = proyecto(&t.0);
    p.guardar(&ruta).unwrap();
    p.guardar(&ruta).unwrap(); // también encima de sí mismo
    assert_eq!(Contenido::abrir(&ruta).unwrap(), p);
    let texto = std::fs::read_to_string(&ruta).unwrap();
    assert!(texto.contains(r#""txt": "losas/N1.TXT""#));
    assert!(!t.0.join("edificio.cdcrd.tmp").exists());
}

#[test]
fn se_puede_mover_con_su_carpeta_o_sin_los_listados() {
    let t = Temporal::nueva("mover");
    let otra = Temporal::nueva("mover-destino");
    proyecto(&t.0).guardar(&t.0.join("a.cdcrd")).unwrap();
    std::fs::copy(t.0.join("a.cdcrd"), otra.0.join("a.cdcrd")).unwrap();

    let solo = Contenido::abrir(&otra.0.join("a.cdcrd")).unwrap();
    let datos = solo.datos().unwrap().unwrap();
    assert_eq!(datos.niveles[0].mom.len(), 27);
    assert_eq!(datos.avisos.len(), 1);
    assert!(datos.avisos[0].contains("última lectura guardada"));

    std::fs::copy(t.0.join("losas/N1.TXT"), otra.0.join("losas/N1.TXT")).unwrap();
    let completo = Contenido::abrir(&otra.0.join("a.cdcrd")).unwrap();
    assert!(completo.datos().unwrap().unwrap().avisos.is_empty());
}

#[test]
fn guardar_la_lectura_de_respaldo_no_repite_el_aviso() {
    let t = Temporal::nueva("aviso");
    let p = proyecto(&t.0);
    std::fs::remove_file(t.0.join("losas/N1.TXT")).unwrap();
    let primera = p.datos().unwrap().unwrap();
    let otra = Contenido {
        lectura: Lectura {
            niveles: primera.niveles.clone(),
            ..Lectura::default()
        },
        ..p
    };
    assert_eq!(otra.datos().unwrap().unwrap(), primera);
}

#[test]
fn rechaza_lo_que_no_entiende() {
    let t = Temporal::nueva("rechaza");
    let ruta = t.0.join("x.cdcrd");
    for (texto, motivo) in [
        ("{", "formato"),
        ("[]", "no es un proyecto"),
        (r#"{"portada": {}}"#, "no es un proyecto"),
        (r#"{"formato": "cdcrd-proyecto"}"#, "más nueva"),
        (
            r#"{"formato": "cdcrd-proyecto", "version": 4}"#,
            "más nueva",
        ),
        (
            r#"{"formato": "cdcrd-proyecto", "version": 1, "verificaciones": [{"tipo": "otra"}]}"#,
            "no existe la verificación",
        ),
    ] {
        std::fs::write(&ruta, texto).unwrap();
        let e = Contenido::abrir(&ruta).unwrap_err().to_string();
        assert!(e.contains(motivo), "{texto}: {e}");
    }
    std::fs::write(&ruta, r#"{"formato": "cdcrd-proyecto", "version": 1}"#).unwrap();
    let vacio = Contenido::abrir(&ruta).unwrap();
    assert_eq!(vacio, Contenido::default());
    assert!(vacio.datos().unwrap().is_none());
}

#[test]
fn si_no_se_puede_guardar_conserva_lo_anterior() {
    let t = Temporal::nueva("falla");
    let p = proyecto(&t.0);
    assert!(p.guardar(&t.0.join("no-existe").join("a.cdcrd")).is_err());
    // Una carpeta con ese nombre impide el reemplazo.
    let ocupada = t.0.join("b.cdcrd");
    std::fs::create_dir(&ocupada).unwrap();
    assert!(p.guardar(&ocupada).is_err());
    assert!(ocupada.is_dir() && !t.0.join("b.cdcrd.tmp").exists());
}

/// El proyecto con su `.DL`, ya leído, y las rutas del listado y del `.DL`.
fn con_dl(carpeta: &Path) -> (Contenido, PathBuf, PathBuf) {
    let origen = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../calculo/memoria-diseno/ejemplo/sistema_demo_27_losas.DL");
    let mut p = proyecto(carpeta);
    let (txt, dl) = (carpeta.join("losas/N1.TXT"), carpeta.join("losas/N1.DL"));
    std::fs::copy(origen, &dl).unwrap();
    p.fuentes.niveles[0].dl = Some(dl.clone());
    p.lectura = p.leer().unwrap();
    (p, txt, dl)
}

fn cambiar(txt: &Path) {
    let bytes = std::fs::read(txt).unwrap();
    let texto: String = bytes.iter().map(|&b| char::from(b)).collect();
    let nuevo = texto.replace("4.413", "5.555");
    std::fs::write(txt, nuevo.chars().map(|c| c as u8).collect::<Vec<_>>()).unwrap();
}

#[test]
fn sin_el_dl_se_lee_el_listado_nuevo() {
    let t = Temporal::nueva("sin-dl");
    let (p, txt, dl) = con_dl(&t.0);
    assert_eq!(p.lectura.niveles[0].esp.len(), 27);
    std::fs::remove_file(dl).unwrap();
    // Igual listado: valen los datos del .DL que se guardaron con él.
    let igual = p.datos().unwrap().unwrap();
    assert_eq!(igual.niveles[0].esp.len(), 27);
    assert!(igual.avisos.iter().any(|a| a.contains(".DL")));
    cambiar(&txt);
    let nuevo = p.datos().unwrap().unwrap();
    assert_eq!(nuevo.niveles[0].mom[&2].msy, "5.555");
    assert!(nuevo.avisos.iter().any(|a| a.contains("no se contrastó")));
}

#[test]
fn un_listado_vacio_o_ilegible_no_borra_la_lectura() {
    let t = Temporal::nueva("vacio");
    let p = proyecto(&t.0);
    let txt = t.0.join("losas/N1.TXT");
    std::fs::write(&txt, "").unwrap();
    let datos = p.datos().unwrap().unwrap();
    assert_eq!(datos.niveles[0].mom.len(), 27);
    assert!(datos.avisos.iter().any(|a| a.contains("ninguna losa")));
}

#[cfg(windows)]
#[test]
fn un_listado_tomado_por_otro_programa_no_impide_abrir() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Temporal::nueva("tomado");
    let p = proyecto(&t.0);
    let mut exclusivo = std::fs::OpenOptions::new();
    let _tomado = exclusivo
        .read(true)
        .share_mode(0)
        .open(t.0.join("losas/N1.TXT"))
        .unwrap();
    let datos = p.datos().unwrap().unwrap();
    assert_eq!(datos.niveles[0].mom.len(), 27);
    assert!(datos.avisos.iter().any(|a| a.contains("no se pudo leer")));
}

#[test]
fn sin_el_dl_un_encabezado_distinto_ya_es_otro_listado() {
    let t = Temporal::nueva("encabezado");
    let (p, txt, dl) = con_dl(&t.0);
    std::fs::remove_file(dl).unwrap();
    let fc = p.lectura.niveles[0].meta.fc.clone().unwrap();
    let bytes = std::fs::read(&txt).unwrap();
    let texto: String = bytes.iter().map(|&b| char::from(b)).collect();
    let nuevo = texto.replace(&fc, "355");
    std::fs::write(&txt, nuevo.chars().map(|c| c as u8).collect::<Vec<_>>()).unwrap();
    let datos = p.datos().unwrap().unwrap();
    assert_eq!(datos.niveles[0].meta.fc.as_deref(), Some("355"));
}

#[cfg(windows)]
#[test]
fn con_el_dl_tomado_se_lee_el_listado_nuevo() {
    use std::os::windows::fs::OpenOptionsExt;
    let t = Temporal::nueva("dl-tomado");
    let (p, txt, dl) = con_dl(&t.0);
    cambiar(&txt);
    let mut exclusivo = std::fs::OpenOptions::new();
    let _tomado = exclusivo.read(true).share_mode(0).open(dl).unwrap();
    let datos = p.datos().unwrap().unwrap();
    assert_eq!(datos.niveles[0].mom[&2].msy, "5.555");
    assert!(datos.avisos.iter().any(|a| a.contains("no se contrastó")));
}
