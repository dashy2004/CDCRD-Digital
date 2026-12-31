//! La tabla de textos compartidos de un `.xls`, solo para saber cuántos hay y cuánto miden.

/// Los datos del registro SST y de sus registros de continuación, leídos como uno solo.
struct Lector<'a> {
    tramos: &'a [&'a [u8]],
    tramo: usize,
    lugar: usize,
}

impl Lector<'_> {
    /// Bytes que quedan en el tramo actual; pasa al siguiente si se acabó.
    fn quedan(&mut self) -> Option<usize> {
        while self.lugar >= self.tramos.get(self.tramo)?.len() {
            self.tramo += 1;
            self.lugar = 0;
        }
        Some(self.tramos[self.tramo].len() - self.lugar)
    }

    fn byte(&mut self) -> Option<u8> {
        self.quedan()?;
        let b = self.tramos[self.tramo][self.lugar];
        self.lugar += 1;
        Some(b)
    }

    fn entero(&mut self, bytes: u32) -> Option<usize> {
        let mut n = 0u32;
        for i in 0..bytes {
            n |= u32::from(self.byte()?) << (8 * i);
        }
        usize::try_from(n).ok()
    }

    fn saltar(&mut self, mut n: usize) -> Option<()> {
        while n > 0 {
            let paso = n.min(self.quedan()?);
            self.lugar += paso;
            n -= paso;
        }
        Some(())
    }

    /// Longitud de la cadena siguiente.
    fn cadena(&mut self) -> Option<usize> {
        let largo = self.entero(2)?;
        let marcas = self.byte()?;
        let tramos_de_formato = if marcas & 0x08 != 0 {
            self.entero(2)?
        } else {
            0
        };
        let fonetica = if marcas & 0x04 != 0 {
            self.entero(4)?
        } else {
            0
        };
        let mut ancho = 1 + usize::from(marcas & 1);
        let mut faltan = largo;
        while faltan > 0 {
            // Cada registro en que continúan los caracteres empieza con su byte de marcas,
            // aunque no traiga más que eso.
            while self.lugar >= self.tramos.get(self.tramo)?.len() {
                self.tramo += 1;
                self.lugar = 0;
                ancho = 1 + usize::from(self.byte()? & 1);
            }
            let caben = (self.quedan()? / ancho).min(faltan);
            if caben == 0 {
                return None;
            }
            self.lugar += caben * ancho;
            faltan -= caben;
        }
        self.saltar(tramos_de_formato.checked_mul(4)?.checked_add(fonetica)?)?;
        Some(largo)
    }
}

/// Longitud de cada cadena; `None` si la tabla trae menos de las que declara.
pub(super) fn longitudes(tramos: &[&[u8]]) -> Option<Vec<usize>> {
    let mut lector = Lector {
        tramos,
        tramo: 0,
        lugar: 0,
    };
    lector.entero(4)?; // usos en total
    let declaradas = lector.entero(4)?;
    let mut largos = Vec::new();
    for _ in 0..declaradas {
        largos.push(lector.cadena()?);
    }
    Some(largos)
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn cuenta_cadenas_partidas_entre_registros() {
        // Dos cadenas: «ab» y «cd», con la segunda cortada a la mitad.
        let primero: &[u8] = &[2, 0, 0, 0, 2, 0, 0, 0, 2, 0, 0, b'a', b'b', 2, 0, 0, b'c'];
        let resto: &[u8] = &[1, b'd', 0]; // continúa en UTF-16
        assert_eq!(longitudes(&[primero, resto]), Some(vec![2, 2]));
        assert_eq!(longitudes(&[primero]), None);
        // Un registro que solo trae las marcas no cuenta como carácter el byte del siguiente.
        assert_eq!(
            longitudes(&[primero, &[0], &[1, b'd', 0]]),
            Some(vec![2, 2])
        );
        assert_eq!(
            longitudes(&[&[9, 0, 0, 0, 9, 0, 0, 0, 1, 0, 0, b'a']]),
            None
        );
    }
}
