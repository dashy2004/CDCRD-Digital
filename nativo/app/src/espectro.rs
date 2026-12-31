//! Orden de consola que da el espectro de diseño de un punto del mapa.

use std::path::Path;
use std::process::ExitCode;

use cdcrd_nucleo::datos::guardar_json;
use cdcrd_nucleo::sitio::{self, ClaseSitio, Codigo, Consulta, Espectro, OrigenR001, Punto};
use cdcrd_nucleo::{ErrorNucleo, Resultado};

use crate::revision::opciones;

const ADMITIDAS: [&str; 7] = [
    "--lat",
    "--lon",
    "--lugar",
    "--sitio",
    "--codigo",
    "--r001-por",
    "-o",
];

fn entrada(mensaje: impl Into<String>) -> ErrorNucleo {
    ErrorNucleo::Entrada(mensaje.into())
}

fn numero(texto: &str, nombre: &str) -> Resultado<f64> {
    let leido = texto.replace(',', ".").parse::<f64>();
    leido.map_err(|_| {
        entrada(format!(
            "{nombre} «{texto}» no es un número; van grados decimales, como 18.47"
        ))
    })
}

/// Arma la consulta a partir de los argumentos; devuelve también el nombre del lugar y la salida.
fn leer<'a>(argumentos: &[&'a str]) -> Resultado<(Consulta, Option<String>, Option<&'a str>)> {
    let o = opciones(argumentos, &ADMITIDAS)?;
    let uno = |clave: &str| match o.get(clave).map(Vec::as_slice) {
        None => Ok(None),
        Some([valor]) => Ok(Some(*valor)),
        Some(_) => Err(entrada(format!("{clave} lleva un solo valor"))),
    };
    let (punto, lugar) = match (uno("--lat")?, uno("--lon")?, o.get("--lugar")) {
        (Some(lat), Some(lon), None) => (
            Punto {
                lat: numero(lat, "la latitud")?,
                lon: numero(lon, "la longitud")?,
            },
            None,
        ),
        (None, None, Some(palabras)) => {
            let (punto, nombre) = sitio::cabecera(&palabras.join(" "))?;
            (punto, Some(nombre))
        }
        _ => {
            return Err(entrada(
                "indique el punto con --lat y --lon, o con --lugar y el nombre de una cabecera",
            ))
        }
    };
    let clase = uno("--sitio")?.ok_or_else(|| {
        entrada("falta --sitio con la clase de sitio (A a E), que sale del estudio de suelos")
    })?;
    let codigo = uno("--codigo")?.map_or(Ok(Codigo::Cdcrd), Codigo::leer)?;
    let origen_r001 = match uno("--r001-por")? {
        None | Some("tabla") => OrigenR001::Tabla,
        Some("mapa") => OrigenR001::Mapa,
        Some(otro) => {
            return Err(entrada(format!(
                "--r001-por admite tabla o mapa, no «{otro}»"
            )))
        }
    };
    if codigo == Codigo::Cdcrd && o.contains_key("--r001-por") {
        return Err(entrada(
            "--r001-por solo vale con --codigo r001: el CDCRD siempre lee el mapa",
        ));
    }
    let consulta = Consulta {
        punto,
        clase: ClaseSitio::leer(clase)?,
        codigo,
        origen_r001,
    };
    Ok((consulta, lugar, uno("-o")?))
}

fn resumen(e: &Espectro, lugar: Option<&str>) -> String {
    let u = &e.ubicacion;
    let p = &e.parametros;
    let campo = if u.campo_cercano { "sí" } else { "no" };
    let t0 = p.t0.map_or("no aplica".to_owned(), |t| format!("{t:.3} s"));
    let mut lineas = vec![
        format!("Espectro de diseño elástico — {}", e.codigo),
        format!(
            "Punto: latitud {}, longitud {}{}",
            u.lat,
            u.lon,
            lugar.map_or(String::new(), |l| format!(
                " — {l}, coordenadas aproximadas"
            ))
        ),
        format!(
            "Zona {:?} · sitio clase {} · campo cercano: {campo} (falla más cercana a {} km)",
            u.zona, e.clase_sitio, u.distancia_a_falla_km
        ),
        format!(
            "Ss = {:.3} g · S1 = {:.3} g ({}); en el mapa, {:.3} y {:.3}",
            e.ss, e.s1, e.origen_de_ss_y_s1, u.ss_mapa, u.s1_mapa
        ),
        format!(
            "Fa = {:.3} · Fv = {:.3} · SMS = {:.3} g · SM1 = {:.3} g",
            e.fa, e.fv, p.sms, p.sm1
        ),
        format!(
            "SDS = {:.3} g · SD1 = {:.3} g · T0 = {t0} · Ts = {:.3} s",
            p.sds, p.sd1, p.ts
        ),
    ];
    if let Some(c) = &e.categoria_de_diseno_sismico {
        lineas.push(format!(
            "Categoría de diseño sísmico: {} (riesgo I, II o III) · {} (riesgo IV)",
            c.riesgo_i_ii_iii, c.riesgo_iv
        ));
    }
    lineas.push("Fuentes:".to_owned());
    lineas.extend(e.fuentes.iter().map(|f| format!("  - {f}")));
    if !e.avisos.is_empty() {
        lineas.push("Avisos:".to_owned());
        lineas.extend(e.avisos.iter().map(|a| format!("  - {a}")));
    }
    lineas.join("\n")
}

pub fn espectro(argumentos: &[&str]) -> Resultado<ExitCode> {
    let (consulta, lugar, salida) = leer(argumentos)?;
    let e = sitio::espectro(consulta)?;
    println!("{}", resumen(&e, lugar.as_deref()));
    match salida.map(Path::new) {
        None => {
            println!("T (s)    Sa (g)");
            print!("{}", sitio::texto_para_etabs(&e));
        }
        Some(ruta) => {
            match ruta
                .extension()
                .and_then(|x| x.to_str())
                .map(str::to_lowercase)
                .as_deref()
            {
                Some("json") => guardar_json(ruta, &e)?,
                Some("txt") => std::fs::write(ruta, sitio::texto_para_etabs(&e))
                    .map_err(|causa| ErrorNucleo::archivo(ruta, causa))?,
                _ => {
                    return Err(entrada(format!(
                        "la salida {} debe terminar en .json o .txt",
                        ruta.display()
                    )))
                }
            }
            println!("Curva T–Sa en {}", ruta.display());
        }
    }
    Ok(ExitCode::SUCCESS)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn lee_el_punto_por_coordenadas_con_longitud_negativa() {
        let (c, lugar, salida) = leer(&[
            "--lat", "18.47", "--lon", "-69.90", "--sitio", "d", "-o", "e.txt",
        ])
        .unwrap();
        assert_eq!((c.punto.lat, c.punto.lon), (18.47, -69.90));
        assert_eq!(
            (c.clase, c.codigo, c.origen_r001),
            (ClaseSitio::D, Codigo::Cdcrd, OrigenR001::Tabla)
        );
        assert_eq!((lugar, salida), (None, Some("e.txt")));
    }

    #[test]
    fn lee_el_punto_por_el_nombre_de_la_cabecera() {
        let (c, lugar, _) = leer(&[
            "--lugar",
            "San",
            "Juan",
            "de",
            "la",
            "Maguana",
            "--sitio",
            "C",
            "--codigo",
            "r001",
            "--r001-por",
            "mapa",
        ])
        .unwrap();
        assert_eq!(
            (c.punto.lat, c.codigo, c.origen_r001),
            (18.806, Codigo::R001, OrigenR001::Mapa)
        );
        assert!(lugar.unwrap().contains("San Juan"));
    }

    #[test]
    fn sin_punto_sin_sitio_o_con_opciones_que_no_casan_es_un_error() {
        for (a, parte) in [
            (&["--sitio", "D"][..], "--lat y --lon"),
            (&["--lat", "18.4", "--sitio", "D"], "--lat y --lon"),
            (&["--lat", "18.4", "--lon", "-69.9"], "falta --sitio"),
            (
                &[
                    "--lat", "18.4", "--lon", "-69.9", "--lugar", "Azua", "--sitio", "D",
                ],
                "--lat y --lon",
            ),
            (
                &["--lat", "norte", "--lon", "-69.9", "--sitio", "D"],
                "no es un número",
            ),
            (
                &[
                    "--lat",
                    "18.4",
                    "--lon",
                    "-69.9",
                    "--sitio",
                    "D",
                    "--r001-por",
                    "mapa",
                ],
                "solo vale con",
            ),
            (
                &["--lat", "18.4", "--lon", "-69.9", "--sitio", "F"],
                "específica",
            ),
        ] {
            let e = leer(a).map(|_| ()).unwrap_err().to_string();
            assert!(e.contains(parte), "{a:?}: {e}");
        }
    }

    #[test]
    fn el_resumen_dice_de_donde_sale_cada_dato() {
        let (c, _, _) = leer(&["--lat", "18.47", "--lon", "-69.90", "--sitio", "D"]).unwrap();
        let texto = resumen(&sitio::espectro(c).unwrap(), None);
        for parte in [
            "Zona II",
            "Figuras 4 y 5",
            "Tablas 7 y 8",
            "Categoría de diseño sísmico: D",
        ] {
            assert!(texto.contains(parte), "falta «{parte}» en:\n{texto}");
        }
    }
}
