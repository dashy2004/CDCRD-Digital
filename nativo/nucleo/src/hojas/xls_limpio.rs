//! Antes de entregar un `.xls` a `calamine` se le quita lo que reconstruiría sin que aquí se
//! use: las fórmulas (queda su último valor), los nombres definidos, las dimensiones y las
//! celdas combinadas. Pocos bytes de eso pueden pedirle gigas de memoria.

use std::io::{Cursor, Write};

const FORMULA: u16 = 0x0006;
/// Registros que se anulan enteros: SHRFMLA, ARRAY, LBL, EXTERNSHEET, DIMENSIONS y MERGECELLS.
const SOBRANTES: [u16; 6] = [0x04BC, 0x0221, 0x0018, 0x0017, 0x0200, 0x00E5];
/// Un tipo que `calamine` no reconoce.
const IGNORADO: [u8; 2] = [0, 0];
/// Cabecera del registro, y en los datos, lo que precede a los tokens de una fórmula.
const TOKENS: usize = 4 + 20;

pub(super) fn sobra(tipo: u16) -> bool {
    tipo == FORMULA || SOBRANTES.contains(&tipo)
}

/// Anula los registros que empiezan en `lugares`; `None` si una fórmula está mal formada.
pub(super) fn anular(flujo: &mut [u8], lugares: &[usize]) -> Option<()> {
    for &lugar in lugares {
        let registro = flujo.get_mut(lugar..)?;
        let cabecera: [u8; 4] = registro.get(..4)?.try_into().ok()?;
        if u16::from_le_bytes([cabecera[0], cabecera[1]]) != FORMULA {
            registro[..2].copy_from_slice(&IGNORADO);
            continue;
        }
        let fin = 4 + usize::from(u16::from_le_bytes([cabecera[2], cabecera[3]]));
        // Queda como un argumento omitido: un solo token (PtgMissArg) y ningún texto.
        registro
            .get_mut(..fin)?
            .get_mut(TOKENS..TOKENS + 3)?
            .copy_from_slice(&[1, 0, 0x16]);
    }
    Some(())
}

/// Un contenedor nuevo, en memoria, con el flujo como único contenido.
pub(super) fn empaquetar(flujo: &[u8]) -> std::io::Result<Cursor<Vec<u8>>> {
    let memoria = Cursor::new(Vec::new());
    let mut contenedor = cfb::CompoundFile::create_with_version(cfb::Version::V3, memoria)?;
    let mut destino = contenedor.create_stream("Workbook")?;
    destino.write_all(flujo)?;
    destino.flush()?;
    drop(destino);
    contenedor.flush()?;
    Ok(contenedor.into_inner())
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn anula_formulas_y_sobrantes() {
        let mut flujo = vec![0x06, 0, 25, 0];
        flujo.extend([9; 25]);
        flujo.extend([0x18, 0, 1, 0, 7]);
        anular(&mut flujo, &[0, 29]).unwrap();
        assert_eq!(flujo[..2], [0x06, 0]);
        assert_eq!(flujo[24..27], [1, 0, 0x16]);
        assert_eq!(flujo[29..], [0, 0, 1, 0, 7]);
        let mut corta = vec![0x06, 0, 22, 0];
        corta.extend([9; 40]);
        assert!(anular(&mut corta, &[0]).is_none());
        assert!(sobra(0x04BC) && !sobra(0x0203));
    }
}
