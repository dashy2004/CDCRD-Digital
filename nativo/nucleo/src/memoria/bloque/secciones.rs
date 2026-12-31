//! Secciones del modelo y modificador de la constante de torsión.

use std::collections::BTreeSet;

use super::super::numeros::{con_formato, fijo, o_falta, Sistema, Unidades, FALTA};
use super::super::Generador;
use super::{centradas, Edificio};
use crate::etabs::SeccionPortico;

/// Diferencia admitida entre el nombre de una viga y sus dimensiones, en cm.
const TOLERANCIA_NOMBRE_CM: f64 = 0.6;

/// Base y altura (cm) deducidas del área y la inercia; `None` si no es rectangular.
fn base_y_altura(s: &SeccionPortico, u: &Unidades) -> Option<(f64, f64)> {
    if !s.shape.contains("Rectangular") || s.area <= 0.0 || s.i33 <= 0.0 {
        return None;
    }
    let alto = (12.0 * s.i33 / s.area).sqrt() * u.largo_cm;
    Some((s.area * u.area_cm2 / alto, alto))
}

fn dimensiones(lados: Option<(f64, f64)>) -> String {
    lados.map_or_else(
        || FALTA.to_owned(),
        |(b, h)| format!("{} × {}", fijo(b, 0), fijo(h, 0)),
    )
}

/// Las dimensiones que dice un nombre como «V3070».
fn lados_del_nombre(nombre: &str) -> Option<(f64, f64)> {
    let cifras = nombre.strip_prefix('V')?;
    if cifras.len() != 4 || !cifras.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some((cifras[..2].parse().ok()?, cifras[2..].parse().ok()?))
}

fn usada(en_uso: Option<&Vec<String>>, nombre: &str) -> bool {
    en_uso.is_none_or(|u| u.iter().any(|x| x == nombre))
}

/// Si hay modificadores de torsión que mostrar, de la hoja o del modelo.
pub(super) fn hay_torsion(ed: &Edificio) -> bool {
    !ed.bloque.torsion.is_empty() || !vigas_con_modificador(ed).is_empty()
}

/// Las secciones de viga del modelo que declaran su modificador de J.
fn vigas_con_modificador<'a>(ed: &Edificio<'a>) -> Vec<(&'a String, &'a SeccionPortico, f64)> {
    let e = ed.e;
    let vigas: BTreeSet<&str> = e
        .beam
        .keys()
        .filter_map(|k| Some(k.split_once('|')?.1))
        .collect();
    e.frame
        .iter()
        .filter(|(n, _)| vigas.contains(n.as_str()) && usada(e.frame_en_uso.as_ref(), n))
        .filter_map(|(nombre, s)| Some((nombre, s, s.m_j?)))
        .collect()
}

/// Decimales de un momento torsional de la hoja, que viene en kg·cm con uno. En kN·m, con uno
/// solo un momento de 3 000 kg·cm (0.294 kN·m) se leería «0.3».
const DECIMALES_DE_TORSION_SI: usize = 3;

/// Un cero es que el modelo no da el dato: ninguna sección mide cero.
fn medida(x: f64, decimales: usize) -> String {
    o_falta((x != 0.0).then_some(x), decimales)
}

impl Generador<'_> {
    pub(super) fn torsion_en_vigas(&mut self, ed: &Edificio) {
        if ed.bloque.torsion.is_empty() {
            self.torsion_del_modelo(ed);
        } else {
            self.torsion_de_la_hoja(ed);
        }
    }

    fn torsion_de_la_hoja(&mut self, ed: &Edificio) {
        const CLAVES: [(&str, usize); 11] = [
            ("tipo", 0),
            ("Bw", 0),
            ("H", 0),
            ("hf", 0),
            ("Bf", 0),
            ("fc", 0),
            ("Acp", 0),
            ("Pcp", 0),
            ("Tmin", 1),
            ("Tu", 1),
            ("factor", 4),
        ];
        let (tension, momento) = (ed.s.tension(), ed.s.momento());
        let de_mas = usize::from(ed.s == Sistema::Si);
        let de_momento = |tecnicos: usize| match ed.s {
            Sistema::Si => DECIMALES_DE_TORSION_SI,
            Sistema::Tecnico => tecnicos,
        };
        let titulos = [
            format!("f'c ({})", tension.unidad),
            format!("T mín. ({})", momento.unidad),
            format!("T corrida ({})", momento.unidad),
        ];
        let filas: Vec<Vec<String>> = ed
            .bloque
            .torsion
            .iter()
            .map(|t| {
                CLAVES
                    .iter()
                    .map(|(clave, decimales)| match *clave {
                        // En MPa, un f'c sin decimales no distingue dos hormigones.
                        "fc" => tension.de_hoja(t.get(*clave), *decimales + de_mas),
                        "Tmin" | "Tu" => momento.de_hoja(t.get(*clave), de_momento(*decimales)),
                        _ => con_formato(t.get(*clave), *decimales),
                    })
                    .collect()
            })
            .collect();
        let columnas = centradas([
            ("Sección", 1.5),
            ("bw (cm)", 1.2),
            ("h (cm)", 1.2),
            ("hf (cm)", 1.2),
            ("bf (cm)", 1.2),
            (&titulos[0], 1.6),
            ("Acp (cm²)", 1.6),
            ("Pcp (cm)", 1.4),
            (&titulos[1], 2.2),
            (&titulos[2], 2.4),
            ("Factor", 1.5),
        ]);
        self.tabla(
            "Modificador de la constante de torsión J",
            &columnas,
            &filas,
            8.0,
        );
        self.nota(
            "T mín.: momento torsional por debajo del cual se desprecia la torsión (φ = 0.75). Factor = T mín. / T de \
             la corrida; es el modificador de J asignado a las vigas.",
        );
    }

    /// El modificador de J de las vigas, tomado del modelo.
    fn torsion_del_modelo(&mut self, ed: &Edificio) {
        let filas: Vec<Vec<String>> = vigas_con_modificador(ed)
            .into_iter()
            .map(|(nombre, s, j)| {
                vec![
                    nombre.clone(),
                    s.mat.clone(),
                    dimensiones(base_y_altura(s, &ed.u)),
                    fijo(j, 2),
                    format!("{} %", fijo((1.0 - j) * 100.0, 0)),
                ]
            })
            .collect();
        let columnas = centradas([
            ("Sección de viga", 4.0),
            ("Material", 3.0),
            ("b × h (cm)", 3.4),
            ("Modificador de J", 3.6),
            ("Reducción", 3.2),
        ]);
        self.tabla(
            "Modificador de la constante de torsión J asignado en ETABS",
            &columnas,
            &filas,
            9.0,
        );
        self.nota(
            "Valores leídos de las secciones de viga del modelo de ETABS. El modificador multiplica la constante de \
             torsión J de la sección bruta; la reducción es la parte de esa rigidez que el modelo no considera.",
        );
    }

    pub(super) fn secciones(&mut self, ed: &Edificio) {
        self.subseccion("Secciones");
        self.secciones_de_portico(ed);
        self.secciones_de_area(ed);
    }

    fn secciones_de_portico(&mut self, ed: &Edificio) {
        let en_uso = ed.e.frame_en_uso.as_ref();
        let mut filas = Vec::new();
        for (nombre, s) in ed.e.frame.iter().filter(|(n, _)| usada(en_uso, n)) {
            let lados = base_y_altura(s, &ed.u);
            filas.push(vec![
                nombre.clone(),
                s.mat.clone(),
                dimensiones(lados),
                medida(s.area * ed.u.area_cm2, 0),
                o_falta(s.m_i33, 2),
                o_falta(s.m_i22, 2),
                o_falta(s.m_j, 2),
            ]);
            self.contrastar_nombre(ed, nombre, lados);
        }
        let columnas = centradas([
            ("Sección", 3.0),
            ("Material", 2.4),
            ("b × h (cm)", 3.0),
            ("Área (cm²)", 2.6),
            ("Modif. I33", 2.1),
            ("Modif. I22", 2.1),
            ("Modif. J", 2.0),
        ]);
        self.tabla_o(
            "Secciones de pórtico y modificadores de rigidez",
            &columnas,
            &filas,
            9.0,
            "Los datos del modelo no traen secciones de pórtico.",
        );
        if filas.is_empty() {
            return;
        }
        let alcance = match en_uso {
            Some(_) => " Solo se listan las secciones asignadas a algún elemento del modelo.",
            None => "",
        };
        self.nota(&format!(
            "b × h se deduce del área y la inercia I33 reportadas. «—»: el reporte no incluye esa columna.{alcance}"
        ));
    }

    fn contrastar_nombre(&mut self, ed: &Edificio, nombre: &str, lados: Option<(f64, f64)>) {
        let (Some((b, h)), Some((b_dicha, h_dicha))) = (lados, lados_del_nombre(nombre)) else {
            return;
        };
        let distinto = |a: f64, b: f64| (a - b).abs() > TOLERANCIA_NOMBRE_CM;
        if distinto(b, b_dicha) || distinto(h, h_dicha) {
            self.observar(
                ed,
                format!(
                    "la sección «{nombre}» tiene dimensiones {} × {} cm en el modelo, distintas de las que indica su \
                     nombre.",
                    fijo(b, 0),
                    fijo(h, 0)
                ),
            );
        }
    }

    fn secciones_de_area(&mut self, ed: &Edificio) {
        let en_uso = ed.e.area_en_uso.as_ref();
        let filas: Vec<Vec<String>> =
            ed.e.area
                .iter()
                .filter(|a| usada(en_uso, &a.name))
                .map(|a| {
                    vec![
                        a.name.clone(),
                        a.tipo.clone(),
                        a.elem.clone(),
                        a.mat.clone(),
                        medida(a.t * ed.u.largo_cm, 1),
                    ]
                })
                .collect();
        let columnas = centradas([
            ("Sección de área", 4.0),
            ("Tipo", 3.0),
            ("Elemento", 4.0),
            ("Material", 3.0),
            ("Espesor (cm)", 3.2),
        ]);
        self.tabla_o(
            "Secciones de losa y muro",
            &columnas,
            &filas,
            9.0,
            "Los datos del modelo no traen secciones de losa ni de muro.",
        );
    }
}

#[cfg(test)]
mod pruebas {
    use super::lados_del_nombre;

    #[test]
    fn solo_lee_nombres_de_viga_con_cuatro_cifras() {
        assert_eq!(lados_del_nombre("V3070"), Some((30.0, 70.0)));
        for n in ["V307", "V30705", "C4040", "V30x7", "V3070A", "Vé70"] {
            assert_eq!(lados_del_nombre(n), None, "{n}");
        }
    }
}
