//! Topes contra archivos que, con pocos bytes, agotarían la memoria o el tiempo. Ningún libro
//! de cargas ni de espectro se acerca a ellos.

const MIB: usize = 1024 * 1024;

/// Hasta dónde se lee un libro y con cuánta exigencia.
#[derive(Clone, Copy)]
pub(super) struct Opciones {
    /// Bytes, ya descomprimidos, de una parte del archivo.
    pub parte: u64,
    /// Entre todas las partes que se descomprimen.
    pub total: u64,
    /// Celdas en todo el libro, contando las vacías intermedias.
    celdas: usize,
    /// Caracteres de texto repartidos entre todas las celdas.
    texto: usize,
    /// Una celda con error («#N/A») queda como texto en vez de vacía, para que se note; una
    /// fórmula sin calcular y una celda o fila fuera de orden no se admiten.
    pub estricta: bool,
}

impl Opciones {
    pub const LIBRO: Self = Self {
        parte: 32 * MIB as u64,
        total: 64 * MIB as u64,
        celdas: 4_000_000,
        texto: 64 * MIB,
        estricta: false,
    };
    pub const EXPORTACION: Self = Self {
        parte: 128 * MIB as u64,
        total: 256 * MIB as u64,
        celdas: 8_000_000,
        texto: 128 * MIB,
        estricta: true,
    };
}

pub(super) const HOJAS: usize = 1_000;

/// Lo que queda por gastar al leer un libro.
pub(super) struct Presupuesto {
    celdas: usize,
    texto: usize,
}

impl Default for Presupuesto {
    fn default() -> Self {
        Opciones::LIBRO.into()
    }
}

impl From<Opciones> for Presupuesto {
    fn from(opciones: Opciones) -> Self {
        Self {
            celdas: opciones.celdas,
            texto: opciones.texto,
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
