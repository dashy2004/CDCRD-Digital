//! Páginas iniciales: portada, hoja de control e índice.

use super::academica::Medidas;
use super::piezas::{espacio, fila_de_titulos, LISTA_DE_FIGURAS, LISTA_DE_TABLAS};
use super::{o_guion, unir, Generador, ANCHO_CM};
use crate::config::Firma;
use crate::docx::{estilo, Alineacion, Borde, Celda, Fila, Parrafo, Tabla, Trazo, Vertical};
use crate::imagenes::Imagen;

const ANCHO_PORTADA_CM: f64 = 15.5;
const ANCHO_LOGO_CM: f64 = 4.6;
const COLUMNA_LOGO_CM: f64 = 7.0;
const SEPARACION_FIRMAS_CM: f64 = 0.7;
const ALTO_FIRMA_CM: f64 = 2.3;

impl Generador<'_> {
    pub(super) fn portada(&mut self, logo: Option<&Imagen>) {
        let p = &self.cfg.portada;
        // La académica lleva más texto: ajusta la imagen y los espacios para caber en una página.
        let m = if self.academica {
            Medidas::para(self.cfg, logo.map_or(0.0, |i| i.alto_para(ANCHO_LOGO_CM)))
        } else {
            Medidas::FIJAS
        };
        self.doc.parrafo(&espacio(m.arriba));
        match self.imagen(&p.imagen) {
            Some(i) => self.imagen_centrada(i, ANCHO_PORTADA_CM, m.alto_de_imagen_cm, &p.titulo),
            None => self.doc.parrafo(&espacio(m.sin_imagen)),
        }
        self.doc.parrafo(&espacio(m.tras_la_imagen));
        let centrado = |despues| {
            Parrafo::nuevo()
                .alinear(Alineacion::Centro)
                .espaciar(0.0, despues)
                .interlineado(1.15)
        };
        let con_subtitulo = !p.subtitulo.is_empty();
        let titulo = Trazo::nuevo(&p.titulo, estilo::CUERPO, 38.0, estilo::ACENTO_CLARO);
        self.doc
            .parrafo(&centrado(if con_subtitulo { 0.0 } else { 14.0 }).trazo(titulo));
        if con_subtitulo {
            let subtitulo = Trazo::nuevo(&p.subtitulo, estilo::CUERPO, 26.0, estilo::ACENTO_CLARO);
            self.doc.parrafo(&centrado(14.0).trazo(subtitulo));
        }
        let documento = Trazo::nuevo(&p.documento, estilo::INTERFAZ_FUERTE, 13.0, estilo::TINTA);
        self.doc.parrafo(
            &centrado(3.0)
                .borde(Borde::nuevo("top", 6, estilo::ACENTO).a_puntos(10))
                .trazo(documento),
        );
        let alcance = Trazo::nuevo(&p.alcance, estilo::INTERFAZ, 10.5, estilo::GRIS);
        self.doc.parrafo(&centrado(0.0).trazo(alcance));
        self.doc.parrafo(&espacio(m.antes_del_pie));
        self.pie_de_portada(logo);
        self.doc.parrafo(&Parrafo::nuevo().salto_de_pagina());
    }

    fn pie_de_portada(&mut self, logo: Option<&Imagen>) {
        let izquierda = match logo {
            Some(i) => {
                let alto = i.alto_para(ANCHO_LOGO_CM);
                let (relacion, id) = self.doc.registrar(i.clone());
                Parrafo::nuevo().imagen(&relacion, id, ANCHO_LOGO_CM, alto, "Logotipo")
            }
            None => Parrafo::nuevo(),
        };
        let celdas = vec![
            Celda::nueva(izquierda, COLUMNA_LOGO_CM).vertical(Vertical::Abajo),
            Celda::nueva(self.firmante_de_portada(), ANCHO_CM - COLUMNA_LOGO_CM)
                .vertical(Vertical::Abajo),
        ];
        self.doc
            .tabla(&Tabla::nueva(vec![Fila::nueva(celdas)]).sin_lineas());
    }

    fn firmante_de_portada(&self) -> Parrafo {
        if self.academica {
            return self.personas_de_portada();
        }
        let r = &self.cfg.responsable;
        let fuerte = |t, puntos| Trazo::nuevo(t, estilo::INTERFAZ_FUERTE, puntos, estilo::TINTA);
        let gris = |t| Trazo::nuevo(t, estilo::INTERFAZ, 8.5, estilo::GRIS);
        let normal = |t| Trazo::nuevo(t, estilo::INTERFAZ, 10.0, estilo::TINTA);
        let mut p = Parrafo::nuevo()
            .alinear(Alineacion::Derecha)
            .interlineado(1.2);
        if !r.nombre.is_empty() {
            p = p.trazo(gris("Preparado por")).salto_de_linea();
            p = p.trazo(fuerte(&r.nombre, 13.0)).salto_de_linea();
        }
        if !r.credencial.is_empty() {
            p = p.trazo(normal(&r.credencial)).salto_de_linea();
        }
        if !r.contacto.is_empty() {
            p = p.trazo(gris(&r.contacto)).salto_de_linea().salto_de_linea();
        }
        if !r.diseno.is_empty() {
            p = p.trazo(gris("Diseño  ")).trazo(fuerte(&r.diseno, 10.5));
            p = p.salto_de_linea().salto_de_linea();
        }
        p.trazo(normal(&self.cfg.portada.lugar_fecha))
    }

    pub(super) fn imagen_centrada(
        &mut self,
        imagen: Imagen,
        ancho_cm: f64,
        alto_maximo_cm: f64,
        descripcion: &str,
    ) {
        let alto = imagen.alto_para(ancho_cm);
        let (ancho, alto) = if alto > alto_maximo_cm {
            (imagen.ancho_para(alto_maximo_cm), alto_maximo_cm)
        } else {
            (ancho_cm, alto)
        };
        let (relacion, id) = self.doc.registrar(imagen);
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Centro)
            .espaciar(4.0, 0.0)
            .con_siguiente(true)
            .imagen(&relacion, id, ancho, alto, descripcion);
        self.doc.parrafo(&p);
    }

    fn titulo_suelto(&mut self, texto: &str) {
        let t = Trazo::nuevo(texto, estilo::INTERFAZ_FUERTE, 19.0, estilo::ACENTO);
        let p = Parrafo::nuevo()
            .alinear(Alineacion::Izquierda)
            .espaciar(0.0, 14.0)
            .interlineado(1.15)
            .borde(Borde::nuevo("bottom", 8, estilo::ACENTO).a_puntos(6))
            .trazo(t);
        self.doc.parrafo(&p);
    }

    fn subtitulo_suelto(&mut self, texto: &str, antes: f64) {
        let t = Trazo::nuevo(texto, estilo::INTERFAZ_FUERTE, 11.0, estilo::ACENTO);
        let p = Parrafo::nuevo()
            .espaciar(antes, 4.0)
            .interlineado(1.15)
            .con_siguiente(true)
            .trazo(t);
        self.doc.parrafo(&p);
    }

    /// La entrega académica que la conserva no lleva firmas.
    pub(super) fn hoja_de_control(&mut self, con_firmas: bool) {
        let (p, k) = (&self.cfg.portada, &self.cfg.control);
        self.titulo_suelto("Hoja de control");
        let pares = [
            ("Proyecto", unir(" — ", &[&p.titulo, &p.subtitulo])),
            ("Documento", "Memoria de cálculos estructurales".to_owned()),
            ("Alcance", p.alcance.clone()),
            ("Código del documento", k.codigo.clone()),
            ("Revisión / fecha", unir(" · ", &[&k.revision, &k.fecha])),
            ("Estado", k.estado.clone()),
            ("Origen de los datos", k.origen.clone()),
        ];
        let pares: Vec<(&str, &str)> = pares.iter().map(|(a, b)| (*a, o_guion(b))).collect();
        self.ficha(&pares, (6.0, 11.2), 9.5);
        self.registro_de_revisiones();
        if con_firmas {
            self.doc.parrafo(&espacio(16.0));
            self.firmas();
        }
        self.doc.parrafo(&Parrafo::nuevo().salto_de_pagina());
    }

    fn registro_de_revisiones(&mut self) {
        use Alineacion::{Centro, Izquierda};
        self.subtitulo_suelto("Registro de revisiones", 8.0);
        let columnas = [
            ("Rev.", 1.6, Centro),
            ("Fecha", 3.4, Centro),
            ("Descripción", 8.8, Izquierda),
            ("Elaboró", 3.4, Centro),
        ];
        let mut filas = vec![fila_de_titulos(&columnas, 1.0, 9.0)];
        let llenas = self.cfg.revisiones.iter().map(|r| {
            [
                r.rev.as_str(),
                &r.fecha,
                &r.descripcion,
                o_guion(&r.elaboro),
            ]
        });
        // Dos filas en blanco para anotar a mano las revisiones siguientes.
        for textos in llenas.chain([[""; 4]; 2]) {
            let celdas = textos
                .iter()
                .zip(&columnas)
                .map(|(t, (_, ancho, alineacion))| Celda::de_texto(t, 9.0, *alineacion, *ancho))
                .collect();
            filas.push(Fila::nueva(celdas));
        }
        self.doc.tabla(&Tabla::nueva(filas).margenes(70, 70));
    }

    fn firmas(&mut self) {
        let firmas = &self.cfg.firmas;
        if firmas.is_empty() {
            return;
        }
        self.subtitulo_suelto("Firmas", 0.0);
        let n = firmas.len() as f64;
        let ancho = (ANCHO_CM - SEPARACION_FIRMAS_CM * (n - 1.0)) / n;
        let hueco = || Celda::de_texto(" ", 6.0, Alineacion::Centro, SEPARACION_FIRMAS_CM);
        let (mut lineas, mut datos) = (Vec::new(), Vec::new());
        for (i, f) in firmas.iter().enumerate() {
            if i > 0 {
                lineas.push(hueco());
                datos.push(hueco());
            }
            lineas.push(self.linea_de_firma(f, ancho));
            datos.push(datos_del_firmante(f, ancho));
        }
        let filas = vec![Fila::nueva(lineas).alto(2.8), Fila::nueva(datos)];
        self.doc
            .tabla(&Tabla::nueva(filas).sin_lineas().margenes(40, 40));
        self.doc.parrafo(&espacio(10.0));
        self.nota(
            "El espacio sobre cada línea queda libre para firma y sello. Este documento no tiene validez como memoria \
             emitida hasta estar firmado por el ingeniero responsable.",
        );
    }

    fn linea_de_firma(&mut self, f: &Firma, ancho: f64) -> Celda {
        let mut p = Parrafo::nuevo().alinear(Alineacion::Centro);
        if let Some(i) = self.imagen(&f.imagen) {
            let alto = i.alto_para(ancho - 0.6).min(ALTO_FIRMA_CM);
            let ancho = i.ancho_para(alto);
            let (relacion, id) = self.doc.registrar(i);
            p = p.imagen(&relacion, id, ancho, alto, "Firma");
        }
        Celda::nueva(p, ancho)
            .vertical(Vertical::Abajo)
            .bordes(vec![Borde::nuevo("bottom", 6, estilo::TINTA)])
    }

    pub(super) fn indice(&mut self) {
        self.titulo_suelto("Contenido");
        self.doc.indice();
        let indices = self.cfg.indices;
        let pedidas = [
            (indices.figuras, LISTA_DE_FIGURAS, "Índice de figuras"),
            (indices.tablas, LISTA_DE_TABLAS, "Índice de tablas"),
        ];
        for (_, lista, titulo) in pedidas.into_iter().filter(|p| p.0) {
            let t = Trazo::nuevo(titulo, estilo::INTERFAZ_FUERTE, 13.0, estilo::ACENTO);
            let p = Parrafo::nuevo()
                .espaciar(18.0, 8.0)
                .interlineado(1.15)
                .con_siguiente(true)
                .trazo(t);
            self.doc.lista_de_rotulos(lista, &p);
        }
    }
}

fn datos_del_firmante(f: &Firma, ancho: f64) -> Celda {
    let p = Parrafo::nuevo()
        .alinear(Alineacion::Centro)
        .trazo(Trazo::nuevo(&f.rol, estilo::INTERFAZ, 8.0, estilo::GRIS))
        .salto_de_linea()
        .trazo(Trazo::nuevo(
            &f.nombre,
            estilo::INTERFAZ_FUERTE,
            9.5,
            estilo::TINTA,
        ))
        .salto_de_linea()
        .trazo(Trazo::nuevo(
            &f.credencial,
            estilo::INTERFAZ,
            8.5,
            estilo::TINTA,
        ))
        .salto_de_linea()
        .trazo(Trazo::nuevo(
            "Fecha: ____ / ____ / ________",
            estilo::INTERFAZ,
            8.0,
            estilo::GRIS,
        ));
    Celda::nueva(p, ancho)
}
