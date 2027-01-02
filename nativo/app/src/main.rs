//! Consola de CDCRD-Digital: lee losas, verifica contra el CDCRD y genera la memoria.

mod espectro;
mod revision;
mod sismo;

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use cdcrd_nucleo::cargas::SinHojas;
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{armar, guardar_json, leer_json, Datos};
use cdcrd_nucleo::memoria::Entrada;
use cdcrd_nucleo::proyecto::{Contenido, EXTENSION};
use cdcrd_nucleo::verificaciones::Verificacion;
use cdcrd_nucleo::{memoria, verificaciones, ErrorNucleo, Resultado};
use serde_json::Value;

const AYUDA: &str = "\
cdcrd — cálculo y memoria de CDCRD-Digital, sin internet y sin IA

  cdcrd datos <fuentes.json> <data.json>
      Lee lo que declara el manifiesto: listados de losas, libro de cargas y edificios de ETABS
      (el Excel que exporta el programa, con sus hojas de espectro y del Art. 38).
  cdcrd memoria <fuentes.json | data.json> <memoria.docx> [--memoria <memoria.json>] [--imagenes <carpeta>]
      Genera el Word. Si memoria.json no existe, lo crea para que se edite.
  cdcrd memoria <proyecto.cdcrd> <memoria.docx> [--imagenes <carpeta>]
      Genera el Word de un proyecto guardado desde la ventana, con sus verificaciones.
  cdcrd memoria <memoria.json> <memoria.docx> [--imagenes <carpeta>]
      Genera el Word de una memoria que solo lleva capítulos propios («capitulos»), sin losas ni
      edificios. Si el contenido tiene errores, los dice todos y no escribe el documento.
  cdcrd verificar <verificación> <entrada.json> [-o <salida.json>]
      Comprueba contra el CDCRD. Termina con 0 si CUMPLE o no aplica, y con 1 en los demás casos.
  cdcrd verificaciones
      Lista las verificaciones disponibles.
  cdcrd comparar <antes.dxf> <después.dxf> [--tolerancia <t>] [-o <informe.json>]
      Dice qué objetos faltan, son nuevos o cambian entre dos versiones de un dibujo.
      Termina con 0 si no hay diferencias y con 1 si las hay.
  cdcrd auditar <piezas.csv> --niveles <z1> <z2>… [--ajenos <nivel>…] [--otro <otro.csv>] [-o <informe.json>]
      Busca piezas que cruzan un nivel, sin tipo, sin marca o repetidas en otro modelo.
      Las elevaciones van en m. Termina con 0 si no hay hallazgos y con 1 si los hay.
  cdcrd espectro (--lat <lat> --lon <lon> | --lugar <cabecera>) --sitio <A-E> [--codigo cdcrd|r001]
                 [--r001-por tabla|mapa] [-o <espectro.json | espectro.txt>]
      Espectro elástico de diseño de un punto, leído de las Figuras 3 a 6 del CDCRD. Con r001
      da el del reglamento anterior para comparar. El .txt son dos columnas, período en s y
      aceleración en g, sin encabezado: lo que importa ETABS como «Period vs Value».
  cdcrd sismo <proyecto.json> [-o <sismo.json>]
      Cálculo sísmico con el CDCRD desde el libro de tablas de ETABS: peso sísmico, período,
      cortante en la base, reparto por niveles, factor de escala y combinaciones. El proyecto
      declara el sitio, la categoría de riesgo, el sistema de la Tabla 11 y el papel de cada
      caso. Termina con 0 si queda COMPLETO y con 1 si falta algún dato.
  cdcrd --version
";

/// Uso incorrecto o archivo ilegible; se distingue de una verificación que no cumple.
const CODIGO_DE_ERROR: u8 = 2;

fn main() -> ExitCode {
    let argumentos: Vec<String> = std::env::args().skip(1).collect();
    match ejecutar(&argumentos) {
        Ok(codigo) => codigo,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::from(CODIGO_DE_ERROR)
        }
    }
}

fn ejecutar(argumentos: &[String]) -> Resultado<ExitCode> {
    let a: Vec<&str> = argumentos.iter().map(String::as_str).collect();
    if a.iter().any(|x| matches!(*x, "--help" | "-h")) {
        print!("{AYUDA}");
        return Ok(ExitCode::SUCCESS);
    }
    match a.as_slice() {
        ["datos", fuentes, salida] => leer_datos(Path::new(fuentes), Path::new(salida)),
        ["memoria", entrada, salida, opciones @ ..] => generar_memoria(
            Path::new(entrada),
            Path::new(salida),
            &Opciones::leer(opciones)?,
        ),
        ["verificar", nombre, entrada] => verificar(nombre, Path::new(entrada), None),
        ["verificar", nombre, entrada, "-o", salida] => {
            verificar(nombre, Path::new(entrada), Some(Path::new(salida)))
        }
        ["verificaciones"] => {
            for nombre in verificaciones::NOMBRES {
                println!(
                    "{nombre:<28} {}",
                    verificaciones::titulo(nombre).unwrap_or_default()
                );
            }
            Ok(ExitCode::SUCCESS)
        }
        ["comparar", antes, despues, opciones @ ..] => revision::comparar(antes, despues, opciones),
        ["auditar", tabla, opciones @ ..] => revision::auditar(tabla, opciones),
        ["espectro", opciones @ ..] => espectro::espectro(opciones),
        ["sismo", opciones @ ..] => sismo::sismo(opciones),
        ["--version"] => {
            println!("cdcrd {}", env!("CARGO_PKG_VERSION"));
            Ok(ExitCode::SUCCESS)
        }
        [] | ["ayuda"] => {
            print!("{AYUDA}");
            Ok(ExitCode::SUCCESS)
        }
        _ => Err(ErrorNucleo::Entrada(format!(
            "orden no reconocida\n\n{AYUDA}"
        ))),
    }
}

#[derive(Default)]
struct Opciones {
    memoria: Option<PathBuf>,
    imagenes: Option<PathBuf>,
}

impl Opciones {
    fn leer(argumentos: &[&str]) -> Resultado<Self> {
        let mut o = Self::default();
        for par in argumentos.chunks(2) {
            match par {
                ["--memoria", v] => o.memoria = Some(v.into()),
                ["--imagenes", v] => o.imagenes = Some(v.into()),
                _ => {
                    return Err(ErrorNucleo::Entrada(format!(
                        "opción no reconocida: {}",
                        par.join(" ")
                    )))
                }
            }
        }
        Ok(o)
    }
}

/// Evita que un argumento mal puesto escriba encima de un archivo de entrada.
fn comprobar_salida(salida: &Path, extension: &str, entrada: &Path) -> Resultado<()> {
    if !salida
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(extension))
    {
        return Err(ErrorNucleo::Entrada(format!(
            "la salida {} debe terminar en .{extension}",
            salida.display()
        )));
    }
    match (salida.canonicalize(), entrada.canonicalize()) {
        (Ok(s), Ok(e)) if s == e => Err(ErrorNucleo::Entrada(format!(
            "la salida y la entrada son el mismo archivo: {}",
            salida.display()
        ))),
        _ => Ok(()),
    }
}

fn leer_datos(fuentes: &Path, salida: &Path) -> Resultado<ExitCode> {
    comprobar_salida(salida, "json", fuentes)?;
    let datos = armar(fuentes)?;
    guardar_json(salida, &datos)?;
    println!(
        "Niveles leídos: {}. Bloques leídos: {}. Datos en {}",
        datos.niveles.len(),
        datos.bloques.len(),
        salida.display()
    );
    mostrar("Avisos", &datos.avisos);
    Ok(ExitCode::SUCCESS)
}

/// Admite el manifiesto de fuentes o unos datos ya leídos.
fn datos_de(entrada: &Path) -> Resultado<Datos> {
    let v = leer_json(entrada)?;
    let alguno = |lista: &str, leido: fn(&Value) -> bool| {
        let elementos = v[lista].as_array();
        elementos.is_some_and(|x| x.iter().any(leido))
    };
    // En un manifiesto, «etabs» es la ruta de un modelo; en unos datos, sus resultados.
    let ya_leidos = alguno("niveles", |n| n.get("mom").is_some())
        || alguno("bloques", |b| b["etabs"].is_object());
    if ya_leidos {
        serde_json::from_value(v).map_err(|e| ErrorNucleo::formato(entrada, e))
    } else {
        armar(entrada)
    }
}

fn generar_memoria(entrada: &Path, salida: &Path, o: &Opciones) -> Resultado<ExitCode> {
    comprobar_salida(salida, "docx", entrada)?;
    if entrada
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(EXTENSION))
    {
        return generar_del_proyecto(entrada, salida, o);
    }
    if solo_capitulos_propios(&leer_json(entrada)?) {
        return generar_de_la_memoria(entrada, salida, o);
    }
    let datos = datos_de(entrada)?;
    let editable = o
        .memoria
        .clone()
        .unwrap_or_else(|| salida.with_file_name("memoria.json"));
    let cfg = if editable.exists() {
        Memoria::leer(&editable)?
    } else {
        let nueva = Memoria::default();
        guardar_json(&editable, &nueva)?;
        println!(
            "Se creó {}; edítelo y repita para completar el documento.",
            editable.display()
        );
        nueva
    };
    let junto = editable.parent().map(Path::to_path_buf);
    let carpetas: Vec<PathBuf> = o.imagenes.clone().into_iter().chain(junto).collect();
    escribir_memoria(
        Entrada {
            cfg: &cfg,
            datos: &datos,
            verificaciones: &[],
            carpetas_imagenes: &carpetas,
        },
        salida,
    )
}

/// Un `memoria.json` dado como entrada: declara capítulos propios o la lectura de Tekla, y
/// ninguna otra fuente de datos del programa.
fn solo_capitulos_propios(v: &Value) -> bool {
    let con_algo = |clave: &str| v.get(clave).is_some_and(|x| !x.is_null());
    let fuentes = [
        "niveles",
        "bloques",
        "bloques_json",
        "cargas",
        "fundaciones",
    ];
    let con_tekla = v["tekla"].as_str().is_some_and(|t| !t.trim().is_empty());
    (con_algo("capitulos") || con_tekla) && !fuentes.iter().any(|f| con_algo(f))
}

/// La memoria de un `memoria.json` que solo lleva capítulos propios.
fn generar_de_la_memoria(ruta: &Path, salida: &Path, o: &Opciones) -> Resultado<ExitCode> {
    if o.memoria.is_some() {
        return Err(ErrorNucleo::Entrada(
            "la entrada ya es el memoria.json; quite --memoria".into(),
        ));
    }
    let cfg = Memoria::leer(ruta)?;
    let junto = ruta.parent().map(Path::to_path_buf);
    let carpetas: Vec<PathBuf> = o.imagenes.clone().into_iter().chain(junto).collect();
    escribir_memoria(
        Entrada {
            cfg: &cfg,
            datos: &Datos::default(),
            verificaciones: &[],
            carpetas_imagenes: &carpetas,
        },
        salida,
    )
}

fn generar_del_proyecto(ruta: &Path, salida: &Path, o: &Opciones) -> Resultado<ExitCode> {
    if o.memoria.is_some() {
        return Err(ErrorNucleo::Entrada(
            "el proyecto ya trae los textos de la memoria; quite --memoria".into(),
        ));
    }
    let p = Contenido::abrir(ruta)?;
    let lectura = p.leer()?;
    if let Some(cambios) = lectura.cambios(&p.lectura) {
        println!("Desde que se guardó el proyecto cambió {cambios}.");
    }
    let datos = lectura
        .datos(&p.fuentes, SinHojas::Avisa)?
        .unwrap_or_default();
    let junto = ruta.parent().map(Path::to_path_buf);
    let carpetas: Vec<PathBuf> = o.imagenes.clone().into_iter().chain(junto).collect();
    escribir_memoria(
        Entrada {
            cfg: &p.memoria,
            datos: &datos,
            verificaciones: &p.verificaciones,
            carpetas_imagenes: &carpetas,
        },
        salida,
    )
}

fn escribir_memoria(entrada: Entrada, salida: &Path) -> Resultado<ExitCode> {
    let g = memoria::generar_archivo(entrada, salida)?;
    println!("Memoria en {}", salida.display());
    mostrar("Observaciones", &g.observaciones);
    Ok(ExitCode::SUCCESS)
}

fn verificar(nombre: &str, entrada: &Path, salida: Option<&Path>) -> Resultado<ExitCode> {
    if !verificaciones::NOMBRES.contains(&nombre) {
        return Err(ErrorNucleo::Entrada(format!(
            "no existe la verificación «{nombre}»; las hay: {}",
            verificaciones::NOMBRES.join(", ")
        )));
    }
    // Como en la ventana: lo que no se entiende deja el resultado INCOMPLETO.
    let r = Verificacion {
        tipo: nombre.to_owned(),
        nombre: String::new(),
        en_memoria: false,
        entrada: leer_json(entrada)?,
    }
    .resultado()?;
    match salida {
        Some(ruta) => {
            comprobar_salida(ruta, "json", entrada)?;
            guardar_json(ruta, &r)?;
            println!("Resultado en {}", ruta.display());
        }
        None => println!("{r:#}"),
    }
    // También cumple «CUMPLE CON REQUISITOS ADICIONALES»; los requisitos van en el resultado.
    let cumple =
        verificaciones::veredicto(&r).is_some_and(|v| v.starts_with("CUMPLE") || v == "NO APLICA");
    Ok(ExitCode::from(u8::from(!cumple)))
}

fn mostrar(titulo: &str, textos: &[String]) {
    if textos.is_empty() {
        return;
    }
    println!("{titulo}: {}", textos.len());
    for t in textos {
        println!("  - {t}");
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn la_ayuda_vale_detras_de_cualquier_orden() {
        for a in [
            &["auditar", "--help"][..],
            &["comparar", "-h"],
            &["ayuda"],
            &[],
        ] {
            let a: Vec<String> = a.iter().map(|x| (*x).to_owned()).collect();
            assert!(ejecutar(&a).is_ok(), "{a:?}");
        }
    }

    #[test]
    fn la_salida_no_puede_pisar_la_entrada() {
        let este = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
        assert!(comprobar_salida(&este, "docx", Path::new("fuentes.json")).is_err());
        assert!(comprobar_salida(&este, "toml", &este).is_err());
        assert!(comprobar_salida(Path::new("nueva.docx"), "docx", &este).is_ok());
    }

    #[test]
    fn distingue_unos_bloques_ya_leidos_de_un_manifiesto() {
        let ruta = std::env::temp_dir().join(format!("cdcrd-datos-{}.json", std::process::id()));
        let leer = |texto: &str| {
            std::fs::write(&ruta, texto).unwrap();
            datos_de(&ruta)
        };
        let leidos = leer(r#"{"bloques": [{"nombre": "A", "etabs": {"unidad_long": "m"}}]}"#);
        let manifiesto = leer(r#"{"bloques": [{"nombre": "A", "etabs": "torre.EDB"}]}"#);
        std::fs::remove_file(&ruta).unwrap();
        assert_eq!(leidos.unwrap().bloques[0].nombre, "A");
        assert!(manifiesto.unwrap_err().to_string().contains("etabs_xlsx"));
    }

    #[test]
    fn reconoce_un_memoria_json_que_solo_lleva_capitulos_propios() {
        use serde_json::json;
        assert!(solo_capitulos_propios(
            &json!({"capitulos": ["a.json"], "portada": {}})
        ));
        assert!(solo_capitulos_propios(
            &json!({"capitulos": ["a.json"], "niveles": null})
        ));
        assert!(!solo_capitulos_propios(
            &json!({"capitulos": ["a.json"], "niveles": []})
        ));
        assert!(!solo_capitulos_propios(
            &json!({"niveles": [{"txt": "a.TXT"}]})
        ));
        assert!(!solo_capitulos_propios(&json!({"portada": {}})));
        assert!(solo_capitulos_propios(&json!({"tekla": "tekla.json"})));
        assert!(!solo_capitulos_propios(&json!({"tekla": ""})));
        assert!(!solo_capitulos_propios(
            &json!({"tekla": "tekla.json", "bloques": []})
        ));
        let o = Opciones {
            memoria: Some("m.json".into()),
            ..Opciones::default()
        };
        let e = generar_de_la_memoria(Path::new("m.json"), Path::new("m.docx"), &o);
        assert!(e.unwrap_err().to_string().contains("quite --memoria"));
    }

    #[test]
    fn una_opcion_desconocida_no_se_ignora() {
        assert!(Opciones::leer(&["--memoria", "m.json"])
            .unwrap()
            .memoria
            .is_some());
        assert!(Opciones::leer(&["--memoria"]).is_err());
        assert!(Opciones::leer(&["--otra", "x"]).is_err());
    }
}
