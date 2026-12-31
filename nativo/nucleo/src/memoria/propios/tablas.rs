//! Tablas de los capítulos propios y el anexo al que van las largas.

use super::texto::{con_tramos, Letra};
use crate::capitulos::{Capitulo, Clase, Lado, Tabla};
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Parrafo, Tabla as TablaDeWord};
use crate::memoria::piezas::espacio;
use crate::memoria::{Generador, ANCHO_CM};

fn alineacion(lado: Lado) -> Alineacion {
    match lado {
        Lado::Izquierda => Alineacion::Izquierda,
        Lado::Centro => Alineacion::Centro,
        Lado::Derecha => Alineacion::Derecha,
    }
}

impl<'a> Generador<'a> {
    /// Escribe la tabla en el capítulo o, si es larga, la deja para el anexo y lo dice.
    pub(super) fn tabla_propia(&mut self, c: &Capitulo, t: &'a Tabla) {
        let numero = if t.en_anexo {
            let letra = self.letra_del_anexo_de_tablas();
            let numero = format!("{letra}.{}", self.tablas_de_anexo.len() + 1);
            self.tablas_de_anexo.push(t);
            self.parrafo(&format!(
                "La Tabla {numero}, «{}», tiene {} filas y va completa en el Anexo {letra}.",
                t.titulo,
                t.filas.len()
            ));
            numero
        } else {
            self.escribir_tabla(t);
            format!("{}.{}", self.capitulo, self.tablas)
        };
        self.numerar(t.clave.as_deref(), Clase::Tabla, &numero);
        if t.no_cumplen > 0 {
            self.observaciones.push(format!(
                "Capítulo «{}», Tabla {numero} «{}»: {} de sus {} filas dan NO CUMPLE.",
                c.titulo,
                t.titulo,
                t.no_cumplen,
                t.filas.len()
            ));
        }
        if t.sin_comprobar > 0 {
            self.observaciones.push(format!(
                "Capítulo «{}», Tabla {numero} «{}»: {} de sus {} filas quedan sin comprobar porque les \
                 falta un dato.",
                c.titulo,
                t.titulo,
                t.sin_comprobar,
                t.filas.len()
            ));
        }
    }

    /// El anexo de figuras, si lo hay, es el A; entonces este es el B.
    fn letra_del_anexo_de_tablas(&self) -> char {
        if self.cfg.anexo_figuras.is_empty() {
            'A'
        } else {
            'B'
        }
    }

    /// Las tablas que se sacaron de sus capítulos, con el número con que ya se citaron.
    pub(in crate::memoria) fn anexo_de_tablas(&mut self) {
        let tablas = std::mem::take(&mut self.tablas_de_anexo);
        if tablas.is_empty() {
            return;
        }
        let letra = self.letra_del_anexo_de_tablas();
        self.abrir_capitulo(
            &letra.to_string(),
            &format!("Anexo {letra}  Tablas completas"),
        );
        self.parrafo(
            "Tablas que por su extensión se sacaron de sus capítulos. Cada una conserva el número con que se cita \
             en el texto.",
        );
        for t in tablas {
            self.escribir_tabla(t);
        }
    }

    /// Rótulo, encabezado que se repite en cada página, filas y nota.
    fn escribir_tabla(&mut self, t: &Tabla) {
        let propios = self.propios;
        self.rotulo_propio(Clase::Tabla, &t.titulo_escrito, 0.0);
        let factor = ANCHO_CM / t.columnas.iter().map(|c| c.ancho).sum::<f64>();
        let de_titulo = Letra::nueva(estilo::INTERFAZ_FUERTE, t.letra, estilo::ACENTO);
        let de_celda = Letra::nueva(estilo::INTERFAZ, t.letra, estilo::TINTA);
        let titulos = t.columnas.iter().map(|c| {
            let p = Parrafo::nuevo().alinear(alineacion(c.lado));
            Celda::nueva(
                con_tramos(p, &c.titulo, de_titulo, propios),
                c.ancho * factor,
            )
            .fondo(estilo::FONDO_ENCABEZADO)
            .bordes(vec![Borde::nuevo("bottom", 6, estilo::ACENTO)])
        });
        let mut filas = vec![Fila::nueva(titulos.collect()).encabezado()];
        for f in &t.filas {
            let celdas = f.celdas.iter().zip(&t.columnas).map(|(tramos, c)| {
                let p = Parrafo::nuevo().alinear(alineacion(c.lado));
                Celda::nueva(con_tramos(p, tramos, de_celda, propios), c.ancho * factor)
            });
            let fila = Fila::nueva(celdas.collect());
            filas.push(if f.resaltada {
                fila.fondo(estilo::FONDO_AVISO)
            } else {
                fila
            });
        }
        self.doc.tabla(&TablaDeWord::nueva(filas));
        self.doc.parrafo(&espacio(5.0));
        if !t.nota.is_empty() {
            self.nota_propia(&t.nota);
        }
    }
}
