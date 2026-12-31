//! Entrega académica: la portada nombra a los integrantes, al profesor y la asignatura, y no hay
//! credenciales profesionales ni firmas.

use super::{unir, Generador};
use crate::config::Memoria;
use crate::docx::{estilo, Alineacion, Parrafo, Trazo};

/// Pie de las páginas: el que se escribió o la asignatura y la institución.
pub(super) fn pie(cfg: &Memoria) -> String {
    let a = &cfg.academica;
    match a.pie.as_str() {
        "" => unir(" · ", &[&a.asignatura, &a.institucion]),
        escrito => escrito.to_owned(),
    }
}

impl Generador<'_> {
    /// Lo que va abajo a la derecha de la portada, donde la entrega profesional pone al
    /// responsable: integrantes con su matrícula, profesor, asignatura y fecha.
    pub(super) fn personas_de_portada(&self) -> Parrafo {
        let a = &self.cfg.academica;
        let gris = |t| Trazo::nuevo(t, estilo::INTERFAZ, 8.5, estilo::GRIS);
        let normal = |t| Trazo::nuevo(t, estilo::INTERFAZ, 10.0, estilo::TINTA);
        let mut p = Parrafo::nuevo()
            .alinear(Alineacion::Derecha)
            .interlineado(1.2);
        if !a.integrantes.is_empty() {
            p = p.trazo(gris("Preparado por")).salto_de_linea();
        }
        for integrante in &a.integrantes {
            p = p.trazo(Trazo::nuevo(
                &integrante.0,
                estilo::INTERFAZ_FUERTE,
                10.5,
                estilo::TINTA,
            ));
            if !integrante.1.is_empty() {
                p = p.trazo(gris("   ")).trazo(gris(&integrante.1));
            }
            p = p.salto_de_linea();
        }
        // «Profesor: » delante, salvo que el texto ya diga quién es, como en «Asesor: …».
        let profesor = match a.profesor.as_str() {
            "" => String::new(),
            con_cargo if con_cargo.contains(':') => con_cargo.to_owned(),
            nombre => format!("Profesor: {nombre}"),
        };
        let lugar = unir(" · ", &[&a.institucion, &a.facultad, &a.asignatura]);
        for linea in [&profesor, &lugar] {
            if !linea.is_empty() {
                p = p.trazo(gris(linea)).salto_de_linea();
            }
        }
        p.salto_de_linea()
            .trazo(normal(&self.cfg.portada.lugar_fecha))
    }
}
