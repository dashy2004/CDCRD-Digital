//! Núcleo de CDCRD-Digital: lectura de losas, verificaciones y memoria de cálculo.
//!
//! No usa la red, ni abre ETABS, ni un asistente de IA. Las mismas entradas dan la misma salida.

pub mod bloques;
pub mod capitulos;
pub mod cargas;
pub mod config;
pub mod datos;
pub mod dibujos;
pub mod docx;
pub mod error;
pub mod etabs;
pub mod hojas;
pub mod imagenes;
pub mod losas;
pub mod memoria;
pub mod piezas;
pub mod proyecto;
pub mod sismo;
pub mod sitio;
mod solidos;
pub mod tekla;
pub mod texto;
pub mod verificaciones;

pub use error::{ErrorNucleo, Resultado};
