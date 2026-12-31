//! Los capítulos de cargas y de losas en unidades del SI: se convierte al imprimir, no cambia
//! ninguna comparación y no queda ninguna unidad técnica. Datos inventados y el sistema de
//! demostración del repositorio.

mod documento_comun;

use std::path::Path;

use cdcrd_nucleo::cargas::Sobrecarga;
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{armar, Datos};
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use documento_comun::{hay, texto};

fn generar(datos: &Datos, unidades: &str) -> Generada {
    let cfg = Memoria {
        unidades: unidades.into(),
        ..Memoria::default()
    };
    memoria::generar(Entrada {
        cfg: &cfg,
        datos,
        verificaciones: &[],
        carpetas_imagenes: &[],
    })
    .unwrap()
}

/// Entrepiso y techo, en tonf y metros como los guarda el libro de cargas.
fn sobrecarga(peso_del_hormigon: f64, qu_de_techo: f64) -> Vec<Sobrecarga> {
    let bloque = |qu: f64| Sobrecarga {
        espesores: vec![[0.12, peso_del_hormigon, 0.288, 0.469]],
        pesos: vec![("Mosaicos".into(), 0.03, 2.3, 0.069)],
        vivas: vec![("Oficinas".into(), 0.25)],
        resumen: vec![("Interior".into(), 0.5, 0.2, qu)],
        ..Sobrecarga::default()
    };
    vec![bloque(0.92), bloque(qu_de_techo)]
}

/// Las 27 losas del sistema de demostración, con un libro de cargas inventado.
fn demo(sobrecarga: Vec<Sobrecarga>) -> Datos {
    let raiz = Path::new(env!("CARGO_MANIFEST_DIR"));
    let ejemplo = raiz.join("../../calculo/memoria-diseno/ejemplo");
    Datos {
        sobrecarga,
        ..armar(&ejemplo.join("fuentes.json")).unwrap()
    }
}

fn escrito(g: &Generada) -> String {
    format!("{}\n{}", texto(g), g.observaciones.join("\n"))
}

/// Las unidades técnicas que quedan en un texto.
fn tecnicas(t: &str) -> Vec<&str> {
    let palabras = t.split(|c: char| !c.is_alphanumeric());
    let sueltas = palabras.filter(|p| ["ton", "tonf", "kgf"].contains(p));
    let compuestas = ["kg/cm", "t/m²", "t/m³", "ton/", "ton·"];
    sueltas
        .chain(compuestas.into_iter().filter(|u| t.contains(u)))
        .collect()
}

#[test]
fn en_si_no_queda_ninguna_unidad_tecnica_en_cargas_ni_en_losas() {
    // Con un libro que no cuadra, para que también salgan sus observaciones.
    let g = generar(&demo(sobrecarga(1.9, 1.04)), "SI");
    let t = escrito(&g);
    assert_eq!(tecnicas(&t), Vec::<&str>::new(), "{t}");
    hay(
        &t,
        &[
            "Cuantificación de cargas",
            "Diseño de losas",
            "(kN/m²)",
            "kN·m/m",
            "MPa",
        ],
    );
}

#[test]
fn las_cargas_salen_en_kn_por_metro_cuadrado() {
    let t = texto(&generar(&demo(sobrecarga(2.4, 0.92)), "SI"));
    hay(
        &t,
        &[
            // 2.40 tonf/m³ son 23.54 kN/m³.
            "peso unitario del hormigón de 23.54 kN/m³.",
            "Espesor (m)|γ (kN/m³)|w (kN/m²)|",
            // El espesor no cambia; 2.3 tonf/m³ y 0.069 tonf/m², sí.
            "Entrepiso|Mosaicos|0.03|22.56|0.68|",
            "Entrepiso|Oficinas|2.45|",
            "Espesor h (cm)|Peso propio (kN/m²)|qd entrepiso (kN/m²)|qd techo (kN/m²)|",
            "12|2.82|4.60|4.60|",
            "qd (kN/m²)|ql (kN/m²)|qu (kN/m²)|",
            "Entrepiso|Interior|4.90|1.96|9.02|",
        ],
    );
}

#[test]
fn las_losas_salen_con_sus_momentos_en_kn_m_por_metro() {
    let t = texto(&generar(&demo(Vec::new()), "SI"));
    hay(
        &t,
        &[
            "Los momentos están en kN·m/m",
            "qu (kN/m²)|",
            // El listado da f'c = 210 kg/cm² y un momento de 4.413 ton·m/m.
            "f'c = 20.6 MPa",
            "|43.277|",
            "losas que concurren (kN·m/m)",
        ],
    );
    assert!(!t.contains("|4.413|"), "{t}");
}

#[test]
fn sin_unidades_los_dos_capitulos_salen_como_siempre() {
    let datos = demo(sobrecarga(1.9, 1.04));
    let g = generar(&datos, "");
    let de_siempre = escrito(&g);
    hay(
        &de_siempre,
        &[
            "peso unitario del hormigón de 2.40 ton/m³.",
            "Espesor (m)|γ (ton/m³)|w (ton/m²)|",
            "Entrepiso|Mosaicos|0.03|2.30|0.07|",
            "Entrepiso|Interior|0.50|0.20|0.92|",
            "Los momentos están en ton·m/m",
            "qu (t/m²)|",
            "f'c = 210 kg/cm² · fy = ",
            "|4.413|",
            "el libro usa un peso unitario del hormigón de 1.90 ton/m³, no de 2.40.",
            "el libro da qu = 1.04 ton/m² para «Interior» y con 1.2·qd + 1.6·ql resulta 0.92.",
        ],
    );
    assert_eq!(escrito(&generar(&datos, "tecnicas")), de_siempre);
    assert!(!de_siempre.contains("kN"), "{de_siempre}");
}

#[test]
fn las_comparaciones_no_dependen_de_las_unidades() {
    // Lo que no cuadra se decide con lo guardado: sale lo mismo, escrito en otra unidad.
    let no_cuadra = demo(sobrecarga(1.9, 1.04));
    let en_si = generar(&no_cuadra, "SI").observaciones;
    assert_eq!(en_si.len(), generar(&no_cuadra, "").observaciones.len());
    hay(
        &en_si.join("\n"),
        &[
            "el libro usa un peso unitario del hormigón de 18.63 kN/m³, no de 23.54.",
            "el libro da qu = 10.20 kN/m² para «Interior» y con 1.2·qd + 1.6·ql resulta 9.02.",
        ],
    );
    // Y lo que cuadra en toneladas no deja de cuadrar por el redondeo en kN.
    let cuadra = demo(sobrecarga(2.4, 0.92));
    assert_eq!(
        generar(&cuadra, "SI").observaciones,
        generar(&cuadra, "").observaciones
    );
}
