//! La tarjeta de un ejemplo: cabecera, datos, pasos y el veredicto que da el programa.

use super::texto::{con_tramos, Letra};
use crate::capitulos::{Capitulo, Clase, Comprobacion, Cotejo, Dato, Ejemplo, Paso, Tramo};
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Parrafo, Tabla, Trazo};
use crate::memoria::piezas::espacio;
use crate::memoria::{Generador, ANCHO_CM};

/// Letra de la cabecera, de los datos y del veredicto, en puntos.
const LETRA: f64 = 8.5;
const DE_CELDA: Letra = Letra::nueva(estilo::INTERFAZ, LETRA, estilo::TINTA);
/// Anchos del nombre, el valor y la unidad de un dato, en cm. Van dos datos por fila.
const ANCHOS_DE_DATO: [f64; 3] = [4.8, 2.6, 1.2];
/// Anchos de la fila de veredicto: rótulo, texto y veredicto.
const ANCHOS_DE_VEREDICTO: [f64; 3] = [3.4, 10.5, 3.3];

impl Generador<'_> {
    pub(super) fn ejemplo_propio(&mut self, c: &Capitulo, e: &Ejemplo) {
        self.ejemplos += 1;
        let numero = format!("{}.{}", self.capitulo, self.ejemplos);
        self.numerar(e.clave.as_deref(), Clase::Ejemplo, &numero);
        self.doc.parrafo(&espacio(4.0).con_siguiente(true));
        self.cabecera_de_ejemplo(&numero, e);
        self.datos_de_ejemplo(&e.datos);
        for (i, paso) in e.pasos.iter().enumerate() {
            self.paso_de_ejemplo(i + 1, paso);
        }
        self.veredictos(e);
        let lugar = format!("Capítulo «{}», Ejemplo {numero} «{}»", c.titulo, e.titulo);
        if let Some(k) = e.comprobacion.as_ref().filter(|k| !k.cumple) {
            let unidad = espacio_y(&k.unidad);
            self.observaciones.push(format!(
                "{lugar}: la comprobación da NO CUMPLE ({} {} {}{unidad} no se verifica).",
                k.valor,
                k.operador.signo(),
                k.limite
            ));
        }
        if let Some(k) = e.cotejo.as_ref().filter(|k| !k.coincide) {
            self.observaciones.push(format!(
                "{lugar}: el cotejo NO COINCIDE: {} a mano y {} guardado; diferencia, {} %; tolerancia, {} %.",
                k.calculado, k.guardado, k.diferencia, k.tolerancia
            ));
        }
    }

    /// Franja con el número, el título y la cláusula que se aplica.
    fn cabecera_de_ejemplo(&mut self, numero: &str, e: &Ejemplo) {
        let rotulo = format!("Ejemplo {numero}. ");
        let de_titulo = Letra::nueva(estilo::INTERFAZ, 10.0, estilo::ACENTO);
        let de_clausula = Letra::nueva(estilo::INTERFAZ, 8.0, estilo::GRIS);
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .con_siguiente(true)
            .trazo(Trazo::nuevo(
                &rotulo,
                estilo::INTERFAZ_FUERTE,
                10.0,
                estilo::ACENTO,
            ));
        let mut p = con_tramos(p, &e.titulo_escrito, de_titulo, self.propios);
        if !e.clausula.is_empty() {
            p = p.trazo(Trazo::nuevo("   ", estilo::INTERFAZ, 8.0, estilo::GRIS));
            p = con_tramos(p, &e.clausula, de_clausula, self.propios);
        }
        let fila = Fila::nueva(vec![Celda::nueva(p, ANCHO_CM)]).fondo(estilo::FONDO_ENCABEZADO);
        self.doc.tabla(&Tabla::nueva(vec![fila]).margenes(60, 80));
        // La cabecera no se queda sola al pie de una página: sigue con sus datos o su primer paso.
        self.doc.parrafo(&espacio(4.0).con_siguiente(true));
    }

    /// Los datos en dos columnas: nombre, valor y unidad de cada uno.
    fn datos_de_ejemplo(&mut self, datos: &[Dato]) {
        if datos.is_empty() {
            return;
        }
        let propios = self.propios;
        let (izquierda, derecha) = datos.split_at(datos.len().div_ceil(2));
        let raya = || vec![Borde::nuevo("bottom", 2, estilo::LINEA)];
        let celdas = |d: Option<&Dato>| -> Vec<Celda> {
            let texto = |alineacion, tramos: &[Tramo], ancho| {
                let p = Parrafo::nuevo().alinear(alineacion).con_siguiente(true);
                Celda::nueva(con_tramos(p, tramos, DE_CELDA, propios), ancho).bordes(raya())
            };
            let vacio: &[Tramo] = &[];
            let (nombre, valor, unidad) = match d {
                Some(d) => (d.nombre.as_slice(), d.valor.as_slice(), d.unidad.as_slice()),
                None => (vacio, vacio, vacio),
            };
            vec![
                texto(Alineacion::Izquierda, nombre, ANCHOS_DE_DATO[0]),
                texto(Alineacion::Derecha, valor, ANCHOS_DE_DATO[1]),
                texto(Alineacion::Izquierda, unidad, ANCHOS_DE_DATO[2]),
            ]
        };
        let filas: Vec<Fila> = izquierda
            .iter()
            .enumerate()
            .map(|(i, d)| Fila::nueva([celdas(Some(d)), celdas(derecha.get(i))].concat()))
            .collect();
        self.doc
            .tabla(&Tabla::nueva(filas).sin_lineas().margenes(45, 80));
        // Los datos siguen con el primer paso: la tarjeta no se corta entre ellos.
        self.doc.parrafo(&espacio(4.0).con_siguiente(true));
    }

    /// El número del paso con su texto y, debajo, sus renglones de fórmula.
    fn paso_de_ejemplo(&mut self, n: usize, paso: &Paso) {
        let numero = format!("{n}. ");
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(5.0, 2.0)
            .interlineado(1.15)
            .con_siguiente(!paso.renglones.is_empty())
            .trazo(Trazo::nuevo(
                &numero,
                estilo::INTERFAZ_FUERTE,
                9.5,
                estilo::ACENTO,
            ));
        self.doc
            .parrafo(&con_tramos(p, &paso.texto, Letra::EJEMPLO, self.propios));
        let ultimo = paso.renglones.len().saturating_sub(1);
        for (i, renglon) in paso.renglones.iter().enumerate() {
            let p = Parrafo::nuevo()
                .espaciar(1.0, 1.0)
                .con_siguiente(i < ultimo)
                .ecuacion(
                    renglon,
                    Letra::EJEMPLO.puntos,
                    estilo::TINTA,
                    Alineacion::Centro,
                    None,
                );
            self.doc.parrafo(&p);
        }
    }

    /// La comprobación y el cotejo, cada uno en su fila, con el veredicto a la derecha.
    fn veredictos(&mut self, e: &Ejemplo) {
        let comprobacion = e
            .comprobacion
            .as_ref()
            .map(|k| self.fila_de_comprobacion(k));
        let cotejo = e.cotejo.as_ref().map(|k| self.fila_de_cotejo(k));
        let filas: Vec<Fila> = comprobacion.into_iter().chain(cotejo).collect();
        if !filas.is_empty() {
            self.doc.parrafo(&espacio(3.0));
            self.doc
                .tabla(&Tabla::nueva(filas).margenes(60, 80).entera());
        }
        self.doc.parrafo(&espacio(10.0));
    }

    fn fila_de_comprobacion(&self, k: &Comprobacion) -> Fila {
        let cuenta = format!(
            ":  {} {} {}{}",
            k.valor,
            k.operador.signo(),
            k.limite,
            espacio_y(&k.unidad)
        );
        let texto: Vec<Tramo> = k
            .nombre
            .iter()
            .cloned()
            .chain([Tramo::texto(cuenta)])
            .collect();
        let veredicto = if k.cumple { "CUMPLE" } else { "NO CUMPLE" };
        self.fila_de_veredicto("Comprobación", &texto, veredicto, k.cumple)
    }

    fn fila_de_cotejo(&self, k: &Cotejo) -> Fila {
        let cuenta = format!(
            ": {} a mano y {} guardado. Diferencia, {} %; tolerancia, {} %",
            k.calculado, k.guardado, k.diferencia, k.tolerancia
        );
        let texto: Vec<Tramo> = k
            .nombre
            .iter()
            .cloned()
            .chain([Tramo::texto(cuenta)])
            .collect();
        let veredicto = if k.coincide {
            "COINCIDE"
        } else {
            "NO COINCIDE"
        };
        self.fila_de_veredicto("Cotejo", &texto, veredicto, k.coincide)
    }

    fn fila_de_veredicto(
        &self,
        rotulo: &str,
        texto: &[Tramo],
        veredicto: &str,
        bien: bool,
    ) -> Fila {
        let izquierda = Parrafo::nuevo().alinear(Alineacion::Izquierda);
        let fuerte = |t, puntos, color| Trazo::nuevo(t, estilo::INTERFAZ_FUERTE, puntos, color);
        let (color, fondo) = if bien {
            (estilo::BIEN, estilo::FONDO_BIEN)
        } else {
            (estilo::ALERTA, estilo::FONDO_AVISO)
        };
        let [ancho_rotulo, ancho_texto, ancho_veredicto] = ANCHOS_DE_VEREDICTO;
        Fila::nueva(vec![
            Celda::nueva(
                izquierda
                    .clone()
                    .trazo(fuerte(rotulo, LETRA, estilo::TINTA)),
                ancho_rotulo,
            ),
            Celda::nueva(
                con_tramos(izquierda, texto, DE_CELDA, self.propios),
                ancho_texto,
            ),
            Celda::nueva(
                Parrafo::nuevo()
                    .alinear(Alineacion::Centro)
                    .trazo(fuerte(veredicto, 9.0, color)),
                ancho_veredicto,
            )
            .fondo(fondo),
        ])
    }
}

/// La unidad con un espacio delante, o nada si no hay unidad.
fn espacio_y(unidad: &str) -> String {
    match unidad.trim() {
        "" => String::new(),
        u => format!(" {u}"),
    }
}
