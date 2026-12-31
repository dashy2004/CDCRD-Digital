//! Piezas de formato que se repiten en los capítulos.

use super::{Generador, ANCHO_CM};
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Grafico, Parrafo, Tabla, Trazo};

/// Columnas de una tabla: título, ancho relativo y alineación.
pub(super) type Columna<'a> = (&'a str, f64, Alineacion);

/// Letras con que Word distingue las entradas del índice de figuras y del de tablas.
pub(super) const LISTA_DE_FIGURAS: char = 'F';
pub(super) const LISTA_DE_TABLAS: char = 'T';

pub(super) fn espacio(puntos: f64) -> Parrafo {
    Parrafo::nuevo().alto_exacto(puntos)
}

impl Generador<'_> {
    pub(super) fn abrir_capitulo(&mut self, capitulo: &str, titulo: &str) {
        self.capitulo = capitulo.to_owned();
        self.tablas = 0;
        self.figuras = 0;
        self.abiertos.push((capitulo.to_owned(), titulo.to_owned()));
        self.doc.titulo(1, titulo);
    }

    /// Título de segundo nivel; desde él se numeran sus subsecciones.
    pub(super) fn seccion(&mut self, numero: &str, titulo: &str) {
        self.seccion = numero.to_owned();
        self.subsecciones = 0;
        self.doc.titulo(2, &format!("{numero}  {titulo}"));
    }

    pub(super) fn subseccion(&mut self, titulo: &str) {
        self.subsecciones += 1;
        let numero = format!("{}.{}", self.seccion, self.subsecciones);
        self.doc.titulo(3, &format!("{numero}  {titulo}"));
    }

    pub(super) fn parrafo(&mut self, texto: &str) {
        self.parrafo_de(texto, 11.0);
    }

    pub(super) fn parrafo_de(&mut self, texto: &str, puntos: f64) {
        let t = Trazo::nuevo(texto, estilo::CUERPO, puntos, estilo::TINTA);
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Justificado)
            .espaciar(0.0, 6.0)
            .interlineado(1.15)
            .trazo(t);
        self.doc.parrafo(&p);
    }

    /// Párrafo en rojo para lo que incumple un mínimo.
    pub(super) fn alerta(&mut self, texto: &str) {
        let t = Trazo::nuevo(texto, estilo::CUERPO, 9.5, estilo::ALERTA).negrita();
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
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
        let p = self.en_su_lista(p, LISTA_DE_TABLAS, &numero, texto);
        self.rotulo(p, &numero, texto);
    }

    pub(super) fn rotulo_figura(&mut self, texto: &str) {
        self.rotulo_de_figura(texto, 10.0);
    }

    /// Como `rotulo_figura`, con el espacio que deja debajo, en puntos.
    pub(super) fn rotulo_de_figura(&mut self, texto: &str, despues: f64) {
        self.figuras += 1;
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Centro)
            .espaciar(3.0, despues)
            .interlineado(1.0);
        let numero = format!("Figura {}.{}", self.capitulo, self.figuras);
        let p = self.en_su_lista(p, LISTA_DE_FIGURAS, &numero, texto);
        self.rotulo(p, &numero, texto);
    }

    /// Si `memoria.json` pidió el índice de esa lista, anota en él el rótulo.
    pub(super) fn en_su_lista(
        &mut self,
        p: Parrafo,
        lista: char,
        numero: &str,
        texto: &str,
    ) -> Parrafo {
        let indices = self.cfg.indices;
        let pedida = match lista {
            LISTA_DE_FIGURAS => indices.figuras,
            _ => indices.tablas,
        };
        if !pedida {
            return p;
        }
        let entrada = format!("{numero}  {texto}");
        self.doc.anotar_rotulo(lista, &entrada);
        p.entrada_de_lista(lista, &entrada)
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

    /// Gráfica centrada; `descripcion` es su texto alternativo.
    pub(super) fn grafico_centrado(
        &mut self,
        grafico: Grafico,
        ancho_cm: f64,
        alto_cm: f64,
        descripcion: &str,
    ) {
        let (relacion, id) = self.doc.registrar_grafico(grafico);
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Centro)
            .espaciar(4.0, 0.0)
            .con_siguiente(true)
            .grafico(&relacion, id, ancho_cm, alto_cm, descripcion);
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
        self.tabla_sombreada(titulo, columnas, filas, puntos, &[]);
    }

    /// Como `tabla`; si no hay filas, escribe `sin_filas` en vez de una tabla vacía.
    pub(super) fn tabla_o(
        &mut self,
        titulo: &str,
        columnas: &[Columna],
        filas: &[Vec<String>],
        puntos: f64,
        sin_filas: &str,
    ) {
        if filas.is_empty() {
            self.parrafo_de(sin_filas, 10.0);
        } else {
            self.tabla(titulo, columnas, filas, puntos);
        }
    }

    /// Como `tabla`, con un fondo de aviso en las filas `sombreadas`.
    pub(super) fn tabla_sombreada(
        &mut self,
        titulo: &str,
        columnas: &[Columna],
        filas: &[Vec<String>],
        puntos: f64,
        sombreadas: &[usize],
    ) {
        self.rotulo_tabla(titulo);
        let factor = ANCHO_CM / columnas.iter().map(|c| c.1).sum::<f64>();
        let mut todas = vec![fila_de_titulos(columnas, factor, puntos)];
        todas.extend(filas.iter().enumerate().map(|(i, f)| {
            let celdas = f.iter().zip(columnas);
            let fila = Fila::nueva(
                celdas
                    .map(|(texto, (_, ancho, alineacion))| {
                        Celda::de_texto(texto, puntos, *alineacion, ancho * factor)
                    })
                    .collect(),
            );
            if sombreadas.contains(&i) {
                fila.fondo(estilo::FONDO_AVISO)
            } else {
                fila
            }
        }));
        self.doc.tabla(&Tabla::nueva(todas));
        self.doc.parrafo(&espacio(5.0));
    }

    /// `ficha` con valores ya armados.
    pub(super) fn ficha_de(&mut self, pares: &[(&str, String)], anchos: (f64, f64), puntos: f64) {
        let pares: Vec<(&str, &str)> = pares.iter().map(|(k, v)| (*k, v.as_str())).collect();
        self.ficha(&pares, anchos, puntos);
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
