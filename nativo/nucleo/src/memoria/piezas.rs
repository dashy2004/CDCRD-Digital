//! Piezas de formato que se repiten en los capítulos.

use super::{Generador, ANCHO_CM};
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Parrafo, Tabla, Trazo};

/// Columnas de una tabla: título, ancho relativo y alineación.
pub(super) type Columna<'a> = (&'a str, f64, Alineacion);

pub(super) fn espacio(puntos: f64) -> Parrafo {
    Parrafo::nuevo().alto_exacto(puntos)
}

impl Generador<'_> {
    pub(super) fn abrir_capitulo(&mut self, capitulo: &str, titulo: &str) {
        self.capitulo = capitulo.to_owned();
        self.tablas = 0;
        self.figuras = 0;
        self.doc.titulo(1, titulo);
    }

    pub(super) fn parrafo(&mut self, texto: &str) {
        self.parrafo_de(texto, 11.0);
    }

    fn parrafo_de(&mut self, texto: &str, puntos: f64) {
        let t = Trazo::nuevo(texto, estilo::CUERPO, puntos, estilo::TINTA);
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Justificado)
            .espaciar(0.0, 6.0)
            .interlineado(1.15)
            .trazo(t);
        self.doc.parrafo(&p);
    }

    pub(super) fn nota(&mut self, texto: &str) {
        let t = Trazo::nuevo(texto, estilo::INTERFAZ, 8.0, estilo::GRIS).cursiva();
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(0.0, 9.0)
            .interlineado(1.05)
            .trazo(t);
        self.doc.parrafo(&p);
    }

    pub(super) fn vinetas(&mut self, textos: &[impl AsRef<str>], puntos: f64) {
        for texto in textos {
            let t = Trazo::nuevo(texto.as_ref(), estilo::CUERPO, puntos, estilo::TINTA);
            let p = Parrafo::con_estilo("ListBullet")
                .espaciar(0.0, 4.0)
                .interlineado(1.15)
                .trazo(t);
            self.doc.parrafo(&p);
        }
    }

    pub(super) fn rotulo_tabla(&mut self, texto: &str) {
        self.tablas += 1;
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(4.0, 3.0)
            .interlineado(1.0)
            .con_siguiente(true);
        let numero = format!("Tabla {}.{}", self.capitulo, self.tablas);
        self.rotulo(p, &numero, texto);
    }

    pub(super) fn rotulo_figura(&mut self, texto: &str) {
        self.figuras += 1;
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Centro)
            .espaciar(3.0, 10.0)
            .interlineado(1.0);
        let numero = format!("Figura {}.{}", self.capitulo, self.figuras);
        self.rotulo(p, &numero, texto);
    }

    fn rotulo(&mut self, p: Parrafo, numero: &str, texto: &str) {
        let p = p
            .trazo(Trazo::nuevo(
                numero,
                estilo::INTERFAZ_FUERTE,
                8.5,
                estilo::ACENTO,
            ))
            .trazo(Trazo::nuevo(
                &format!("  {texto}"),
                estilo::INTERFAZ,
                8.5,
                estilo::TINTA,
            ));
        self.doc.parrafo(&p);
    }

    /// Tabla con rótulo; los anchos se reparten en todo el ancho útil.
    pub(super) fn tabla(
        &mut self,
        titulo: &str,
        columnas: &[Columna],
        filas: &[Vec<String>],
        puntos: f64,
    ) {
        self.rotulo_tabla(titulo);
        let factor = ANCHO_CM / columnas.iter().map(|c| c.1).sum::<f64>();
        let mut todas = vec![fila_de_titulos(columnas, factor, puntos)];
        todas.extend(filas.iter().map(|f| {
            Fila::nueva(
                f.iter()
                    .zip(columnas)
                    .map(|(texto, (_, ancho, alineacion))| {
                        Celda::de_texto(texto, puntos, *alineacion, ancho * factor)
                    })
                    .collect(),
            )
        }));
        self.doc.tabla(&Tabla::nueva(todas));
        self.doc.parrafo(&espacio(5.0));
    }

    /// Ficha de dos columnas: rótulo y valor.
    pub(super) fn ficha(&mut self, pares: &[(&str, &str)], anchos: (f64, f64), puntos: f64) {
        let filas = pares
            .iter()
            .map(|(k, v)| {
                Fila::nueva(vec![
                    celda_fuerte(k, puntos, Alineacion::Izquierda, anchos.0),
                    Celda::de_texto(v, puntos, Alineacion::Izquierda, anchos.1),
                ])
            })
            .collect::<Vec<_>>();
        if filas.is_empty() {
            return;
        }
        self.doc
            .tabla(&Tabla::nueva(filas).margenes(55, 80).entera());
        self.doc.parrafo(&espacio(5.0));
    }
}

pub(super) fn celda_fuerte(
    texto: &str,
    puntos: f64,
    alineacion: Alineacion,
    ancho_cm: f64,
) -> Celda {
    let t = Trazo::nuevo(texto, estilo::INTERFAZ_FUERTE, puntos, estilo::ACENTO);
    Celda::nueva(Parrafo::nuevo().alinear(alineacion).trazo(t), ancho_cm)
}

pub(super) fn fila_de_titulos(columnas: &[Columna], factor: f64, puntos: f64) -> Fila {
    let celdas = columnas
        .iter()
        .map(|(titulo, ancho, alineacion)| {
            celda_fuerte(titulo, puntos, *alineacion, ancho * factor)
                .fondo(estilo::FONDO_ENCABEZADO)
                .bordes(vec![Borde::nuevo("bottom", 6, estilo::ACENTO)])
        })
        .collect();
    Fila::nueva(celdas).encabezado()
}
