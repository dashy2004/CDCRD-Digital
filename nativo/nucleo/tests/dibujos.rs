//! Comparación de dos versiones de un dibujo, con DXF inventados.

use std::path::{Path, PathBuf};

use cdcrd_nucleo::dibujos::{comparar, Comparacion, TOLERANCIA};

struct Temporal(PathBuf);

impl Temporal {
    fn nueva(nombre: &str) -> Self {
        let d = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("dibujos-{nombre}"));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        Self(d)
    }

    fn escribir(&self, nombre: &str, contenido: &[u8]) -> PathBuf {
        let r = self.0.join(nombre);
        std::fs::write(&r, contenido).unwrap();
        r
    }

    fn comparar(&self, a: &str, b: &str) -> Comparacion {
        let (a, b) = (
            self.escribir("a.dxf", a.as_bytes()),
            self.escribir("b.dxf", b.as_bytes()),
        );
        comparar(&a, &b, TOLERANCIA).unwrap()
    }
}

/// Un objeto: tipo, identificador, capa y el resto como «código valor|código valor».
fn objeto(tipo: &str, id: &str, capa: &str, resto: &str) -> String {
    let campos: String = resto
        .split('|')
        .filter(|c| !c.is_empty())
        .map(|c| {
            let (codigo, valor) = c.split_once(' ').unwrap();
            format!("{codigo}\n{valor}\n")
        })
        .collect();
    format!("0\n{tipo}\n5\n{id}\n330\n1F\n8\n{capa}\n{campos}")
}

fn dxf(bloques: &[String], entidades: &[String]) -> String {
    format!(
        "0\nSECTION\n2\nHEADER\n9\n$ACADVER\n1\nAC1032\n0\nENDSEC\n\
         0\nSECTION\n2\nBLOCKS\n{}0\nENDSEC\n0\nSECTION\n2\nENTITIES\n{}0\nENDSEC\n0\nEOF\n",
        bloques.concat(),
        entidades.concat()
    )
}

fn plano(entidades: &[String]) -> String {
    dxf(&[], entidades)
}

fn ids(objetos: &[cdcrd_nucleo::dibujos::Objeto]) -> Vec<&str> {
    objetos.iter().map(|o| o.id.as_str()).collect()
}

#[test]
fn dos_copias_son_iguales_aunque_cambie_el_fin_de_linea() {
    let t = Temporal::nueva("iguales");
    let a = plano(&[objeto("LINE", "A1", "EJES", "10 0.0|20 0.0|11 5.0|21 0.0")]);
    assert!(t.comparar(&a, &a).son_iguales());
    assert!(t.comparar(&a, &a.replace('\n', "\r\n")).son_iguales());
}

#[test]
fn dice_que_falta_que_es_nuevo_y_que_cambia() {
    let t = Temporal::nueva("cambios");
    let a = dxf(
        &[objeto("CIRCLE", "B1", "0", "10 0|20 0|40 1")],
        &[
            objeto("LINE", "A1", "EJES", "10 0.0|20 0.0"),
            objeto("LINE", "A2", "MUROS", "10 1.0|20 0.0"),
            objeto("TEXT", "A3", "TEXTOS", "10 1.0|20 0.0|1 Losa"),
            objeto("LINE", "A4", "EJES", "10 1.0|20 0.0"),
        ],
    );
    let b = dxf(
        &[objeto("CIRCLE", "B1", "0", "10 0|20 0|40 2")],
        &[
            objeto("LINE", "A1", "EJES", "10 0.0000001|20 0.0"),
            objeto("TEXT", "A3", "ROTULOS", "10 1.5|20 0.0|1 Losa"),
            objeto("CIRCLE", "A4", "EJES", "10 1.0|20 0.0"),
            objeto("ARC", "A5", "EJES", "10 1.0|20 0.0"),
        ],
    );
    let r = t.comparar(&a, &b);
    assert_eq!((r.objetos_antes, r.objetos_despues), (5, 5));
    // A4 pasó de línea a círculo: es otro objeto.
    assert_eq!(ids(&r.faltan), ["A2", "A4"]);
    assert_eq!(ids(&r.nuevos), ["A4", "A5"]);
    let cambios: Vec<_> = r
        .cambian
        .iter()
        .map(|c| {
            (
                c.objeto.id.as_str(),
                c.objeto.en_bloque,
                c.cambios.join(", "),
            )
        })
        .collect();
    assert_eq!(
        cambios,
        [
            ("A3", false, "capa, posición".to_owned()),
            ("B1", true, "código 40".to_owned())
        ]
    );
}

#[test]
fn un_rotulo_no_se_compara_como_numero() {
    let t = Temporal::nueva("rotulo");
    let con = |texto: &str| plano(&[objeto("TEXT", "A1", "0", &format!("10 1.0|1 {texto}"))]);
    let r = t.comparar(&con("2.50"), &con("2.5"));
    assert_eq!(r.cambian[0].cambios, ["texto"]);
}

#[test]
fn ve_la_escala_de_linea_y_el_espacio() {
    let t = Temporal::nueva("escala");
    let con = |x: &str| plano(&[objeto("LINE", "A1", "0", x)]);
    let r = t.comparar(&con("67 0|48 1.0"), &con("67 1|48 0.5"));
    assert_eq!(
        r.cambian[0].cambios,
        ["escala del tipo de línea", "espacio modelo o presentación"]
    );
    let r = t.comparar(&con("48 1.0"), &con("67 1|410 Planta|48 1.0"));
    assert!(r.cambian.is_empty());
    assert_eq!(ids(&r.solo_espacio), ["A1"]);
    assert!(!r.son_iguales());
}

#[test]
fn los_cambios_de_solo_enlaces_van_aparte() {
    let t = Temporal::nueva("enlaces");
    let con = |x: &str| plano(&[objeto("LINE", "A1", "0", x)]);
    let r = t.comparar(
        &con("10 1.0"),
        &con("102 {ACAD_REACTORS|330 5F|102 }|10 1.0"),
    );
    assert!(r.cambian.is_empty());
    assert_eq!(ids(&r.solo_enlaces), ["A1"]);
    assert!(!r.son_iguales());
}

#[test]
fn un_vertice_mas_y_una_curva_que_cambia_de_tramo() {
    let t = Temporal::nueva("polilinea");
    let con = |x: &str| plano(&[objeto("LWPOLYLINE", "A1", "0", x)]);
    let r = t.comparar(
        &con("90 2|10 0|20 0|10 1|20 0"),
        &con("90 3|10 0|20 0|10 1|20 0|10 2|20 0"),
    );
    assert_eq!(r.cambian[0].cambios, ["código 90", "posición"]);
    let r = t.comparar(
        &con("90 2|10 0|20 0|42 1|10 1|20 0"),
        &con("90 2|10 0|20 0|10 1|20 0|42 1"),
    );
    assert_eq!(r.cambian[0].cambios, ["orden de los datos"]);
}

#[test]
fn un_objeto_de_civil_3d_que_difiere_se_dice_sin_interpretarlo() {
    let t = Temporal::nueva("propio");
    let con = |x: &str| plano(&[objeto("ACAD_PROXY_ENTITY", "A1", "0", &format!("310 {x}"))]);
    let r = t.comparar(&con("00FF"), &con("00FE"));
    assert!(r.cambian.is_empty());
    assert_eq!(ids(&r.propios_distintos), ["A1"]);
}

#[test]
fn un_valor_por_defecto_escrito_u_omitido_es_lo_mismo() {
    let t = Temporal::nueva("defecto");
    let con = |tipo: &str, x: &str| plano(&[objeto(tipo, "A1", "0", x)]);
    for (tipo, antes, despues, iguales) in [
        ("LWPOLYLINE", "43 0.0|10 0|20 0", "10 0|20 0", true),
        ("LWPOLYLINE", "43 0.5|10 0|20 0", "10 0|20 0", false),
        (
            "LINE",
            "370    -1|10 0|210 0.0|220 0.0|230 1.0",
            "10 0",
            true,
        ),
        ("LINE", "10 0|210 0.0|220 0.0|230 -1.0", "10 0", false),
        ("CIRCLE", "10 0|40 0.0", "10 0", false),
        ("LINE", "62 3|6 EJE|10 0", "6 EJE|62 3|10 0", true),
    ] {
        let r = t.comparar(&con(tipo, antes), &con(tipo, despues));
        assert_eq!(r.son_iguales(), iguales, "{tipo}: {antes} → {despues}");
    }
}

#[test]
fn ve_el_cambio_de_un_solido_guardado_aparte() {
    let t = Temporal::nueva("solido");
    let con = |x: f64, datos: &str| {
        let registro = format!(
            "0\nSECTION\n2\nACDSDATA\n70\n2\n0\nACDSSCHEMA\n90\n0\n0\nACDSRECORD\n90\n0\n\
             2\nAcDbDs::ID\n280\n10\n320\nA1\n2\nASM_Data\n280\n15\n94\n2\n310\n{datos}\n0\nENDSEC\n0\nEOF\n"
        );
        plano(&[objeto("3DSOLID", "A1", "0", &format!("48 {x}|290 1"))])
            .replace("0\nEOF\n", &registro)
    };
    assert!(t
        .comparar(&con(1.0, "00FF"), &con(1.0, "00FF"))
        .son_iguales());
    // Los mismos datos con otro fin de línea o partidos de otra manera no son un cambio.
    let otro = con(1.0, "00\n310\nFF").replace('\n', "\r\n");
    let r = t.comparar(&con(1.0, "00FF"), &otro);
    assert!(r.son_iguales() && r.solidos_regrabados == 0);
    let r = t.comparar(&con(1.0, "00FF"), &con(1.0, "00FE"));
    let cambio = "datos del sólido, sin poder comprobar si cambia su forma";
    assert_eq!(r.cambian[0].cambios, [cambio]);
    let r = t.comparar(&con(1.0, "00FF"), &con(2.0, "00FE"));
    assert_eq!(r.cambian[0].cambios, [cambio, "escala del tipo de línea"]);
}

#[test]
fn la_tolerancia_pedida_solo_vale_para_posiciones() {
    let t = Temporal::nueva("tolerancia");
    let con = |tipo: &str, x: &str| plano(&[objeto(tipo, "A1", "0", x)]);
    for (tipo, antes, despues, iguales) in [
        ("LWPOLYLINE", "10 0|20 0|42 0.0", "10 0.4|20 0|42 0.0", true),
        ("LWPOLYLINE", "10 0|20 0|42 0.0", "10 0|20 0|42 0.4", false),
        ("INSERT", "10 0|41 1.0", "10 0|41 1.4", false),
        ("LINE", "10 0|11 1.0", "10 0|11 1.4", true),
        ("MTEXT", "10 0|11 1.0|21 0.0", "10 0|11 0.9|21 0.4", false),
    ] {
        let a = t.escribir("a.dxf", con(tipo, antes).as_bytes());
        let b = t.escribir("b.dxf", con(tipo, despues).as_bytes());
        let r = comparar(&a, &b, 0.5).unwrap();
        assert_eq!(r.son_iguales(), iguales, "{tipo}: {antes} → {despues}");
    }
}

#[test]
fn dos_dibujos_vacios_no_se_dan_por_iguales() {
    let t = Temporal::nueva("vacios");
    let r = t.comparar(&plano(&[]), &plano(&[]));
    assert_eq!(r.avisos.len(), 2);
    assert!(!r.son_iguales());
}

#[test]
fn compara_las_letras_y_no_su_codificacion() {
    let t = Temporal::nueva("codificacion");
    let con = |texto: &str| plano(&[objeto("TEXT", "A1", "0", &format!("1 {texto}"))]);
    let latino = |s: &str| s.chars().map(|c| c as u8).collect::<Vec<_>>();
    let a = t.escribir("a.dxf", &latino(&con("baño")));
    let b = t.escribir("b.dxf", con("baño").as_bytes());
    let c = t.escribir("c.dxf", &latino(&con("baóo")));
    assert!(comparar(&a, &b, TOLERANCIA).unwrap().son_iguales());
    assert_eq!(comparar(&a, &c, TOLERANCIA).unwrap().cambian.len(), 1);
}

#[test]
fn avisa_de_lo_que_no_pudo_comparar() {
    let t = Temporal::nueva("avisos");
    let varios = |desde: u32| {
        let e: Vec<_> = (desde..desde + 20)
            .map(|i| objeto("LINE", &format!("{i:X}"), "0", "10 1"))
            .collect();
        plano(&e)
    };
    let r = t.comparar(&varios(100), &varios(500));
    assert!(
        r.avisos[0].contains("no parecen versiones"),
        "{:?}",
        r.avisos
    );
    let sin = plano(&[
        "0\nLINE\n8\n0\n".into(),
        objeto("LINE", "A", "0", ""),
        objeto("LINE", "A", "0", ""),
    ]);
    let r = t.comparar(&sin, &sin);
    assert_eq!(r.avisos.len(), 4, "{:?}", r.avisos);
    assert!(!r.son_iguales());
}

#[test]
fn rechaza_lo_que_no_es_un_dxf_de_texto_completo() {
    let t = Temporal::nueva("rechazos");
    let bueno = t.escribir("bueno.dxf", plano(&[]).as_bytes());
    let completo = plano(&[objeto("LINE", "A1", "0", "10 1")]);
    let cortado = &completo[..completo.len() - 6];
    for (contenido, texto) in [
        (&b"AC1032\0\0\0"[..], "es un DWG"),
        (b"AutoCAD Binary DXF\r\n\x1a\0", "binario"),
        (cortado.as_bytes(), "termina antes de tiempo"),
        (b"", "termina antes de tiempo"),
        (b"0\nSECTION\nhola\n2\n", "la línea 3 no es un código"),
    ] {
        let malo = t.escribir("malo.dxf", contenido);
        let e = comparar(&bueno, &malo, TOLERANCIA).unwrap_err().to_string();
        assert!(e.contains(texto), "{e}");
    }
    assert!(comparar(&bueno, &t.0.join("no-existe.dxf"), TOLERANCIA).is_err());
    assert!(comparar(&bueno, &bueno, f64::NAN).is_err());
}
