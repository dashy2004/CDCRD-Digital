//! Capítulo del modelo de acero: lo que Tekla Structures dice de sus piezas, conjuntos, uniones y
//! láminas. Sale solo de la lectura del programa; es de modelo y cantidades, no de resistencia.

use std::path::Path;

mod uniones;

use super::numeros::{fijo, o_falta, FALTA};
use super::piezas::Columna;
use super::Generador;
use crate::capitulos::hallar;
use crate::docx::Alineacion::{Centro, Izquierda};
use crate::tekla::{self, Agrupado, Tekla};
use crate::{ErrorNucleo, Resultado};

/// Lo que escribe una sección del capítulo a partir de la lectura.
type Seccion<G> = fn(&mut G, &Tekla);

/// Filas a partir de las cuales una lista de conjuntos no cabe en el capítulo.
const FILAS_EN_CAPITULO: usize = 40;
const ROTULO: &str = "Modelo de acero";
const FICHA: (f64, f64) = (6.0, 11.2);

fn texto(s: Option<&String>) -> String {
    s.map_or(FALTA, |s| s.as_str()).to_owned()
}

fn si_o_no(b: Option<bool>) -> String {
    match b {
        Some(true) => "Sí".to_owned(),
        Some(false) => "No".to_owned(),
        None => FALTA.to_owned(),
    }
}

/// Una cantidad de una fila o de un total: la que falta no es cero.
fn cantidad(n: Option<u64>) -> String {
    n.map_or_else(|| FALTA.to_owned(), |n| fijo(n as f64, 0))
}

/// Una cuenta del resumen: sin leer no es cero.
fn cuenta(n: Option<u64>) -> String {
    n.map_or_else(|| "no se leyó".to_owned(), |n| fijo(n as f64, 0))
}

impl Generador<'_> {
    /// Escribe el capítulo si `memoria.json` declara la lectura; devuelve si lo escribió. Una
    /// lectura declarada que no se puede leer detiene la memoria: saldría sin su capítulo.
    pub(super) fn capitulo_tekla(&mut self, n: u32) -> Resultado<bool> {
        let cfg = self.cfg;
        let nombre = cfg.tekla.trim();
        if nombre.is_empty() {
            return Ok(false);
        }
        let ruta = hallar(nombre, self.carpetas_imagenes).ok_or_else(|| {
            ErrorNucleo::Entrada(format!(
                "memoria.json: no se encontró la lectura de Tekla «{nombre}» (clave «tekla»)"
            ))
        })?;
        let t = tekla::leer(&ruta)?;
        self.abrir_capitulo(&n.to_string(), &format!("{n}  {ROTULO} (Tekla Structures)"));
        self.parrafo(
            "Este capítulo describe el modelo de acero tal como lo da Tekla Structures: piezas, conjuntos, uniones \
             y láminas. Es de modelo y cantidades; la resistencia de los elementos se comprueba en los capítulos \
             de cálculo.",
        );
        let secciones: [(&str, Seccion<Self>); 6] = [
            ("Resumen del modelo", Self::resumen_de_tekla),
            ("Peso por grupo", Self::peso_por_grupo),
            ("Peso por perfil", Self::peso_por_perfil),
            ("Materiales", Self::materiales_de_tekla),
            ("Uniones", Self::uniones_de_tekla),
            ("Láminas", Self::laminas_de_tekla),
        ];
        for (k, (titulo, escribir)) in (1..).zip(secciones) {
            self.seccion(&format!("{n}.{k}"), titulo);
            escribir(self, &t);
        }
        self.fotos_de_tekla(n, &t, ruta.parent().unwrap_or(Path::new("")))?;
        self.observaciones_de_tekla(&t);
        Ok(true)
    }

    fn observar_tekla(&mut self, texto: &str) {
        self.observaciones.push(format!("{ROTULO}: {texto}"));
    }

    fn resumen_de_tekla(&mut self, t: &Tekla) {
        let r = &t.resumen;
        let programa = [&t.programa.nombre, &t.programa.version];
        let programa: Vec<&str> = programa.iter().filter_map(|p| p.as_deref()).collect();
        let peso = |kg: Option<f64>| {
            kg.map_or_else(|| FALTA.to_owned(), |kg| format!("{} kg", fijo(kg, 1)))
        };
        let pares = [
            ("Modelo", texto(t.modelo.nombre.as_ref())),
            ("Programa", programa.join(" ")),
            ("Leído el", texto(t.generado.as_ref())),
            ("Piezas de acero", cuenta(r.piezas)),
            ("Conjuntos", cuenta(r.conjuntos)),
            ("Soldaduras", cuenta(r.soldaduras)),
            ("Tornillos", cuenta(r.tornillos)),
            ("Láminas", cuenta(r.planos)),
            ("Peso de catálogo", peso(r.peso_kg)),
            ("Numeración al día", si_o_no(t.modelo.numeracion_al_dia)),
        ];
        self.ficha_de(&pares, FICHA, 9.5);
        let proyecto: Vec<String> = t
            .proyecto_escrito()
            .iter()
            .map(|(clave, valor)| format!("{}: {valor}", clave.replace('_', " ")))
            .collect();
        if !proyecto.is_empty() {
            self.nota(&format!(
                "Datos del proyecto en Tekla: {}.",
                proyecto.join("; ")
            ));
        }
        self.nota(
            "Solo acero: las piezas de otro material quedan fuera de las cuentas. El peso es el de catálogo de Tekla \
             (sección por longitud), que es el que sirve para pedir y comparar; no se recalcula.",
        );
    }

    fn peso_por_grupo(&mut self, t: &Tekla) {
        let Some(grupos) = t.por_grupo() else {
            self.parrafo_de("Los conjuntos del modelo no se leyeron.", 10.0);
            return;
        };
        if grupos.is_empty() {
            self.parrafo_de("El modelo no tiene conjuntos.", 10.0);
            return;
        }
        let total = t.resumen.peso_kg.filter(|p| *p > 0.0);
        let filas = filas_de_agrupados(&grupos, total, "Sin grupo");
        let columnas: [Columna; 4] = [
            ("Grupo", 7.0, Izquierda),
            ("Conjuntos", 3.0, Centro),
            ("Peso (kg)", 4.0, Centro),
            ("% del peso", 3.2, Centro),
        ];
        self.tabla("Conjuntos y peso por grupo", &columnas, &filas, 9.0);
        self.nota(
            "El grupo de cada conjunto es el que le da el modelo, no se deduce de su posición. «Sin grupo»: conjuntos \
             a los que el modelo no asigna ninguno. «—»: a algún conjunto del grupo le falta el peso o la cantidad.",
        );
        self.conjuntos_por_marca(t);
    }

    /// La lista por marca, o por nombre si las marcas son provisionales; si es larga, solo su
    /// cuenta.
    fn conjuntos_por_marca(&mut self, t: &Tekla) {
        let Some(lista) = t.por_marca_o_nombre() else {
            return;
        };
        let (por, titulo) = if t.marcas_al_dia() {
            ("Marca", "Conjuntos por marca")
        } else {
            ("Nombre", "Conjuntos por nombre")
        };
        if !t.marcas_al_dia() {
            self.nota(
                "La numeración del modelo no está al día: las marcas son provisionales y no se imprimen. Los \
                 conjuntos se agrupan por su nombre.",
            );
        }
        if lista.len() > FILAS_EN_CAPITULO {
            self.parrafo_de(
                &format!(
                    "El modelo tiene {} conjuntos distintos por {}: la lista completa está en el archivo de lectura \
                     del modelo (tekla.json) y no se imprime aquí.",
                    fijo(lista.len() as f64, 0),
                    por.to_lowercase()
                ),
                10.0,
            );
            return;
        }
        let filas = filas_de_agrupados(&lista, t.resumen.peso_kg.filter(|p| *p > 0.0), FALTA);
        let columnas: [Columna; 4] = [
            (por, 7.0, Izquierda),
            ("Conjuntos", 3.0, Centro),
            ("Peso (kg)", 4.0, Centro),
            ("% del peso", 3.2, Centro),
        ];
        self.tabla(titulo, &columnas, &filas, 9.0);
    }

    fn peso_por_perfil(&mut self, t: &Tekla) {
        match t.perfiles.as_deref() {
            None => self.parrafo_de("Los perfiles del modelo no se leyeron.", 10.0),
            Some([]) => self.parrafo_de("El modelo no tiene perfiles de acero.", 10.0),
            Some(perfiles) => {
                let mut filas: Vec<Vec<String>> = perfiles
                    .iter()
                    .map(|p| {
                        let por_metro = p.peso_kg.zip(p.longitud_m.filter(|l| *l > 0.0));
                        vec![
                            texto(p.perfil.as_ref()),
                            texto(p.material.as_ref()),
                            cantidad(p.cantidad),
                            o_falta(p.longitud_m, 2),
                            o_falta(p.peso_kg, 1),
                            o_falta(por_metro.map(|(kg, m)| kg / m), 1),
                        ]
                    })
                    .collect();
                let total = tekla::suma_de_cuentas(perfiles.iter().map(|p| p.cantidad));
                filas.push(vec![
                    "Total".to_owned(),
                    String::new(),
                    cantidad(total),
                    o_falta(tekla::suma(perfiles.iter().map(|p| p.longitud_m)), 2),
                    o_falta(tekla::suma(perfiles.iter().map(|p| p.peso_kg)), 1),
                    String::new(),
                ]);
                let columnas: [Columna; 6] = [
                    ("Perfil", 4.2, Izquierda),
                    ("Material", 3.6, Izquierda),
                    ("Cant.", 1.8, Centro),
                    ("Longitud (m)", 2.8, Centro),
                    ("Peso (kg)", 2.8, Centro),
                    ("kg/m", 2.0, Centro),
                ];
                self.tabla("Perfiles de acero", &columnas, &filas, 9.0);
                self.nota_de_pesos(t);
            }
        }
        self.placas_de_tekla(t);
    }

    /// Cuál de los dos pesos de Tekla se imprime y por qué el neto puede ser mayor.
    fn nota_de_pesos(&mut self, t: &Tekla) {
        let neto = t
            .resumen
            .peso_neto_kg
            .map(|kg| format!(" El peso neto del modelo es {} kg.", fijo(kg, 1)));
        let mayores = match t.netos_mayores() {
            0 => String::new(),
            n => format!(
                " En {n} fila(s) el neto es mayor que el de catálogo, y no es un error: en un tubo, el catálogo da \
                 el área con el espesor de cálculo de la pared (0.93 del nominal) y con las esquinas redondeadas, y \
                 el sólido se dibuja con el espesor nominal y las esquinas vivas."
            ),
        };
        self.nota(&format!(
            "Peso: el de catálogo (WEIGHT de Tekla), sección por longitud sin descontar cortes. El neto (WEIGHT_NET) \
             sale del sólido que Tekla dibuja y no se imprime por fila.{}{mayores}",
            neto.unwrap_or_default()
        ));
    }

    fn placas_de_tekla(&mut self, t: &Tekla) {
        match t.placas.as_deref() {
            None => self.parrafo_de("Las placas del modelo no se leyeron.", 10.0),
            Some([]) => self.parrafo_de("El modelo no tiene placas.", 10.0),
            Some(placas) => {
                let mut filas: Vec<Vec<String>> = placas
                    .iter()
                    .map(|p| {
                        vec![
                            texto(p.perfil.as_ref()),
                            o_falta(p.espesor_mm, 1),
                            texto(p.material.as_ref()),
                            cantidad(p.cantidad),
                            o_falta(p.area_m2, 2),
                            o_falta(p.peso_kg, 1),
                        ]
                    })
                    .collect();
                let total = tekla::suma_de_cuentas(placas.iter().map(|p| p.cantidad));
                filas.push(vec![
                    "Total".to_owned(),
                    String::new(),
                    String::new(),
                    cantidad(total),
                    o_falta(tekla::suma(placas.iter().map(|p| p.area_m2)), 2),
                    o_falta(tekla::suma(placas.iter().map(|p| p.peso_kg)), 1),
                ]);
                let columnas: [Columna; 6] = [
                    ("Placa", 3.4, Izquierda),
                    ("Espesor (mm)", 2.6, Centro),
                    ("Material", 3.6, Izquierda),
                    ("Cant.", 1.8, Centro),
                    ("Área (m²)", 2.8, Centro),
                    ("Peso (kg)", 3.0, Centro),
                ];
                self.tabla("Placas de acero", &columnas, &filas, 9.0);
                self.nota("Área: la de una cara, ya descontados cortes y agujeros. «—»: el dato falta en alguna placa.");
            }
        }
    }

    fn materiales_de_tekla(&mut self, t: &Tekla) {
        match t.materiales.as_deref() {
            None => self.parrafo_de("Los materiales del modelo no se leyeron.", 10.0),
            Some([]) => self.parrafo_de("El modelo no tiene piezas de acero.", 10.0),
            Some(materiales) => {
                let total = t.resumen.peso_kg.filter(|p| *p > 0.0);
                let filas: Vec<Vec<String>> = materiales
                    .iter()
                    .map(|m| {
                        vec![
                            texto(m.material.as_ref()),
                            cantidad(m.cantidad),
                            o_falta(m.peso_kg, 1),
                            o_falta(m.peso_kg.zip(total).map(|(p, t)| p / t * 100.0), 1),
                        ]
                    })
                    .collect();
                let columnas: [Columna; 4] = [
                    ("Material", 6.0, Izquierda),
                    ("Piezas", 3.4, Centro),
                    ("Peso (kg)", 4.2, Centro),
                    ("% del peso", 3.6, Centro),
                ];
                self.tabla("Acero por material", &columnas, &filas, 9.0);
            }
        }
        let fases = t.fases.as_deref().unwrap_or_default();
        if fases.len() > 1 {
            let filas: Vec<Vec<String>> = fases
                .iter()
                .map(|f| {
                    vec![
                        f.numero.map_or_else(|| FALTA.to_owned(), |n| n.to_string()),
                        texto(f.nombre.as_ref()),
                        cantidad(f.cantidad),
                        o_falta(f.peso_kg, 1),
                    ]
                })
                .collect();
            let columnas: [Columna; 4] = [
                ("Fase", 2.4, Centro),
                ("Nombre", 7.4, Izquierda),
                ("Piezas", 3.4, Centro),
                ("Peso (kg)", 4.0, Centro),
            ];
            self.tabla("Acero por fase", &columnas, &filas, 9.0);
        }
    }

    /// Lo que la lectura avisa, las sumas que no cierran y los pesos netos sin explicación.
    fn observaciones_de_tekla(&mut self, t: &Tekla) {
        for aviso in &t.avisos {
            self.observar_tekla(aviso);
        }
        if !t.marcas_al_dia()
            && !t
                .avisos
                .iter()
                .any(|a| a.to_lowercase().contains("numeraci"))
        {
            self.observar_tekla(
                "la numeración no está al día: las marcas de conjunto son provisionales.",
            );
        }
        for descuadre in t.descuadres() {
            self.observar_tekla(&format!("{descuadre}."));
        }
        for sin_total in t.cantidades_sin_total() {
            self.observar_tekla(&format!("{sin_total}."));
        }
        let sin_explicar = t.netos_sin_explicar();
        if !sin_explicar.is_empty() {
            self.observar_tekla(&format!(
                "peso neto mayor que el de catálogo sin explicación en {}. Conviene cotejar esas filas con un \
                 informe de Tekla.",
                sin_explicar.join("; ")
            ));
        }
    }
}

/// Una fila por grupo y la del total. El porcentaje es sobre el peso del resumen.
fn filas_de_agrupados(
    grupos: &[Agrupado],
    total: Option<f64>,
    sin_clave: &str,
) -> Vec<Vec<String>> {
    let fila = |nombre: &str, conjuntos: Option<u64>, peso: Option<f64>| {
        vec![
            nombre.to_owned(),
            cantidad(conjuntos),
            o_falta(peso, 1),
            o_falta(peso.zip(total).map(|(p, t)| p / t * 100.0), 1),
        ]
    };
    let de_grupos = grupos.iter().map(|g| {
        fila(
            g.clave.as_deref().unwrap_or(sin_clave),
            g.conjuntos,
            g.peso_kg,
        )
    });
    let conjuntos = tekla::suma_de_cuentas(grupos.iter().map(|g| g.conjuntos));
    let peso = tekla::suma(grupos.iter().map(|g| g.peso_kg));
    de_grupos.chain([fila("Total", conjuntos, peso)]).collect()
}
