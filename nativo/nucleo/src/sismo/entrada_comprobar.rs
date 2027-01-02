//! Lo que se puede rechazar de un `proyecto.json` sin abrir el libro.
//!
//! Los topes de cada número son físicos y amplios: no son límites del Código. Sirven para que
//! un 1e300 o un dato en otra unidad se diga por su nombre en vez de dar un resultado absurdo.

use std::collections::BTreeSet;

use super::entrada::{Adopcion, Excepcion, Motivo, Proyecto};
use crate::bloques::Papel;
use crate::{ErrorNucleo, Resultado};

/// Papeles sin los cuales no hay cortante en la base ni factor de escala.
const PAPELES_EXIGIDOS: [Papel; 4] = [
    Papel::Muerta,
    Papel::EspectralX,
    Papel::EspectralY,
    Papel::Modal,
];
const REDUNDANCIAS: [f64; 2] = [1.0, 1.3];
/// Topes físicos, amplios: por encima el dato es un error de escritura o de unidad.
const TOPE_DE_ACELERACION_G: f64 = 10.0;
pub(super) const TOPE_DE_ALTURA_M: f64 = 2000.0;
const TOPE_DE_CU: f64 = 10.0;
pub(super) const TOPE_DE_PESO_KN: f64 = 1e9;

fn error<T>(mensaje: impl Into<String>) -> Resultado<T> {
    Err(ErrorNucleo::Entrada(mensaje.into()))
}

impl Proyecto {
    /// Lo que se puede rechazar sin abrir el libro.
    pub fn comprobar(&self) -> Resultado<()> {
        let adopciones = [
            ("sitio.ss", &self.sitio.ss, true, TOPE_DE_ACELERACION_G, "g"),
            ("sitio.s1", &self.sitio.s1, true, TOPE_DE_ACELERACION_G, "g"),
            ("hn", &self.hn, true, TOPE_DE_ALTURA_M, "m"),
            ("cu", &self.cu, true, TOPE_DE_CU, ""),
            ("redundancia", &self.redundancia, true, 1.3, ""),
            (
                "peso_en_la_base",
                &self.peso_en_la_base,
                false,
                TOPE_DE_PESO_KN,
                "kN",
            ),
        ];
        for (clave, adopcion, mayor_que_cero, tope, unidad) in adopciones {
            if let Some(a) = adopcion {
                comprobar_adopcion(clave, a, mayor_que_cero, tope, unidad)?;
            }
        }
        self.comprobar_declaraciones()?;
        self.comprobar_irregulares()?;
        if let Some(rho) = &self.redundancia {
            if !REDUNDANCIAS.contains(&rho.valor) {
                return error(format!(
                    "«redundancia» vale {}: el factor ρ solo puede ser 1.0 o 1.3 (CDCRD 2.10.5.1.1 y 2.10.5.1.2)",
                    rho.valor
                ));
            }
        }
        for papel in PAPELES_EXIGIDOS {
            if self.casos.asignados(papel).is_empty() {
                return error(format!(
                    "falta declarar en «casos» el papel «{}» ({}): el cálculo no lo deduce del nombre",
                    papel.clave(),
                    papel.nombre()
                ));
            }
        }
        self.comprobar_niveles()
    }

    fn comprobar_declaraciones(&self) -> Resultado<()> {
        let con_motivo = [
            ("usar_la_rampa", self.usar_la_rampa.as_ref()),
            ("diafragma_rigido", self.diafragma_rigido.as_ref()),
            ("planta_por_vigas", self.planta_por_vigas.as_ref()),
        ];
        for (clave, declarado) in con_motivo {
            if declarado.is_some_and(|m: &Motivo| m.motivo.trim().is_empty()) {
                return error(format!(
                    "«{clave}» se declara sin decir por qué: falta su «motivo»"
                ));
            }
        }
        if self.sa_igual_a_sds && self.usar_la_rampa.is_some() {
            return error(
                "«sa_igual_a_sds» y «usar_la_rampa» se contradicen: la primera toma la meseta \
                 para cualquier período y la segunda pide la rama ascendente",
            );
        }
        let excepciones = [
            ("muertas_que_restan", self.muertas_que_restan.as_ref()),
            ("pisos_sin_masa", self.pisos_sin_masa.as_ref()),
        ];
        for (clave, excepcion) in excepciones {
            let Some(Excepcion { nombres, motivo }) = excepcion else {
                continue;
            };
            if nombres.is_empty() || nombres.iter().any(|n| n.trim().is_empty()) {
                return error(format!(
                    "«{clave}» no dice a qué se aplica: faltan sus «nombres»"
                ));
            }
            if motivo.trim().is_empty() {
                return error(format!(
                    "«{clave}» se declara sin decir por qué: falta su «motivo»"
                ));
            }
        }
        if let Some(d) = &self.desplazamientos {
            if d.archivos.is_empty() || d.archivos.iter().any(|a| a.trim().is_empty()) {
                return error("«desplazamientos» no nombra ningún archivo en «archivos»");
            }
            if d.unidad.trim().is_empty() {
                return error(
                    "«desplazamientos» no dice su «unidad» de longitud («m», «mm»…): un CSV no \
                     trae la fila de unidades y no se supone ninguna",
                );
            }
        }
        Ok(())
    }

    fn comprobar_niveles(&self) -> Resultado<()> {
        let mut nombres = BTreeSet::new();
        let mut pisos = BTreeSet::new();
        for nivel in &self.niveles {
            let nombre = nivel.nombre.trim();
            if nombre.is_empty() || !nombres.insert(nombre.to_lowercase()) {
                return error(format!(
                    "en «niveles», el nombre «{nombre}» está vacío o repetido"
                ));
            }
            if nivel.pisos.is_empty() {
                return error(format!(
                    "el nivel «{nombre}» no dice qué pisos del modelo lo forman"
                ));
            }
            for piso in &nivel.pisos {
                if !pisos.insert(super::peso::normal(piso)) {
                    return error(format!(
                        "el piso «{piso}» está en dos niveles o dos veces en uno"
                    ));
                }
            }
            if nivel.altura_m.is_some_and(|h| !h.is_finite() || h <= 0.0) {
                return error(format!(
                    "la altura del nivel «{nombre}» debe ser un número de metros mayor que cero"
                ));
            }
            if nivel.altura_m.is_some_and(|h| h > TOPE_DE_ALTURA_M) {
                return error(format!(
                    "la altura del nivel «{nombre}» pasa de {TOPE_DE_ALTURA_M} m: no es un valor \
                     posible; revise el número y su unidad"
                ));
            }
            if let (Some(h), Some(hn)) = (nivel.altura_m, &self.hn) {
                if h > hn.valor + 1e-9 {
                    return error(format!(
                        "la altura adoptada del nivel «{nombre}», {h} m, queda por encima de la \
                         altura sísmica adoptada, hn = {} m: las dos se miden desde la base sísmica",
                        hn.valor
                    ));
                }
            }
            let adopta = nivel.altura_m.is_some() || nivel.pisos.len() > 1;
            if adopta && nivel.motivo.trim().is_empty() {
                return error(format!(
                    "el nivel «{nombre}» adopta una altura o junta varios pisos: falta su «motivo»"
                ));
            }
            if nivel.altura_m.is_none() && nivel.pisos.len() > 1 {
                return error(format!(
                    "el nivel «{nombre}» junta varios pisos: falta su «altura_m»"
                ));
            }
        }
        Ok(())
    }
}

fn comprobar_adopcion(
    clave: &str,
    a: &Adopcion,
    mayor_que_cero: bool,
    tope: f64,
    unidad: &str,
) -> Resultado<()> {
    let valido = a.valor.is_finite() && (a.valor > 0.0 || (!mayor_que_cero && a.valor == 0.0));
    if !valido {
        let limite = if mayor_que_cero {
            "mayor que cero"
        } else {
            "mayor o igual que cero"
        };
        return error(format!("«{clave}» debe ser un número {limite}"));
    }
    if a.valor > tope {
        let con_unidad = |x: String| format!("{x} {unidad}").trim().to_owned();
        return error(format!(
            "«{clave}» vale {}, más que {}: no es un valor posible. El tope es físico y amplio, \
             no del Código; revise el número y su unidad",
            con_unidad(format!("{:e}", a.valor)),
            con_unidad(tope.to_string())
        ));
    }
    if a.motivo.trim().is_empty() {
        return error(format!(
            "«{clave}» adopta un valor sin decir por qué: escriba su «motivo», que va a la memoria"
        ));
    }
    Ok(())
}
