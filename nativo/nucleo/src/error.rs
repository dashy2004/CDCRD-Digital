//! Errores del núcleo. El mensaje va dirigido a quien usa el programa, no a quien lo programa.

use std::fmt;
use std::path::Path;

pub type Resultado<T> = Result<T, ErrorNucleo>;

#[derive(Debug)]
pub enum ErrorNucleo {
    /// Un archivo que no se pudo leer o escribir.
    Archivo { ruta: String, causa: String },
    /// Un JSON mal formado o con un tipo inesperado.
    Formato { ruta: String, causa: String },
    /// Un dato de entrada que falta o no se admite.
    Entrada(String),
}

impl ErrorNucleo {
    pub fn archivo(ruta: &Path, causa: impl fmt::Display) -> Self {
        Self::Archivo {
            ruta: ruta.display().to_string(),
            causa: causa.to_string(),
        }
    }

    pub fn formato(ruta: &Path, causa: impl fmt::Display) -> Self {
        Self::Formato {
            ruta: ruta.display().to_string(),
            causa: causa.to_string(),
        }
    }
}

impl fmt::Display for ErrorNucleo {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Archivo { ruta, causa } => {
                write!(f, "no se pudo usar el archivo {ruta}: {causa}")
            }
            Self::Formato { ruta, causa } => {
                write!(f, "{ruta} no tiene el formato esperado: {causa}")
            }
            Self::Entrada(m) => f.write_str(m),
        }
    }
}

impl std::error::Error for ErrorNucleo {}
