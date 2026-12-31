//! El texto con formato de los capítulos propios: negrita, cursiva, subíndices, fórmulas y
//! remisiones.

use crate::capitulos::citas::{cita_escrita, contraer, en_texto, es_cita_masculina};
use crate::capitulos::{Clase, Propios, Tramo};
use crate::docx::{estilo, Alineacion, Parrafo, Trazo};
use crate::memoria::piezas::{LISTA_DE_FIGURAS, LISTA_DE_TABLAS};
use crate::memoria::Generador;

/// Apariencia del texto de un párrafo.
#[derive(Debug, Clone, Copy)]
pub(super) struct Letra {
    pub fuente: &'static str,
    pub puntos: f64,
    pub color: &'static str,
    /// Todo en cursiva; lo que el texto marque como cursiva sale entonces derecho.
    pub cursiva: bool,
}

impl Letra {
    pub const CUERPO: Self = Self::nueva(estilo::CUERPO, 11.0, estilo::TINTA);
    pub const AVISO: Self = Self::nueva(estilo::CUERPO, 10.5, estilo::TINTA);
    pub const EJEMPLO: Self = Self::nueva(estilo::CUERPO, 10.5, estilo::TINTA);
    /// La de los rótulos de figuras y tablas, igual que en los capítulos del programa.
    pub const ROTULO: Self = Self::nueva(estilo::INTERFAZ, 8.5, estilo::TINTA);
    pub const NOTA: Self = Self {
        cursiva: true,
        ..Self::nueva(estilo::INTERFAZ, 8.0, estilo::GRIS)
    };

    pub const fn nueva(fuente: &'static str, puntos: f64, color: &'static str) -> Self {
        Self {
            fuente,
            puntos,
            color,
            cursiva: false,
        }
    }
}

/// Añade al párrafo los tramos de un texto. Las citas quedan con su número marcado hasta que
/// el documento los conoce todos.
pub(super) fn con_tramos(
    parrafo: Parrafo,
    tramos: &[Tramo],
    letra: Letra,
    propios: &Propios,
) -> Parrafo {
    fn trazo(texto: &str, letra: Letra) -> Trazo<'_> {
        Trazo::nuevo(texto, letra.fuente, letra.puntos, letra.color)
    }
    let claves = propios.claves();
    let mut p = parrafo;
    // Lo ya escrito del párrafo, para saber si una cita abre una frase.
    let mut anterior = String::new();
    for (i, tramo) in tramos.iter().enumerate() {
        match tramo {
            Tramo::Texto {
                texto,
                negrita,
                cursiva,
                subindice,
            } => {
                let texto = if es_cita_masculina(tramos.get(i + 1), claves) {
                    contraer(texto)
                } else {
                    texto.clone()
                };
                let mut t = trazo(&texto, letra);
                if *negrita {
                    t = t.negrita();
                }
                if *cursiva != letra.cursiva {
                    t = t.cursiva();
                }
                if *subindice {
                    t = t.subindice();
                }
                p = p.trazo(t);
                anterior.push_str(&texto);
            }
            Tramo::Formula(e) => {
                p = p.formula(e, letra.puntos, letra.color);
                anterior.push('x');
            }
            Tramo::Referencia(cita) => {
                let escrito = cita_escrita(claves, cita, &anterior, tramos.len() == 1);
                p = p.trazo(trazo(&escrito, letra));
                anterior.push('x');
            }
        }
    }
    p
}

impl Generador<'_> {
    /// Nota en letra pequeña, como las de los capítulos del programa.
    pub(super) fn nota_propia(&mut self, tramos: &[Tramo]) {
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(0.0, 9.0)
            .interlineado(1.05);
        self.doc
            .parrafo(&con_tramos(p, tramos, Letra::NOTA, self.propios));
    }

    /// Un texto con formato donde solo cabe texto corrido, como un título: las citas salen
    /// escritas y las fórmulas, en una línea.
    pub(super) fn corrido(&self, tramos: &[Tramo]) -> String {
        en_texto(tramos, self.propios.claves())
    }

    /// El rótulo numerado de una figura o de una tabla, con el formato de su título. Se anota
    /// en su índice si `memoria.json` lo pidió. El de una tabla nunca se separa de ella; el de
    /// una figura va tras la imagen y, si es `con_fuente`, tampoco se separa de la fuente que
    /// le sigue.
    pub(super) fn rotulo_propio(&mut self, clase: Clase, titulo: &[Tramo], con_fuente: bool) {
        let (lista, numero, p) = if clase == Clase::Tabla {
            self.tablas += 1;
            let p = Parrafo::nuevo()
                .alinear(Alineacion::Izquierda)
                .espaciar(4.0, 3.0)
                .interlineado(1.0)
                .con_siguiente(true);
            let numero = format!("Tabla {}.{}", self.capitulo, self.tablas);
            (LISTA_DE_TABLAS, numero, p)
        } else {
            self.figuras += 1;
            let despues = if con_fuente { 1.0 } else { 10.0 };
            let p = Parrafo::nuevo()
                .alinear(Alineacion::Centro)
                .espaciar(3.0, despues)
                .interlineado(1.0)
                .con_siguiente(con_fuente);
            let numero = format!("Figura {}.{}", self.capitulo, self.figuras);
            (LISTA_DE_FIGURAS, numero, p)
        };
        let para_el_indice = self.corrido(titulo);
        let p = self.en_su_lista(p, lista, &numero, &para_el_indice);
        let p = p
            .trazo(Trazo::nuevo(
                &numero,
                estilo::INTERFAZ_FUERTE,
                Letra::ROTULO.puntos,
                estilo::ACENTO,
            ))
            .trazo(Trazo::nuevo(
                "  ",
                Letra::ROTULO.fuente,
                Letra::ROTULO.puntos,
                Letra::ROTULO.color,
            ));
        self.doc
            .parrafo(&con_tramos(p, titulo, Letra::ROTULO, self.propios));
    }
}
