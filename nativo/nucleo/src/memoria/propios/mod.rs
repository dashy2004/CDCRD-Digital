//! Escribe los capítulos propios, que `capitulos::leer` ya comprobó.

mod ejemplo;
mod tablas;
mod texto;

use super::Generador;
use crate::capitulos::citas::identidad;
use crate::capitulos::{hallar, Bloque, Capitulo, Clase, Figura, Lugar};
use crate::config::PPP_MINIMO;
use crate::docx::{estilo, Alineacion, Borde, Ecuacion, Parrafo, Trazo};
use crate::imagenes::Imagen;
use crate::{ErrorNucleo, Resultado};
use texto::{con_tramos, Letra};

/// Alto máximo de una figura: más alta no deja sitio a su rótulo en la misma página.
const ALTO_DE_FIGURA_CM: f64 = 17.0;
const ALTO_SIN_FIGURA_CM: f64 = 7.0;
const CM_POR_PULGADA: f64 = 2.54;

/// Ancho con que se imprime una imagen a la que se pide `ancho_cm` sin pasar de un alto.
fn ancho_impreso(imagen: &Imagen, ancho_cm: f64, alto_maximo_cm: f64) -> f64 {
    if imagen.alto_para(ancho_cm) > alto_maximo_cm {
        imagen.ancho_para(alto_maximo_cm)
    } else {
        ancho_cm
    }
}
/// Lo que separa, al ordenar, a un capítulo sin número del que va delante de él.
const TRAS_EL_ANTERIOR: f64 = 1e-3;
const LUGARES: [Lugar; 4] = [
    Lugar::DespuesDeProyecto,
    Lugar::AntesDeEdificio,
    Lugar::DespuesDeEdificio,
    Lugar::AlFinal,
];

impl<'a> Generador<'a> {
    /// Escribe los capítulos propios de ese lugar tras el capítulo `ultimo`, y devuelve el
    /// número del último capítulo que queda escrito.
    pub(super) fn capitulos_propios(&mut self, ultimo: u32, lugar: Lugar) -> Resultado<u32> {
        let propios = self.propios;
        let de_ese_lugar = propios.capitulos.iter().filter(|c| c.lugar == lugar);
        self.escribir_propios(ultimo, de_ese_lugar.collect())
    }

    /// Escribe todos los capítulos propios seguidos. Vale cuando el programa no escribe ningún
    /// capítulo entre ellos: entonces `lugar` no separa nada y manda el número que pida cada
    /// uno. El que no pide número sigue al que tenía delante.
    pub(super) fn capitulos_propios_por_numero(&mut self, ultimo: u32) -> Resultado<u32> {
        let propios = self.propios;
        let mut ordenados: Vec<(f64, &'a Capitulo)> = Vec::new();
        let mut lugar_en_el_orden = f64::from(ultimo);
        for lugar in LUGARES {
            for capitulo in propios.capitulos.iter().filter(|c| c.lugar == lugar) {
                lugar_en_el_orden = match capitulo.numero {
                    Some(n) => f64::from(n),
                    None => lugar_en_el_orden + TRAS_EL_ANTERIOR,
                };
                ordenados.push((lugar_en_el_orden, capitulo));
            }
        }
        // Estable: dos capítulos con el mismo número siguen en el orden en que se declararon.
        ordenados.sort_by(|a, b| a.0.total_cmp(&b.0));
        self.escribir_propios(ultimo, ordenados.into_iter().map(|o| o.1).collect())
    }

    /// Escribe esos capítulos en ese orden. Un capítulo puede pedir su número si es mayor que
    /// el del anterior; si no, el error dice qué capítulo ocupa ya ese número.
    fn escribir_propios(&mut self, ultimo: u32, capitulos: Vec<&'a Capitulo>) -> Resultado<u32> {
        let mut n = ultimo;
        for capitulo in capitulos {
            n = match capitulo.numero {
                None => n + 1,
                Some(pedido) if pedido > n => pedido,
                Some(pedido) => return Err(self.numero_ocupado(capitulo, pedido)),
            };
            self.capitulo_propio(n, capitulo);
        }
        Ok(n)
    }

    /// El error de un capítulo que pide un número que ya no está libre.
    fn numero_ocupado(&self, capitulo: &Capitulo, pedido: u32) -> ErrorNucleo {
        let mismo = pedido.to_string();
        let ocupante = self.abiertos.iter().find(|(numero, _)| *numero == mismo);
        let motivo = match (ocupante, self.abiertos.last()) {
            (Some((_, titulo)), _) => format!("que ya es el de «{titulo}»"),
            (None, Some((_, titulo))) => {
                format!("y ya se escribió «{titulo}»: los capítulos van en orden")
            }
            (None, None) => "que no está libre".to_owned(),
        };
        let salida = if pedido == 1 && !self.cfg.omitir_descripcion {
            "; si este capítulo describe el proyecto, ponga \"omitir_descripcion\": true en memoria.json"
        } else {
            "; quite su «numero» o dele uno que esté libre"
        };
        ErrorNucleo::Entrada(format!(
            "el capítulo «{}» ({}) pide el número {pedido}, {motivo}{salida}",
            capitulo.titulo, capitulo.archivo
        ))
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
        let titulo = self.corrido(&c.titulo_escrito);
        self.abrir_capitulo(&n.to_string(), &format!("{n}  {titulo}"));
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
                let titulo = self.corrido(titulo);
                self.seccion(&numero, &titulo);
            }
            Bloque::Subseccion(titulo) => {
                let titulo = self.corrido(titulo);
                self.subseccion(&titulo);
            }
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
            Some(i) => {
                self.avisar_si_tiene_poca_resolucion(c, f, &i);
                self.imagen_centrada(i, f.ancho_cm, ALTO_DE_FIGURA_CM, &f.titulo);
            }
            None => self.espacio_reservado(&f.titulo, ALTO_SIN_FIGURA_CM),
        }
        let con_fuente = !f.fuente.is_empty();
        self.rotulo_propio(Clase::Figura, &f.titulo_escrito, con_fuente);
        let numero = format!("{}.{}", self.capitulo, self.figuras);
        self.numerar(f.clave.as_deref(), Clase::Figura, &numero);
        if con_fuente {
            // La fuente es texto como cualquier otro: puede citar otra figura o llevar un dato.
            let t = Trazo::nuevo("Fuente: ", estilo::INTERFAZ, 8.0, estilo::GRIS).cursiva();
            let p = Parrafo::nuevo()
                .alinear(Alineacion::Centro)
                .espaciar(0.0, 10.0)
                .interlineado(1.0)
                .trazo(t);
            self.doc
                .parrafo(&con_tramos(p, &f.fuente, Letra::NOTA, self.propios));
        }
    }

    /// Una figura con pocos puntos por pulgada se imprime borrosa: queda como observación, con
    /// lo que mide, pero no detiene la memoria.
    fn avisar_si_tiene_poca_resolucion(&mut self, c: &Capitulo, f: &Figura, imagen: &Imagen) {
        let ancho_cm = ancho_impreso(imagen, f.ancho_cm, ALTO_DE_FIGURA_CM);
        let resolucion = f64::from(imagen.ancho) * CM_POR_PULGADA / ancho_cm;
        // Un mínimo mal escrito ya se rechazó al empezar la memoria.
        let minima = self.cfg.resolucion_minima().unwrap_or(PPP_MINIMO);
        if resolucion >= minima {
            return;
        }
        let hacen_falta = (minima * ancho_cm / CM_POR_PULGADA).ceil();
        let aviso = format!(
            "Capítulo «{}»: la figura «{}» ({}) se imprime a {resolucion:.0} puntos por pulgada, con sus {} \
             píxeles de ancho en {ancho_cm:.1} cm; el mínimo es {minima:.0}. Use una imagen de al \
             menos {hacen_falta:.0} píxeles de ancho o imprímala más pequeña.",
            c.titulo, f.titulo, f.ruta, imagen.ancho
        );
        let resumen = format!("{} ({resolucion:.0}; {hacen_falta:.0} píxeles)", f.ruta);
        self.figuras_borrosas.push((aviso, resumen));
    }

    /// Las figuras con poca resolución, en una sola observación: una por figura taparía las demás.
    pub(super) fn observar_figuras_borrosas(&mut self) {
        let borrosas = std::mem::take(&mut self.figuras_borrosas);
        let observacion = match borrosas.as_slice() {
            [] => return,
            [(aviso, _)] => aviso.clone(),
            varias => {
                let minima = self.cfg.resolucion_minima().unwrap_or(PPP_MINIMO);
                let resumenes: Vec<&str> = varias.iter().map(|(_, r)| r.as_str()).collect();
                format!(
                    "{} figuras se imprimen a menos de {minima:.0} puntos por pulgada. De cada una, su resolución y el \
                     ancho de imagen que le hace falta: {}.",
                    varias.len(),
                    resumenes.join(", ")
                )
            }
        };
        self.observaciones.push(observacion);
    }

    /// La imagen de una figura: junto al archivo del capítulo o donde las demás. Si no se puede
    /// usar, queda su espacio reservado y una observación.
    fn imagen_de_capitulo(&mut self, c: &Capitulo, nombre: &str) -> Option<Imagen> {
        // Junto al capítulo o en las carpetas del proyecto; no en el directorio de trabajo.
        let junto = Some(c.carpeta.join(nombre)).filter(|p| p.is_file());
        let ruta = junto.or_else(|| hallar(nombre, self.carpetas_imagenes));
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
