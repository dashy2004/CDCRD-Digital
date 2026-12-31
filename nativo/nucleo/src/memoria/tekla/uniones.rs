//! Uniones, láminas y fotos del modelo de acero.

use std::path::Path;

use super::super::numeros::o_falta;
use super::super::piezas::Columna;
use super::super::Generador;
use super::{cantidad, si_o_no, texto};
use crate::docx::Alineacion::{Centro, Izquierda};
use crate::imagenes::Imagen;
use crate::tekla::{self, Tekla, Vistas};
use crate::Resultado;

/// Ancho y alto máximo de una foto del modelo, en cm.
const FOTO: (f64, f64) = (15.0, 9.5);
const ALTO_RESERVADO: f64 = 6.0;

impl Generador<'_> {
    pub(super) fn uniones_de_tekla(&mut self, t: &Tekla) {
        self.subseccion("Tornillos");
        match t.tornillos.as_deref() {
            None => self.parrafo_de("Los tornillos del modelo no se leyeron.", 10.0),
            Some([]) => self.parrafo_de("El modelo no tiene tornillos.", 10.0),
            Some(tornillos) => {
                let filas: Vec<Vec<String>> = tornillos
                    .iter()
                    .map(|x| {
                        vec![
                            texto(x.norma.as_ref()),
                            o_falta(x.diametro_mm, 1),
                            texto(x.calidad.as_ref()),
                            o_falta(x.longitud_mm, 0),
                            texto(x.montaje.as_ref()),
                            cantidad(x.grupos),
                            cantidad(x.cantidad),
                        ]
                    })
                    .collect();
                let columnas: [Columna; 7] = [
                    ("Norma", 3.4, Izquierda),
                    ("Ø (mm)", 1.8, Centro),
                    ("Calidad", 2.6, Centro),
                    ("Largo (mm)", 2.2, Centro),
                    ("Montaje", 2.2, Centro),
                    ("Grupos", 2.0, Centro),
                    ("Tornillos", 2.4, Centro),
                ];
                self.tabla("Tornillos del modelo", &columnas, &filas, 9.0);
            }
        }
        self.subseccion("Soldaduras");
        match t.soldaduras.as_deref() {
            None => self.parrafo_de("Las soldaduras del modelo no se leyeron.", 10.0),
            Some([]) => self.parrafo_de("El modelo no tiene soldaduras.", 10.0),
            Some(soldaduras) => {
                let lado = |tipo: &Option<String>, de_tekla: &Option<String>| {
                    // «bisel_simple» es el nombre del contrato; en el documento va «bisel simple».
                    let tipo = tipo.as_ref().map(|t| t.replace('_', " "));
                    texto(tipo.as_ref().or(de_tekla.as_ref()))
                };
                let filas: Vec<Vec<String>> = soldaduras
                    .iter()
                    .map(|s| {
                        vec![
                            lado(&s.tipo, &s.tipo_tekla),
                            o_falta(s.tamano_mm, 0),
                            lado(&s.tipo_inferior, &s.tipo_inferior_tekla),
                            o_falta(s.tamano_inferior_mm, 0),
                            texto(s.montaje.as_ref()),
                            cantidad(s.cantidad),
                            o_falta(s.longitud_m, 2),
                            o_falta(s.longitud_inferior_m, 2),
                        ]
                    })
                    .collect();
                let columnas: [Columna; 8] = [
                    ("Lado superior", 3.0, Izquierda),
                    ("mm", 1.2, Centro),
                    ("Lado inferior", 3.0, Izquierda),
                    ("mm", 1.2, Centro),
                    ("Montaje", 2.0, Centro),
                    ("Cant.", 1.6, Centro),
                    ("Long. sup. (m)", 2.6, Centro),
                    ("Long. inf. (m)", 2.6, Centro),
                ];
                self.tabla("Soldaduras del modelo", &columnas, &filas, 8.5);
                self.nota(
                    "Cada lado lleva su longitud. «—»: Tekla no da ese tamaño, esa longitud o esa cantidad; un bisel \
                     sin tamaño no se da aquí por penetración completa.",
                );
            }
        }
    }

    pub(super) fn laminas_de_tekla(&mut self, t: &Tekla) {
        match t.planos.as_deref() {
            None => self.parrafo_de("Las láminas del modelo no se leyeron.", 10.0),
            Some([]) => self.parrafo_de("El modelo no tiene láminas.", 10.0),
            Some(planos) => {
                let filas: Vec<Vec<String>> = planos
                    .iter()
                    .map(|p| {
                        vec![
                            texto(p.nombre.as_ref()),
                            texto(p.titulo.as_ref()),
                            texto(p.tipo.as_ref()),
                            si_o_no(p.al_dia),
                            si_o_no(p.emitido),
                            texto(p.modificado.as_ref()),
                        ]
                    })
                    .collect();
                let columnas: [Columna; 6] = [
                    ("Lámina", 2.4, Izquierda),
                    ("Título", 6.4, Izquierda),
                    ("Tipo", 2.2, Centro),
                    ("Al día", 1.6, Centro),
                    ("Emitida", 1.8, Centro),
                    ("Modificada", 2.8, Centro),
                ];
                self.tabla("Láminas del modelo", &columnas, &filas, 9.0);
            }
        }
    }

    /// Las fotos del índice que nombra la lectura, cada una con su pie. Son del programa: la que
    /// falta deja su espacio y una observación.
    pub(super) fn fotos_de_tekla(&mut self, n: u32, t: &Tekla, carpeta: &Path) -> Resultado<()> {
        let Some(indice) = t.vistas.as_deref().filter(|v| !v.trim().is_empty()) else {
            return Ok(());
        };
        // El índice se lee de la carpeta de la lectura y de ninguna otra.
        if !es_nombre_de_archivo(indice) {
            self.observar_tekla(&format!(
                "el índice de fotos «{indice}» no es un nombre de archivo de la carpeta de la lectura (lleva una \
                 carpeta, «..» o una unidad): no se lee y el capítulo sale sin las vistas del modelo."
            ));
            return Ok(());
        }
        let vistas: Vistas = tekla::leer_vistas(&carpeta.join(indice))?;
        self.seccion(&format!("{n}.7"), "Vistas del modelo");
        if vistas.vistas.is_empty() {
            self.parrafo_de("El índice de fotos del modelo no trae ninguna vista.", 10.0);
        }
        for v in &vistas.vistas {
            let titulo = v
                .titulo
                .as_deref()
                .or(v.archivo.as_deref())
                .unwrap_or("Vista del modelo");
            let pie = match v.grupo.as_deref().or(v.conjunto.as_deref()) {
                Some(de) if !titulo.contains(de) => format!("{titulo} — {de}"),
                _ => titulo.to_owned(),
            };
            let archivo = v.archivo.as_deref().unwrap_or_default();
            let leida = self.foto_de_tekla(archivo, carpeta);
            match leida {
                Some(imagen) => self.imagen_centrada(imagen, FOTO.0, FOTO.1, &pie),
                None => self.espacio_reservado(&pie, ALTO_RESERVADO),
            }
            self.rotulo_figura(&pie);
        }
        for falta in &vistas.no_hechas {
            self.observar_tekla(&format!(
                "no se pudo sacar la vista «{}»: {}.",
                texto(falta.titulo.as_ref()),
                texto(falta.motivo.as_ref()).trim_end_matches('.')
            ));
        }
        Ok(())
    }

    /// La foto `archivo` de la carpeta de la lectura. Un nombre con carpetas, «..» o una unidad
    /// no se abre: se dice y queda el espacio reservado.
    fn foto_de_tekla(&mut self, archivo: &str, carpeta: &Path) -> Option<Imagen> {
        if archivo.is_empty() {
            return None;
        }
        if !es_nombre_de_archivo(archivo) {
            self.observar_tekla(&format!(
                "la foto «{archivo}» del índice no es un nombre de archivo de la carpeta de la lectura (lleva \
                 una carpeta, «..» o una unidad): no se abre y queda su espacio reservado."
            ));
            return None;
        }
        let ruta = carpeta.join(archivo).to_string_lossy().into_owned();
        self.imagen(&ruta)
    }
}

/// Si es solo un nombre de archivo: sin carpetas, sin «..» y sin unidad de disco.
fn es_nombre_de_archivo(nombre: &str) -> bool {
    let limpio = nombre.trim();
    !limpio.is_empty()
        && limpio != "."
        && !limpio.contains(['/', '\\', ':'])
        && !limpio.contains("..")
}

#[cfg(test)]
mod pruebas {
    use super::es_nombre_de_archivo;

    #[test]
    fn solo_admite_un_nombre_sin_carpetas() {
        for bueno in ["general.png", "vista 3d (2).png", "índice.json", "v1.0.png"] {
            assert!(es_nombre_de_archivo(bueno), "{bueno}");
        }
        for malo in [
            "",
            " ",
            ".",
            "..",
            "../x.png",
            "../../x.png",
            "fotos/x.png",
            "fotos\\x.png",
            "..\\x.png",
            "/etc/x.png",
            "\\\\servidor\\x.png",
            "C:\\fotos\\x.png",
            "C:x.png",
            "x..png",
        ] {
            assert!(!es_nombre_de_archivo(malo), "{malo}");
        }
    }
}
