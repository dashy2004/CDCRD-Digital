//! El capítulo de observaciones: lo que el ingeniero debe confirmar antes de emitir.

use super::Generador;

impl Generador<'_> {
    /// Escribe el capítulo y devuelve las observaciones; sin ninguna, no hay capítulo.
    pub(super) fn capitulo_observaciones(&mut self, n: u32) -> Vec<String> {
        for b in &self.datos.bloques {
            self.observaciones_de_bloque(b);
        }
        let todas = self.por_mostrar();
        if todas.is_empty() {
            return todas;
        }
        self.abrir_capitulo(&n.to_string(), &format!("{n}  Observaciones para revisión"));
        self.parrafo(
            "Al reunir los datos de los distintos programas se detectaron los puntos siguientes. No se corrigió ningún \
             valor: se listan para que el ingeniero responsable los confirme o ajuste antes de emitir el documento.",
        );
        let grupos = self.repartir(&todas);
        for (k, (titulo, textos)) in grupos.iter().enumerate() {
            self.seccion(&format!("{n}.{}", k + 1), titulo);
            self.vinetas(textos, 10.5);
        }
        todas
    }

    /// Las de `memoria.json`, los avisos de lectura y las del documento, sin repetir ni las que
    /// se pidió omitir.
    fn por_mostrar(&self) -> Vec<String> {
        let mut todas: Vec<String> = Vec::new();
        let fuentes = [
            &self.cfg.observaciones_extra,
            &self.datos.avisos,
            &self.observaciones,
        ];
        for o in fuentes.into_iter().flatten() {
            let mut omitir = self.cfg.observaciones_omitir.iter();
            let omitida = omitir.any(|x| !x.is_empty() && o.contains(x));
            if !o.trim().is_empty() && !omitida && !todas.contains(o) {
                todas.push(o.clone());
            }
        }
        todas
    }

    /// Las generales y las de cada bloque, que llevan su nombre delante. Solo los grupos con algo.
    fn repartir(&self, todas: &[String]) -> Vec<(String, Vec<String>)> {
        let bloques = self.datos.bloques.iter().map(|b| b.nombre.clone());
        let mut grupos: Vec<(String, Vec<String>)> = std::iter::once("Generales".to_owned())
            .chain(bloques)
            .map(|titulo| (titulo, Vec::new()))
            .collect();
        for o in todas {
            let propio = |nombre: &str| o.strip_prefix(nombre)?.strip_prefix(':');
            let del_bloque = grupos
                .iter()
                .enumerate()
                .skip(1)
                .find_map(|(i, (nombre, _))| Some((i, propio(nombre)?.trim())));
            let (i, texto) = del_bloque.unwrap_or((0, o));
            let texto = con_mayuscula(texto);
            grupos[i].1.push(texto);
        }
        grupos.retain(|(_, textos)| !textos.is_empty());
        grupos
    }
}

fn con_mayuscula(s: &str) -> String {
    let mut letras = s.chars();
    letras
        .next()
        .map(|c| c.to_uppercase().chain(letras).collect())
        .unwrap_or_default()
}
