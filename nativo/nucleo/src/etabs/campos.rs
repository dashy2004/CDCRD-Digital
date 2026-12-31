//! Las tablas y los campos que se usan, con su clave en la API y su nombre visible.
//!
//! Fuente: «Table and Field Keys.xml» de ETABS 23.3.0, que instala el propio programa. Ese
//! archivo es de CSI y no se copia ni se lee: aquí van solo los pares que hacen falta. Los
//! nombres del diseño de elementos valen para todos los códigos del archivo; donde uno
//! llama distinto al mismo campo, van las dos formas.

use super::unidades::Magnitud;

pub(super) const PISOS: &str = "Story Definitions";
pub(super) const MATERIALES: &str = "Material Properties - General";
pub(super) const CONCRETOS: &str = "Material Properties - Concrete Data";
pub(super) const PORTICO: &str = "Frame Section Property Definitions - Summary";
pub(super) const AREA: &str = "Area Section Property Definitions - Summary";
pub(super) const PATRONES: &str = "Load Pattern Definitions";
pub(super) const CARGAS_LOSA: &str = "Shell Uniform Load Sets";
pub(super) const FUENTE_MASA: &str = "Mass Source Definition";
pub(super) const MASA: &str = "Mass Summary by Story";
pub(super) const SISMO_AUTO: &str = "Load Pattern Definitions - Auto Seismic - User Coefficient";
pub(super) const CASOS: &str = "Load Case Definitions - Summary";
pub(super) const COMBOS: &str = "Load Combination Definitions";
pub(super) const BASE: &str = "Base Reactions";
pub(super) const DERIVAS: &str = "Story Drifts";
pub(super) const CORTANTES: &str = "Story Forces";
pub(super) const MODAL: &str = "Modal Participating Mass Ratios";
pub(super) const PROYECTO: &str = "Project Information";
pub(super) const PROGRAMA: &str = "Program Control";
pub(super) const ASIG_PORTICO: &str = "Frame Assignments - Section Properties";
pub(super) const ASIG_AREA: &str = "Area Assignments - Section Properties";
pub(super) const COLUMNAS: &str = "Concrete Column Design Summary";
pub(super) const VIGAS: &str = "Concrete Beam Design Summary";
pub(super) const NUDOS: &str = "Concrete Joint Design Summary";
pub(super) const PILAS: &str = "Pier Label Definitions";
pub(super) const ASIG_PILAS: &str = "Area Assignments - Pier Labels";
pub(super) const MUROS: &str = "Shear Wall Pier Design Summary";
pub(super) const MUROS_PREF: &str = "Shear Wall Design Preferences";
pub(super) const MUROS_COMBOS: &str = "Shear Wall Design Load Combination Data";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clase {
    Texto,
    /// Solo importa si la celda trae algo, así que su unidad no se mira.
    Marca,
    Numero(Magnitud),
}

/// Qué pasa si la tabla no trae la columna. ETABS omite las que están vacías de arriba abajo.
/// Lo que pasa si la vacía es una celda suelta está en `vacias.rs`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Presencia {
    /// Es un error, y también una fila que termine antes de ella.
    Completa,
    /// Es un error.
    Obligatoria,
    /// Se avisa y queda vacía.
    Avisar,
    /// Queda vacía: es normal que falte.
    Opcional,
}

#[derive(Debug)]
pub(super) struct Campo {
    /// Clave en la API, que también se admite como encabezado.
    pub clave: &'static str,
    pub visibles: &'static [&'static str],
    /// Principio del código y nombre que solo vale en él: en otros, el mismo nombre es otro campo.
    pub en_codigo: Option<(&'static str, &'static str)>,
    pub clase: Clase,
    pub presencia: Presencia,
}

#[derive(Debug)]
pub(super) struct Definicion {
    pub nombre: &'static str,
    /// El nombre real lleva detrás el código de diseño: «… - ACI 318-19».
    pub con_codigo: bool,
    pub campos: &'static [Campo],
}

const fn campo(
    clave: &'static str,
    visibles: &'static [&'static str],
    clase: Clase,
    presencia: Presencia,
) -> Campo {
    Campo {
        clave,
        visibles,
        en_codigo: None,
        clase,
        presencia,
    }
}

const fn segun_codigo(
    clave: &'static str,
    visibles: &'static [&'static str],
    codigo: &'static str,
    nombre: &'static str,
) -> Campo {
    Campo {
        en_codigo: Some((codigo, nombre)),
        ..campo(clave, visibles, Texto, Opcional)
    }
}

const fn tabla(nombre: &'static str, campos: &'static [Campo]) -> Definicion {
    Definicion {
        nombre,
        con_codigo: false,
        campos,
    }
}

const fn por_codigo(nombre: &'static str, campos: &'static [Campo]) -> Definicion {
    Definicion {
        nombre,
        con_codigo: true,
        campos,
    }
}

use Clase::{Marca, Numero, Texto};
use Magnitud::{
    Adimensional, Area, AreaPorLongitud, Fuerza, Inercia, Longitud, Masa, Porcentaje, Presion,
    Tiempo,
};
use Presencia::{Avisar, Completa, Obligatoria, Opcional};

#[rustfmt::skip]
pub(super) static TABLAS: [Definicion; 28] = [
    tabla(PROYECTO, &[campo("ModelName", &["Model Name"], Texto, Opcional)]),
    tabla(PROGRAMA, &[
        campo("ProgramName", &[], Texto, Opcional),
        campo("Version", &[], Texto, Opcional),
        campo("ConcFrmCode", &[], Texto, Opcional),
    ]),
    tabla(PISOS, &[
        campo("Story", &["Name"], Texto, Obligatoria),
        campo("Height", &[], Numero(Longitud), Completa),
    ]),
    tabla(MATERIALES, &[
        campo("Material", &[], Texto, Obligatoria),
        campo("Type", &[], Texto, Obligatoria),
    ]),
    tabla(CONCRETOS, &[
        campo("Material", &[], Texto, Obligatoria),
        campo("Fc", &[], Numero(Presion), Obligatoria),
    ]),
    tabla(PORTICO, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("Material", &[], Texto, Opcional),
        campo("Shape", &[], Texto, Opcional),
        campo("Area", &[], Numero(Area), Obligatoria),
        campo("I33", &[], Numero(Inercia), Obligatoria),
        campo("I22", &[], Numero(Inercia), Obligatoria),
        campo("JMod", &["J Modifier"], Numero(Adimensional), Avisar),
        campo("I3Mod", &["I33 Modifier"], Numero(Adimensional), Avisar),
        campo("I2Mod", &["I22 Modifier"], Numero(Adimensional), Avisar),
    ]),
    tabla(AREA, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("Type", &[], Texto, Obligatoria),
        campo("AnalType", &["Element Type"], Texto, Opcional),
        campo("Material", &[], Texto, Opcional),
        campo("TotalThick", &["Total Thickness"], Numero(Longitud), Avisar),
    ]),
    tabla(PATRONES, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("IsAuto", &["Is Auto Load"], Texto, Opcional),
        campo("Type", &[], Texto, Obligatoria),
        campo("SelfWtMult", &["Self Weight Multiplier"], Texto, Avisar),
        campo("AutoLoad", &["Auto Load"], Texto, Opcional),
    ]),
    tabla(CARGAS_LOSA, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("LoadPattern", &["Load Pattern"], Texto, Obligatoria),
        campo("LoadValue", &["Load Value"], Numero(Presion), Opcional),
    ]),
    tabla(FUENTE_MASA, &[
        campo("LoadPattern", &["Load Pattern"], Texto, Opcional),
        campo("Multiplier", &[], Numero(Adimensional), Opcional),
    ]),
    tabla(CASOS, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("Type", &[], Texto, Obligatoria),
    ]),
    tabla(COMBOS, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("Type", &[], Texto, Obligatoria),
        campo("LoadName", &["Load Name"], Texto, Avisar),
        campo("SF", &[], Numero(Adimensional), Opcional),
        campo("Notes", &[], Texto, Opcional),
    ]),
    // En las asignaciones cuentan todas las columnas: el motor en Python busca los nombres de
    // sección en la fila entera.
    tabla(ASIG_PORTICO, &[
        campo("Story", &[], Texto, Opcional),
        campo("Label", &[], Texto, Opcional),
        campo("UniqueName", &[], Texto, Opcional),
        campo("Shape", &[], Texto, Opcional),
        campo("AutoSelect", &["Auto Select List"], Texto, Opcional),
        campo("SectProp", &["Section Property"], Texto, Obligatoria),
    ]),
    tabla(ASIG_AREA, &[
        campo("Story", &[], Texto, Opcional),
        campo("Label", &[], Texto, Opcional),
        campo("UniqueName", &[], Texto, Obligatoria),
        campo("SectProp", &["Section Property"], Texto, Obligatoria),
        campo("PropType", &["Property Type"], Texto, Opcional),
    ]),
    tabla(PILAS, &[campo("Name", &[], Texto, Obligatoria)]),
    tabla(ASIG_PILAS, &[
        campo("UniqueName", &[], Texto, Obligatoria),
        campo("PierName", &["Pier Name"], Texto, Avisar),
    ]),
    tabla(MASA, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("UX", &[], Numero(Masa), Completa),
        campo("UY", &[], Numero(Masa), Completa),
    ]),
    // El archivo de CSI no trae los dos últimos, aunque la API sí los devuelve: el nombre
    // visible es el que se espera por el resto del programa.
    tabla(SISMO_AUTO, &[
        campo("Name", &[], Texto, Obligatoria),
        campo("C", &[], Numero(Adimensional), Avisar),
        campo("WeightUsed", &["Weight Used"], Numero(Fuerza), Avisar),
        campo("BaseShear", &["Base Shear"], Numero(Fuerza), Avisar),
    ]),
    tabla(BASE, &[
        campo("OutputCase", &["Output Case"], Texto, Obligatoria),
        campo("StepType", &["Step Type"], Texto, Opcional),
        campo("FX", &[], Numero(Fuerza), Completa),
        campo("FY", &[], Numero(Fuerza), Completa),
        campo("FZ", &[], Numero(Fuerza), Completa),
    ]),
    tabla(DERIVAS, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("OutputCase", &["Output Case"], Texto, Obligatoria),
        campo("Direction", &[], Texto, Obligatoria),
        campo("Drift", &[], Numero(Adimensional), Completa),
    ]),
    tabla(CORTANTES, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("OutputCase", &["Output Case"], Texto, Obligatoria),
        campo("Location", &[], Texto, Obligatoria),
        campo("VX", &[], Numero(Fuerza), Completa),
        campo("VY", &[], Numero(Fuerza), Completa),
    ]),
    tabla(MODAL, &[
        campo("Case", &[], Texto, Opcional),
        campo("Mode", &[], Numero(Adimensional), Completa),
        campo("Period", &[], Numero(Tiempo), Completa),
        campo("UX", &[], Numero(Adimensional), Completa),
        campo("UY", &[], Numero(Adimensional), Completa),
        campo("UZ", &[], Numero(Adimensional), Completa),
        campo("SumUX", &[], Numero(Adimensional), Completa),
        campo("SumUY", &[], Numero(Adimensional), Completa),
        campo("SumUZ", &[], Numero(Adimensional), Completa),
        campo("RX", &[], Numero(Adimensional), Completa),
        campo("RY", &[], Numero(Adimensional), Completa),
        campo("RZ", &[], Numero(Adimensional), Completa),
    ]),
    por_codigo(COLUMNAS, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("UniqueName", &[], Texto, Obligatoria),
        campo("DesignSect", &[], Texto, Obligatoria),
        campo("DesignOpt", &[], Texto, Opcional),
        campo("Status", &[], Texto, Opcional),
        campo("PMMRatio", &[], Numero(Adimensional), Avisar),
        campo("PMMCombo", &[], Texto, Avisar),
        campo("As", &[], Numero(Area), Avisar),
        campo("AsMin", &[], Numero(Area), Avisar),
        campo("WarnMsg", &[], Texto, Avisar),
        campo("ErrMsg", &[], Texto, Avisar),
    ]),
    por_codigo(VIGAS, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("UniqueName", &[], Texto, Obligatoria),
        campo("DesignSect", &[], Texto, Obligatoria),
        campo("Status", &[], Texto, Opcional),
        campo("AsTop", &[], Numero(Area), Avisar),
        campo("AsBot", &[], Numero(Area), Avisar),
        campo("VRebar", &[], Numero(AreaPorLongitud), Avisar),
        campo("WarnMsg", &[], Texto, Avisar),
        campo("ErrMsg", &[], Texto, Avisar),
    ]),
    por_codigo(NUDOS, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("UniqueName", &[], Texto, Obligatoria),
        campo("DesignSect", &[], Texto, Opcional),
        campo("Status", &[], Texto, Opcional),
        campo("BCMajRatio", &[], Numero(Adimensional), Avisar),
        campo("BCMinRatio", &[], Numero(Adimensional), Avisar),
        campo("JSMajRatio", &[], Numero(Adimensional), Avisar),
        campo("JSMinRatio", &[], Numero(Adimensional), Avisar),
        campo("WarnMsg", &[], Texto, Avisar),
        campo("ErrMsg", &[], Texto, Avisar),
    ]),
    por_codigo(MUROS, &[
        campo("Story", &[], Texto, Obligatoria),
        campo("Pier", &["Pier Label"], Texto, Obligatoria),
        campo("PierSec", &["Pier Section"], Texto, Opcional),
        campo("DesignType", &["Design Type"], Texto, Opcional),
        campo("PierLeg", &["Pier Leg"], Texto, Opcional),
        campo("Length", &[], Numero(Longitud), Obligatoria),
        campo("Thickness", &[], Numero(Longitud), Obligatoria),
        campo("ShearAv", &["Shear Rebar"], Numero(AreaPorLongitud), Avisar),
        campo("DCRatio", &["D/C Ratio"], Numero(Adimensional), Opcional),
        campo("ReinfPcent", &["Required Reinf. Percentage"], Numero(Porcentaje), Opcional),
        campo("CurrPcent", &["Current Reinf. Percentage"], Numero(Porcentaje), Opcional),
        campo("BZoneL", &["Boundary Zone Left"], Marca, Opcional),
        campo("BZoneR", &["Boundary Zone Right"], Marca, Opcional),
        campo("WarnMsg", &["Warnings"], Texto, Avisar),
        campo("ErrMsg", &["Errors"], Texto, Avisar),
    ]),
    // Cada código trae solo una parte; el orden es el de la memoria.
    por_codigo(MUROS_PREF, &[
        segun_codigo("Ductility", &[], "ACI 318", "Ductility Type"),
        campo("SDC", &["Seismic Design Category"], Texto, Opcional),
        campo("R", &["Design System R"], Texto, Opcional),
        campo("Omega0", &["Design System Omega0"], Texto, Opcional),
        campo("Cd", &["System Cd", "System Q"], Texto, Opcional),
        campo("Rho", &["Design System Rho"], Texto, Opcional),
        campo("PhiShrSeis", &["Phi (Shear Seismic)"], Texto, Opcional),
        segun_codigo("PhiShrTor", &["Phi (Shear and Torsion)"], "ACI 530", "Phi (Shear)"),
        // El nombre visible lleva esa errata en el programa.
        campo("DCLimit", &["Utlization Factor Limit"], Texto, Opcional),
        campo("RebarMat", &["Rebar Material"], Texto, Opcional),
    ]),
    tabla(MUROS_COMBOS, &[
        campo("ComboType", &["Combo Type"], Texto, Obligatoria),
        campo("ComboName", &["Combo Name"], Texto, Obligatoria),
    ]),
];

/// La tabla que corresponde a un nombre completo y el código que lleva detrás, si lleva.
pub(super) fn definicion_de(completo: &str) -> Option<(&'static Definicion, &str)> {
    TABLAS.iter().find_map(|d| {
        if d.nombre == completo {
            return Some((d, ""));
        }
        let codigo = completo.strip_prefix(d.nombre)?.strip_prefix(" - ")?.trim();
        (d.con_codigo && !codigo.is_empty()).then_some((d, codigo))
    })
}

impl Presencia {
    pub fn es_exigida(self) -> bool {
        matches!(self, Self::Completa | Self::Obligatoria)
    }
}

impl Campo {
    pub fn se_llama(&self, encabezado: &str, codigo: &str) -> bool {
        self.clave == encabezado
            || self.visibles.contains(&encabezado)
            || self
                .en_codigo
                .is_some_and(|(c, nombre)| codigo.starts_with(c) && nombre == encabezado)
    }

    /// Nombre que ve quien usa ETABS.
    pub fn visible(&self) -> &'static str {
        self.visibles.first().copied().unwrap_or(self.clave)
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;

    #[test]
    fn tablas_con_y_sin_codigo() {
        let (d, codigo) = definicion_de("Concrete Beam Design Summary - ACI 318-19").unwrap();
        assert_eq!((d.nombre, codigo), (VIGAS, "ACI 318-19"));
        let (d, codigo) = definicion_de(SISMO_AUTO).unwrap();
        assert_eq!((d.nombre, codigo), (SISMO_AUTO, ""));
        for otra in [
            "Load Pattern Definitions - Auto Wind - User",
            "Concrete Beam Design Summary - ",
            "Concrete Beam Flexure Envelope - ACI 318-19",
            "Story Drifts - Otra",
            "",
        ] {
            assert!(definicion_de(otra).is_none(), "{otra}");
        }
    }

    #[test]
    fn ningun_encabezado_sirve_para_dos_campos() {
        for d in &TABLAS {
            for c in d.campos {
                for nombre in c.visibles.iter().chain([&c.clave]) {
                    let cuantos = d.campos.iter().filter(|o| o.se_llama(nombre, "")).count();
                    assert_eq!(cuantos, 1, "{}: {nombre}", d.nombre);
                }
            }
        }
    }
}
