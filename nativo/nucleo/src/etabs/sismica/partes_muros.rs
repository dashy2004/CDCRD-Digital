//! Las tablas que hacen falta para el diafragma y las irregularidades: los machones de muro de
//! cada piso, las riostras y qué sección de área hay en cada nivel.

use crate::etabs::unidades::Magnitud;
use crate::Resultado;

use super::hoja::{texto_en, Tabla};
use super::{AreaAsignada, Machon};

/// Los machones de «Pier Section Properties»: dónde está cada muro en cada piso.
pub(super) fn leer_machones(t: &Tabla) -> Resultado<Vec<Machon>> {
    let (piso, nombre) = (t.texto(&["Story"])?, t.texto(&["Pier"])?);
    let angulo = t.texto(&["AxisAngle", "Axis Angle"])?;
    let largo = |que: &str| t.numero(&[que], Magnitud::Longitud);
    let ancho = [largo("Width Bottom")?, largo("Width Top")?];
    let espesor = [largo("Thickness Bottom")?, largo("Thickness Top")?];
    let centro = [
        [
            largo("CG Bottom X")?,
            largo("CG Bottom Y")?,
            largo("CG Bottom Z")?,
        ],
        [largo("CG Top X")?, largo("CG Top Y")?, largo("CG Top Z")?],
    ];
    let mut machones = Vec::new();
    for f in t.filas() {
        let texto = texto_en(f, angulo);
        let grados: f64 = texto
            .parse()
            .map_err(|_| t.falla(format!("«{texto}» no es un ángulo en «AxisAngle»")))?;
        if !grados.is_finite() {
            return Err(t.falla("trae un ángulo que no es finito"));
        }
        let mut cg = [[0.0; 3]; 2];
        for (extremo, columnas) in centro.iter().enumerate() {
            for (eje, columna) in columnas.iter().enumerate() {
                cg[extremo][eje] = columna.exigido(f, t, "CG")?;
            }
        }
        machones.push(Machon {
            piso: texto_en(f, piso),
            nombre: texto_en(f, nombre),
            angulo: grados,
            ancho: [
                ancho[0].exigido(f, t, "Width Bottom")?,
                ancho[1].exigido(f, t, "Width Top")?,
            ],
            espesor: [
                espesor[0].exigido(f, t, "Thickness Bottom")?,
                espesor[1].exigido(f, t, "Thickness Top")?,
            ],
            centro: cg,
        });
    }
    Ok(machones)
}

/// La sección y el tipo de cada objeto de área, con su piso.
pub(super) fn leer_areas(t: &Tabla) -> Resultado<Vec<AreaAsignada>> {
    let (piso, seccion) = (
        t.texto(&["Story"])?,
        t.texto(&["Section Property", "SectProp"])?,
    );
    let tipo = t.texto(&["Property Type", "PropType"])?;
    let nombre = t.texto_opcional(&["UniqueName"]);
    let filas = t.filas();
    Ok(filas
        .map(|f| AreaAsignada {
            nombre: nombre.map_or(String::new(), |n| texto_en(f, n)),
            piso: texto_en(f, piso),
            seccion: texto_en(f, seccion),
            tipo: texto_en(f, tipo),
        })
        .collect())
}
