//! Pruebas del espectro por punto contra lecturas hechas sobre las figuras.

use super::datos::mapas;
use super::*;

fn consulta(lat: f64, lon: f64, clase: ClaseSitio, codigo: Codigo) -> Consulta {
    Consulta {
        punto: Punto { lat, lon },
        clase,
        codigo,
        origen_r001: OrigenR001::Tabla,
    }
}

fn cerca(a: f64, b: f64, margen: f64) -> bool {
    (a - b).abs() <= margen
}

#[test]
fn santo_domingo_queda_en_zona_ii_con_los_valores_bajos_del_mapa() {
    // Figura 4: entre la curva cerrada de 0.62 g y la maestra de 0.70 g. Figura 5: 0.22 a 0.30 g.
    let u = ubicar(Punto {
        lat: 18.47,
        lon: -69.90,
    })
    .unwrap();
    assert_eq!((u.zona, u.zona_por_ss), (Zona::II, Zona::II));
    assert!(u.ss_mapa > 0.60 && u.ss_mapa < 0.70, "{}", u.ss_mapa);
    assert!(u.s1_mapa > 0.20 && u.s1_mapa < 0.30, "{}", u.s1_mapa);
    assert!(!u.campo_cercano && !u.en_area_rayada);
}

#[test]
fn santiago_queda_en_zona_i_cerca_del_maximo() {
    // Figura 4: sobre la segunda curva fina por encima de la maestra de 1.40 g.
    let u = ubicar(Punto {
        lat: 19.45,
        lon: -70.69,
    })
    .unwrap();
    assert_eq!(u.zona, Zona::I);
    assert!(cerca(u.ss_mapa, 1.43, 0.015), "{}", u.ss_mapa);
    assert!(cerca(u.s1_mapa, 0.73, 0.015), "{}", u.s1_mapa);
    // El centro queda a unos 7 km de la Falla Septentrional, fuera del área rayada.
    assert!(
        !u.campo_cercano && cerca(u.distancia_a_falla_km, 7.5, 1.0),
        "{u:?}"
    );
}

#[test]
fn la_vega_queda_dentro_del_area_rayada_de_campo_cercano() {
    let u = ubicar(Punto {
        lat: 19.22,
        lon: -70.53,
    })
    .unwrap();
    assert!(
        u.en_area_rayada && u.campo_cercano && u.distancia_a_falla_km < 3.0,
        "{u:?}"
    );
    assert!(
        cerca(u.ss_mapa, 1.32, 0.02) && cerca(u.s1_mapa, 0.66, 0.015),
        "{u:?}"
    );
}

#[test]
fn los_valores_del_mapa_no_salen_del_rango_de_sus_rotulos() {
    let (mut ss, mut s1) = ((f64::MAX, f64::MIN), (f64::MAX, f64::MIN));
    for c in &mapas().cabeceras.valores {
        let u = ubicar(Punto {
            lat: c.lat,
            lon: c.lon,
        })
        .unwrap_or_else(|e| panic!("{}: {e}", c.cabecera));
        ss = (ss.0.min(u.ss_mapa), ss.1.max(u.ss_mapa));
        s1 = (s1.0.min(u.s1_mapa), s1.1.max(u.s1_mapa));
    }
    assert!(ss.0 >= 0.60 && ss.1 <= 1.52, "{ss:?}");
    assert!(s1.0 >= 0.22 && s1.1 <= 0.78, "{s1:?}");
}

#[test]
fn las_cabeceras_caen_en_la_zona_que_les_da_el_articulo_10_del_r001() {
    let lista = &mapas().cabeceras;
    let mut distintas = Vec::new();
    for c in lista.valores.iter().chain(&lista.otras_localidades_art10) {
        let u = ubicar(Punto {
            lat: c.lat,
            lon: c.lon,
        })
        .unwrap_or_else(|e| panic!("{}: {e}", c.cabecera));
        if format!("{:?}", u.zona) != c.zona_art10 {
            distintas.push(format!(
                "{} ({:.1} km del límite)",
                c.cabecera, u.distancia_al_limite_de_zonas_km
            ));
        }
    }
    assert!(distintas.is_empty(), "{distintas:?}");
}

#[test]
fn un_punto_en_el_mar_o_en_haiti_es_un_error_y_no_una_extrapolacion() {
    for (lat, lon) in [(18.0, -69.5), (19.0, -72.5), (20.5, -70.0), (18.15, -68.70)] {
        let e = ubicar(Punto { lat, lon }).unwrap_err().to_string();
        assert!(
            e.contains("fuera de la República Dominicana") || e.contains("isla"),
            "{lat},{lon}: {e}"
        );
    }
}

#[test]
fn latitud_y_longitud_invertidas_se_avisan() {
    let e = ubicar(Punto {
        lat: -69.9,
        lon: 18.47,
    })
    .unwrap_err()
    .to_string();
    assert!(e.contains("invertidas"), "{e}");
    assert!(ubicar(Punto {
        lat: f64::NAN,
        lon: -70.0
    })
    .is_err());
}

#[test]
fn el_r001_por_tabla_da_los_valores_de_su_zona() {
    let e = espectro(consulta(18.47, -69.90, ClaseSitio::D, Codigo::R001)).unwrap();
    assert_eq!((e.ss, e.s1, e.fa, e.fv), (0.95, 0.55, 1.2, 1.5));
    assert!(cerca(e.parametros.sds, 0.76, 1e-9) && cerca(e.parametros.sd1, 0.55, 1e-9));
    assert!(cerca(e.parametros.ts, 0.7237, 1e-4) && cerca(e.parametros.t0.unwrap(), 0.1447, 1e-4));
    assert!(e.categoria_de_diseno_sismico.is_none());
}

#[test]
fn el_cdcrd_lee_el_mapa_y_da_menos_que_la_tabla_del_r001_en_santo_domingo() {
    let cdcrd = espectro(consulta(18.47, -69.90, ClaseSitio::D, Codigo::Cdcrd)).unwrap();
    let r001 = espectro(consulta(18.47, -69.90, ClaseSitio::D, Codigo::R001)).unwrap();
    assert_eq!(cdcrd.ss, cdcrd.ubicacion.ss_mapa);
    assert!(
        cdcrd.parametros.sds < r001.parametros.sds,
        "{} {}",
        cdcrd.parametros.sds,
        r001.parametros.sds
    );
    let p = cdcrd.parametros;
    assert!(cerca(p.sds, 2.0 / 3.0 * cdcrd.fa * cdcrd.ss, 1e-4));
    assert!(cerca(p.sd1, 2.0 / 3.0 * cdcrd.fv * cdcrd.s1, 1e-4));
    assert_eq!(
        cdcrd.categoria_de_diseno_sismico.unwrap().riesgo_i_ii_iii,
        "D"
    );
}

#[test]
fn el_r001_por_mapa_usa_las_mismas_curvas_que_el_cdcrd() {
    let mut c = consulta(18.81, -71.23, ClaseSitio::C, Codigo::R001);
    c.origen_r001 = OrigenR001::Mapa;
    let r001 = espectro(c).unwrap();
    let cdcrd = espectro(consulta(18.81, -71.23, ClaseSitio::C, Codigo::Cdcrd)).unwrap();
    assert_eq!((r001.ss, r001.s1), (cdcrd.ss, cdcrd.s1));
}

#[test]
fn en_campo_cercano_la_meseta_arranca_en_cero_y_no_se_reduce() {
    let e = espectro(consulta(19.22, -70.53, ClaseSitio::D, Codigo::Cdcrd)).unwrap();
    assert!(e.ubicacion.campo_cercano && e.parametros.t0.is_none());
    assert!(cerca(e.parametros.sds, e.fa * e.ss, 1e-4));
    assert_eq!(e.curva[0], (0.0, redondear(e.parametros.sds, 5)));
}

#[test]
fn cerca_del_limite_de_zonas_o_de_los_5_km_se_avisa() {
    // Bonao queda a menos de 5 km del límite dibujado entre zonas.
    let u = ubicar(Punto {
        lat: 18.905,
        lon: -70.409,
    })
    .unwrap();
    assert!(u.distancia_al_limite_de_zonas_km < 2.0, "{u:?}");
    assert!(
        u.avisos
            .iter()
            .any(|a| a.contains("Zona") || a.contains("zonas")),
        "{:?}",
        u.avisos
    );
}

/// Avisos de lectura poco firme de `nombre` en el punto.
fn avisos_de_rotulos(lat: f64, lon: f64, nombre: &str) -> Vec<String> {
    let u = ubicar(Punto { lat, lon }).unwrap();
    let de_rotulos = |a: &String| a.starts_with(&format!("{nombre} = ")) && a.contains("rótulos");
    u.avisos.into_iter().filter(de_rotulos).collect()
}

#[test]
fn entre_las_curvas_rotuladas_110_y_115_no_se_avisa_de_los_rotulos() {
    // Dos puntos dentro de la curva rotulada 1.15 (en el segundo la malla se pasa 0.0012 g del
    // rótulo) e Higüey, entre la de 1.10 y la de 1.15.
    for (lat, lon, ss) in [
        (18.6924, -68.4601, 1.15),
        (18.598, -68.520, 1.151),
        (18.617, -68.708, 1.114),
    ] {
        let u = ubicar(Punto { lat, lon }).unwrap();
        assert!(cerca(u.ss_mapa, ss, 0.0006), "{u:?}");
        assert!(u.avisos.iter().all(|a| !a.starts_with("Ss = ")), "{u:?}");
    }
}

#[test]
fn donde_los_rotulos_saltan_se_avisa_sin_decir_que_faltan() {
    // Ss entre 1.15 y 1.30, Ss entre 0.70 y 0.90, y S1 entre 0.30 y 0.50.
    for (lat, lon, nombre, tramo) in [
        (18.96, -70.04, "Ss", "1.15 a 1.30"),
        (18.806, -71.23, "Ss", "0.70 a 0.90"),
        (18.806, -71.23, "S1", "0.30 a 0.50"),
    ] {
        let avisos = avisos_de_rotulos(lat, lon, nombre);
        assert_eq!(avisos.len(), 1, "{nombre} {tramo}: {avisos:?}");
        assert!(avisos[0].contains(tramo), "{avisos:?}");
        assert!(!avisos[0].contains("sin rótulo"), "{avisos:?}");
    }
}

#[test]
fn el_texto_para_etabs_son_dos_columnas_sin_encabezado() {
    let e = espectro(consulta(18.47, -69.90, ClaseSitio::D, Codigo::R001)).unwrap();
    let texto = texto_para_etabs(&e);
    let filas: Vec<Vec<f64>> = texto
        .lines()
        .map(|l| l.split(' ').map(|x| x.parse().unwrap()).collect())
        .collect();
    assert_eq!(filas.len(), e.curva.len());
    assert!(filas.iter().all(|f| f.len() == 2));
    assert_eq!(filas[0], vec![0.0, 0.304]);
    assert!(cerca(filas[filas.len() - 1][1], 0.55 / 6.0, 1e-5));
}

#[test]
fn una_cabecera_se_busca_sin_acentos_ni_mayusculas() {
    let (p, nombre) = cabecera("  san francisco de macoris ").unwrap();
    assert_eq!((p.lat, p.lon), (19.301, -70.253));
    assert!(nombre.contains("Duarte"));
    assert_eq!(
        cabecera("Monseñor Nouel").unwrap().1,
        "Bonao (Monseñor Nouel)"
    );
    assert!(cabecera("Atlántida")
        .unwrap_err()
        .to_string()
        .contains("--lat"));
}

#[test]
fn las_clases_y_los_codigos_se_leen_del_texto() {
    assert_eq!(ClaseSitio::leer(" d ").unwrap(), ClaseSitio::D);
    assert!(ClaseSitio::leer("F")
        .unwrap_err()
        .to_string()
        .contains("específica"));
    assert!(ClaseSitio::leer("G").is_err());
    assert_eq!(Codigo::leer("R-001").unwrap(), Codigo::R001);
    assert_eq!(Codigo::leer("CDCRD").unwrap(), Codigo::Cdcrd);
    assert!(Codigo::leer("asce").is_err());
}

#[test]
fn las_capas_del_mapa_traen_todo_lo_que_se_dibuja() {
    let c = capas_del_mapa();
    assert!(c.contorno.len() > 1000 && c.limite_de_zonas.len() > 30);
    assert!(c.curvas_ss.len() > 50 && c.curvas_s1.len() > 40 && c.fallas.len() > 100);
    assert_eq!(c.areas_de_campo_cercano.len(), 8);
    let (oeste, sur, este, norte) = c.encuadre;
    assert!(
        oeste < -71.9 && este > -68.4 && sur < 17.7 && norte > 19.9,
        "{:?}",
        c.encuadre
    );
}
