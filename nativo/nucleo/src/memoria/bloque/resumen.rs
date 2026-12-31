//! Lo que el primer capítulo dice de los bloques: de dónde salen y sus indicadores.

use super::super::numeros::{o_falta, Magnitud, Sistema, FALTA};
use super::super::{o_guion, Generador};
use super::estado::{no_utilizable, NUDOS};
use super::{centradas, deriva, en_la_base, niveles_con_masa, peso_sismico, programa};
use crate::bloques::{modos_de, Bloque, Papel, Papeles};
use crate::etabs::Etabs;

struct Resumen {
    niveles: usize,
    peso: Option<f64>,
    periodo: Option<f64>,
    cortantes: [Option<f64>; 2],
    derivas: [Option<f64>; 2],
    /// Relación P-M-M máxima en columnas.
    relacion: Option<f64>,
    /// Verificaciones de nudo por encima de 1.00; `None` si no hay nudos diseñados.
    nudos: Option<usize>,
}

impl Resumen {
    fn de(e: &Etabs, papeles: &Papeles) -> Self {
        let (x, y) = (Papel::EspectralX, Papel::EspectralY);
        let modos = modos_de(e, papeles.de(Papel::Modal).first());
        let nudos: usize = e.joint.values().map(|j| j.bc_gt1 + j.js_gt1).sum();
        Self {
            niveles: niveles_con_masa(e),
            peso: peso_sismico(e, papeles),
            periodo: modos.first().map(|m| m.periodo),
            cortantes: [
                en_la_base(e, papeles, x, |r| r.fx),
                en_la_base(e, papeles, y, |r| r.fy),
            ],
            derivas: [
                deriva(e, papeles, x, "X", None),
                deriva(e, papeles, y, "Y", None),
            ],
            relacion: e.col.values().filter_map(|c| c.relacion()).reduce(f64::max),
            // Una tabla de nudos que ETABS no revisó no dice que no haya ninguno por encima.
            nudos: (!e.joint.is_empty() && no_utilizable(e, NUDOS).is_none()).then_some(nudos),
        }
    }

    fn por_revisar(&self) -> bool {
        self.nudos.is_some_and(|n| n > 0) || self.relacion.is_some_and(|r| r > 1.0)
    }

    fn fila(&self, nombre: &str, fuerza: Magnitud) -> Vec<String> {
        let nudos = self.nudos.map(|n| n.to_string());
        vec![
            nombre.replace("Bloque ", ""),
            self.niveles.to_string(),
            fuerza.o_falta(self.peso, 0),
            o_falta(self.periodo, 3),
            fuerza.o_falta(self.cortantes[0], 1),
            fuerza.o_falta(self.cortantes[1], 1),
            o_falta(self.derivas[0], 5),
            o_falta(self.derivas[1], 5),
            o_falta(self.relacion, 3),
            nudos.unwrap_or_else(|| FALTA.to_owned()),
        ]
    }
}

/// Filas de la tabla de trazabilidad: las hojas de cálculo que haya y el modelo.
pub(in crate::memoria) fn origen(b: &Bloque) -> Vec<Vec<String>> {
    let hojas: Vec<&str> = [
        (
            "espectro",
            b.espectro.is_empty() && b.tabla_espectro.is_empty(),
        ),
        ("torsión", b.torsion.is_empty()),
        ("Art. 38", b.art38.is_empty()),
        ("cuasiestático", b.cuasi.is_empty()),
    ]
    .iter()
    .filter(|(_, falta)| !falta)
    .map(|(hoja, _)| *hoja)
    .collect();
    let de_hojas = (!hojas.is_empty()).then(|| {
        vec![
            format!("{} — {}", b.nombre, hojas.join(", ")),
            "Hoja de cálculo (Excel)".to_owned(),
            FALTA.to_owned(),
        ]
    });
    let del_modelo = vec![
        format!("{} — análisis y diseño", b.nombre),
        programa(&b.etabs).to_owned(),
        o_guion(&b.etabs.modelo).to_owned(),
    ];
    de_hojas.into_iter().chain([del_modelo]).collect()
}

impl Generador<'_> {
    pub(in crate::memoria) fn resumen_de_bloques(&mut self) {
        // Unas unidades mal escritas ya se rechazaron al empezar la memoria.
        let fuerza = Sistema::de(&self.cfg.unidades).unwrap_or_default().fuerza();
        let resumenes: Vec<(&str, Resumen)> = self
            .datos
            .bloques
            .iter()
            .zip(self.papeles)
            .map(|(b, p)| (b.nombre.as_str(), Resumen::de(&b.etabs, p)))
            .collect();
        let filas: Vec<Vec<String>> = resumenes.iter().map(|(n, r)| r.fila(n, fuerza)).collect();
        let sombreadas: Vec<usize> = (0..resumenes.len())
            .filter(|i| resumenes[*i].1.por_revisar())
            .collect();
        let unidad = fuerza.unidad;
        let titulos = [
            format!(
                "V base {} ({unidad})",
                self.rotulo_comun(Papel::EspectralX, "X")
            ),
            format!(
                "V base {} ({unidad})",
                self.rotulo_comun(Papel::EspectralY, "Y")
            ),
            format!("W ({unidad})"),
        ];
        let columnas = centradas([
            ("Bloque", 1.3),
            ("Niveles con masa", 1.6),
            (&titulos[2], 1.7),
            ("T modo 1 (s)", 1.7),
            (&titulos[0], 1.9),
            (&titulos[1], 1.9),
            ("Deriva máx. X", 1.9),
            ("Deriva máx. Y", 1.9),
            ("P-M-M máx.", 1.7),
            ("Nudos > 1.00", 1.6),
        ]);
        self.tabla_sombreada(
            "Indicadores principales del análisis y diseño en ETABS",
            &columnas,
            &filas,
            8.5,
            &sombreadas,
        );
        self.nota(
            "W: peso sísmico usado por ETABS. Derivas elásticas de entrepiso para los casos espectrales. P-M-M: relación \
             demanda/capacidad máxima en columnas. Nudos > 1.00: verificaciones de nudo (capacidad viga/columna o \
             cortante) por encima de 1.00; las filas sombreadas se detallan en el capítulo de observaciones.",
        );
        if self.papeles.iter().any(|p| !p.factores().is_empty()) {
            self.nota(
                "V base y derivas: con el factor de escala que el proyecto declara para cada caso; el capítulo del \
                 bloque dice cuál.",
            );
        }
        if resumenes.iter().any(|(_, r)| r.peso.is_none()) {
            self.nota("W = «—»: los datos del modelo no traen el peso de un sismo estático por coeficiente en X.");
        }
    }

    /// El nombre del caso si es el mismo en todos los bloques; si no, el de la dirección.
    fn rotulo_comun(&self, papel: Papel, direccion: &'static str) -> &str {
        let mut rotulos = self.papeles.iter().map(|p| p.rotulo(papel));
        match rotulos.next() {
            Some(primero) if rotulos.all(|r| r == primero) => primero,
            _ => direccion,
        }
    }
}
