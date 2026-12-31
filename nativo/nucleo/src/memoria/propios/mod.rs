//! Escribe los capítulos propios, que `capitulos::leer` ya comprobó.

mod ejemplo;
mod tablas;
mod texto;

use std::path::PathBuf;

use super::Generador;
use crate::capitulos::{Bloque, Capitulo, Clase, Figura, Lugar};
use crate::docx::{estilo, Alineacion, Borde, Ecuacion, Parrafo, Trazo};
use crate::imagenes::Imagen;
use crate::{ErrorNucleo, Resultado};
use texto::{con_tramos, identidad, Letra};

/// Alto máximo de una figura: más alta no deja sitio a su rótulo en la misma página.
const ALTO_DE_FIGURA_CM: f64 = 17.0;
const ALTO_SIN_FIGURA_CM: f64 = 7.0;

impl<'a> Generador<'a> {
    /// Escribe los capítulos propios de ese lugar tras el capítulo `ultimo`, y devuelve el
    /// número del último capítulo que queda escrito. Un capítulo puede pedir su número si es
    /// mayor que el del anterior.
    pub(super) fn capitulos_propios(&mut self, ultimo: u32, lugar: Lugar) -> Resultado<u32> {
        let propios = self.propios;
        let mut n = ultimo;
        for capitulo in propios.capitulos.iter().filter(|c| c.lugar == lugar) {
            n = match capitulo.numero {
                None => n + 1,
                Some(pedido) if pedido > n => pedido,
                Some(pedido) => {
                    return Err(ErrorNucleo::Entrada(format!(
                        "el capítulo «{}» pide el número {pedido}, pero el capítulo anterior ya es el {n}; \
                         quite «numero» de {} o dele uno mayor",
                        capitulo.titulo, capitulo.archivo
                    )))
                }
            };
            self.capitulo_propio(n, capitulo);
        }
        Ok(n)
    }

    /// Filas de la tabla de trazabilidad: cada capítulo propio y cada archivo de datos.
    pub(super) fn origen_de_los_propios(&self) -> Vec<Vec<String>> {
        let fila = |contenido: String, herramienta: &str, archivo: &str| {
            vec![contenido, herramienta.to_owned(), archivo.to_owned()]
        };
        let capitulos = self.propios.capitulos.iter();
        let capitulos = capitulos.map(|c| fila(c.titulo.clone(), "Capítulo propio", &c.archivo));
        let fuentes = self.propios.fuentes.iter();
        let fuentes = fuentes.map(|(nombre, archivo)| {
            fila(format!("Datos «{nombre}»"), "Archivo de datos", archivo)
        });
        capitulos.chain(fuentes).collect()
    }

    fn capitulo_propio(&mut self, n: u32, c: &'a Capitulo) {
        self.abrir_capitulo(&n.to_string(), &format!("{n}  {}", c.titulo));
        self.secciones = 0;
        self.ecuaciones = 0;
        self.ejemplos = 0;
        if c.provisional {
            self.rotulo_provisional();
            self.observaciones.push(format!(
                "El capítulo «{}» está marcado como provisional.",
                c.titulo
            ));
        }
        for bloque in &c.bloques {
            self.bloque_propio(c, bloque);
        }
    }

    fn bloque_propio(&mut self, c: &'a Capitulo, bloque: &'a Bloque) {
        let propios = self.propios;
        match bloque {
            Bloque::Seccion(titulo) => {
                self.secciones += 1;
                let numero = format!("{}.{}", self.capitulo, self.secciones);
                self.seccion(&numero, titulo);
            }
            Bloque::Subseccion(titulo) => self.subseccion(titulo),
            Bloque::Parrafo(tramos) => {
                let p = Parrafo::nuevo()
                    .alinear(Alineacion::Justificado)
                    .espaciar(0.0, 6.0)
                    .interlineado(1.15);
                self.doc
                    .parrafo(&con_tramos(p, tramos, Letra::CUERPO, propios));
            }
            Bloque::Lista(elementos) => {
                for tramos in elementos {
                    let p = Parrafo::con_estilo("ListBullet")
                        .espaciar(0.0, 4.0)
                        .interlineado(1.15);
                    self.doc
                        .parrafo(&con_tramos(p, tramos, Letra::CUERPO, propios));
                }
            }
            Bloque::Nota(tramos) => self.nota_propia(tramos),
            Bloque::Aviso(tramos) => {
                let p = Parrafo::nuevo()
                    .alinear(Alineacion::Izquierda)
                    .espaciar(4.0, 8.0)
                    .interlineado(1.15)
                    .fondo(estilo::FONDO_AVISO)
                    .borde(Borde::nuevo("left", 18, estilo::ALERTA).a_puntos(6));
                self.doc
                    .parrafo(&con_tramos(p, tramos, Letra::AVISO, propios));
            }
            Bloque::Ecuacion {
                formula,
                numerada,
                clave,
            } => self.ecuacion_propia(formula, *numerada, clave.as_deref()),
            Bloque::Figura(figura) => self.figura_propia(c, figura),
            Bloque::Tabla(tabla) => self.tabla_propia(c, tabla),
            Bloque::Ejemplo(ejemplo) => self.ejemplo_propio(c, ejemplo),
        }
    }

    /// Avisa, bajo el título, de que el capítulo no es definitivo.
    fn rotulo_provisional(&mut self) {
        let t = Trazo::nuevo(
            "CAPÍTULO PROVISIONAL · su contenido puede cambiar antes de la entrega",
            estilo::INTERFAZ_FUERTE,
            8.5,
            estilo::ALERTA,
        );
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(0.0, 10.0)
            .interlineado(1.15)
            .fondo(estilo::FONDO_AVISO)
            .borde(Borde::nuevo("left", 18, estilo::ALERTA).a_puntos(6))
            .trazo(t);
        self.doc.parrafo(&p);
    }

    /// Guarda el número con que se cita una clave: «(3.1)» en una ecuación y «3.2» en lo demás.
    fn numerar(&mut self, clave: Option<&str>, clase: Clase, numero: &str) {
        if let Some(clave) = clave {
            self.remisiones
                .insert(identidad(clase, clave), numero.to_owned());
        }
    }

    /// Cambia cada cita del documento por su número, ya con todos dados.
    pub(super) fn resolver_remisiones(&mut self) -> Resultado<()> {
        let remisiones = &self.remisiones;
        self.doc.resolver(|clave| remisiones.get(clave).cloned())
    }

    fn ecuacion_propia(&mut self, formula: &Ecuacion, numerada: bool, clave: Option<&str>) {
        let numero = numerada.then(|| {
            self.ecuaciones += 1;
            format!("({}.{})", self.capitulo, self.ecuaciones)
        });
        if let Some(n) = &numero {
            self.numerar(clave, Clase::Ecuacion, n);
        }
        let p = Parrafo::nuevo().espaciar(4.0, 8.0).ecuacion(
            formula,
            Letra::CUERPO.puntos,
            estilo::TINTA,
            Alineacion::Centro,
            numero.as_deref(),
        );
        self.doc.parrafo(&p);
    }

    fn figura_propia(&mut self, c: &Capitulo, f: &Figura) {
        match self.imagen_de_capitulo(c, &f.ruta) {
            Some(i) => self.imagen_centrada(i, f.ancho_cm, ALTO_DE_FIGURA_CM, &f.titulo),
            None => self.espacio_reservado(&f.titulo, ALTO_SIN_FIGURA_CM),
        }
        let con_fuente = !f.fuente.trim().is_empty();
        self.rotulo_de_figura(&f.titulo, if con_fuente { 1.0 } else { 10.0 });
        let numero = format!("{}.{}", self.capitulo, self.figuras);
        self.numerar(f.clave.as_deref(), Clase::Figura, &numero);
        if con_fuente {
            let texto = format!("Fuente: {}", f.fuente.trim());
            let t = Trazo::nuevo(&texto, estilo::INTERFAZ, 8.0, estilo::GRIS).cursiva();
            let p = Parrafo::nuevo()
                .alinear(Alineacion::Centro)
                .espaciar(0.0, 10.0)
                .interlineado(1.0)
                .trazo(t);
            self.doc.parrafo(&p);
        }
    }

    /// La imagen de una figura: junto al archivo del capítulo o donde las demás. Si no se puede
    /// usar, queda su espacio reservado y una observación.
    fn imagen_de_capitulo(&mut self, c: &Capitulo, nombre: &str) -> Option<Imagen> {
        let junto = c.carpeta.join(nombre);
        let demas = self.carpetas_imagenes.iter().map(|x| x.join(nombre));
        let ruta = [junto, PathBuf::from(nombre)]
            .into_iter()
            .chain(demas)
            .find(|p| p.is_file());
        let problema = match ruta.as_deref().map(Imagen::leer) {
            Some(Ok(i)) => return Some(i),
            Some(Err(_)) => "no es PNG ni JPEG",
            None => "no se encontró",
        };
        let observacion = format!(
            "Capítulo «{}»: la imagen «{nombre}» de {} {problema}.",
            c.titulo, c.archivo
        );
        if !self.observaciones.contains(&observacion) {
            self.observaciones.push(observacion);
        }
        None
    }
}
