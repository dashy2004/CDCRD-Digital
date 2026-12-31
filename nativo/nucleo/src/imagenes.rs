//! Tipo y tamaño de las imágenes PNG y JPEG, leídos de su cabecera.

use std::path::Path;

use crate::{ErrorNucleo, Resultado};

#[derive(Debug, Clone, PartialEq)]
pub struct Imagen {
    pub datos: Vec<u8>,
    pub extension: &'static str,
    pub ancho: u32,
    pub alto: u32,
}

impl Imagen {
    pub fn leer(ruta: &Path) -> Resultado<Self> {
        let datos = std::fs::read(ruta).map_err(|e| ErrorNucleo::archivo(ruta, e))?;
        Self::desde_bytes(datos)
            .ok_or_else(|| ErrorNucleo::formato(ruta, "se esperaba una imagen PNG o JPEG"))
    }

    pub fn desde_bytes(datos: Vec<u8>) -> Option<Self> {
        let (extension, (ancho, alto)) = match medida_png(&datos) {
            Some(m) => ("png", m),
            None => ("jpeg", medida_jpeg(&datos)?),
        };
        (ancho > 0 && alto > 0).then_some(Self {
            datos,
            extension,
            ancho,
            alto,
        })
    }

    /// Alto que corresponde a un ancho dado, sin deformar.
    pub fn alto_para(&self, ancho: f64) -> f64 {
        ancho * f64::from(self.alto) / f64::from(self.ancho)
    }

    pub fn ancho_para(&self, alto: f64) -> f64 {
        alto * f64::from(self.ancho) / f64::from(self.alto)
    }
}

fn medida_png(d: &[u8]) -> Option<(u32, u32)> {
    let resto = d.strip_prefix(b"\x89PNG\r\n\x1a\n")?;
    let numero = |i: usize| Some(u32::from_be_bytes(resto.get(i..i + 4)?.try_into().ok()?));
    (resto.get(4..8)? == b"IHDR").then_some(())?;
    Some((numero(8)?, numero(12)?))
}

fn medida_jpeg(d: &[u8]) -> Option<(u32, u32)> {
    d.strip_prefix(b"\xFF\xD8")?;
    let corto = |i: usize| Some(u16::from_be_bytes(d.get(i..i + 2)?.try_into().ok()?));
    let mut i = 2;
    loop {
        if *d.get(i)? != 0xFF {
            return None;
        }
        let marca = *d.get(i + 1)?;
        match marca {
            0xFF => i += 1,               // relleno
            0x01 | 0xD0..=0xD8 => i += 2, // marcas sin contenido
            0xC0..=0xCF if !matches!(marca, 0xC4 | 0xC8 | 0xCC) => {
                return Some((u32::from(corto(i + 7)?), u32::from(corto(i + 5)?)));
            }
            _ => i += 2 + usize::from(corto(i + 2)?),
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    fn png(ancho: u32, alto: u32) -> Vec<u8> {
        let mut d = b"\x89PNG\r\n\x1a\n\0\0\0\rIHDR".to_vec();
        d.extend(ancho.to_be_bytes());
        d.extend(alto.to_be_bytes());
        d
    }

    #[test]
    fn mide_png() {
        let i = Imagen::desde_bytes(png(400, 200)).unwrap();
        assert_eq!((i.extension, i.ancho, i.alto), ("png", 400, 200));
        assert!((i.alto_para(10.0) - 5.0).abs() < 1e-9);
    }

    #[test]
    fn mide_jpeg_saltando_segmentos() {
        let d = b"\xFF\xD8\xFF\xE0\x00\x04ab\xFF\xC0\x00\x11\x08\x00\x64\x00\xC8".to_vec();
        let i = Imagen::desde_bytes(d).unwrap();
        assert_eq!((i.extension, i.ancho, i.alto), ("jpeg", 200, 100));
    }

    #[test]
    fn rechaza_lo_que_no_es_imagen_o_esta_cortado() {
        assert!(Imagen::desde_bytes(b"hola".to_vec()).is_none());
        assert!(Imagen::desde_bytes(b"\xFF\xD8\xFF\xE0".to_vec()).is_none());
        assert!(Imagen::desde_bytes(png(0, 5)).is_none());
    }
}
