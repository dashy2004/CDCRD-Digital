//! Capítulo de cuantificación de cargas, desde el libro de cargas y espesores.

use std::collections::{BTreeMap, BTreeSet};

use super::numeros::{Magnitud, Sistema};
use super::piezas::Columna;
use super::Generador;
use crate::cargas::{Encabezado, Sobrecarga};
use crate::docx::Alineacion;

use Alineacion::{Centro, Izquierda};

const FACTOR_MUERTA: f64 = 1.2;
const FACTOR_VIVA: f64 = 1.6;
const PESO_DEL_HORMIGON: f64 = 2.40; // ton/m³
/// Lo que puede separar a qu de su fórmula por escribir las tres cargas con dos decimales.
const TOLERANCIA_QU: f64 = 0.02; // ton/m²
const MITAD_DE_CENTESIMA: f64 = 0.005;
/// Las palabras cortas del título no distinguen un proyecto de otro.
const LETRAS_POR_PALABRA: usize = 4;

/// «qd (ton/m²)»: el símbolo con la unidad en que se imprime.
fn con_unidad(simbolo: &str, m: Magnitud) -> String {
    format!("{simbolo} ({})", m.unidad)
}

impl Generador<'_> {
    /// Escribe el capítulo si el libro trae los dos bloques; devuelve si lo escribió.
    pub(super) fn capitulo_cargas(&mut self, n: u32) -> bool {
        let datos = self.datos;
        let [entrepiso, techo] = datos.sobrecarga.as_slice() else {
            if !datos.sobrecarga.is_empty() {
                self.observaciones.push(format!(
                    "Cargas: se esperaban dos hojas de sobrecarga (entrepiso y techo) y llegaron {}; \
                     el capítulo se omitió.",
                    datos.sobrecarga.len()
                ));
            }
            return false;
        };
        let nombre_techo = nombre_del_techo(techo);
        let bloques = [("Entrepiso", entrepiso), (nombre_techo.as_str(), techo)];
        self.abrir_capitulo(&n.to_string(), &format!("{n}  Cuantificación de cargas"));
        let s = self.sistema();
        let (carga, gamma) = (s.carga(), s.peso_unitario());
        self.parrafo(&format!(
            "La carga última se obtiene con qu = 1.2·qd + 1.6·ql. El peso propio de la losa se calcula con un peso \
             unitario del hormigón de {} {}.",
            gamma.dos(PESO_DEL_HORMIGON),
            gamma.unidad
        ));
        self.terminaciones_y_vivas(n, &bloques, s);
        let de_muerta = ["Peso propio", "qd entrepiso", "qd techo"].map(|x| con_unidad(x, carga));
        let columnas_muerta: [Columna; 4] = [
            ("Espesor h (cm)", 3.5, Centro),
            (&de_muerta[0], 4.5, Centro),
            (&de_muerta[1], 4.6, Centro),
            (&de_muerta[2], 4.6, Centro),
        ];
        let de_resumen = ["qd", "ql", "qu"].map(|x| con_unidad(x, carga));
        let columnas_resumen: [Columna; 5] = [
            ("Nivel", 4.0, Izquierda),
            ("Caso", 5.6, Izquierda),
            (&de_resumen[0], 2.5, Centro),
            (&de_resumen[1], 2.5, Centro),
            (&de_resumen[2], 2.6, Centro),
        ];
        self.doc
            .titulo(2, &format!("{n}.2  Carga muerta según espesor de losa"));
        self.tabla(
            "Carga muerta total (peso propio más terminaciones)",
            &columnas_muerta,
            &filas_de_muerta(entrepiso, techo, carga),
            9.0,
        );
        self.doc.titulo(2, &format!("{n}.3  Cargas de diseño"));
        let filas: Vec<Vec<String>> = bloques
            .iter()
            .flat_map(|(nivel, b)| {
                b.resumen.iter().map(|(caso, qd, ql, qu)| {
                    vec![
                        (*nivel).to_owned(),
                        caso.clone(),
                        carga.dos(*qd),
                        carga.dos(*ql),
                        carga.dos(*qu),
                    ]
                })
            })
            .collect();
        self.tabla("Cargas de diseño resumidas", &columnas_resumen, &filas, 9.0);
        self.comprobar_resumen(&bloques, s);
        if let Some(meta) = &datos.cargas_meta {
            self.origen_del_libro(meta);
        }
        true
    }

    fn terminaciones_y_vivas(&mut self, n: u32, bloques: &[(&str, &Sobrecarga)], s: Sistema) {
        self.doc
            .titulo(2, &format!("{n}.1  Terminaciones y carga viva"));
        let (carga, gamma) = (s.carga(), s.peso_unitario());
        let titulos = [
            con_unidad("γ", gamma),
            con_unidad("w", carga),
            con_unidad("ql", carga),
        ];
        let columnas_pesos: [Columna; 5] = [
            ("Nivel", 4.0, Izquierda),
            ("Terminación", 5.0, Izquierda),
            ("Espesor (m)", 2.8, Centro),
            (&titulos[0], 2.8, Centro),
            (&titulos[1], 2.6, Centro),
        ];
        let columnas_vivas: [Columna; 3] = [
            ("Nivel", 5.0, Izquierda),
            ("Uso", 8.0, Izquierda),
            (&titulos[2], 4.2, Centro),
        ];
        let pesos: Vec<Vec<String>> = bloques
            .iter()
            .flat_map(|(nivel, b)| {
                b.pesos.iter().map(|(que, h, peso, w)| {
                    vec![
                        (*nivel).to_owned(),
                        que.clone(),
                        dos(*h),
                        gamma.dos(*peso),
                        carga.dos(*w),
                    ]
                })
            })
            .collect();
        self.tabla("Peso de terminaciones", &columnas_pesos, &pesos, 9.0);
        let vivas: Vec<Vec<String>> = bloques
            .iter()
            .flat_map(|(nivel, b)| {
                b.vivas
                    .iter()
                    .map(|(uso, ql)| vec![(*nivel).to_owned(), uso.clone(), carga.dos(*ql)])
            })
            .collect();
        self.tabla("Carga viva por uso", &columnas_vivas, &vivas, 9.0);
    }

    /// El capítulo dice con qué fórmula y con qué peso del hormigón salen las cargas: si el
    /// libro usó otros, hay que decirlo.
    fn comprobar_resumen(&mut self, bloques: &[(&str, &Sobrecarga)], s: Sistema) {
        // Se compara lo guardado; las unidades solo cambian lo que se escribe.
        let (carga, gamma) = (s.carga(), s.peso_unitario());
        for (nivel, bloque) in bloques {
            let otro = |e: &&[f64; 4]| (e[1] - PESO_DEL_HORMIGON).abs() > MITAD_DE_CENTESIMA;
            if let Some(e) = bloque.espesores.iter().find(otro) {
                self.observaciones.push(format!(
                    "Cargas, {}: el libro usa un peso unitario del hormigón de {} {}, no de {}.",
                    nivel.to_lowercase(),
                    gamma.dos(e[1]),
                    gamma.unidad,
                    gamma.dos(PESO_DEL_HORMIGON)
                ));
            }
            for (caso, qd, ql, qu) in &bloque.resumen {
                let esperada = FACTOR_MUERTA * qd + FACTOR_VIVA * ql;
                if (qu - esperada).abs() > TOLERANCIA_QU {
                    self.observaciones.push(format!(
                        "Cargas, {}: el libro da qu = {} {} para «{caso}» y con 1.2·qd + 1.6·ql resulta {}.",
                        nivel.to_lowercase(),
                        carga.dos(*qu),
                        carga.unidad,
                        carga.dos(esperada)
                    ));
                }
            }
        }
    }

    fn origen_del_libro(&mut self, meta: &Encabezado) {
        if let Some(archivo) = &meta.archivo {
            self.nota(&format!("Fuente: libro de cargas y espesores «{archivo}»."));
        }
        let Some(proyecto) = meta.proyecto.as_deref().filter(|p| !p.is_empty()) else {
            return;
        };
        let portada = &self.cfg.portada;
        let titulo = format!("{} {}", portada.titulo, portada.subtitulo).to_lowercase();
        let palabras: Vec<&str> = titulo
            .split(|c: char| !c.is_alphanumeric() && c != '_')
            .filter(|p| p.chars().count() >= LETRAS_POR_PALABRA)
            .collect();
        let del_libro = proyecto.to_lowercase();
        if palabras.is_empty() || palabras.iter().any(|p| del_libro.contains(p)) {
            return;
        }
        let fecha = match meta.fecha.as_deref().filter(|f| !f.is_empty()) {
            Some(f) => format!(" y fecha {f}"),
            None => String::new(),
        };
        self.observaciones.push(format!(
            "Cargas: el libro de cargas y espesores lleva como proyecto «{proyecto}»{fecha}."
        ));
    }
}

fn nombre_del_techo(techo: &Sobrecarga) -> String {
    let titulo = techo.titulo.as_deref().unwrap_or_default().trim();
    match titulo.to_lowercase().as_str() {
        "" | "techo" => "Techo".to_owned(),
        _ => format!("Techo ({titulo})"),
    }
}

/// Una fila por espesor. Se emparejan por su valor, porque los dos bloques pueden traer listas
/// distintas; si un espesor se repite (maciza y aligerada), por su orden entre los iguales.
fn filas_de_muerta(
    entrepiso: &Sobrecarga,
    techo: &Sobrecarga,
    carga: Magnitud,
) -> Vec<Vec<String>> {
    let (de_entrepiso, de_techo) = (por_espesor(entrepiso), por_espesor(techo));
    let claves: BTreeSet<_> = de_entrepiso.keys().chain(de_techo.keys()).collect();
    claves
        .into_iter()
        .filter_map(|clave| {
            let (e, t) = (de_entrepiso.get(clave), de_techo.get(clave));
            let [h, _, propio, _] = *e.or(t)?;
            let muerta =
                |fila: Option<&&[f64; 4]>| fila.map_or_else(|| "—".to_owned(), |x| carga.dos(x[3]));
            Some(vec![
                centimetros(*h),
                carga.dos(*propio),
                muerta(e),
                muerta(t),
            ])
        })
        .collect()
}

/// Filas por espesor, en décimas de milímetro, y lugar entre las del mismo espesor.
fn por_espesor(b: &Sobrecarga) -> BTreeMap<(i64, usize), &[f64; 4]> {
    let mut filas = BTreeMap::new();
    for fila in &b.espesores {
        let h = (fila[0] * 10_000.0).round() as i64;
        let lugar = filas.range((h, 0)..=(h, usize::MAX)).count();
        filas.insert((h, lugar), fila);
    }
    filas
}

/// Con un decimal solo si hace falta: 12 y 12.5.
fn centimetros(metros: f64) -> String {
    let cm = metros * 100.0;
    if (cm - cm.round()).abs() < 0.05 {
        format!("{cm:.0}")
    } else {
        format!("{cm:.1}")
    }
}

fn dos(x: f64) -> String {
    format!("{x:.2}")
}
