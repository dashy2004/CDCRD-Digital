//! Parámetros sísmicos y espectro de diseño, de la hoja de cálculo.

use super::super::numeros::{fijo, Hoja, FALTA};
use super::super::Generador;
use super::{geometria, Edificio, FICHA};
use crate::docx::Grafico;

/// Ancho y alto de la gráfica del espectro, en cm.
const GRAFICA: (f64, f64) = (13.5, 5.5);

impl Generador<'_> {
    pub(super) fn espectro(&mut self, ed: &Edificio) {
        if ed.bloque.espectro.is_empty() {
            self.parrafo(
                "Las fuentes leídas para este bloque no incluyen la hoja de espectro: faltan aquí sus parámetros \
                 sísmicos.",
            );
            self.observar(
                ed,
                "falta la hoja de espectro (la que rotula SDS, SD1, Fa y Fv); el capítulo no presenta los parámetros sísmicos.",
            );
        } else {
            self.parametros_sismicos(&Hoja(&ed.bloque.espectro));
        }
        self.grafica_del_espectro(ed);
    }

    fn parametros_sismicos(&mut self, sp: &Hoja) {
        let f = |clave| sp.fijo(clave, 2);
        let t = |clave| sp.texto(clave);
        let nota = match t("Rd_nota").as_str() {
            FALTA => String::new(),
            n => format!(" ({n})"),
        };
        self.ficha_de(
            &[
                (
                    "Uso / ubicación",
                    format!("{} · {}", t("uso"), t("ubicacion")),
                ),
                ("Geometría declarada", geometria(sp)),
                ("Categoría ocupacional (Art. 22)", format!("I = {}", t("I"))),
                (
                    "Zona sísmica (Art. 8) · Factor de uso (Art. 36)",
                    format!("Z = {} · U = {}", t("Z"), t("U")),
                ),
                ("Clasificación de sitio (Art. 12)", t("S")),
                ("Sistema estructural (Art. 37)", t("sistema")),
                (
                    "Factor de reducción",
                    format!("Rd = {} · Rd final = {}{nota}", f("Rd"), f("Rd_final")),
                ),
                (
                    "Ordenadas espectrales (Art. 21)",
                    format!("Ss = {} · S1 = {}", f("Ss"), f("S1")),
                ),
                (
                    "Factores de suelo",
                    format!("Fa = {} · Fv = {}", f("Fa"), f("Fv")),
                ),
                (
                    "Aceleraciones de diseño",
                    format!("SDS = {} m/s² · SD1 = {} m/s²", f("SDS"), f("SD1")),
                ),
                (
                    "Períodos de esquina",
                    format!("To = {} s · Ts = {} s", f("To"), f("Ts")),
                ),
            ],
            FICHA,
            9.0,
        );
    }

    fn grafica_del_espectro(&mut self, ed: &Edificio) {
        let puntos = &ed.bloque.tabla_espectro;
        let (Some(ultimo), Some(meseta)) =
            (puntos.last(), puntos.iter().map(|p| p.1).reduce(f64::max))
        else {
            if !ed.bloque.espectro.is_empty() {
                self.parrafo(
                    "La hoja de espectro no trae la tabla de período y aceleración: falta la gráfica del espectro de \
                     diseño.",
                );
            }
            self.observar(
                ed,
                "falta la tabla de período y aceleración del espectro de diseño; el capítulo no trae su gráfica.",
            );
            return;
        };
        let titulo = format!(
            "Espectro de diseño (elástico dividido entre Rd) — meseta de {} m/s²",
            fijo(meseta, 2)
        );
        let grafico = Grafico {
            serie: "Sa de diseño (m/s²)".to_owned(),
            eje_x: "Período T (s)".to_owned(),
            eje_y: "Sa de diseño (m/s²)".to_owned(),
            puntos: puntos.clone(),
        };
        self.grafico_centrado(grafico, GRAFICA.0, GRAFICA.1, &titulo);
        self.rotulo_figura(&titulo);
        self.nota(&format!(
            "Sa(T = {} s) = {} m/s². La tabla T–Sa tiene {} puntos.",
            fijo(ultimo.0, 2),
            fijo(ultimo.1, 2),
            puntos.len()
        ));
    }
}
