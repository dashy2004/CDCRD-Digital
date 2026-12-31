//! Topes contra archivos que, con pocos bytes, agotarían la memoria o el tiempo. Ningún libro
//! de cargas ni de espectro se acerca a ellos.

/// Celdas en todo el libro, contando las vacías intermedias.
const CELDAS: usize = 4_000_000;
/// Caracteres de texto repartidos entre todas las celdas.
const TEXTO: usize = 64 * 1024 * 1024;
pub(super) const HOJAS: usize = 1_000;

/// Lo que queda por gastar al leer un libro.
pub(super) struct Presupuesto {
    celdas: usize,
    texto: usize,
}

impl Default for Presupuesto {
    fn default() -> Self {
        Self {
            celdas: CELDAS,
            texto: TEXTO,
        }
    }
}

impl Presupuesto {
    pub fn celdas(&mut self, n: usize) -> Result<(), String> {
        self.celdas = self
            .celdas
            .checked_sub(n)
            .ok_or("la hoja es demasiado grande")?;
        Ok(())
    }

    pub fn texto(&mut self, n: usize) -> Result<(), String> {
        self.texto = self
            .texto
            .checked_sub(n)
            .ok_or("el libro trae demasiado texto")?;
        Ok(())
    }
}
