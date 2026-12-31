//! Los capítulos de edificio en unidades del SI: la conversión se hace al imprimir, no cambia
//! ningún veredicto y no deja ninguna unidad técnica en el documento. Datos inventados.

mod bloque_comun;
mod documento_comun;
#[allow(dead_code)]
mod etabs_comun;
mod hojas_comun;
mod nave_comun;

use bloque_comun::{escribir_fuentes, manifiesto, Carpeta};
use cdcrd_nucleo::config::Memoria;
use cdcrd_nucleo::datos::{armar, Datos};
use cdcrd_nucleo::memoria::{self, Entrada, Generada};
use documento_comun::{hay, texto};
use nave_comun::{asignados, datos, nave};

fn generar(datos: &Datos, unidades: &str) -> Result<Generada, String> {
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
    .map_err(|e| e.to_string())
}

/// Un bloque con sus hojas de espectro, cortante basal y Art. 38.
fn con_hojas(nombre: &str) -> Datos {
    let c = Carpeta::nueva(nombre);
    escribir_fuentes(&c.0);
    armar(&manifiesto(&c.0)).unwrap()
}

/// Las unidades técnicas que quedan en un texto, como palabras sueltas.
fn tecnicas(t: &str) -> Vec<&str> {
    let palabras = t.split(|c: char| !c.is_alphanumeric());
    let sueltas = palabras.filter(|p| ["ton", "tonf", "kgf"].contains(p));
    sueltas.chain(t.matches("kg/cm")).collect()
}

#[test]
fn en_si_no_queda_ninguna_unidad_tecnica() {
    for (nombre, datos) in [
        ("si-hojas", con_hojas("si-hojas")),
        ("si-nave", datos("si-nave", &nave(), &asignados())),
    ] {
        let g = generar(&datos, "SI").unwrap();
        let escrito = format!("{}\n{}", texto(&g), g.observaciones.join("\n"));
        assert_eq!(
            tecnicas(&escrito),
            Vec::<&str>::new(),
            "{nombre}:\n{escrito}"
        );
        hay(&escrito, &["(kN)"]);
    }
}

#[test]
fn las_fuerzas_salen_en_kn_y_las_masas_en_t() {
    let t = texto(&generar(&con_hojas("si-valores"), "SI").unwrap());
    hay(
        &t,
        &[
            "|FX| (kN)|",
            // 1,000 tonf de carga muerta en la base.
            "Dead||0.00|0.00|9,806.65|",
            "Masa (t)|Peso equivalente (kN)|",
            "Cortante dinámico (kN)|65 % del estático (kN)|",
            // 123.5 tonf de cortante mínimo.
            "|1,211.12|Escalar|1.0000|",
            "W (kN)|V = C·W (kN)|",
            "(kN/m²)",
        ],
    );
}

#[test]
fn por_defecto_el_documento_es_el_de_siempre() {
    let datos = con_hojas("si-defecto");
    let de_siempre = texto(&generar(&datos, "").unwrap());
    hay(
        &de_siempre,
        &[
            "|FX| (ton)|",
            "Dead||0.00|0.00|1,000.00|",
            "Masa (ton·s²/m)|",
        ],
    );
    assert_eq!(texto(&generar(&datos, "tecnicas").unwrap()), de_siempre);
    assert!(!de_siempre.contains("(kN)"), "{de_siempre}");
}

#[test]
fn los_veredictos_no_dependen_de_las_unidades() {
    // El estático y el espectral difieren lo mismo se imprima en lo que se imprima.
    let nave = datos("si-veredicto", &nave(), &asignados());
    let en = |unidades: &str| generar(&nave, unidades).unwrap().observaciones.join("\n");
    hay(&en(""), &["(77.00 ton) difieren 29.9 %"]);
    hay(&en("SI"), &["kN) difieren 29.9 %", "en toneladas-fuerza"]);
    assert_eq!(en("").lines().count(), en("SI").lines().count());
}

#[test]
fn unas_unidades_que_no_existen_son_un_error() {
    let e = generar(&con_hojas("si-error"), "imperiales").unwrap_err();
    assert!(e.contains("«imperiales»") && e.contains("SI"), "{e}");
}

#[test]
fn un_momento_torsional_pequeno_no_se_queda_en_un_decimal() {
    // 3 000 kg·cm son 0.294 kN·m: con un decimal se leía «0.3». 25 000 kg·cm son 2.452 kN·m.
    let mut datos = con_hojas("si-torsion");
    let fila = serde_json::json!({"tipo": "V3070", "Bw": 30, "H": 70, "hf": 15, "Bf": 60, "fc": 280,
        "Acp": 2775, "Pcp": 260, "Tmin": 3000.0, "Tu": 25000.0, "factor": 0.12});
    datos.bloques[0].torsion = vec![fila.as_object().unwrap().clone()];
    let en_si = texto(&generar(&datos, "SI").unwrap());
    hay(&en_si, &["T mín. (kN·m)", "|0.294|2.452|0.1200|"]);
    assert!(!en_si.contains("|0.3|2.5|"), "{en_si}");
    // En las unidades técnicas nada cambia: kg·cm con un decimal.
    let tecnico = texto(&generar(&datos, "").unwrap());
    hay(&tecnico, &["T mín. (kg·cm)", "|3,000.0|25,000.0|0.1200|"]);
}
