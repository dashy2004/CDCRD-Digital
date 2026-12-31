//! Tablas de los capítulos propios y el anexo al que van las largas.

use super::texto::{con_tramos, Letra};
use crate::capitulos::{cuantos, Capitulo, Clase, Lado, Tabla};
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Parrafo, Tabla as TablaDeWord};
use crate::memoria::piezas::espacio;
use crate::memoria::{Generador, ANCHO_CM};

/// Hasta esta cantidad de filas, sin contar el encabezado, la tabla no se parte entre páginas.
const FILAS_QUE_VAN_JUNTAS: usize = 6;

/// «1 de sus 8 filas», «3 de sus 8 filas» o, si la tabla tiene una sola, «su única fila».
fn parte_de_las_filas(n: usize, total: usize) -> String {
    if total == 1 {
        "su única fila".to_owned()
    } else {
        format!("{n} de sus {total} filas")
    }
}

/// Lo que se avisa de las filas que no cumplen; nada si cumplen todas.
fn aviso_de_incumplidas(n: usize, total: usize) -> Option<String> {
    let verbo = if n == 1 { "da" } else { "dan" };
    (n > 0).then(|| format!("{} {verbo} NO CUMPLE.", parte_de_las_filas(n, total)))
}

/// Lo que se avisa de las filas que no se pudieron comprobar; nada si no hay ninguna.
fn aviso_de_sin_comprobar(n: usize, total: usize) -> Option<String> {
    let resto = if n == 1 {
        "queda sin comprobar porque le falta un dato."
    } else {
        "quedan sin comprobar porque les falta un dato."
    };
    (n > 0).then(|| format!("{} {resto}", parte_de_las_filas(n, total)))
}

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
                "La Tabla {numero}, «{}», tiene {} y va completa en el Anexo {letra}.",
                t.titulo,
                cuantos(t.filas.len(), "fila", "filas")
            ));
            numero
        } else {
            self.escribir_tabla(t);
            format!("{}.{}", self.capitulo, self.tablas)
        };
        self.numerar(t.clave.as_deref(), Clase::Tabla, &numero);
        let lugar = format!("Capítulo «{}», Tabla {numero} «{}»", c.titulo, t.titulo);
        let avisos = [
            aviso_de_incumplidas(t.no_cumplen, t.filas.len()),
            aviso_de_sin_comprobar(t.sin_comprobar, t.filas.len()),
        ];
        for aviso in avisos.into_iter().flatten() {
            self.observaciones.push(format!("{lugar}: {aviso}"));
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
        self.rotulo_propio(Clase::Tabla, &t.titulo_escrito, false);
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
        // Una tabla corta va entera. Una más larga puede partirse entre páginas: si no, la que no
        // cabe en lo que queda de la página se va entera a la siguiente y deja un hueco.
        let tabla = TablaDeWord::nueva(filas);
        self.doc.tabla(&if t.filas.len() > FILAS_QUE_VAN_JUNTAS {
            tabla.partible()
        } else {
            tabla
        });
        self.doc.parrafo(&espacio(5.0));
        if !t.nota.is_empty() {
            self.nota_propia(&t.nota);
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn con_una_sola_fila_el_aviso_va_en_singular() {
        assert_eq!(
            aviso_de_incumplidas(1, 8).as_deref(),
            Some("1 de sus 8 filas da NO CUMPLE.")
        );
        assert_eq!(
            aviso_de_sin_comprobar(1, 8).as_deref(),
            Some("1 de sus 8 filas queda sin comprobar porque le falta un dato.")
        );
        assert_eq!(
            aviso_de_incumplidas(1, 1).as_deref(),
            Some("su única fila da NO CUMPLE.")
        );
    }

    #[test]
    fn con_dos_filas_el_aviso_va_en_plural() {
        assert_eq!(
            aviso_de_incumplidas(2, 8).as_deref(),
            Some("2 de sus 8 filas dan NO CUMPLE.")
        );
        assert_eq!(
            aviso_de_sin_comprobar(2, 8).as_deref(),
            Some("2 de sus 8 filas quedan sin comprobar porque les falta un dato.")
        );
    }

    #[test]
    fn sin_filas_que_avisar_no_hay_aviso() {
        assert_eq!(aviso_de_incumplidas(0, 8), None);
        assert_eq!(aviso_de_sin_comprobar(0, 8), None);
    }
}
